//! Release provisioning on the migration-owner connection (`--provision`, and the grant part after every migration): grants every schema object to the existing runtime group and connector login, configures and activates database authority, verifies the result and optionally bootstraps the first operator. It never creates logins or passwords; those belong to the database manager. Every change takes its locks through the setup job, which gives way to the release that is still serving.
use crate::migrations::locks::{Job, Standing};
use crate::store::migrations as setup;
use crate::store::provision::{self as store, Coverage};
use sqlx::{PgConnection, PgPool};
use std::env;
use veyndo::scoped_pool::ScopedPool;
use veyndo_runtime::store as authority;

type Failure = Box<dyn std::error::Error>;

/// Role names from the environment. A name that was explicitly configured must exist; a default
/// name that does not exist is skipped with a note (a development database may have no such role).
pub(crate) struct Roles {
    runtime: (String, bool),
    connector: (String, bool),
}

fn named(key: &str, default: &str) -> Result<(String, bool), Failure> {
    match env::var(key) {
        Ok(value) if value.trim().is_empty() => Err(format!("{key} is empty").into()),
        Ok(value) => Ok((value.trim().to_owned(), true)),
        Err(_) => Ok((default.to_owned(), false)),
    }
}

impl Roles {
    pub(crate) fn from_env() -> Result<Self, Failure> {
        Ok(Self {
            runtime: named("DB_RUNTIME_ROLE", "veyndo_runtime")?,
            connector: named("DB_CONNECTOR_LOGIN", "veyndo_connectors")?,
        })
    }

    /// Grants the new tables of a migration in its own transaction, so that the release that still serves reaches them at once.
    pub(crate) async fn admit(&self, conn: &mut PgConnection) -> Result<(), sqlx::Error> {
        store::grant_new(conn, &self.runtime.0, &self.connector.0).await
    }
}

fn complete(what: &str, role: &str, c: &Coverage) -> Result<(), Failure> {
    println!(
        "{what} {role}: {}/{} tables, {}/{} sequences",
        c.tables - c.missing_tables,
        c.tables,
        c.sequences - c.missing_sequences,
        c.sequences
    );
    if c.missing_tables > 0 || c.missing_sequences > 0 {
        return Err(format!(
            "{what} {role} lacks privileges on {} tables and {} sequences",
            c.missing_tables, c.missing_sequences
        )
        .into());
    }
    if !c.connect || !c.schema_usage {
        return Err(format!(
            "{what} {role} needs CONNECT on the database and USAGE on schema public; the database manager grants these"
        )
        .into());
    }
    Ok(())
}

/// Grants the runtime group and connector login on every current object and verifies them.
/// `strict` turns a missing role into an error even when its name is the default.
async fn grant(job: &mut Job, roles: &Roles, strict: bool) -> Result<(), Failure> {
    let pool = job.pool().clone();
    let db = &pool;
    let (runtime, explicit) = &roles.runtime;
    if store::role_exists(db, runtime).await? {
        job.run(
            &format!("The grants of {runtime}"),
            Standing::InTheWay,
            async |db| {
                Ok(
                    store::execute(db, &store::runtime_statements(db, runtime, false).await?)
                        .await?,
                )
            },
        )
        .await?;
        complete(
            "Runtime role",
            runtime,
            &store::runtime_coverage(db, runtime).await?,
        )?;
    } else if strict || *explicit {
        return Err(format!(
            "Runtime role {runtime} does not exist; the database manager creates it (DB_RUNTIME_ROLE)"
        )
        .into());
    } else {
        println!("Runtime role {runtime} does not exist; runtime grants skipped");
    }
    let (connector, explicit) = &roles.connector;
    if store::role_exists(db, connector).await? {
        job.run(
            &format!("The grants of {connector}"),
            Standing::InTheWay,
            async |db| {
                Ok(store::execute(
                    db,
                    &store::connector_statements(db, connector, false).await?,
                )
                .await?)
            },
        )
        .await?;
        complete(
            "Connector login",
            connector,
            &store::connector_coverage(db, connector).await?,
        )?;
    } else if *explicit {
        return Err(format!(
            "Connector login {connector} does not exist; the database manager creates it (DB_CONNECTOR_LOGIN)"
        )
        .into());
    } else {
        println!("Connector login {connector} does not exist; connector grants skipped");
    }
    Ok(())
}

fn text(status: &serde_json::Value, key: &str) -> Option<String> {
    status[key].as_str().map(str::to_owned)
}

