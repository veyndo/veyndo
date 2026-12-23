//! The commerce database executor: transaction-local tenant scope, including direct queries and cancelled streams; marked reads may use the replica.
use crate::read_replica::{Fallback, Replica};
use crate::tenant_scope::{Scope, current};
use futures_util::{StreamExt, future::BoxFuture, stream::BoxStream};
use sqlx::{
    Describe, Either, Error, Execute, Executor, Postgres, SqlSafeStr, Transaction,
    postgres::{PgQueryResult, PgRow, PgStatement, PgTypeInfo},
};
use std::pin::Pin;
use std::sync::{Arc, RwLock};
use std::task::{Context, Poll, ready};
#[derive(Clone, Debug)]
pub struct ScopedPool {
    pool: sqlx::PgPool,
    transaction_mode: bool,
    system: Option<sqlx::PgPool>,
    signer: Option<Arc<RwLock<crate::database_scope::Signer>>>,
    replica: Option<Arc<Replica>>,
}
impl ScopedPool {
    pub fn new(pool: sqlx::PgPool, transaction_mode: bool) -> Self {
        Self {
            pool,
            transaction_mode,
            system: None,
            signer: None,
            replica: None,
        }
    }
    /// Adds the optional read replica and starts its lag monitor on the primary's system pool.
    /// `tenant_login` is the login the replica must use when tickets are signed.
    pub fn with_replica(mut self, replica: Replica, tenant_login: Option<String>) -> Self {
        let replica = Arc::new(replica);
        let primary = self.system.clone().unwrap_or_else(|| self.pool.clone());
        replica.monitor(primary, tenant_login);
        self.replica = Some(replica);
        self
    }
    pub fn replica(&self) -> Option<&Arc<Replica>> {
        self.replica.as_ref()
    }
    /// An executor for an explicitly marked public catalog read or merchant report: the replica
    /// while its lag is within the bound, otherwise a read-only snapshot on the primary. Never use
    /// it for a write or for a read that must observe the caller's own preceding write.
    pub fn replica_reads(&self) -> ReplicaReads {
        ReplicaReads { db: self.clone() }
    }
    /// A read-only transaction for a marked read; see [`Self::replica_reads`].
    pub async fn begin_replica_read(&self) -> Result<Transaction<'static, Postgres>, Error> {
        if let Some(replica) = &self.replica {
            let scope = current();
            match replica.admit(&scope) {
                Ok(()) => match self.begin_on_replica(replica, scope).await {
                    Ok(tx) => {
                        replica.routed();
                        return Ok(tx);
                    }
                    Err(_) => replica.fell_back(Fallback::Error),
                },
                Err(reason) => replica.fell_back(reason),
            }
        }
        self.begin_read_snapshot().await
    }
    async fn begin_on_replica(
        &self,
        replica: &Replica,
        scope: Scope,
    ) -> Result<Transaction<'static, Postgres>, Error> {
        let tenant = match &scope {
            Scope::Tenant(t)
            | Scope::Personal { tenant: t, .. }
            | Scope::Actor { tenant: t, .. } => t.clone(),
            _ => return Err(Error::Protocol("Replica reads need a tenant scope".into())),
        };
        let ticket = self.ticket(&scope)?;
        crate::request_cost::note_transaction();
        let mut tx = begin_on(&replica.pool, begin_statement(scope, true)?).await?;
        // A replica that has not replayed the current signing key would answer with empty rows
        // under forced RLS; the same statement binds the ticket and proves it is accepted there.
        if !crate::store::bind_replica_ticket(&mut tx, ticket, &tenant).await? {
            return Err(Error::Protocol("Replica did not accept the scope".into()));
        }
        Ok(tx)
    }
    fn ticket(&self, scope: &Scope) -> Result<String, Error> {
        Ok(self
            .signer
            .as_ref()
            .map(|s| {
                s.read()
                    .map_err(|_| Error::Protocol("Database scope signer unavailable".into()))?
                    .ticket(scope)
            })
            .transpose()?
            .unwrap_or_default())
    }
    pub fn with_authority(
        pool: sqlx::PgPool,
        system: sqlx::PgPool,
        signer: crate::database_scope::Signer,
    ) -> Self {
        Self {
            pool,
            system: Some(system),
            transaction_mode: true,
            signer: Some(Arc::new(RwLock::new(signer))),
            replica: None,
        }
    }
    /// Native commit guards may use system authority without reacquiring the tenant pool.
    pub fn has_separate_authority(&self) -> bool {
        self.system.is_some()
    }
    pub fn size(&self) -> u32 {
        self.pool.size() + self.system.as_ref().map_or(0, sqlx::PgPool::size)
    }
    pub fn num_idle(&self) -> usize {
        self.pool.num_idle() + self.system.as_ref().map_or(0, sqlx::PgPool::num_idle)
    }
    /// Records one occupancy sample of each pool for the wait/saturation metrics.
    pub fn sample_occupancy(&self, primary_max: u32, system_max: u32) {
        crate::pool_metrics::sample(
            "primary",
            self.pool.size(),
            self.pool.num_idle(),
            primary_max,
        );
        if let Some(system) = &self.system {
            crate::pool_metrics::sample("system", system.size(), system.num_idle(), system_max);
        }
    }
    pub async fn close(&self) {
        self.pool.close().await;
        if let Some(system) = &self.system {
            system.close().await;
        }
        if let Some(replica) = &self.replica {
            replica.pool.close().await;
        }
    }
    pub async fn begin(&self) -> Result<Transaction<'static, Postgres>, Error> {
        self.begin_scoped(current(), false).await
    }
    pub async fn begin_read_snapshot(&self) -> Result<Transaction<'static, Postgres>, Error> {
        self.begin_scoped(current(), true).await
    }
    pub async fn refresh_authority(&self) -> Result<(), Error> {
        let (Some(system), Some(signer)) = (&self.system, &self.signer) else {
            return Ok(());
        };
        let role = crate::store::scope_login(system).await?;
        let refreshed = crate::database_scope::Signer::load(system, &role).await?;
        *signer
            .write()
            .map_err(|_| Error::Protocol("Database scope signer unavailable".into()))? = refreshed;
        Ok(())
    }
    /// Only trusted native schema/provisioning owners call this; transport/app code never receives the pool.
    pub async fn begin_privileged(&self) -> Result<Transaction<'static, Postgres>, Error> {
        self.begin_scoped(Scope::System, false).await
    }
    /// Gives an open transaction of [`Self::begin_privileged`] a fresh ticket. A ticket covers the statements of a few
    /// minutes; work that runs longer renews it between two of them.
    pub async fn renew_privileged(&self, conn: &mut sqlx::PgConnection) -> Result<(), Error> {
        let ticket = self.ticket(&Scope::System)?;
        crate::store::bind_ticket(conn, ticket).await
    }
    async fn begin_scoped(
        &self,
        scope: Scope,
        read_only: bool,
    ) -> Result<Transaction<'static, Postgres>, Error> {
        let pool = if matches!(scope, Scope::System) {
            self.system.as_ref().unwrap_or(&self.pool)
        } else {
            &self.pool
        };
        let label = if std::ptr::eq(pool, &self.pool) {
            "primary"
        } else {
            "system"
        };
        let ticket = self.ticket(&scope)?;
        crate::request_cost::note_transaction();
        let statement = begin_statement(scope, read_only)?;
        let mut last_err = None;
        for attempt in 0..3u64 {
            let waiting = crate::pool_metrics::wait(label);
            let begun = begin_on(pool, statement.clone()).await;
            waiting.finish(&begun);
            match begun {
                Ok(mut tx) => match crate::store::bind_ticket(&mut tx, ticket.clone()).await {
                    Ok(()) => return Ok(tx),
                    Err(err) if attempt < 2 && is_transient_begin_error(&err) => {
                        last_err = Some(err);
                        tokio::time::sleep(std::time::Duration::from_millis(15 * (attempt + 1)))
                            .await;
                    }
                    Err(err) => return Err(err),
                },
                Err(err) if attempt < 2 && is_transient_begin_error(&err) => {
                    last_err = Some(err);
                    tokio::time::sleep(std::time::Duration::from_millis(15 * (attempt + 1))).await;
                }
                Err(err) => return Err(err),
            }
        }
        Err(last_err.unwrap_or(Error::PoolTimedOut))
    }
}

