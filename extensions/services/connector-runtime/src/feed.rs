//! The neutral product feed item as Core sends it to shopping-surface apps, the finding and diagnostics shapes they answer with, and the cell escaping their file formats share.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// An amount in one currency, as a decimal text.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Money {
    pub amount: String,
    pub currency: String,
}

impl Money {
    /// `79.90 EUR`: the text form Google files, Meta and OpenAI use.
    pub fn text(&self) -> String {
        format!("{} {}", self.amount, self.currency)
    }
    /// The amount in millionths as a decimal text (Google's `amountMicros`); `None` if not a plain decimal.
    pub fn micros(&self) -> Option<String> {
        let (whole, fraction) = self.amount.split_once('.').unwrap_or((&self.amount, ""));
        if whole.is_empty()
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || !fraction.bytes().all(|b| b.is_ascii_digit())
            || fraction.len() > 6
        {
            return None;
        }
        let digits = format!("{whole}{fraction:0<6}");
        let trimmed = digits.trim_start_matches('0');
        Some(if trimmed.is_empty() {
            "0".into()
        } else {
            trimmed.into()
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shipping {
    pub country: String,
    pub service: String,
    pub price: Money,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seller {
    pub name: String,
    #[serde(default)]
    pub privacy_policy: Option<String>,
    #[serde(default)]
    pub terms_of_service: Option<String>,
    #[serde(default)]
    pub return_policy: Option<String>,
    #[serde(default)]
    pub accepts_returns: Option<bool>,
    #[serde(default)]
    pub return_days: Option<u32>,
}

/// One offer in Veyndo's neutral feed model (see `docs/product-feeds.md`).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    #[serde(default)]
    pub group_id: Option<String>,
    pub product_id: String,
    pub title: String,
    pub description: String,
    pub link: String,
    #[serde(default)]
    pub image_link: Option<String>,
    #[serde(default)]
    pub additional_image_links: Vec<String>,
    pub availability: String,
    pub condition: String,
    pub price: Money,
    #[serde(default)]
    pub sale_price: Option<Money>,
    #[serde(default)]
    pub tax_exclusive: bool,
    #[serde(default)]
    pub gtin: Option<String>,
    #[serde(default)]
    pub mpn: Option<String>,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub identifier_exists: bool,
    #[serde(default)]
    pub google_product_category: Option<String>,
    #[serde(default)]
    pub product_type: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub age_group: Option<String>,
    #[serde(default)]
    pub variant_options: BTreeMap<String, String>,
    pub country: String,
    pub language: String,
    #[serde(default)]
    pub shipping: Vec<Shipping>,
    pub seller: Seller,
    pub enable_search: bool,
    pub enable_checkout: bool,
}

/// A finding on one item, in Core's shape (`error` keeps the row out of the file).
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub code: String,
    pub field: String,
    pub severity: String,
}

pub fn issue(code: &str, field: &str, severity: &str) -> Issue {
    Issue {
        code: code.into(),
        field: field.into(),
        severity: severity.into(),
    }
}

/// Reads the bounded `items` of a map or push request.
pub fn items(input: &Value, max: usize) -> crate::Result<Vec<Item>> {
    let rows = input
        .get("items")
        .and_then(Value::as_array)
        .ok_or(crate::Error::Invalid("Feed items required"))?;
    crate::checked(rows.len() <= max, "Too many feed items in one request")?;
    rows.iter()
        .map(|r| {
            serde_json::from_value::<Item>(r.clone())
                .map_err(|_| crate::Error::Invalid("Invalid neutral feed item"))
        })
        .collect()
}

/// The item IDs a push request deletes.
pub fn deletes(input: &Value, max: usize) -> crate::Result<Vec<String>> {
    let ids = input
        .get("deletes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    crate::checked(ids.len() <= max, "Too many feed deletions in one request")?;
    ids.iter()
        .map(|v| {
            v.as_str()
                .filter(|s| !s.is_empty() && s.len() <= 200)
                .map(str::to_owned)
                .ok_or(crate::Error::Invalid("Invalid feed item ID"))
        })
        .collect()
}

/// A mapping answer: content type, header/footer and one row per item.
pub fn mapped(content_type: &str, header: &str, footer: &str, rows: Vec<Value>) -> Value {
    json!({"contentType": content_type, "header": header, "footer": footer, "rows": rows})
}

/// One mapped row: the file line or the findings that keep it out.
pub fn row(id: &str, line: Option<String>, errors: &[Issue]) -> Value {
    json!({"id": id, "line": line, "errors": errors})
}

/// A tab-separated cell: tabs and line breaks become spaces.
pub fn tsv_cell(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// A CSV cell (RFC 4180): quoted when it holds a comma, quote or line break; formula prefixes are neutralized.
pub fn csv_cell(value: &str) -> String {
    let flat: String = value
        .chars()
        .map(|c| if matches!(c, '\n' | '\r') { ' ' } else { c })
        .collect();
    let safe = if flat.starts_with(['=', '+', '-', '@']) {
        format!("'{flat}")
    } else {
        flat
    };
    if safe.contains([',', '"']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// A normalized surface diagnostic.
pub fn diagnostic(id: &str, code: &str, severity: &str, attribute: &str, message: &str) -> Value {
    json!({
        "id": id, "code": code.chars().take(100).collect::<String>(), "severity": severity,
        "attribute": attribute.chars().take(100).collect::<String>(),
        "message": message.chars().take(500).collect::<String>(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Money, csv_cell, tsv_cell};

    #[test]
    fn amounts_and_cells() {
        let m = |a: &str| Money {
            amount: a.into(),
            currency: "EUR".into(),
        };
        assert_eq!(m("79.90").micros().as_deref(), Some("79900000"));
        assert_eq!(m("5").micros().as_deref(), Some("5000000"));
        assert_eq!(m("0.05").micros().as_deref(), Some("50000"));
        assert_eq!(m("1e3").micros(), None);
        assert_eq!(m("79.90").text(), "79.90 EUR");
        assert_eq!(tsv_cell("a\tb\nc"), "a b c");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_cell("=SUM(A1)"), "'=SUM(A1)");
    }
}
