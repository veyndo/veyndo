//! Merchant order search with admitted app filters, token-redacted detail with the effective workflow, and append-only operational notes.
use crate::domain::views::IdValue;
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use serde_json::{Value, json};
use veyndo_app_model::Object;
use veyndo_app_platform::domain::native_lifecycle::order_machine;
use veyndo_app_platform::store::extension_filter::{admit as admit_filters, predicate};
use veyndo_app_platform::store::extension_projection::attach;
use veyndo_core::document::{merge, view};
use veyndo_core::{RequestContext, Result, State};
use veyndo_identity::{merchant, permit};
use veyndo_orders::domain::open_obligations::describe;
use veyndo_orders::domain::order_fields::order_fields;
use veyndo_orders::domain::order_workflow::{may_change, settles_payment, workflow};
use veyndo_orders::service::kernel_lifecycle::still_open;
use veyndo_orders::store::machine::machine;
use veyndo_orders::store::{order_list, order_reads};
use veyndo_orders::types::list_criteria::Criteria;

/// The native bounds of an order or customer list plus the admission of app-contributed filters.
pub fn validate_criteria(c: &Criteria) -> Result<i64> {
    let limit = c.validate()?;
    veyndo_app_platform::domain::extension_filter::decode(&c.app_filter)?;
    Ok(limit)
}
/// The containment document of the list's exact custom-field filter, admitted against the stored type.
async fn custom_filter(a: &State, t: &str, c: &Criteria) -> Result<Option<Value>> {
    if c.custom_filter.is_empty() {
        return Ok(None);
    }
    let mut tx = a.db.begin().await?;
    let doc = veyndo_core::store::custom_types::admit_filter(
        &mut tx,
        t,
        "order",
        &c.custom_type,
        &c.custom_filter,
    )
    .await?;
    tx.rollback().await?;
    Ok(Some(doc))
}
/// One page of orders.
pub async fn list(
    Shared(a): Shared<State>,
    h: RequestContext,
    Query(c): Query<Criteria>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "orders.read")?;
    permit(&h, "customers.pii")?;
    let n = validate_criteria(&c)?;
    let filters = admit_filters(&a, &h, Object::Order, &c.app_filter).await?;
    let custom = custom_filter(&a, &t, &c).await?;
    let rows = order_list::rows(&a, &t, &c, n, &|q| {
        predicate(q, Object::Order, &t, &filters);
        if let Some(doc) = &custom {
            q.push(" AND o.custom @> ").push_bind(doc.clone());
        }
    })
    .await?;
    let more = rows.len() > n as usize;
    let mut elements = rows
        .into_iter()
        .take(n as usize)
        .map(|r| {
            let mut o: Value = r.data;
            order_fields(&mut o);
            merge(&mut o, json!({ "createdAt": r.created }))?;
            merge(&mut o, json!({ "customerEmail": r.email }))?;
            // Only orders with custom values carry the key, so existing list rows stay unchanged.
            if let Some(custom) = r.custom {
                merge(&mut o, json!({ "custom": custom }))?;
            }
            Ok(o)
        })
        .collect::<Result<Vec<_>>>()?;
    attach(&a, &h, Object::Order, &mut elements).await?;
    let after = elements.last().map(|v| view::<IdValue>(v).id);
    Ok(Json(
        json!({"elements":elements,"hasMore":more,"nextCursor":if more{after}else{None}}),
    ))
}
/// One order with its workflow, what it still owes and its app extensions.
pub async fn detail(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "orders.read")?;
    permit(&h, "customers.pii")?;
    let mut v = order_reads::detail(&a, &t, &id).await?;
    let (machine, revision) = machine(&a.db, &t).await?;
    let (machine, revision) = order_machine(&v, machine, revision)?;
    let mut workflow = workflow(&v, &machine, revision, &h);
    let mut tx = a.db.begin().await?;
    let open = still_open(&mut tx, &t, &id, &v).await?;
    tx.rollback().await?;
    describe(&mut workflow, &open, settles_payment(&v), may_change(&h));
    merge(&mut v, json!({ "workflow": workflow }))?;
    attach(&a, &h, Object::Order, std::slice::from_mut(&mut v)).await?;
    Ok(Json(v))
}
/// Appends an operational note.
pub async fn note(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "orders.write")?;
    permit(&h, "customers.pii")?;
    order_reads::note(&a, &h, &t, &id, &v).await?;
    Ok(Json(json!({"saved":true})))
}
