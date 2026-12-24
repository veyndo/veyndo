//! What happens to each table when a shop moves, read from `move-tables.json`, and the order in which the tables of a shop arrive.
use crate::migrations::locks::{Job, Standing, Stopped};
use crate::store::move_rows::{self as rows, Reach};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use veyndo_core::{Result, conflict};

/// How the rows of one table move. Without an option they arrive as they left.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Moving {
    /// Why the table needs what the other options say; for the reader of the file.
    #[serde(rename = "why")]
    _why: Option<String>,
    /// Columns with a number of a counter all shops share, and the table that owns the counter.
    pub numbers: BTreeMap<String, String>,
    /// The column that keeps the number a row had at its first installation.
    pub origin: Option<String>,
    /// Columns that belong to an installation: the value they get here, or `null` for what the table gives them.
    pub here: BTreeMap<String, Value>,
    /// Tables that have to be here before this one, beside the ones it refers to.
    pub after: Vec<String>,
    /// Values the rows arrive with until every other table is here.
    pub first: BTreeMap<String, Value>,
    /// The table arrives after all others.
    pub last: bool,
    /// A column whose numbers stay and whose counter moves past them.
    pub counted: Option<String>,
    /// The table names its shop through another one.
    through: Option<Through>,
    /// The rows are in the archive and are made anew here.
    pub rebuilt: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Through {
    column: String,
    table: String,
    key: String,
}

impl Moving {
    pub(super) fn reach(&self) -> Reach {
        self.through
            .as_ref()
            .map_or_else(Reach::default, |t| Reach {
                column: Some(t.column.clone()),
                table: Some(t.table.clone()),
                key: Some(t.key.clone()),
            })
    }
    /// Columns that are no part of what is compared between the two installations.
    pub(super) fn without(&self) -> Vec<String> {
        self.here.keys().cloned().collect()
    }
    /// Columns the table fills itself when a row arrives.
    pub(super) fn omitted(&self) -> Vec<String> {
        self.here
            .iter()
            .filter(|(_, value)| value.is_null())
            .map(|(column, _)| column.clone())
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Classes {
    #[serde(rename = "version")]
    _version: u32,
    moves: BTreeMap<String, Moving>,
    stays: BTreeMap<String, String>,
    global: BTreeMap<String, String>,
}

fn classes() -> &'static Classes {
    static CLASSES: OnceLock<Classes> = OnceLock::new();
    CLASSES.get_or_init(|| {
        serde_json::from_str(include_str!("../../move-tables.json"))
            .expect("move-tables.json is checked by scripts/move_tables.py")
    })
}

/// How a table moves; `None` when its rows stay or belong to no shop.
pub(super) fn moving(table: &str) -> Option<&'static Moving> {
    classes().moves.get(table)
}

/// How the rows of a shop are found in a table, whatever its class.
pub(super) fn reach(table: &str) -> Reach {
    moving(table).map_or_else(Reach::default, Moving::reach)
}

/// Tables whose rows a worker may hold while the shop is being frozen. A page is built anew at the target, so nobody waits for one.
pub(super) fn leased() -> Vec<String> {
    classes()
        .moves
        .iter()
        .filter(|(_, rule)| !rule.rebuilt)
        .map(|(table, _)| table.clone())
        .collect()
}

/// Installs the fence on every table whose rows leave with a shop. Runs after every migration, so a new table has it before the release serves.
/// A fence keeps the writers of its table waiting while it is installed, so each table is a step of its own that gives way.
pub(crate) async fn install(job: &mut Job) -> std::result::Result<(), Stopped> {
    for (table, moving) in &classes().moves {
        if table != "tenants" {
            let reach = moving.reach();
            job.run(
                &format!("The shop fence of {table}"),
                Standing::InTheWay,
                async |db| Ok(rows::prepare(db, table, &reach).await?),
            )
            .await?;
        }
    }
    Ok(())
}

/// The tables of this database without a class. One of them is enough to stop a move: nobody has decided what becomes of its rows.
pub(super) async fn unclassified(conn: &mut PgConnection) -> Result<Vec<String>> {
    let known = classes();
    Ok(rows::tables(conn)
        .await?
        .into_iter()
        .filter(|t| {
            !known.moves.contains_key(t)
                && !known.stays.contains_key(t)
                && !known.global.contains_key(t)
        })
        .collect())
}

