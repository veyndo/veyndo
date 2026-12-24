//! The operator's own session and the control-plane audit trail.
use crate::http::operator::actor;
use crate::store::operator_control;
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo_core::{RequestContext, Result, bad};

/// What the trail shows of each recorded action: the fields named here, and nothing else.
///
/// The fields say what was changed, how much of it and why. A field that names a person, such as the owner of a created shop
/// or the account of the first operator, and every action or field that is not listed stays in the database only.
const SHOWN: &[(&str, &[&str])] = &[
    ("shop.created", &["seedCatalog"]),
    ("shop.status_changed", &["before", "after", "reason"]),
    (
        "shop.quota_changed",
        &["dailyAi", "importRows", "reason", "revision"],
    ),
    (
        "shop.rate_limits_changed",
        &[
            "plan",
            "overrides",
            "overridesExpireAt",
            "reason",
            "revision",
        ],
    ),
    ("shop.move_started", &["move", "targetKey", "retentionDays"]),
    ("shop.move_packed", &["move", "archive"]),
    ("shop.move_cancelled", &["move"]),
    ("shop.moved", &["move", "archive", "retentionDays"]),
    (
        "shop.move_deleted",
        &["shops", "tables", "rowsLeft", "objectCopies"],
    ),
    ("shop.move_arrived", &["move", "archive"]),
    ("shop.move_opened", &["move", "archive"]),
    ("shop.move_discarded", &["move", "state"]),
    ("ai.updated", &["defaultProvider", "sovereign"]),
    ("cache.purged", &["scope", "id", "tag", "reason"]),
    ("outbox.replayed", &["eventId"]),
    ("outbox.replayed_shop", &["released", "reason"]),
];

/// The listed fields of an entry; nothing for an action whose details stay in the database.
fn shown(action: &str, data: &Value) -> Option<Map<String, Value>> {
    let (_, fields) = SHOWN.iter().find(|(name, _)| *name == action)?;
    Some(
        fields
            .iter()
            .filter_map(|field| Some(((*field).to_owned(), data.get(field)?.clone())))
            .collect(),
    )
}

/// The filters of an audit read.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Filter {
    shop: Option<String>,
    action: Option<String>,
    before: Option<i64>,
    limit: Option<i64>,
}

/// Who the operator is and what the control plane lets them do.
pub async fn session(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
) -> Result<Json<Value>> {
    let actor = actor(&h)?;
    let row = operator_control::account(&a, actor).await?;
    Ok(Json(
        json!({"user":{"id":row.id,"name":row.name,"email":row.email},"scope":"platform","canCreateShops":true}),
    ))
}
/// Control-plane actions, newest first: the latest hundred, or a filtered page (`shop`, `action`
/// or an action prefix such as `cache.`, `before` an ID, `limit` up to 200).
pub async fn audit(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Query(f): Query<Filter>,
) -> Result<Json<Value>> {
    actor(&h)?;
    if f.shop.as_deref().is_some_and(|s| s.len() > 64)
        || f.action.as_deref().is_some_and(|s| s.len() > 64)
        || !(1..=200).contains(&f.limit.unwrap_or(100))
    {
        return Err(bad("Invalid audit filter"));
    }
    let limit = f.limit.unwrap_or(100);
    let rows = operator_control::audit_trail(
        &a,
        &operator_control::AuditFilter {
            tenant: f.shop.as_deref().filter(|s| !s.is_empty()),
            action: f.action.as_deref().filter(|s| !s.is_empty()),
            before: f.before,
            limit: limit + 1,
        },
    )
    .await?;
    let more = rows.len() as i64 > limit;
    let rows = &rows[..rows.len().min(limit as usize)];
    Ok(Json(
        json!({"elements":rows.iter().map(|r| json!({"id":r.id,"actor":r.actor,"actorName":r.actor_name,"action":r.action,"shop":r.tenant,"time":r.time,"details":shown(&r.action,&r.data)})).collect::<Vec<_>>(),"nextBefore":if more {rows.last().map(|r|r.id)} else {None}}),
    ))
}

#[cfg(test)]
mod tests {
    use super::shown;
    use serde_json::json;

    #[test]
    fn the_trail_shows_the_listed_fields_and_no_person() {
        let created = json!({"owner": "account-1", "seedCatalog": true});
        assert_eq!(
            json!(shown("shop.created", &created)),
            json!({"seedCatalog": true})
        );
        let deleted = json!({"shops": ["north"], "tables": {"orders": 12}, "rowsLeft": 0, "objectCopies": 3, "holder": "x"});
        assert_eq!(
            json!(shown("shop.move_deleted", &deleted)),
            json!({"shops": ["north"], "tables": {"orders": 12}, "rowsLeft": 0, "objectCopies": 3})
        );
        // An action nobody listed keeps its details, whatever they are.
        assert_eq!(
            shown("operator.bootstrap", &json!({"userId": "account-1"})),
            None
        );
        assert_eq!(shown("shop.renamed", &json!({"reason": "typo"})), None);
    }
}