/// Starts a transaction that a cancelled caller cannot leave open on the pooled connection.
async fn begin_on(
    pool: &sqlx::PgPool,
    statement: String,
) -> Result<Transaction<'static, Postgres>, Error> {
    // The pool closes the connection of a cancelled acquire.
    let connection = pool.acquire().await?;
    let statement = sqlx::AssertSqlSafe(statement).into_sql_str();
    Begin(Some(Transaction::begin(connection, Some(statement)))).await
}

/// A `BEGIN` on its way. sqlx rolls a dropped transaction back only once the server has confirmed it:
/// dropped earlier, the connection would return to the pool with the transaction open, and the next
/// request would run inside it. So the rest of a dropped `BEGIN` runs in the background; the
/// transaction it yields is dropped there and rolled back.
struct Begin(Option<BoxFuture<'static, Result<Transaction<'static, Postgres>, Error>>>);

impl Future for Begin {
    type Output = Result<Transaction<'static, Postgres>, Error>;
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let Some(begin) = &mut self.0 else {
            return Poll::Pending;
        };
        let result = ready!(begin.as_mut().poll(context));
        self.0 = None;
        Poll::Ready(result)
    }
}

impl Drop for Begin {
    fn drop(&mut self) {
        if let Some(begin) = self.0.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(begin);
        }
    }
}