/// The moving tables of this database in the order they arrive. Refused when a table has no class.
pub(super) async fn order(conn: &mut PgConnection) -> Result<Vec<String>> {
    let missing = unclassified(conn).await?;
    if !missing.is_empty() {
        return Err(conflict(&format!(
            "These tables have no class in move-tables.json: {}",
            missing.join(", ")
        )));
    }
    let present: BTreeSet<String> = rows::tables(conn).await?.into_iter().collect();
    let moving: Vec<&str> = classes()
        .moves
        .keys()
        .map(String::as_str)
        .filter(|t| present.contains(*t))
        .collect();
    let mut needs: Vec<(String, String)> = rows::references(conn).await?;
    for (table, rule) in &classes().moves {
        needs.extend(
            rule.after
                .iter()
                .map(|first| (table.clone(), first.clone())),
        );
        needs.extend(rule.reach().table.map(|first| (table.clone(), first)));
        // The shop itself comes first: every other row is written into a shop that is arriving.
        needs.push((table.clone(), "tenants".into()));
    }
    sorted(&moving, &needs, |t| classes().moves[t].last)
}

/// The tables whose rows stay behind, in the order they can be emptied together with the moving ones.
pub(super) async fn emptying(conn: &mut PgConnection) -> Result<Vec<String>> {
    let present: BTreeSet<String> = rows::tables(conn).await?.into_iter().collect();
    let owned: Vec<&str> = classes()
        .moves
        .keys()
        .chain(classes().stays.keys())
        .map(String::as_str)
        .filter(|t| present.contains(*t) && !["shop_moves", "shop_move_parts"].contains(t))
        .collect();
    let mut order = sorted(&owned, &rows::references(conn).await?, |_| false)?;
    order.reverse();
    Ok(order)
}

/// A stable order in which every table comes after the ones it needs.
fn sorted(
    tables: &[&str],
    needs: &[(String, String)],
    last: impl Fn(&str) -> bool,
) -> Result<Vec<String>> {
    let mut waiting: BTreeMap<&str, BTreeSet<&str>> =
        tables.iter().map(|t| (*t, BTreeSet::new())).collect();
    for (child, parent) in needs {
        if child != parent
            && waiting.contains_key(parent.as_str())
            && let Some(on) = waiting.get_mut(child.as_str())
        {
            on.insert(parent);
        }
    }
    let mut order: Vec<String> = Vec::with_capacity(tables.len());
    while !waiting.is_empty() {
        let next = waiting
            .iter()
            .filter(|(_, on)| on.is_empty())
            .map(|(t, _)| *t)
            .min_by_key(|t| (last(t), *t));
        let Some(next) = next else {
            return Err(conflict(&format!(
                "These tables refer to each other in a circle that is checked at once: {}",
                waiting.keys().copied().collect::<Vec<_>>().join(", ")
            )));
        };
        waiting.remove(next);
        for on in waiting.values_mut() {
            on.remove(next);
        }
        order.push(next.to_owned());
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::{classes, sorted};

    fn needs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(a, b)| ((*a).into(), (*b).into()))
            .collect()
    }

    #[test]
    fn a_table_arrives_after_the_ones_it_needs() {
        let order = sorted(
            &["a", "b", "c", "history"],
            &needs(&[("a", "c"), ("b", "a"), ("b", "elsewhere")]),
            |t| t == "history",
        )
        .unwrap();
        assert_eq!(order, ["c", "a", "b", "history"]);
    }

    #[test]
    fn a_circle_that_cannot_wait_is_refused_with_its_tables() {
        let refused = sorted(&["a", "b", "c"], &needs(&[("a", "b"), ("b", "a")]), |_| {
            false
        })
        .unwrap_err();
        assert!(refused.1.ends_with("a, b"), "{}", refused.1);
    }

    #[test]
    fn every_table_has_one_class_and_the_file_is_readable() {
        let c = classes();
        assert!(c.moves.contains_key("kernel_obligations"));
        assert!(
            c.moves
                .keys()
                .all(|t| !c.stays.contains_key(t) && !c.global.contains_key(t))
        );
        assert!(c.stays.keys().all(|t| !c.global.contains_key(t)));
    }
}
