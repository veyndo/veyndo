//! Typed GraphQL views of owner JSON documents: fields read their keys, the unchanged document stays available.
use async_graphql::Json;
use serde::de::DeserializeOwned;
use serde_json::Value;
use veyndo_core::document::view;

/// A typed view that also keeps the complete owner document it was read from.
pub(crate) trait OwnerDocument: Default {
    fn from_value(raw: Value) -> Self;
    fn raw(&self) -> &Value;
}

/// Reads a typed view; a key with an unexpected type is absent from the view but kept in `document`.
pub(crate) fn read<T: OwnerDocument>(raw: Value) -> T {
    T::from_value(raw)
}

/// The complete owner document, for keys the typed view does not name.
pub(crate) fn whole<T: OwnerDocument>(item: &T) -> Json<Value> {
    Json(item.raw().clone())
}

/// The first present key of a document as `T`; an absent key or another type reads as the default.
pub(crate) fn field<T: DeserializeOwned + Default>(raw: &Value, keys: &[&str]) -> T {
    keys.iter()
        .find_map(|key| raw.get(*key))
        .map(view)
        .unwrap_or_default()
}

/// Declares a typed view: each field names the owner key it reads (the first present of several spellings);
/// nested views keep their own documents, and `raw` holds this one unchanged.
macro_rules! document {
    ($(#[$meta:meta])* $name:ident {
        $($(#[$field_meta:meta])* $field:ident : $ty:ty = $($key:literal)|+),* $(,)?
    }) => {
        $(#[$meta])*
        #[derive(async_graphql::SimpleObject, Default, Clone)]
        #[graphql(complex)]
        pub(crate) struct $name {
            $(
                $(#[$field_meta])*
                pub(crate) $field: $ty,
            )*
            #[graphql(skip)]
            pub(crate) raw: serde_json::Value,
        }
        impl $crate::graphql::document::OwnerDocument for $name {
            fn from_value(raw: serde_json::Value) -> Self {
                Self {
                    $($field: $crate::graphql::document::field(&raw, &[$($key),+]),)*
                    raw,
                }
            }
            fn raw(&self) -> &serde_json::Value {
                &self.raw
            }
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Ok($crate::graphql::document::OwnerDocument::from_value(
                    <serde_json::Value as serde::Deserialize>::deserialize(d)?,
                ))
            }
        }
    };
}
pub(crate) use document;

/// Declares the `document` field of views that need no other computed field.
macro_rules! plain {
    ($($name:ident),*) => {$(
        #[async_graphql::ComplexObject]
        impl $name {
            /// The complete document as the owner returned it.
            async fn document(&self) -> async_graphql::Json<serde_json::Value> {
                $crate::graphql::document::whole(self)
            }
        }
    )*};
}
pub(crate) use plain;

document! {
    /// The currency a response is priced in and how it was converted.
    PriceCurrency {
        code: Option<String> = "code",
        base_currency: Option<String> = "baseCurrency",
        pricing_currency: Option<String> = "pricingCurrency",
        factor: Option<String> = "factor",
        pricing_factor: Option<String> = "pricingFactor",
        scale: Option<i64> = "scale",
        strategy: Option<String> = "strategy",
        rate_source: Option<String> = "rateSource",
        rate_date: Option<String> = "rateDate",
    }
}
document! {
    /// One product image or file reference.
    Media {
        id: Option<String> = "id",
        url: Option<String> = "url",
        view: Option<String> = "view",
    }
}
document! {
    /// A cursor page position.
    Pagination {
        has_more: Option<bool> = "hasMore",
        limit: Option<i64> = "limit",
        next_cursor: Option<String> = "nextCursor",
    }
}
document! {
    /// One counted facet value (`veyndo_catalog::domain::listing::FacetValue`).
    FacetValue {
        value: Option<String> = "value",
        label: Option<String> = "label",
        count: Option<i64> = "count",
    }
}
document! {
    /// Counted values of one property or variant-option group (`listing::FacetGroup`).
    FacetGroup {
        name: Option<String> = "name",
        values: Vec<FacetValue> = "values",
    }
}
document! {
    /// One price bucket and its count (`listing::PriceBucket`).
    PriceBucket {
        from: Option<String> = "from",
        to: Option<String> = "to",
        count: Option<i64> = "count",
    }
}
document! {
    /// The price range of the matching products in the selected currency (`listing::PriceFacet`).
    PriceFacet {
        currency: Option<String> = "currency",
        min: Option<String> = "min",
        max: Option<String> = "max",
        buckets: Vec<PriceBucket> = "buckets",
    }
}
document! {
    /// Facet counts of a listing-projection search (`listing::Facets`).
    Facets {
        complete: Option<bool> = "complete",
        properties: Vec<FacetGroup> = "properties",
        options: Vec<FacetGroup> = "options",
        price: Option<PriceFacet> = "price",
        available: Option<i64> = "available",
    }
}
document! {
    /// A shipping or payment method offered to the buyer, with its localized name.
    Method {
        id: Option<String> = "id",
        name: Option<String> = "name",
        description: Option<String> = "description",
        active: Option<bool> = "active",
        mode: Option<String> = "mode",
        price: Option<f64> = "price",
        min_days: Option<i64> = "minDays",
        max_days: Option<i64> = "maxDays",
        free_above: Option<Json<Value>> = "freeAbove",
        countries: Vec<String> = "countries",
    }
}
plain!(
    PriceCurrency,
    Media,
    Pagination,
    FacetValue,
    FacetGroup,
    PriceBucket,
    PriceFacet,
    Facets,
    Method
);
