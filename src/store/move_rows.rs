//! The rows of a moving shop, table by table: how a table is prepared for a move, read, written, counted and emptied. The database functions of the foundation do the work, because one statement serves every table; they admit only the system scope and only a shop in the state the step belongs to.
use futures_util::Stream;
use sqlx::PgConnection;
use veyndo_core::Result;

/// How the rows of a shop are found in a table: by its `tenant` column, or through another table.
#[derive(Clone, Default)]
pub(crate) struct Reach {
    pub column: Option<String>,
    pub table: Option<String>,
    pub key: Option<String>,
}

/// Installs the fence of a table and lets references that close a circle wait. `true` when something was missing. The setup tries a lost lock again, so it gets the database's own error.
/// A table that needs both is locked for both at once: a purchase that has locked its products and now writes them would
/// be ended by PostgreSQL if the setup held the table for the fence and waited for the stronger lock of the reference.
pub(crate) async fn prepare(
    db: &sqlx::PgPool,
    table: &str,
    reach: &Reach,
) -> std::result::Result<bool, sqlx::Error> {
    let mut tx = db.begin().await?;
    let both = sqlx::query_scalar!(
        r#"SELECT format('LOCK TABLE public.%I IN ACCESS EXCLUSIVE MODE',c.relname) AS "statement!" FROM pg_catalog.pg_class c
           WHERE c.oid=to_regclass(format('public.%I',$1::text))
             AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_trigger t WHERE t.tgrelid=c.oid AND t.tgname='a_shop_fence')
             AND c.oid IN (WITH RECURSIVE needs(oid) AS (SELECT f.confrelid FROM pg_catalog.pg_constraint f WHERE f.contype='f' AND f.conrelid=c.oid
               UNION SELECT f.confrelid FROM needs n JOIN pg_catalog.pg_constraint f ON f.contype='f' AND f.conrelid=n.oid) SELECT oid FROM needs)"#,
        table
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(statement) = both {
        // LOCK TABLE takes no parameter. PostgreSQL quoted the name with `format('%I')`.
        sqlx::raw_sql(sqlx::AssertSqlSafe(statement))
            .execute(&mut *tx)
            .await?;
    }
    let changed = sqlx::query_scalar!(
        r#"SELECT public.veyndo_prepare_shop_move($1,$2,$3,$4) AS "changed!""#,
        table,
        reach.column.as_deref(),
        reach.table.as_deref(),
        reach.key.as_deref()
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(changed)
}

/// Every table of this database.
pub(crate) async fn tables(conn: &mut PgConnection) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT c.relname::text AS "name!" FROM pg_catalog.pg_class c WHERE c.relnamespace='public'::regnamespace AND c.relkind IN ('r','p') ORDER BY 1"#
    )
    .fetch_all(conn)
    .await?)
}

/// Which table has to be filled before which: child and parent of every reference that is checked at once.
pub(crate) async fn references(conn: &mut PgConnection) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query!(
        r#"SELECT DISTINCT c.relname::text AS "child!",p.relname::text AS "parent!" FROM pg_catalog.pg_constraint f
           JOIN pg_catalog.pg_class c ON c.oid=f.conrelid JOIN pg_catalog.pg_class p ON p.oid=f.confrelid
           WHERE f.contype='f' AND NOT f.condeferrable AND f.conrelid<>f.confrelid AND c.relnamespace='public'::regnamespace AND p.relnamespace='public'::regnamespace ORDER BY 1,2"#
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.child, r.parent))
    .collect())
}

/// The migrations of this database with their checksums, as one line each.
pub(crate) async fn schema(conn: &mut PgConnection) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT version||' '||checksum AS "line!" FROM public.commerce_migrations WHERE version<>'demo-v1' ORDER BY version COLLATE "C""#
    )
    .fetch_all(conn)
    .await?)
}

/// One row: its content, and the numbers this installation gave it.
pub(crate) struct Row {
    pub content: String,
    pub numbers: String,
}

/// The rows of a shop in one table, in the order of the primary key.
pub(crate) fn read<'c>(
    conn: &'c mut PgConnection,
    shop: String,
    table: String,
    reach: Reach,
    without: Vec<String>,
    numbers: Vec<String>,
    origin: Option<String>,
) -> impl Stream<Item = std::result::Result<Row, sqlx::Error>> + Send + 'c {
    async_stream::try_stream! {
        let mut rows = sqlx::query_as!(
            Row,
            r#"SELECT content AS "content!",numbers AS "numbers!" FROM public.veyndo_move_rows($1,$2,$3,$4,$5,$6,$7,$8)"#,
            shop, table, reach.column, reach.table, reach.key, &without, &numbers, origin
        )
        .fetch(conn);
        while let Some(row) = futures_util::StreamExt::next(&mut rows).await {
            yield row?;
        }
    }
}

/// Writes rows given as a JSON array; columns in `omit` keep what this installation gives them.
pub(crate) async fn write(
    conn: &mut PgConnection,
    shop: &str,
    table: &str,
    reach: &Reach,
    omit: &[String],
    rows: &str,
) -> std::result::Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT public.veyndo_move_write($1,$2,$3,$4,$5,$6,$7) AS "written!""#,
        shop,
        table,
        reach.table.as_deref(),
        reach.column.as_deref(),
        reach.key.as_deref(),
        omit,
        rows
    )
    .fetch_one(conn)
    .await
}

