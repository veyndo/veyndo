//! Credentials for the roles of a simulated business: each names one role in one private sandbox, holds only rights its starter holds, and ends with the run.
use crate::store::simulated_members as store;
use crate::validate_permissions;
use serde_json::json;
use veyndo_core::{RequestContext, Result, State, conflict, hash, uid};

pub use store::end;

/// Who a credential is for and how long it lasts.
pub struct Assignment<'a> {
    pub run: &'a str,
    pub role: &'a str,
    /// The rights of a staff role; `None` for a storefront visitor, who gets no merchant identity.
    pub rights: Option<&'a [&'a str]>,
    pub seconds: i64,
}

/// The stable name a role acts under in every record it leaves behind. It enters the database scope of its
/// requests, so it consists of letters, digits and dashes only.
pub fn actor_id(run: &str, role: &str) -> String {
    format!("simulated-{run}-{role}")
}

/// Issues the bearer credential of a role. The starter cannot hand on a right it does not hold.
pub async fn issue(
    a: &State,
    starter: &RequestContext,
    tenant: &str,
    assignment: Assignment<'_>,
) -> Result<String> {
    let rights = assignment
        .rights
        .map(|rights| validate_permissions(starter, &json!(rights)))
        .transpose()?;
    let token = format!("{}{}", uid(), uid());
    let stored = store::issue(
        a,
        tenant,
        store::Credential {
            id: &actor_id(assignment.run, assignment.role),
            run: assignment.run,
            role: assignment.role,
            digest: &hash(&token),
            permissions: rights.as_ref(),
            seconds: assignment.seconds,
        },
    )
    .await?;
    if !stored {
        return Err(conflict("Simulated roles act only in a private sandbox"));
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_role_fits_a_database_scope() {
        let name = actor_id("0f8fad5b-d9cb-469f-a165-70867728950e", "procurement");
        assert_eq!(
            name,
            "simulated-0f8fad5b-d9cb-469f-a165-70867728950e-procurement"
        );
        assert!(veyndo_runtime::database_scope::identifier(&name));
    }
}
