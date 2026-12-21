//! Bounded retrieval before inference: product search with optional reranking, source search and the index status.
use super::indexing::query_embedding;
use super::models::{Models, embedding_model};
use crate::knowledge;
use crate::store::context_products::localized_products;
use crate::store::documents as sources;
use crate::store::vectors as store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_cognition::inference::budget::is_budgeted;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::store::lease::Lease;
use veyndo_core::{Result, State, bad};
use veyndo_pricing::domain::catalog::Product;
use veyndo_shop::service::read_cache::config;

/// The four V5 Knowledge Graph domains, strictly separated from authoritative kernel ledgers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeDomain {
    Enterprise,
    BusinessModel,
    SoftwareArchitecture,
    Experience,
}

impl KnowledgeDomain {
    pub const ALL: [Self; 4] = [
        Self::Enterprise,
        Self::BusinessModel,
        Self::SoftwareArchitecture,
        Self::Experience,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enterprise => "enterprise",
            Self::BusinessModel => "business_model",
            Self::SoftwareArchitecture => "software_architecture",
            Self::Experience => "experience",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "enterprise" => Some(Self::Enterprise),
            "business_model" => Some(Self::BusinessModel),
            "software_architecture" => Some(Self::SoftwareArchitecture),
            "experience" => Some(Self::Experience),
            _ => None,
        }
    }

    /// Knowledge Graph retrieval never mutates authoritative stock, payment, booking, or agreement ledgers.
    pub fn allows_authoritative_ledger_write(self) -> bool {
        false
    }
}

/// Maps a knowledge source tag onto its V5 domain without creating a second storage layer.
pub fn classify_source_domain(source_kind: &str) -> KnowledgeDomain {
    match source_kind.trim().to_ascii_lowercase().as_str() {
        "model" | "profile" | "offer_plan" | "pricing" | "policy" => KnowledgeDomain::BusinessModel,
        "manifest" | "app" | "contract" | "route" | "api" | "operation" => {
            KnowledgeDomain::SoftwareArchitecture
        }
        "experiment" | "scenario" | "feedback" | "repair" | "ui_qa" => KnowledgeDomain::Experience,
        _ => KnowledgeDomain::Enterprise,
    }
}

/// Wraps a `sources::search` result array inside a domain-tagged envelope without mutating authoritative ledgers.
pub fn wrap_domain_result(domain: KnowledgeDomain, sources: Value) -> Value {
    json!({
        "domain": domain.as_str(),
        "authoritativeLedger": domain.allows_authoritative_ledger_write(),
        "storageOwner": "intelligence_pg_qdrant",
        "sources": sources,
    })
}

/// Domain-tagged persistent PG+Qdrant retrieval over the existing `sources` store.
pub async fn retrieve_domain(
    m: Models<'_>,
    t: &str,
    domain: KnowledgeDomain,
    query: &str,
    locale: &str,
) -> Result<Value> {
    let rows = search_in(
        m,
        t,
        SourceQuery {
            product: None,
            query: &format!("[domain:{}] {query}", domain.as_str()),
            public: false,
            locale,
            semantic: true,
        },
    )
    .await?;
    Ok(wrap_domain_result(domain, rows))
}

