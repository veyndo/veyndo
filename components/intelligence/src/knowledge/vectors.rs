//! Private Qdrant adapter: tenant/model/domain filters, deterministic identities and durable PostgreSQL index queue.
use super::PgPool;
use crate::store::vectors as store;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use veyndo_core::document::{lenient, view};
fn collection(kind: &str, model: &str, dimensions: usize) -> String {
    format!(
        "veyndo_{kind}_v2_{}_{dimensions}",
        hex(model).get(..16).unwrap()
    )
}
fn hex(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn point(tenant: &str, kind: &str, id: &str) -> String {
    let digest = Sha256::digest(json!([tenant, kind, id]).to_string().as_bytes());
    uuid::Uuid::from_slice(&digest[..16]).unwrap().to_string()
}
pub(super) async fn request(
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    let url = std::env::var("QDRANT_URL").map_err(|_| "Qdrant is not configured")?;
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let client = CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("Qdrant HTTP client")
    });
    let mut req = client.request(method, format!("{}{path}", url.trim_end_matches('/')));
    if let Ok(key) = std::env::var("QDRANT_API_KEY") {
        req = req.header("api-key", key);
    }
    if let Some(body) = body {
        req = req.json(&body);
    }
    let response = req.send().await.map_err(|_| "Qdrant unavailable")?;
    if !response.status().is_success() {
        return Err(format!("Qdrant HTTP {}", response.status().as_u16()));
    }
    veyndo_runtime::http_json::bounded(response, 2 * 1024 * 1024).await
}
async fn ensure(kind: &str, model: &str, dimensions: usize) -> Result<String, String> {
    let name = collection(kind, model, dimensions);
    // The key names the payload indexes, so a collection of an earlier release gets the new one.
    let cache_key = format!(
        "{}:{name}:tenant+domain",
        std::env::var("QDRANT_URL").unwrap_or_default()
    );
    if super::vector_cache::ready(&cache_key) {
        return Ok(name);
    }
    if request(reqwest::Method::GET, &format!("/collections/{name}"), None)
        .await
        .is_err()
    {
        // Concurrent startup may create the collection first; verify the actual shape afterwards.
        let _ = request(
            reqwest::Method::PUT,
            &format!("/collections/{name}"),
            Some(json!({"vectors":{"text":{"size":dimensions,"distance":"Cosine","on_disk":true}},"quantization_config":if std::env::var("QDRANT_QUANTIZATION").as_deref()==Ok("int8"){json!({"scalar":{"type":"int8","quantile":0.99,"always_ram":true}})}else{Value::Null},"on_disk_payload":true})),
        )
        .await;
    }
    let info = request(reqwest::Method::GET, &format!("/collections/{name}"), None).await?;
    let v = super::vector_namespace::vector_shape(&info);
    if v.size != dimensions || v.distance != "Cosine" {
        return Err("Qdrant collection shape mismatch".into());
    }
    if kind != SHARED {
        request(
            reqwest::Method::PUT,
            &format!("/collections/{name}/index?wait=true"),
            Some(json!({"field_name":"tenant","field_schema":{"type":"keyword","is_tenant":true}})),
        )
        .await?;
    }
    if kind == "document" {
        request(
            reqwest::Method::PUT,
            &format!("/collections/{name}/index?wait=true"),
            Some(json!({"field_name":"domain","field_schema":"keyword"})),
        )
        .await?;
    }
    super::vector_cache::verified(cache_key);
    Ok(name)
}
/// The candidate filter: always the shop and the model, and for documents their knowledge domain.
/// A point without a domain was published before domains existed and describes a merchant source,
/// so it is a candidate of the enterprise domain only. PostgreSQL decides on every candidate.
fn filter(tenant: &str, model: &str, domain: Option<&str>) -> Value {
    let mut must = vec![
        json!({"key":"tenant","match":{"value":tenant}}),
        json!({"key":"model","match":{"value":model}}),
    ];
    match domain {
        Some("enterprise") => must.push(json!({"should":[{"key":"domain","match":{"value":"enterprise"}},{"is_empty":{"key":"domain"}}]})),
        Some(domain) => must.push(json!({"key":"domain","match":{"value":domain}})),
        None => {}
    }
    json!({ "must": must })
}
pub async fn query(
    kind: &str,
    tenant: &str,
    model: &str,
    vector: Vec<f32>,
    domain: Option<&str>,
) -> Result<Vec<Value>, String> {
    if !super::embeddings::valid(&vector) {
        return Err("Invalid query vector".into());
    }
    let name = collection(kind, model, vector.len());
    let response=request(reqwest::Method::POST,&format!("/collections/{name}/points/query"),Some(json!({"query":vector,"using":"text","filter":filter(tenant,model,domain),"limit":64,"with_payload":true,"with_vector":false}))).await?;
    view::<QueryResponse>(&response)
        .result
        .points
        .ok_or_else(|| "Invalid query result".into())
}
/// What a point says about its object; only a document chunk belongs to a knowledge domain.
fn payload(tenant: &str, id: &str, model: &str, digest: &str, domain: Option<&str>) -> Value {
    match domain {
        Some(domain) => {
            json!({"tenant":tenant,"object_id":id,"model":model,"digest":digest,"domain":domain})
        }
        None => json!({"tenant":tenant,"object_id":id,"model":model,"digest":digest}),
    }
}
/// The collections of what shops share with each other. A point names the offer, its digest and the model, never the
/// shop; PostgreSQL decides which offers a shop may see.
const SHARED: &str = "shared";
fn shared_payload(id: &str, model: &str, digest: &str) -> Value {
    json!({"object_id":id,"model":model,"digest":digest})
}
/// Writes the vector of the released texts of one offer.
pub async fn publish_shared(
    id: &str,
    digest: &str,
    model: &str,
    vector: &[f32],
) -> Result<(), String> {
    if !super::embeddings::valid(vector) {
        return Err("Invalid shared vector".into());
    }
    let name = ensure(SHARED, model, vector.len()).await?;
    let point = json!({"id":point("", SHARED, id),"vector":{"text":vector},"payload":shared_payload(id, model, digest)});
    let path = format!("/collections/{name}/points?wait=true");
    request(reqwest::Method::PUT, &path, Some(json!({"points":[point]}))).await?;
    Ok(())
}
/// Removes the vector of an offer, whichever model wrote it.
pub async fn remove_shared(id: &str) -> Result<(), String> {
    for name in super::vector_namespace::names(SHARED).await? {
        request(
            reqwest::Method::POST,
            &format!("/collections/{name}/points/delete?wait=true"),
            Some(json!({"points":[point("", SHARED, id)]})),
        )
        .await?;
    }
    Ok(())
}
/// An offer near a need.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub id: String,
    pub digest: String,
    pub score: f32,
}
/// Those of these offers whose released texts are nearest to a need, best first. Any other offer is not even searched,
/// so none takes a place in the answer.
pub async fn nearest_shared(
    model: &str,
    vector: &[f32],
    offers: &[&str],
) -> Result<Vec<Near>, String> {
    if !super::embeddings::valid(vector) {
        return Err("Invalid query vector".into());
    }
    let name = collection(SHARED, model, vector.len());
    let points: Vec<_> = offers.iter().map(|id| point("", SHARED, id)).collect();
    let body = json!({"query":vector,"using":"text","filter":{"must":[{"key":"model","match":{"value":model}},{"has_id":points}]},"limit":64,"with_payload":true,"with_vector":false});
    let path = format!("/collections/{name}/points/query");
    let response = request(reqwest::Method::POST, &path, Some(body)).await?;
    let points = view::<QueryResponse>(&response)
        .result
        .points
        .ok_or("Invalid query result")?;
    Ok(points
        .iter()
        .map(view::<SharedPoint>)
        .filter(|point| !point.payload.object_id.is_empty())
        .map(|point| Near {
            id: point.payload.object_id,
            digest: point.payload.digest,
            score: point.score,
        })
        .collect())
}
/// A matched point of an offer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SharedPoint {
    #[serde(deserialize_with = "lenient")]
    score: f32,
    #[serde(deserialize_with = "lenient")]
    payload: SharedPayload,
}
/// What the point of an offer says.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SharedPayload {
    #[serde(deserialize_with = "lenient")]
    object_id: String,
    #[serde(deserialize_with = "lenient")]
    digest: String,
}
pub async fn drain(db: &PgPool) -> Result<usize, String> {
    let mut tx = db.begin().await.map_err(|_| "Index transaction")?;
    let lease = uuid::Uuid::new_v4().to_string();
    let rows = store::claim(&mut tx, &lease)
        .await
        .map_err(|_| "Index queue")?;
    tx.commit().await.map_err(|_| "Index claim commit")?;
    for row in &rows {
        let result:Result<(),String>=async {
        let (tenant, kind, id) = (&row.tenant, &row.kind, &row.object_id);
        let current = store::source(db, tenant, kind, id).await.map_err(|_|"Index source")?;
        if let Some(store::Source { embedding, model, digest, domain }) = current {
            let name = ensure(kind, &model, embedding.len()).await?;
            request(reqwest::Method::PUT,&format!("/collections/{name}/points?wait=true"),Some(json!({"points":[{"id":point(tenant,kind,id),"vector":{"text":embedding},"payload":payload(tenant,id,&model,&digest,domain.as_deref())}]}))).await?;
        } else {
            for name in super::vector_namespace::names(kind).await? {
                request(
                    reqwest::Method::POST,
                    &format!("/collections/{name}/points/delete?wait=true"),
                    Some(json!({"points":[point(tenant,kind,id)]})),
                )
                .await?;
            }
        }
        Ok(())
        }.await;
        if result.is_ok() {
            store::acknowledge(db, row, &lease)
                .await
                .map_err(|_| "Index acknowledgment")?;
        } else {
            store::retry(db, row, &lease)
                .await
                .map_err(|_| "Index retry")?;
        }
    }
    Ok(rows.len())
}
/// Removes every vector of a shop that is no longer here. Without a vector store there is nothing to remove.
pub async fn forget_shop(tenant: &str) -> Result<(), String> {
    if std::env::var("QDRANT_URL").is_err() {
        return Ok(());
    }
    for kind in ["product", "document"] {
        for name in super::vector_namespace::names(kind).await? {
            request(
                reqwest::Method::POST,
                &format!("/collections/{name}/points/delete?wait=true"),
                Some(json!({"filter":{"must":[{"key":"tenant","match":{"value":tenant}}]}})),
            )
            .await?;
        }
    }
    Ok(())
}
pub fn start(db: PgPool) {
    if std::env::var("QDRANT_URL").is_err() {
        return;
    }
    veyndo_runtime::tenant_scope::spawn(async move {
        loop {
            match drain(&db).await {
                Ok(0) => {}
                Ok(_) => {
                    // Drain ready work without a fixed per-batch throughput ceiling.
                    // Failed jobs have a future available_at and cannot spin here.
                    tokio::task::yield_now().await;
                    continue;
                }
                Err(e) => eprintln!("vector index: {e}"),
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

/// A Qdrant point query response.
#[derive(Deserialize, Default)]
#[serde(default)]
struct QueryResponse {
    #[serde(deserialize_with = "lenient")]
    result: QueryResult,
}

/// The matched points.
#[derive(Deserialize, Default)]
#[serde(default)]
struct QueryResult {
    #[serde(deserialize_with = "lenient")]
    points: Option<Vec<Value>>,
}

#[cfg(test)]
mod tests {
    use super::{filter, payload, shared_payload};
    use serde_json::json;

    #[test]
    fn a_domain_query_never_leaves_its_shop_or_its_domain() {
        let experience = filter("shop-a", "m", Some("experience"));
        assert_eq!(
            experience["must"],
            json!([
                {"key":"tenant","match":{"value":"shop-a"}},
                {"key":"model","match":{"value":"m"}},
                {"key":"domain","match":{"value":"experience"}}
            ])
        );
        // Points from before the domains are merchant sources: enterprise candidates, nothing else.
        let enterprise = filter("shop-a", "m", Some("enterprise"));
        assert_eq!(
            enterprise["must"][2]["should"][1],
            json!({"is_empty":{"key":"domain"}})
        );
        assert_eq!(
            filter("shop-a", "m", None)["must"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn a_shared_point_names_no_shop() {
        let point = shared_payload("offer", "m", "d");
        assert_eq!(point, json!({"object_id":"offer","model":"m","digest":"d"}));
    }

    #[test]
    fn a_document_point_carries_its_domain_and_a_product_point_does_not() {
        let document = payload("t", "d:0", "m", "x", Some("experience"));
        assert_eq!(document["domain"], "experience");
        assert!(payload("t", "p", "m", "x", None).get("domain").is_none());
    }
}
