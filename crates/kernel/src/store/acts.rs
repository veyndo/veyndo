//! Who acted for a party that stands for several people: one entry per action, with the person by reference.
use super::PgKernelStore;
use crate::eis::caller::Act;
use crate::references::reference;
use crate::traits::KernelError;
use serde::Serialize;
use sqlx::PgConnection;

/// An action a person took for a party of an agreement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedAct {
    pub verb: String,
    pub principal_id: String,
    pub person_ref: String,
    pub acted_at_epoch_secs: i64,
}

impl PgKernelStore {
    /// Records an action once per idempotency key.
    pub(crate) async fn record_act_in_conn(
        conn: &mut PgConnection,
        act: &Act<'_>,
    ) -> Result<(), KernelError> {
        reference("person", act.person)?;
        sqlx::query!(
            r#"INSERT INTO public.kernel_agreement_acts (tenant, agreement_id, reference, verb, principal_id, person_ref)
               VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (tenant, agreement_id, verb, reference) DO NOTHING"#,
            act.tenant,
            act.agreement_id,
            act.reference,
            act.verb,
            act.principal_id,
            act.person
        )
        .execute(conn)
        .await
        .map(drop)
        .map_err(|e| KernelError::internal(format!("record who acted failed: {e}")))
    }

    /// Who acted for the parties of an agreement, oldest first.
    pub async fn list_acts_in_conn(
        conn: &mut PgConnection,
        tenant: &str,
        agreement_id: &str,
    ) -> Result<Vec<RecordedAct>, KernelError> {
        sqlx::query_as!(
            RecordedAct,
            r#"SELECT verb AS "verb!", principal_id AS "principal_id!", person_ref AS "person_ref!",
                      EXTRACT(EPOCH FROM acted_at)::bigint AS "acted_at_epoch_secs!"
               FROM public.kernel_agreement_acts WHERE tenant = $1 AND agreement_id = $2 ORDER BY acted_at, reference"#,
            tenant,
            agreement_id
        )
        .fetch_all(conn)
        .await
        .map_err(|e| KernelError::internal(format!("list who acted failed: {e}")))
    }
}