/// Hybrid product search; the vector half needs indexed products and the reranker a free slot.
pub async fn retrieve(m: Models<'_>, t: &str, q: &str) -> Result<Value> {
    if q.is_empty() || q.len() > 2000 {
        return Err(bad("Query must contain 1..2000 characters"));
    }
    let model = embedding_model();
    let indexed = store::indexed(&m.core.db, t, &model).await?;
    let vector = if indexed {
        query_embedding(
            m,
            t,
            &format!("Instruct: Retrieve suitable commerce products.\nQuery: {q}"),
        )
        .await
    } else {
        None
    };
    let mut result = knowledge::search(&m.core.db, t, q, vector, &model).await?;
    if !is_budgeted()
        && let Ok(reranker) = std::env::var("RERANKER_URL")
        && m.inference.admit_endpoint(&reranker).await.is_ok()
        && let Ok(_slot) = m.slot()
        && let Ok(_lease) = Lease::acquire(m.core, t, "reranker", 1).await
        && let Some(hits) = result.get_mut("hits").and_then(Value::as_array_mut)
    {
        let reranked = knowledge::rerank::apply(t, q, hits, &m.core.db).await;
        merge(&mut result, json!({ "reranked": reranked }))?;
    }
    merge(&mut result, json!({ "embeddingModel": model }))?;
    merge(&mut result, json!({ "hasIndexedProducts": indexed }))?;
    Ok(result)
}
/// One retrieval shared by the localized products of a prompt and the advisor's relevant graph.
pub async fn context_retrieval(
    m: Models<'_>,
    t: &str,
    chain: &[String],
    query: &str,
) -> Result<(Vec<Product>, Value)> {
    let search = retrieve(m, t, query).await?;
    let ids = view::<Search>(&search)
        .hits
        .into_iter()
        .flatten()
        .filter_map(|v| view::<Hit>(&v).id)
        .collect::<Vec<_>>();
    Ok((
        localized_products(m.core, t, chain, &ids, true).await?,
        search,
    ))
}
/// Where a source search looks.
pub struct SourceQuery<'a> {
    /// Only sources of this product, if set.
    pub product: Option<&'a str>,
    /// The searched text.
    pub query: &'a str,
    /// Only published sources.
    pub public: bool,
    /// The requested content language.
    pub locale: &'a str,
    /// Whether the vector half may run.
    pub semantic: bool,
}
/// Lexical and, when indexed, vector search over knowledge sources.
pub async fn search_in(m: Models<'_>, t: &str, q: SourceQuery<'_>) -> Result<Value> {
    let (settings, _) = config(m.core, t).await?;
    let model = embedding_model();
    let indexed = sources::indexed(m.core, t, &model, q.public, q.product).await?;
    let vector = if indexed && q.semantic {
        query_embedding(m, t, q.query).await
    } else {
        None
    };
    sources::search(
        m.core,
        t,
        sources::Search {
            product: q.product,
            query: q.query,
            public: q.public,
            locale: q.locale,
            main_locale: &settings.main_locale,
            model: &model,
        },
        vector,
    )
    .await
}
/// The shop's index progress, its error counts and the first indexed products.
pub async fn knowledge_status(a: &State, t: &str) -> Result<Value> {
    let rows = store::indexed_products(&a.db, t).await?;
    let status = store::index_status(&a.db, t).await?;
    let errors = store::index_errors(&a.db, t).await?;
    Ok(
        json!({"indexedProducts":status.as_ref().map(|r|r.indexed_products).unwrap_or(0),"pending":status.as_ref().map(|r|r.pending_jobs).unwrap_or(0),"errors":errors,"documentsLimit":200,"domains":KnowledgeDomain::ALL.iter().map(|d|d.as_str()).collect::<Vec<_>>(),"authoritativeLedger":false,"documents":rows.iter().map(|r|json!({"productId":r.product_id,"model":r.embedding_model,"contentHash":r.content_hash,"vectorDigest":r.vector_digest})).collect::<Vec<_>>()}),
    )
}

/// The hits of a product search.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Search {
    #[serde(deserialize_with = "lenient")]
    hits: Option<Vec<Value>>,
}

/// The product a hit names.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Hit {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{KnowledgeDomain, classify_source_domain};

    #[test]
    fn four_knowledge_domains_stay_separated_from_authoritative_ledgers() {
        use super::wrap_domain_result;
        use serde_json::json;
        assert_eq!(KnowledgeDomain::ALL.len(), 4);
        for d in KnowledgeDomain::ALL {
            assert_eq!(KnowledgeDomain::parse(d.as_str()), Some(d));
            assert!(!d.allows_authoritative_ledger_write());
        }
        assert_eq!(KnowledgeDomain::parse("ledger"), None);
        let wrapped = wrap_domain_result(
            KnowledgeDomain::SoftwareArchitecture,
            json!([{"sourceId": "s1:0"}]),
        );
        assert_eq!(wrapped["domain"], "software_architecture");
        assert_eq!(wrapped["authoritativeLedger"], false);
        assert_eq!(wrapped["storageOwner"], "intelligence_pg_qdrant");
        assert_eq!(wrapped["sources"][0]["sourceId"], "s1:0");
        assert_eq!(
            classify_source_domain("manifest"),
            KnowledgeDomain::SoftwareArchitecture
        );
        assert_eq!(
            classify_source_domain("offer_plan"),
            KnowledgeDomain::BusinessModel
        );
        assert_eq!(
            classify_source_domain("experiment"),
            KnowledgeDomain::Experience
        );
        assert_eq!(
            classify_source_domain("document"),
            KnowledgeDomain::Enterprise
        );
    }
}
