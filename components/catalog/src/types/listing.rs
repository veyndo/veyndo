//! What a storefront listing read from the projection returns besides its products.
use crate::domain::listing::Facets;
use serde::Serialize;

/// Facets, the exact number of matching products (with facets) and the search mode.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListingExtras {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facets: Option<Facets>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
    /// `exact` (substring in the effective texts), `relevance` (also stemmed words) or `fuzzy`
    /// (no exact match; similar words); absent without a search.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_mode: Option<&'static str>,
    /// `projection` or `live`.
    pub source: &'static str,
}

/// One projected row selected for a page: the product ID and the cursor key of its sort.
pub struct ListingHit {
    pub id: String,
    pub key: Option<String>,
}

/// The state of a shop's projection.
pub struct ListingState {
    pub digest: String,
    pub status: String,
    pub chains: Vec<String>,
    /// The chains whose rows are complete; reads use them while a rebuild runs.
    pub served_chains: Vec<String>,
}
