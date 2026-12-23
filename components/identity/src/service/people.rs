//! The people of a shop as other screens name them: no contact data, and whether each of them may use a right now.
use crate::allowed;
use crate::store::members;
use veyndo_core::{RequestContext, Result, State};

/// A member of the shop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub active: bool,
    /// Whether the member may use the right that was asked for.
    pub allowed: bool,
}

/// Every member of the shop by name, and whether they may use `right`.
pub async fn people(a: &State, tenant: &str, right: &str) -> Result<Vec<Person>> {
    let rows = members::people(a, tenant).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let mut member = RequestContext::new();
            member.principal.role = Some(row.role);
            member.principal.permissions =
                (!row.permissions.is_null()).then(|| row.permissions.to_string());
            Person {
                allowed: row.active && allowed(&member, right),
                id: row.id,
                name: row.name,
                active: row.active,
            }
        })
        .collect())
}
