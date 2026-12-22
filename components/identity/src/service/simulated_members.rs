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

/// How the ID of every record begins that a run lists or opens in its sandbox.
pub fn record_prefix(run: &str) -> String {
    format!("sim_{}", &hash(run)[..12])
}

/// Whether a record was made by a simulated business. Such a record is no work of the merchant: it stays in
/// the sandbox and never enters a release.
pub fn is_simulated_record(id: &str) -> bool {
    let run = id
        .strip_prefix("sim_")
        .and_then(|rest| rest.split_once('_'));
    run.is_some_and(|(run, _)| {
        run.len() == 12 && run.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// Ends exactly these credentials of a run.
pub async fn withdraw(
    a: &State,
    tenant: &str,
    run: &str,
    tokens: impl Iterator<Item = &str>,
) -> Result<()> {
    let digests: Vec<String> = tokens.map(hash).collect();
    store::withdraw(a, tenant, run, &digests).await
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

    #[test]
    fn only_records_of_a_run_count_as_simulated() {
        let prefix = record_prefix("0f8fad5b-d9cb-469f-a165-70867728950e");
        assert!(is_simulated_record(&format!("{prefix}_offer_1")));
        for own in [
            "sim_card",
            "sim_card_prepaid",
            "sim_0123456789ab",
            "offer_1",
            "sim_0123456789AB_x",
        ] {
            assert!(!is_simulated_record(own), "{own}");
        }
    }
}
