//! Routes of the merchant payout view: balances, payouts, one payout's transactions and its reconciliation CSV; the payments component owns rights, provider calls and money checks.
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::collections::HashMap;
use veyndo_core::Result;
use veyndo_core::request_context::RequestContext;
use veyndo_payments::service::payouts;

fn input(q: &HashMap<String, String>) -> Value {
    let mut v = serde_json::Map::new();
    for (k, value) in q {
        if k == "limit" {
            v.insert(
                k.clone(),
                value.parse::<i64>().map(Value::from).unwrap_or(Value::Null),
            );
        } else {
            v.insert(k.clone(), Value::from(value.clone()));
        }
    }
    Value::Object(v)
}

pub(crate) async fn balances(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    Ok(Json(
        payouts::balances(&super::host::Gateway(&a), &a, &h, &input(&q)).await?,
    ))
}

pub(crate) async fn list(
    State(a): State<App>,
    h: RequestContext,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    Ok(Json(
        payouts::list(&super::host::Gateway(&a), &a, &h, &input(&q)).await?,
    ))
}

pub(crate) async fn detail(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>> {
    Ok(Json(
        payouts::detail(&super::host::Gateway(&a), &a, &h, &id, &input(&q)).await?,
    ))
}

pub(crate) async fn export(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response> {
    let csv = payouts::export(&super::host::Gateway(&a), &a, &h, &id, &input(&q)).await?;
    let name = format!("attachment; filename=payout-{id}.csv");
    Ok((
        [
            ("content-type", "text/csv; charset=utf-8".to_owned()),
            ("cache-control", "private, no-store".to_owned()),
            ("content-disposition", name),
        ],
        csv,
    )
        .into_response())
}
