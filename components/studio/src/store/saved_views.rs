//! Saved Studio views: who sees, keeps and shares them. A definition is stored as it was saved; what of it works is resolved at every read.
use crate::domain::saved_view::Definition;
use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use std::collections::BTreeMap;
use veyndo_core::{Error, Result, State, StatusCode, bad, conflict};

/// How many views one person keeps and how many a shop shares.
const LARGEST_OWN: i64 = 50;
const LARGEST_SHARED: i64 = 100;

/// The person who reads, with the role the shop gives them now.
pub struct Reader {
    pub user: String,
    pub role: String,
    /// Whether the person manages the team, and with it what is shared with a role.
    pub manages: bool,
}

/// A view as it was saved.
pub struct SavedView {
    pub id: String,
    pub titles: BTreeMap<String, String>,
    pub definition: Definition,
    pub shared_role: Option<String>,
    pub own: bool,
    pub revision: i64,
}

struct Row {
    id: String,
    titles: Value,
    definition: Value,
    shared_role: Option<String>,
    own: bool,
    revision: i64,
}

impl TryFrom<Row> for SavedView {
    type Error = Error;
    fn try_from(row: Row) -> Result<Self> {
        let stored = |_| bad("Invalid saved view");
        Ok(Self {
            id: row.id,
            titles: serde_json::from_value(row.titles).map_err(stored)?,
            definition: serde_json::from_value(row.definition).map_err(stored)?,
            shared_role: row.shared_role,
            own: row.own,
            revision: row.revision,
        })
    }
}

/// Opens a transaction scoped to the person and reads the role of an active membership.
pub async fn begin(
    a: &State,
    tenant: &str,
    user: &str,
    manages: bool,
) -> Result<(Transaction<'static, Postgres>, Reader)> {
    let mut tx = a.db.begin().await?;
    sqlx::query!(
        "SELECT set_config('rac.tenant',$1,true) AS tenant,set_config('rac.actor',$2,true) AS actor",
        tenant,
        user
    )
    .fetch_one(&mut *tx)
    .await?;
    let role = sqlx::query_scalar!(
        r#"SELECT role AS "role!" FROM membership_grants WHERE tenant=$1 AND user_id=$2 AND active"#,
        tenant,
        user
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error(
        StatusCode::FORBIDDEN,
        "Active membership required".into(),
    ))?;
    let reader = Reader {
        user: user.into(),
        role,
        manages,
    };
    Ok((tx, reader))
}

/// The person's own views, those shared with their role and, for who manages the team, every shared one.
pub async fn list(
    conn: &mut PgConnection,
    tenant: &str,
    reader: &Reader,
) -> Result<Vec<SavedView>> {
    sqlx::query_as!(
        Row,
        r#"SELECT id,titles,definition,shared_role,coalesce(owner_id=$2,false) AS "own!",revision
        FROM studio_views
        WHERE tenant=$1 AND (private_to=$2 OR owner_id=$2 OR shared_role=$3 OR ($4 AND shared_role IS NOT NULL))
        ORDER BY created_at,id LIMIT 200"#,
        tenant,
        reader.user,
        reader.role,
        reader.manages
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(SavedView::try_from)
    .collect()
}

/// One view the person may see. A view of someone else is not found rather than refused.
pub async fn find(
    conn: &mut PgConnection,
    tenant: &str,
    reader: &Reader,
    id: &str,
) -> Result<Option<SavedView>> {
    sqlx::query_as!(
        Row,
        r#"SELECT id,titles,definition,shared_role,coalesce(owner_id=$2,false) AS "own!",revision
        FROM studio_views
        WHERE tenant=$1 AND id=$5 AND (private_to=$2 OR owner_id=$2 OR shared_role=$3 OR ($4 AND shared_role IS NOT NULL))"#,
        tenant,
        reader.user,
        reader.role,
        reader.manages,
        id
    )
    .fetch_optional(conn)
    .await?
    .map(SavedView::try_from)
    .transpose()
}

/// Whether the shop has the role and it is active.
pub async fn is_role(conn: &mut PgConnection, tenant: &str, role: &str) -> Result<bool> {
    Ok(veyndo_identity::store::roles::grants(conn, tenant, role)
        .await
        .is_ok())
}

/// The active roles of the shop with their names.
pub async fn roles(a: &State, tenant: &str) -> Result<Vec<(String, Value)>> {
    let roles = veyndo_identity::store::roles::list(a, tenant).await?;
    Ok(roles.into_iter().map(|role| (role.id, role.data)).collect())
}

/// What a view is saved as.
pub struct Saving<'a> {
    pub id: &'a str,
    /// The revision it was read at; none for a new view.
    pub revision: i64,
    pub titles: &'a BTreeMap<String, String>,
    pub definition: &'a Definition,
    pub shared_role: Option<&'a str>,
}

