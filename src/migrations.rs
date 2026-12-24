//! Schema setup, separate from serving: applies the component baselines and then the forward
//! migrations in their global order under one advisory lock, and records each one with its checksum.
//! An applied file that changed, or a pending migration that sorts before an applied one, is refused.
//! An installation without company buying holds its tables back, and every later migration of that component
//! waits with them ([`selection::waits`]); both are applied, in their global order, when company buying is installed.
//! A forward migration runs in one transaction unless its first line is [`NO_TRANSACTION`]; then each
//! [`STEP`]-separated part commits on its own and the migration is recorded after the last part.
//! A database that the pre-baseline release set up with incremental migrations is refused.
//! Every step takes its locks through [`locks::Job`], which gives way to the release that is still serving,
//! and grants its new tables to the logins of that release before it commits.
use crate::foundation::App;
use crate::provision::Roles;
use crate::seed::seed;
use crate::store::migrations as store;
use crate::store::shops;
use locks::{Job, Standing, Stopped};
use serde_json::Value;
use serde_json::json;
use sqlx::PgPool;
use veyndo_core::hash;
use veyndo_intelligence::knowledge;

pub(crate) mod locks;
mod restated;
mod schema;
mod selection;

/// The first migration every database of the pre-baseline incremental release recorded.
const PRE_BASELINE: &str = "001";
/// First line of a migration whose steps must commit separately (batched backfills, concurrent indexes).
const NO_TRANSACTION: &str = "-- veyndo:no-transaction";
/// A line that ends one separately committed step of a [`NO_TRANSACTION`] migration.
const STEP: &str = "-- veyndo:step";

/// The separately committed steps of a migration, or `None` when it runs in one transaction.
fn steps(source: &'static str) -> Option<Vec<&'static str>> {
    let body = source.strip_prefix(NO_TRANSACTION)?;
    Some(
        body.split(&format!("\n{STEP}\n"))
            .map(str::trim)
            .filter(|step| !step.is_empty())
            .collect(),
    )
}

/// The migrations still to apply, in order; refused when an applied file changed or when a pending
/// migration sorts before an applied one (its number must be raised above the applied migrations).
/// Only in a database that was `reduced` once may a migration that waits with held-back tables come late.
fn pending(
    applied: &[Option<String>],
    reduced: bool,
) -> Result<Vec<(&'static str, &'static str)>, Stopped> {
    let last_applied = applied.iter().rposition(Option::is_some);
    let mut out = Vec::new();
    for (index, ((version, source), recorded)) in schema::MIGRATIONS.iter().zip(applied).enumerate()
    {
        match recorded {
            Some(recorded) if !restated::has(version, recorded, source) => {
                return Err(Stopped::new(format!(
                    "Migration {version} changed after it was applied; restore it and add a new migration instead"
                )));
            }
            Some(_) => {}
            None if reduced && selection::waits(version) => out.push((*version, *source)),
            None => {
                if let Some(last) = last_applied.filter(|last| *last > index) {
                    return Err(Stopped::new(format!(
                        "Migration {version} sorts before the applied {}; give it a number above every applied migration",
                        schema::MIGRATIONS[last].0
                    )));
                }
                out.push((*version, *source));
            }
        }
    }
    Ok(out)
}

/// The index a step builds concurrently. Such a step is that one statement alone, because PostgreSQL
/// refuses it beside another one.
fn built_index(step: &str) -> Option<&str> {
    let statement = step.lines().find(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with("--")
    })?;
    let words: Vec<&str> = statement.split_whitespace().collect();
    let named = match words.as_slice() {
        ["CREATE", "UNIQUE", "INDEX", "CONCURRENTLY", rest @ ..]
        | ["CREATE", "INDEX", "CONCURRENTLY", rest @ ..] => rest,
        _ => return None,
    };
    match named {
        ["IF", "NOT", "EXISTS", name, ..] | [name, ..] => Some(name),
        [] => None,
    }
}