/// The first of these rows that is already known here, as `table (column)=(value)`.
pub(crate) async fn known(
    conn: &mut PgConnection,
    table: &str,
    rows: &str,
) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar!("SELECT public.veyndo_move_known($1,$2)", table, rows)
            .fetch_one(conn)
            .await?,
    )
}

/// Removes the rows of a shop from a table and returns how many there were.
pub(crate) async fn clear(
    conn: &mut PgConnection,
    shop: &str,
    table: &str,
    reach: &Reach,
) -> std::result::Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT public.veyndo_move_clear($1,$2,$3,$4,$5) AS "removed!""#,
        shop,
        table,
        reach.column.as_deref(),
        reach.table.as_deref(),
        reach.key.as_deref()
    )
    .fetch_one(conn)
    .await
}

pub(crate) async fn count(
    conn: &mut PgConnection,
    shop: &str,
    table: &str,
    reach: &Reach,
) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT public.veyndo_move_count($1,$2,$3,$4,$5) AS "found!""#,
        shop,
        table,
        reach.column.as_deref(),
        reach.table.as_deref(),
        reach.key.as_deref()
    )
    .fetch_one(conn)
    .await?)
}

/// New numbers of a counter every shop shares, in rising order and above `after`.
pub(crate) async fn numbers(
    conn: &mut PgConnection,
    table: &str,
    column: &str,
    amount: i32,
    after: i64,
) -> Result<Vec<i64>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT public.veyndo_move_numbers($1,$2,$3,$4) AS "numbers!""#,
        table,
        column,
        amount,
        after
    )
    .fetch_one(conn)
    .await?)
}

/// Work of the shop somebody holds right now, by table.
pub(crate) async fn leases(
    conn: &mut PgConnection,
    shop: &str,
    tables: &[String],
) -> Result<Vec<(String, i64)>> {
    Ok(sqlx::query!(
        r#"SELECT held AS "held!",amount AS "amount!" FROM public.veyndo_move_leases($1,$2)"#,
        shop,
        tables
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.held, r.amount))
    .collect())
}

/// One thing the shop owes or holds.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Owed {
    pub section: String,
    pub item: String,
    pub value: String,
}

/// What a shop owes and holds, counted from its rows.
pub(crate) async fn statement(conn: &mut PgConnection, shop: &str) -> Result<Vec<Owed>> {
    Ok(sqlx::query_as!(
        Owed,
        r#"SELECT section AS "section!",item AS "item!",value AS "value!" FROM public.veyndo_shop_statement($1)"#,
        shop
    )
    .fetch_all(conn)
    .await?)
}

/// Something a shop uses that stays with its installation or with a provider.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Access {
    pub kind: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub label: String,
    pub mark: String,
}

/// The accounts, secrets, keys and people a shop leaves behind.
pub(crate) async fn access(conn: &mut PgConnection, shop: &str) -> Result<Vec<Access>> {
    Ok(sqlx::query_as!(
        Access,
        r#"SELECT kind AS "kind!",ref AS "reference!",label AS "label!",mark AS "mark!" FROM public.veyndo_shop_access($1)"#,
        shop
    )
    .fetch_all(conn)
    .await?)
}

/// One of them on the side that received the shop: `done` when it is here again, nothing when nobody can tell from here.
#[derive(serde::Serialize)]
pub(crate) struct Step {
    pub kind: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub label: String,
    pub done: Option<bool>,
}

/// What a shop that arrived here still has to be connected to.
pub(crate) async fn steps(conn: &mut PgConnection, shop: &str) -> Result<Vec<Step>> {
    Ok(sqlx::query_as!(
        Step,
        r#"SELECT kind AS "kind!",ref AS "reference!",label AS "label!",done FROM public.veyndo_shop_reconnected($1)"#,
        shop
    )
    .fetch_all(conn)
    .await?)
}

/// Checks references that close a circle at the end of the arrival, or at once again.
pub(crate) async fn defer_references(conn: &mut PgConnection) -> Result<()> {
    sqlx::query!("SET CONSTRAINTS ALL DEFERRED")
        .execute(conn)
        .await?;
    Ok(())
}

pub(crate) async fn check_references(
    conn: &mut PgConnection,
) -> std::result::Result<(), sqlx::Error> {
    sqlx::query!("SET CONSTRAINTS ALL IMMEDIATE")
        .execute(conn)
        .await?;
    Ok(())
}

/// What a constraint, a counter or a key says about a row that could not be written.
pub(crate) fn refusal(error: &sqlx::Error) -> Option<(String, String)> {
    let sqlx::Error::Database(d) = error else {
        return None;
    };
    let code = d.code()?.to_string();
    let detail = d
        .try_downcast_ref::<sqlx::postgres::PgDatabaseError>()
        .and_then(|p| p.detail())
        .map(|d| format!(" ({d})"))
        .unwrap_or_default();
    Some((code, format!("{}{detail}", d.message())))
}
