//! The merchant's search in one knowledge domain: passages, the relations of the records behind them
//! and whether the search was complete. Reading a domain needs the right its origins need as well.
use super::models::Models;
use super::retrieval::{QueryVector, retrieve_domain};
use crate::domain::knowledge_domain::KnowledgeDomain;
use crate::domain::knowledge_projection::names_app;
use crate::store::knowledge_projection::{experiment_results, recent_attempts};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, bad};
use veyndo_identity::{allowed, merchant, permit};
use veyndo_shop::service::language::language_context;

/// The request of a domain search.
#[derive(Deserialize, Default)]
#[serde(default)]
struct DomainQuery {
    #[serde(deserialize_with = "lenient")]
    domain: Option<String>,
    #[serde(deserialize_with = "lenient")]
    query: Option<String>,
}

/// The passages of one domain for a question, in the envelope planning uses too.
pub async fn search(m: Models<'_>, h: &RequestContext, v: &Value) -> Result<Value> {
    let input: DomainQuery = view(v);
    let t = merchant(h)?;
    permit(h, "knowledge.read")?;
    let domain = input
        .domain
        .as_deref()
        .and_then(KnowledgeDomain::parse)
        .ok_or(bad(
            "Choose enterprise, business_model, software_architecture or experience",
        ))?;
    if let Some(permission) = domain.origin_permission() {
        permit(h, permission)?;
    }
    let query = input
        .query
        .as_deref()
        .filter(|s| !s.trim().is_empty() && s.len() <= 2000)
        .ok_or(bad("Query must be 1..2000 bytes"))?;
    let locale = language_context(m.core, h).await?.0;
    let vector = QueryVector::embed(m, &t, query).await?;
    let mut found = retrieve_domain(m, &t, domain, query, &locale, &vector).await?;
    if domain == KnowledgeDomain::Experience {
        found.experiment_results = json!(experiment_results(m.core, &t, None).await?);
        let shown = |id: &str| !names_app(id) || allowed(h, "apps.read");
        found.recent_attempts = json!(recent_attempts(m.core, &t, shown).await?);
    }
    Ok(json!(found))
}