/// Brings the schema to this release while the previous one serves: every step takes its locks through
/// the job, which gives way instead of keeping requests waiting. What is finished is recorded at once,
/// so a setup that ended early is continued by the next one.
pub(crate) async fn apply(job: &mut Job, roles: &Roles) -> Result<(), Stopped> {
    let pool = job.pool().clone();
    let status = |e: veyndo_core::Error| Stopped::at("Migration status", &e.1);
    store::enter_trusted(&pool)
        .await
        .map_err(|e| Stopped::at("Trusted migration context", &e))?;
    // The dedicated setup pool has exactly one connection, retaining this
    // session lock through schema setup and the bounded demo seed.
    job.run("The setup", Standing::Aside, async |db| {
        Ok(store::lock(db).await?)
    })
    .await?;
    job.run("The migration ledger", Standing::InTheWay, async |db| {
        Ok(store::ensure_ledger(db).await?)
    })
    .await?;
    let earlier = store::applied_checksum(&pool, PRE_BASELINE)
        .await
        .map_err(status)?;
    if earlier.is_some() {
        return Err(Stopped::new(
            "This database was set up by the pre-baseline release; there is no upgrade path from it. Set up a new database",
        ));
    }
    let parts = selection::installed(&pool).await.map_err(status)?;
    let mut applied = Vec::with_capacity(schema::MIGRATIONS.len());
    let mut missing = Vec::new();
    let mut held_back = false;
    let mut purchasing = crate::project::process_includes("b2b");
    for &(version, source) in schema::MIGRATIONS {
        let mut current = store::applied_checksum(&pool, version)
            .await
            .map_err(status)?;
        if let Some(part) = parts.get(version) {
            let reduced = store::applied_checksum(&pool, &part.version)
                .await
                .map_err(status)?;
            if let Some(recorded) = reduced {
                if recorded != hash(&part.shared) {
                    return Err(Stopped::new(format!("Changed partial migration {version}")));
                }
                held_back = true;
                if current.is_none() {
                    // The slot is occupied for global ordering. Only the separate ledger
                    // entry exists until completion commits the original checksum.
                    missing.push((version, source));
                    current = Some(hash(source));
                } else {
                    purchasing = true;
                }
            } else if current.is_some() {
                purchasing = true;
            }
        }
        applied.push(current);
    }
    let mut pending = pending(&applied, held_back)?;
    if purchasing {
        selection::complete(job, parts, &missing).await?;
    } else {
        pending.retain(|(version, _)| !selection::waits(version));
    }
    for (version, source) in pending {
        let (version, source) = match parts.get(version) {
            Some(part) if !purchasing => (part.version.as_str(), part.shared.as_str()),
            _ => (version, source),
        };
        match steps(source) {
            Some(steps) => apply_steps(job, roles, version, &steps, &hash(source)).await?,
            None => {
                job.run(
                    &format!("Migration {version}"),
                    Standing::InTheWay,
                    async |db| {
                        let mut tx = db.begin().await?;
                        store::run_script(&mut tx, source).await?;
                        roles.admit(&mut tx).await?;
                        store::record(&mut tx, version, &hash(source)).await?;
                        Ok(tx.commit().await?)
                    },
                )
                .await?;
            }
        }
    }
    crate::relocation::install(job).await
}

/// Whether a step makes something the logins of the release that still serves need rights on. Such a step is one
/// transaction with its grants, so it cannot commit in batches as well.
fn creates_relations(step: &str) -> bool {
    step.lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some("CREATE")
            && words
                .find(|w| !["OR", "REPLACE", "MATERIALIZED", "UNLOGGED"].contains(w))
                .is_some_and(|w| ["TABLE", "VIEW", "SEQUENCE"].contains(&w))
    })
}