fn is_transient_begin_error(error: &Error) -> bool {
    match error {
        Error::Io(_) | Error::PoolTimedOut | Error::Protocol(_) => true,
        Error::Database(db_err) => db_err.code().is_some_and(|code| {
            matches!(
                code.as_ref(),
                "57P01" | "57P02" | "57P03" | "53300" | "08006"
            )
        }),
        _ => false,
    }
}
fn begin_statement(scope: Scope, read_only: bool) -> Result<String, Error> {
    let (tenant, actor, system) = match scope {
        Scope::Tenant(t) => (t, String::new(), "off"),
        Scope::Personal { tenant, actor } | Scope::Actor { tenant, actor } => {
            (tenant, actor, "off")
        }
        Scope::System => (String::new(), String::new(), "on"),
        Scope::Denied => (String::new(), String::new(), "off"),
    };
    // Only a closed identifier alphabet enters this audited multi-statement BEGIN; no caller SQL is interpolated.
    if !crate::database_scope::identifier(&tenant) || !crate::database_scope::identifier(&actor) {
        return Err(Error::Protocol("Invalid database tenant scope".into()));
    }
    let begin = if read_only {
        "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY"
    } else {
        "BEGIN"
    };
    let trace = crate::trace::current();
    debug_assert!(
        trace.is_empty() || trace.len() == 32 && trace.bytes().all(|b| b.is_ascii_hexdigit())
    );
    Ok(format!(
        "{begin}; SET LOCAL rac.tenant = '{tenant}'; SET LOCAL rac.actor = '{actor}'; SET LOCAL rac.system = '{system}'; SET LOCAL veyndo.scope_ticket = ''; SET LOCAL veyndo.trace_id = '{trace}'"
    ))
}
impl<'c> Executor<'c> for &'c ScopedPool {
    type Database = Postgres;
    fn fetch_many<'e, 'q: 'e, E>(
        self,
        query: E,
    ) -> BoxStream<'e, Result<Either<PgQueryResult, PgRow>, Error>>
    where
        'c: 'e,
        E: Execute<'q, Postgres> + 'q,
    {
        if !self.transaction_mode {
            // An autocommit statement is its own implicit transaction.
            crate::request_cost::note_transaction();
            return (&self.pool).fetch_many(query);
        }
        Box::pin(async_stream::try_stream! {
            let mut tx=self.begin().await?;
            {
                let mut stream=(&mut *tx).fetch_many(query);
                while let Some(row)=stream.next().await { yield row?; }
            }
            tx.commit().await?;
        })
    }
    fn fetch_optional<'e, 'q: 'e, E>(self, query: E) -> BoxFuture<'e, Result<Option<PgRow>, Error>>
    where
        'c: 'e,
        E: Execute<'q, Postgres> + 'q,
    {
        if !self.transaction_mode {
            // An autocommit statement is its own implicit transaction.
            crate::request_cost::note_transaction();
            return (&self.pool).fetch_optional(query);
        }
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let row = (&mut *tx).fetch_optional(query).await?;
            tx.commit().await?;
            Ok(row)
        })
    }
    fn prepare_with<'e>(
        self,
        sql: sqlx::SqlStr,
        parameters: &'e [PgTypeInfo],
    ) -> BoxFuture<'e, Result<PgStatement, Error>>
    where
        'c: 'e,
    {
        if !self.transaction_mode {
            // An autocommit statement is its own implicit transaction.
            crate::request_cost::note_transaction();
            return (&self.pool).prepare_with(sql, parameters);
        }
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let statement = (&mut *tx).prepare_with(sql, parameters).await?;
            tx.commit().await?;
            Ok(statement)
        })
    }
    fn describe<'e>(self, sql: sqlx::SqlStr) -> BoxFuture<'e, Result<Describe<Postgres>, Error>>
    where
        'c: 'e,
    {
        if !self.transaction_mode {
            // An autocommit statement is its own implicit transaction.
            crate::request_cost::note_transaction();
            return (&self.pool).describe(sql);
        }
        Box::pin(async move {
            let mut tx = self.begin().await?;
            let result = (&mut *tx).describe(sql).await?;
            tx.commit().await?;
            Ok(result)
        })
    }
}
/// The executor of explicitly marked reads; each statement runs in its own read-only transaction.
#[derive(Clone, Debug)]
pub struct ReplicaReads {
    db: ScopedPool,
}
impl<'c> Executor<'c> for &'c ReplicaReads {
    type Database = Postgres;
    fn fetch_many<'e, 'q: 'e, E>(
        self,
        query: E,
    ) -> BoxStream<'e, Result<Either<PgQueryResult, PgRow>, Error>>
    where
        'c: 'e,
        E: Execute<'q, Postgres> + 'q,
    {
        Box::pin(async_stream::try_stream! {
            let mut tx=self.db.begin_replica_read().await?;
            {
                let mut stream=(&mut *tx).fetch_many(query);
                while let Some(row)=stream.next().await { yield row?; }
            }
            tx.commit().await?;
        })
    }
    fn fetch_optional<'e, 'q: 'e, E>(self, query: E) -> BoxFuture<'e, Result<Option<PgRow>, Error>>
    where
        'c: 'e,
        E: Execute<'q, Postgres> + 'q,
    {
        Box::pin(async move {
            let mut tx = self.db.begin_replica_read().await?;
            let row = (&mut *tx).fetch_optional(query).await?;
            tx.commit().await?;
            Ok(row)
        })
    }
    fn prepare_with<'e>(
        self,
        sql: sqlx::SqlStr,
        parameters: &'e [PgTypeInfo],
    ) -> BoxFuture<'e, Result<PgStatement, Error>>
    where
        'c: 'e,
    {
        Box::pin(async move {
            let mut tx = self.db.begin_replica_read().await?;
            let statement = (&mut *tx).prepare_with(sql, parameters).await?;
            tx.commit().await?;
            Ok(statement)
        })
    }
    fn describe<'e>(self, sql: sqlx::SqlStr) -> BoxFuture<'e, Result<Describe<Postgres>, Error>>
    where
        'c: 'e,
    {
        Box::pin(async move {
            let mut tx = self.db.begin_replica_read().await?;
            let result = (&mut *tx).describe(sql).await?;
            tx.commit().await?;
            Ok(result)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_literals_have_a_closed_alphabet_and_always_set_local() {
        assert!(begin_statement(Scope::Tenant("a'; SET rac.system='on".into()), false).is_err());
        let denied = begin_statement(Scope::Denied, false).unwrap();
        assert!(
            begin_statement(Scope::Denied, true)
                .unwrap()
                .starts_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;")
        );
        assert!(
            denied.contains("SET LOCAL rac.tenant = ''")
                && denied.contains("SET LOCAL rac.system = 'off'")
        );
    }
}
