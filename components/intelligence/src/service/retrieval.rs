//! Bounded retrieval before inference: product search with optional reranking, source search and the index status.
use super::indexing::query_embedding;
use super::models::{Models, embedding_model};
use crate::domain::knowledge_domain::{
    DomainContext, KnowledgeDomain, Retrieval, SemanticState, passages,
};
use crate::domain::knowledge_projection::origin_label;
use crate::knowledge;
use crate::store::context_products::localized_products;
use crate::store::documents as sources;
pub use crate::store::documents::SourceQuery;
use crate::store::knowledge_projection::{domain_status, projected_at, relations};
use crate::store::vectors as store;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_cognition::inference::budget::is_budgeted;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::store::lease::Lease;
use veyndo_core::{Result, State, bad};
use veyndo_pricing::domain::catalog::Product;
use veyndo_shop::service::read_cache::config;

/// Passages of one knowledge domain with the relations of their origins. The query is embedded by the
/// caller once per turn, so several domains can be searched without paying for it again.
pub async fn retrieve_domain(
    m: Models<'_>,
    t: &str,
    domain: KnowledgeDomain,
    query: &str,
    locale: &str,
    vector: &QueryVector,
) -> Result<DomainContext> {
    let found = search_vector(
        m,
        t,
        &SourceQuery {
            domain,
            product: None,
            query,
            public: false,
            locale,
        },
        vector,
    )
    .await?;
    let origins = passages(&found.sources)
        .filter_map(|p| p.origin)
        .map(|o| origin_label(&o.kind, &o.id))
        .collect::<Vec<_>>();
    let relations = if origins.is_empty() {
        vec![]
    } else {
        relations(m.core, t, &origins).await?
    };
    Ok(DomainContext::found(domain, found, relations))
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
        .ok()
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
/// The embedded form of a query: its vector, or why there is none.
pub enum QueryVector {
    Ready(Vec<f32>),
    Absent(SemanticState),
}
impl QueryVector {
    /// A search that deliberately uses words only.
    pub const LEXICAL: Self = Self::Absent(SemanticState::NotRequested);
    /// Embeds a query for several domains; the provider is only asked when a source is indexed.
    pub async fn embed(m: Models<'_>, t: &str, query: &str) -> Result<Self> {
        if !sources::any_indexed(m.core, t, &embedding_model()).await? {
            return Ok(Self::Absent(SemanticState::NotIndexed));
        }
        Ok(Self::embedded(m, t, query).await)
    }
    async fn embedded(m: Models<'_>, t: &str, query: &str) -> Self {
        match query_embedding(m, t, query).await {
            Ok(vector) => Self::Ready(vector),
            Err(reason) => Self::Absent(SemanticState::Unavailable(reason)),
        }
    }
}
/// Lexical and, when a vector is given and the scope is indexed, vector search over knowledge
/// sources. A PostgreSQL failure is an error; a vector failure is named in the result.
pub async fn search_vector(
    m: Models<'_>,
    t: &str,
    q: &SourceQuery<'_>,
    vector: &QueryVector,
) -> Result<Retrieval> {
    let (settings, _) = config(m.core, t).await?;
    let model = embedding_model();
    let search = sources::Search::of(q, &settings.main_locale, &model);
    let vector = match vector {
        QueryVector::Absent(state) => Err(*state),
        QueryVector::Ready(vector) if sources::indexed(m.core, t, &search).await? => Ok(vector),
        QueryVector::Ready(_) => Err(SemanticState::NotIndexed),
    };
    sources::search(m.core, t, &search, vector).await
}
/// A source search that embeds its own query, only when the searched scope is indexed.
pub async fn search_in(m: Models<'_>, t: &str, q: &SourceQuery<'_>) -> Result<Retrieval> {
    let (settings, _) = config(m.core, t).await?;
    let model = embedding_model();
    let search = sources::Search::of(q, &settings.main_locale, &model);
    let vector = if sources::indexed(m.core, t, &search).await? {
        QueryVector::embedded(m, t, q.query).await
    } else {
        QueryVector::Absent(SemanticState::NotIndexed)
    };
    let vector = match &vector {
        QueryVector::Ready(vector) => Ok(vector),
        QueryVector::Absent(state) => Err(*state),
    };
    sources::search(m.core, t, &search, vector).await
}
/// The shop's index progress, its error counts, the first indexed products and what each knowledge
/// domain really holds.
pub async fn knowledge_status(a: &State, t: &str) -> Result<Value> {
    let rows = store::indexed_products(&a.db, t).await?;
    let status = store::index_status(&a.db, t).await?;
    let errors = store::index_errors(&a.db, t).await?;
    let names = KnowledgeDomain::ALL.map(|d| d.as_str().to_owned());
    let domains = domain_status(a, t, &names, &embedding_model()).await?;
    let domains = domains.iter().map(|d|json!({"domain":d.domain,"documents":d.documents,"chunks":d.chunks,"indexedChunks":d.indexed,"pendingChunks":d.pending,"updatedAt":d.updated_at})).collect::<Vec<_>>();
    let projected_at = projected_at(a, t).await?;
    Ok(
        json!({"indexedProducts":status.as_ref().map(|r|r.indexed_products).unwrap_or(0),"pending":status.as_ref().map(|r|r.pending_jobs).unwrap_or(0),"errors":errors,"documentsLimit":200,"domains":names,"domainStatus":domains,"projectedAt":projected_at,"authoritativeLedger":false,"documents":rows.iter().map(|r|json!({"productId":r.product_id,"model":r.embedding_model,"contentHash":r.content_hash,"vectorDigest":r.vector_digest})).collect::<Vec<_>>()}),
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