/// Applies a [`NO_TRANSACTION`] migration: every step commits on its own and is tried again on its own, and the
/// migration is recorded after the last one. A step that creates a table grants it before it commits. An interrupted
/// concurrent build leaves an index that nobody uses; it is removed before the first step and before every attempt to
/// build it, and none is left when the migration is recorded.
async fn apply_steps(
    job: &mut Job,
    roles: &Roles,
    version: &'static str,
    steps: &[&'static str],
    checksum: &str,
) -> Result<(), Stopped> {
    let built: Vec<String> = steps
        .iter()
        .filter_map(|step| built_index(step))
        .map(str::to_owned)
        .collect();
    job.run(
        &format!("Migration {version}, unfinished indexes"),
        Standing::Aside,
        async |db| Ok(store::clear_unfinished_indexes(db, &built).await?),
    )
    .await?;
    for (place, step) in steps.iter().enumerate() {
        let index: Vec<String> = built_index(step).map(str::to_owned).into_iter().collect();
        let standing = if index.is_empty() {
            Standing::InTheWay
        } else {
            Standing::Aside
        };
        job.run(
            &format!("Migration {version}, step {} of {}", place + 1, steps.len()),
            standing,
            async |db| {
                if creates_relations(step) {
                    let mut tx = db.begin().await?;
                    store::run_script(&mut tx, step).await?;
                    roles.admit(&mut tx).await?;
                    return Ok(tx.commit().await?);
                }
                store::clear_unfinished_indexes(db, &index).await?;
                Ok(store::run_step(&mut *db.acquire().await?, step).await?)
            },
        )
        .await?;
    }
    job.run(
        &format!("Migration {version}, record"),
        Standing::InTheWay,
        async |db| {
            let broken = store::unfinished_indexes(db, &built).await?;
            if !broken.is_empty() {
                return Err(format!("unfinished indexes: {}", broken.join(", ")).into());
            }
            let mut tx = db.begin().await?;
            roles.admit(&mut tx).await?;
            store::record(&mut tx, version, checksum).await?;
            Ok(tx.commit().await?)
        },
    )
    .await
}

pub(crate) async fn seed_demo(a: &App, setup: &PgPool) {
    let ready = store::demo_seeded(setup).await.expect("demo seed status");
    if ready {
        return;
    }
    for t in ["atelier", "workshop"] {
        shops::ensure_settings(
            &a.db,
            t,
            serde_json::from_str::<Value>(include_str!("../fixtures/demo-settings.json")).unwrap(),
        )
        .await
        .expect("demo settings basis");
        shops::seed_automation(&a.db, t)
            .await
            .expect("demo channel before customer creation");
    }
    seed(a).await.expect("demo seed");
    for source in [
        include_str!("../fixtures/demo/01-merchandising.sql"),
        include_str!("../fixtures/demo/02-context.sql"),
        include_str!("../fixtures/demo/03-commerce.sql"),
        include_str!("../fixtures/demo/04-variant-properties.sql"),
    ] {
        store::run_fixture(&a.db, source)
            .await
            .expect("demo metadata");
    }
    let ids = ["chair", "desk", "lamp", "mug", "notebook", "shelf"].map(String::from);
    for t in ["atelier", "workshop"] {
        let default = include_str!("../extensions/company-limit.wat");
        shops::insert_extension(&a.db, t, default, &hash(default), true)
            .await
            .expect("default extension");
        let products = veyndo_catalog::store::products::main_by_ids(&a.core, t, &ids)
            .await
            .expect("bounded demo products");
        for p in products {
            knowledge::sync_product_scoped(&a.db, t, &json!(p))
                .await
                .expect("demo graph product");
        }
        knowledge::seed_relations(&a.db, t)
            .await
            .expect("demo graph relations");
    }
    store::record_demo_seed(setup)
        .await
        .expect("record completed seed");
}

/// A disabled service can still own data. Skip its read guards only when the
/// database explicitly records the empty installation and has not been upgraded.
pub(crate) async fn procurement_absent(conn: &mut sqlx::PgConnection) -> veyndo_core::Result<bool> {
    if crate::project::process_includes("b2b") {
        return Ok(false);
    }
    let part = &selection::CURRENT[selection::PROCUREMENT];
    if store::applied_checksum(&mut *conn, &part.version).await? != Some(hash(&part.shared)) {
        return Ok(false);
    }
    Ok(store::applied_checksum(conn, selection::PROCUREMENT)
        .await?
        .is_none())
}

/// Every migration this binary ships must be recorded with the checksum of the shipped file. Migrations
/// a newer release recorded are not this binary's concern: expand/contract keeps them compatible.
pub(crate) async fn ready(db: &veyndo::scoped_pool::ScopedPool) {
    let parts = selection::installed(db)
        .await
        .expect("Run BOOTSTRAP_MODE=migrate before serving");
    let held_back = !crate::project::process_includes("b2b")
        && store::applied_checksum(db, selection::PROCUREMENT)
            .await
            .expect("Run BOOTSTRAP_MODE=migrate before serving")
            .is_none();
    for (version, source) in schema::MIGRATIONS {
        if held_back && selection::waits(version) {
            continue;
        }
        let current = store::applied_checksum(db, version)
            .await
            .expect("Run BOOTSTRAP_MODE=migrate before serving");
        if current.is_none()
            && held_back
            && let Some(part) = parts.get(version)
        {
            let reduced = store::applied_checksum(db, &part.version)
                .await
                .expect("partial migration status");
            assert_eq!(
                reduced,
                Some(hash(&part.shared)),
                "Schema not ready: {version}"
            );
            continue;
        }
        assert!(
            current.is_some_and(|recorded| restated::has(version, &recorded, source)),
            "Schema not ready: {version}; run BOOTSTRAP_MODE=migrate"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marked_migration_splits_into_its_steps() {
        let source = "-- veyndo:no-transaction\nALTER TABLE a ADD b int;\n-- veyndo:step\nDO $$ BEGIN COMMIT; END $$;\n";
        assert_eq!(
            steps(source).unwrap(),
            ["ALTER TABLE a ADD b int;", "DO $$ BEGIN COMMIT; END $$;"]
        );
        assert!(steps("ALTER TABLE a ADD b int;").is_none());
    }

    #[test]
    fn every_shipped_migration_is_pending_on_an_empty_database() {
        let none = vec![None; schema::MIGRATIONS.len()];
        assert_eq!(
            pending(&none, false).unwrap().len(),
            schema::MIGRATIONS.len()
        );
        let all: Vec<_> = schema::MIGRATIONS
            .iter()
            .map(|(_, s)| Some(hash(s)))
            .collect();
        assert!(pending(&all, false).unwrap().is_empty());
    }

    #[test]
    fn a_changed_applied_file_is_refused() {
        let mut all: Vec<_> = schema::MIGRATIONS
            .iter()
            .map(|(_, s)| Some(hash(s)))
            .collect();
        all[0] = Some("edited".into());
        let refused = pending(&all, true).unwrap_err().to_string();
        assert!(
            refused.contains("changed after it was applied"),
            "{refused}"
        );
    }

    #[test]
    fn a_pending_migration_before_an_applied_one_is_refused() {
        let mut all: Vec<_> = schema::MIGRATIONS
            .iter()
            .map(|(_, s)| Some(hash(s)))
            .collect();
        all[1] = None;
        for reduced in [false, true] {
            let refused = pending(&all, reduced).unwrap_err().to_string();
            assert!(
                refused.contains("give it a number above every applied migration"),
                "{refused}"
            );
        }
    }

    #[test]
    fn migrations_that_waited_with_their_tables_follow_later_in_order() {
        let applied: Vec<_> = schema::MIGRATIONS
            .iter()
            .map(|(version, s)| (!selection::waits(version)).then(|| hash(s)))
            .collect();
        let late = pending(&applied, true).unwrap();
        let versions: Vec<_> = late.iter().map(|(version, _)| *version).collect();
        assert_eq!(
            versions[..2],
            ["b2b/0039-economic-defaults", "b2b/0046-unit-budgets"]
        );
        // A database that always had the tables has no such gap.
        assert!(pending(&applied, false).is_err());
    }

    #[test]
    fn a_step_that_creates_a_table_is_one_transaction_with_its_grants() {
        assert!(creates_relations(
            "-- Why.\nCREATE TABLE IF NOT EXISTS public.a (id text);\nCREATE TRIGGER t AFTER INSERT ON public.b;"
        ));
        assert!(creates_relations(
            "CREATE OR REPLACE VIEW public.a AS SELECT 1;"
        ));
        assert!(!creates_relations(
            "CREATE UNIQUE INDEX CONCURRENTLY a ON b (id);"
        ));
        assert!(!creates_relations(
            "-- CREATE TABLE is in the step before.\nDO $$ BEGIN COMMIT; END $$;"
        ));
        let mut found = 0;
        for (version, source) in schema::MIGRATIONS {
            for step in steps(source).unwrap_or_default() {
                let alone = step
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("--"))
                    .any(|line| line.contains("COMMIT") || line.contains("CONCURRENTLY"));
                assert!(!(alone && creates_relations(step)), "{version}: {step}");
                found += usize::from(creates_relations(step));
            }
        }
        assert!(found >= 2, "the category tree and the storefront listing");
    }

    /// Tables that stay small, or that the migrations of the same release created: an index on them is built at once.
    const SMALL: &[&str] = &[
        "developer_builds",
        "glass_build_runs",
        "intelligence_experiments",
        "kernel_mandate_spend",
        "kernel_offers",
    ];

    #[test]
    fn an_index_on_a_table_that_grows_is_built_beside_its_writers() {
        // The released files are as they are; the rule holds for every one after them.
        let released = include_str!("migrations/history.sha256").lines().count();
        for (version, source) in &schema::MIGRATIONS[released..] {
            let whole = [*source];
            for step in steps(source).as_deref().unwrap_or(&whole) {
                let words: Vec<&str> = step
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("--"))
                    .flat_map(str::split_whitespace)
                    .collect();
                for (at, _) in words.iter().enumerate().filter(|(_, w)| **w == "INDEX") {
                    let made = at > 0 && matches!(words[at - 1], "CREATE" | "UNIQUE");
                    if !made || words[at + 1] == "CONCURRENTLY" {
                        continue;
                    }
                    let on = words[at..].iter().position(|w| *w == "ON").unwrap() + at + 1;
                    let table = words[on].trim_start_matches("public.");
                    let new = [
                        format!("CREATE TABLE public.{table} "),
                        format!("CREATE TABLE IF NOT EXISTS public.{table} "),
                    ];
                    assert!(
                        SMALL.contains(&table) || new.iter().any(|made| source.contains(made)),
                        "{version} keeps every writer of {table} waiting while it builds {}",
                        words[at + 1]
                    );
                }
            }
        }
    }

    #[test]
    fn a_step_that_builds_an_index_concurrently_is_known_by_its_name() {
        assert_eq!(
            built_index(
                "-- Why.\nCREATE INDEX CONCURRENTLY IF NOT EXISTS a_page ON public.a USING btree (id);"
            ),
            Some("a_page")
        );
        assert_eq!(
            built_index("CREATE UNIQUE INDEX CONCURRENTLY b_key ON public.b (id);"),
            Some("b_key")
        );
        assert_eq!(built_index("CREATE INDEX c ON public.c (id);"), None);
        // A build that is written in another way would not be watched as one.
        for (version, source) in schema::MIGRATIONS {
            for step in steps(source).unwrap_or_default() {
                let builds = step
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("--"))
                    .any(|line| line.contains("INDEX CONCURRENTLY"));
                assert_eq!(built_index(step).is_some(), builds, "{version}: {step}");
            }
        }
    }
}
