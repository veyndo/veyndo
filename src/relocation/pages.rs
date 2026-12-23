//! Builds the generated pages an arrived shop brought along again from their source. The signature of the source installation counts nothing here: every page is synthesized, checked and approved for this shop before it can go live.
use crate::foundation::{App, merchant};
use crate::glass_ops_handover::{Experiences, import_experiences};
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use veyndo_core::document::view;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::shop_moves as moves;
use veyndo_core::{Result, conflict, hash};

/// The pages a shop brought along: what was live, and the page behind each with its source.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Brought {
    pub deployments: Vec<Value>,
    pub artifacts: Vec<Value>,
}

/// A row of the database in the names the interface uses.
fn camel(row: &Value) -> Value {
    let mut out = Map::new();
    for (name, value) in row.as_object().into_iter().flatten() {
        let mut parts = name.split('_');
        let mut key = parts.next().unwrap_or("").to_owned();
        for part in parts {
            let mut letters = part.chars();
            if let Some(first) = letters.next() {
                key.extend(first.to_uppercase());
                key.push_str(letters.as_str());
            }
        }
        out.insert(key, value.clone());
    }
    Value::Object(out)
}

pub(super) async fn rebuild(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    let shop = merchant(&a, &h)?;
    let mut tx = a.db.begin().await?;
    let kept = moves::pages(&mut tx, &shop).await?;
    tx.commit().await?;
    let kept = kept.ok_or_else(|| conflict("This shop brought no generated pages along"))?;
    let brought: Brought = view(&kept);
    let artifacts: Vec<Value> = brought.artifacts.iter().map(camel).collect();
    let deployments: Vec<Value> = brought.deployments.iter().map(camel).collect();
    let models = crate::modular_commerce::kernel_store_for_app(&a)
        .list_model_locks(&shop)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?
        .into_iter()
        .map(|lock| (lock.digest, lock.id))
        .collect();
    let built = import_experiences(
        &a,
        &h,
        &shop,
        Experiences {
            source: hash(&kept.to_string()),
            models,
            artifacts: &artifacts,
            deployments: &deployments,
        },
    )
    .await?;
    Ok(Json(json!({
        "pages": built.digests,
        "pending": built.pending,
        "refused": built.refused,
    })))
}

#[cfg(test)]
mod tests {
    use super::camel;
    use serde_json::json;

    #[test]
    fn a_stored_row_reads_like_the_interface() {
        assert_eq!(
            camel(&json!({"model_lock_digest": "d", "sbom": {"a_b": 1}})),
            json!({"modelLockDigest": "d", "sbom": {"a_b": 1}})
        );
    }
}
