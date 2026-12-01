//! The filters and cursor of a storefront catalogue read, and one page of products.
use serde::Deserialize;
use std::collections::BTreeMap;
use veyndo_core::{Result, bad};
use veyndo_pricing::catalog::Product;

/// What a visitor asks for; the sales channel and the B2B unit are set by the server, never by the request.
#[derive(Default, Deserialize)]
pub struct CatalogCriteria {
    pub limit: Option<u32>,
    pub after: Option<String>,
    pub category: Option<String>,
    #[serde(rename = "categoryId")]
    pub category_id: Option<String>,
    #[serde(alias = "query")]
    pub search: Option<String>,
    #[serde(rename = "ids")]
    pub product_ids: Option<Vec<String>>,
    /// `id` (default), `relevance`, `price-asc`, `price-desc`, `newest`, `bestseller`, `name-asc`.
    pub sort: Option<String>,
    /// Facet filters: values of one group match any, groups match all.
    #[serde(default)]
    pub filters: FacetFilters,
    /// Inclusive price bounds in the selected currency, as decimal text or a JSON number.
    #[serde(rename = "minPrice", default, deserialize_with = "price_bound")]
    pub min_price: Option<String>,
    #[serde(rename = "maxPrice", default, deserialize_with = "price_bound")]
    pub max_price: Option<String>,
    /// Only products that can be bought now (`true`) or only sold-out ones (`false`).
    pub available: Option<bool>,
    /// Whether the response counts facets and the exact total of the matching products.
    #[serde(default)]
    pub facets: bool,
    #[serde(skip)]
    pub channel_id: String,
    #[serde(skip)]
    pub b2b_unit: Option<String>,
    /// The currency the price bounds, price sort and price facet use; set by the server.
    #[serde(skip)]
    pub currency: String,
    /// The currency configuration of the request's sales channel; set by the server.
    #[serde(skip)]
    pub currencies: Option<veyndo_pricing::types::currency::Config>,
}

/// Selected facet values: group → values, for properties and variant options.
#[derive(Default, Deserialize)]
pub struct FacetFilters {
    #[serde(default)]
    pub properties: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub options: BTreeMap<String, Vec<String>>,
}

impl FacetFilters {
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty() && self.options.is_empty()
    }
}

fn price_bound<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<String>, D::Error> {
    Ok(match Option::<serde_json::Value>::deserialize(d)? {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) => Some(s),
        Some(serde_json::Value::Number(n)) => Some(n.to_string()),
        Some(_) => return Err(serde::de::Error::custom("price bound must be a decimal")),
    })
}

impl CatalogCriteria {
    /// Whether the request uses what only the listing projection answers: a sort, facet or
    /// price filters, availability or facet counts.
    pub fn needs_projection(&self) -> bool {
        self.sort
            .as_deref()
            .is_some_and(|s| !s.is_empty() && s != "id")
            || !self.filters.is_empty()
            || self.min_price.is_some()
            || self.max_price.is_some()
            || self.available.is_some()
            || self.facets
    }
}

impl CatalogCriteria {
    pub fn page_size(&self) -> Result<usize> {
        if self.product_ids.as_ref().is_some_and(|ids| {
            ids.len() > 500 || ids.iter().any(|id| id.is_empty() || id.len() > 200)
        }) {
            return Err(bad(
                "Catalog ids must contain at most 500 nonempty product IDs",
            ));
        }
        let limit = self.limit.unwrap_or(50);
        if !(1..=100).contains(&limit) {
            return Err(bad("limit must be between 1 and 100"));
        }
        if self.after.as_ref().is_some_and(|s| s.len() > 200)
            || self.category.as_ref().is_some_and(|s| s.len() > 100)
            || self.category_id.as_ref().is_some_and(|s| s.len() > 100)
            || self.search.as_ref().is_some_and(|s| s.len() > 200)
        {
            return Err(bad("Catalog filter is too long"));
        }
        Ok(limit as usize)
    }
}

/// One page in the requested order; `next_cursor` is set when more products follow.
pub struct CatalogPage {
    pub products: Vec<Product>,
    pub next_cursor: Option<String>,
    pub limit: usize,
    /// What only a projected read knows: facets, the exact total and how a search matched.
    pub listing: Option<crate::types::listing::ListingExtras>,
}

#[cfg(test)]
mod tests {
    use super::CatalogCriteria;
    use serde_json::json;
    #[test]
    fn rejects_unbounded_and_invalid_pages() {
        assert_eq!(CatalogCriteria::default().page_size().unwrap(), 50);
        for limit in [0, 101, u32::MAX] {
            assert!(
                CatalogCriteria {
                    limit: Some(limit),
                    ..Default::default()
                }
                .page_size()
                .is_err()
            );
        }
        assert!(
            CatalogCriteria {
                after: Some("x".repeat(201)),
                ..Default::default()
            }
            .page_size()
            .is_err()
        );
        assert!(
            serde_json::from_value::<CatalogCriteria>(json!({"ids":["mug"]}))
                .unwrap()
                .product_ids
                .is_some()
        );
        for ids in [vec![String::new()], vec!["mug".into(); 501]] {
            assert!(
                CatalogCriteria {
                    product_ids: Some(ids),
                    ..Default::default()
                }
                .page_size()
                .is_err()
            );
        }
    }
}