/// Gives the tenant login its tables and records both logins.
async fn configure_authority(job: &mut Job, system: &str, tenant: &str) -> Result<(), Failure> {
    job.run(
        &format!("The grants of {tenant}"),
        Standing::InTheWay,
        async |db| Ok(authority::configure_scope(db, system, tenant).await?),
    )
    .await?;
    Ok(())
}

/// Re-applies an existing authority configuration so the tenant login reaches new tables. A
/// staged configuration stays staged: only `--provision` with named logins activates.
async fn refresh_authority(job: &mut Job) -> Result<Option<(String, String)>, Failure> {
    let status = authority::scope_status(job.pool()).await?;
    let (Some(system), Some(tenant)) = (text(&status, "systemRole"), text(&status, "tenantRole"))
    else {
        return Ok(None);
    };
    configure_authority(job, &system, &tenant).await?;
    Ok(Some((system, tenant)))
}

async fn verify_authority(db: &PgPool, tenant: &str) -> Result<(), Failure> {
    let c = store::authority_coverage(db, tenant).await?;
    println!(
        "Tenant login {tenant}: {}/{} scoped tables",
        c.tenant_tables - c.tenant_missing,
        c.tenant_tables
    );
    if c.tenant_missing > 0 {
        return Err(format!(
            "Tenant login {tenant} lacks {} scoped tables",
            c.tenant_missing
        )
        .into());
    }
    if c.tenant_temporary {
        return Err(format!(
            "Tenant login {tenant} can create temporary objects; the database owner must revoke TEMPORARY on the database from PUBLIC"
        )
        .into());
    }
    Ok(())
}

/// The grant part of provisioning, run after every migration: all rights of the release, granted and verified.
pub(crate) async fn after_migrate(job: &mut Job, roles: &Roles) -> Result<(), Failure> {
    grant(job, roles, false).await?;
    if let Some((_, tenant)) = refresh_authority(job).await? {
        verify_authority(job.pool(), &tenant).await?;
    }
    Ok(())
}

async fn provision(job: &mut Job) -> Result<(), Failure> {
    let pool = job.pool().clone();
    let db = &pool;
    // Two sessions that change the grants of one table end each other, so provisioning is a setup like any other.
    job.run("Provisioning", Standing::Aside, async |db| {
        Ok(setup::lock(db).await?)
    })
    .await?;
    crate::migrations::ready(&ScopedPool::new(pool.clone(), false)).await;
    let roles = Roles::from_env()?;
    grant(job, &roles, true).await?;
    let system = env::var("DB_SYSTEM_LOGIN").ok().filter(|s| !s.is_empty());
    let tenant = env::var("DB_TENANT_LOGIN").ok().filter(|s| !s.is_empty());
    let (system, tenant) = match (system, tenant) {
        (Some(system), Some(tenant)) => {
            configure_authority(job, &system, &tenant).await?;
            job.run("The database authority", Standing::InTheWay, async |db| {
                Ok(authority::activate_scope(db).await?)
            })
            .await?;
            (system, tenant)
        }
        (None, None) => match refresh_authority(job).await? {
            Some(roles) => roles,
            None => {
                println!(
                    "Database authority not configured (DB_SYSTEM_LOGIN and DB_TENANT_LOGIN unset)"
                );
                return Ok(());
            }
        },
        _ => return Err("Set both DB_SYSTEM_LOGIN and DB_TENANT_LOGIN, or neither".into()),
    };
    // The system login serves native identity and workers: it must reach every Core table,
    // normally through membership in the runtime role.
    complete(
        "System login",
        &system,
        &store::runtime_coverage(db, &system).await?,
    )?;
    verify_authority(db, &tenant).await?;
    println!("Database authority: {}", authority::scope_status(db).await?);
    Ok(())
}

/// `veyndo --provision`: run with `BOOTSTRAP_MODE=migrate` on the migration-owner connection.
pub(crate) async fn command() {
    assert_eq!(
        env::var("BOOTSTRAP_MODE").as_deref(),
        Ok("migrate"),
        "Provisioning requires BOOTSTRAP_MODE=migrate"
    );
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL required");
    let result = async {
        let mut job = Job::open(&database_url).await?;
        provision(&mut job).await?;
        job.finish().await.close().await;
        Ok::<_, Failure>(())
    };
    if let Err(error) = result.await {
        eprintln!("Provisioning failed: {error}");
        std::process::exit(1);
    }
    let operator = ["PLATFORM_ADMIN_EMAIL", "PLATFORM_ADMIN_PASSWORD"]
        .iter()
        .all(|key| env::var(key).is_ok_and(|v| !v.is_empty()));
    if operator {
        crate::platform::bootstrap_operator().await;
    }
    println!("Provisioning complete");
}