/// Creates a view at revision 0 or replaces it at the revision it was read at. Returns the new revision.
/// The statement itself reaches a private view of the reader, a shared one they made, and every shared one of a team
/// they manage, so no caller can change the view of another person by knowing its id.
pub async fn save(
    conn: &mut PgConnection,
    tenant: &str,
    reader: &Reader,
    view: &Saving<'_>,
) -> Result<i64> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,946))",
        tenant
    )
    .execute(&mut *conn)
    .await?;
    let titles = serde_json::to_value(view.titles).map_err(|e| bad(e.to_string()))?;
    let definition = serde_json::to_value(view.definition).map_err(|e| bad(e.to_string()))?;
    let private_to = view.shared_role.is_none().then_some(reader.user.as_str());
    let replaced = sqlx::query_scalar!(
        r#"UPDATE studio_views SET titles=$4,definition=$5,shared_role=$6,private_to=$7,revision=revision+1,updated_at=now()
        WHERE tenant=$1 AND id=$2 AND revision=$3 AND (private_to=$8 OR (shared_role IS NOT NULL AND ($9 OR owner_id=$8)))
        RETURNING revision"#,
        tenant,
        view.id,
        view.revision,
        &titles,
        &definition,
        view.shared_role,
        private_to,
        reader.user,
        reader.manages
    )
    .fetch_optional(&mut *conn)
    .await?;
    let revision = if let Some(revision) = replaced {
        revision
    } else if view.revision == 0 {
        sqlx::query_scalar!(
            r#"INSERT INTO studio_views(tenant,id,owner_id,private_to,shared_role,titles,definition)
            VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING RETURNING revision"#,
            tenant,
            view.id,
            reader.user,
            private_to,
            view.shared_role,
            &titles,
            &definition
        )
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| conflict("This view exists already; reload before saving"))?
    } else {
        return Err(changed());
    };
    within_bounds(conn, tenant, reader).await?;
    Ok(revision)
}

/// The refusal of a write against a view that changed since it was read.
fn changed() -> Error {
    conflict("The view changed in another window; reload before saving")
}

async fn within_bounds(conn: &mut PgConnection, tenant: &str, reader: &Reader) -> Result<()> {
    let kept = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE owner_id=$2) AS "own!",count(*) FILTER (WHERE shared_role IS NOT NULL) AS "shared!"
        FROM studio_views WHERE tenant=$1"#,
        tenant,
        reader.user
    )
    .fetch_one(conn)
    .await?;
    if kept.own > LARGEST_OWN || kept.shared > LARGEST_SHARED {
        return Err(conflict(
            "A person keeps up to 50 views and a shop shares up to 100; remove one first",
        ));
    }
    Ok(())
}

/// Removes a view at the revision it was read at, with the same reach as a change.
pub async fn delete(
    conn: &mut PgConnection,
    tenant: &str,
    reader: &Reader,
    id: &str,
    revision: i64,
) -> Result<()> {
    let removed = sqlx::query!(
        "DELETE FROM studio_views WHERE tenant=$1 AND id=$2 AND revision=$3
        AND (private_to=$4 OR (shared_role IS NOT NULL AND ($5 OR owner_id=$4)))",
        tenant,
        id,
        revision,
        reader.user,
        reader.manages
    )
    .execute(conn)
    .await?
    .rows_affected();
    if removed == 0 {
        return Err(changed());
    }
    Ok(())
}
