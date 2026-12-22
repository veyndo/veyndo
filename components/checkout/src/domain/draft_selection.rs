//! Stateless userland DraftSelection adapter mapping cart choices and quote totals to Ring-0 kernel contracts.
use crate::domain::buyer::economic_party;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::document::view;
use veyndo_shop::types::cart::StoredCart;

/// Single line selection derived from the userland draft cart without carrier or pricing monopoly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSelectionItem {
    pub id: String,
    pub quantity: i64,
}

/// Stateless userland draft handed to Ring-0 `request_quote` + `commit_agreement`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSelection {
    pub tenant: String,
    pub cart_id: String,
    pub order_id: String,
    pub model_id: String,
    /// The buyer as the server knows them, see [`economic_party`].
    pub buyer_ref: String,
    pub currency: String,
    pub total_minor: i64,
    pub items: Vec<DraftSelectionItem>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MoneyCodeView {
    code: String,
}

fn deserialize_minor_opt<'de, D>(deserializer: D) -> std::result::Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum MinorWire {
        Int(i64),
        Uint(u64),
        Text(String),
    }
    Ok(match Option::<MinorWire>::deserialize(deserializer)? {
        None => None,
        Some(MinorWire::Int(v)) => Some(v),
        Some(MinorWire::Uint(v)) => i64::try_from(v).ok(),
        Some(MinorWire::Text(s)) => s.trim().parse::<i64>().ok(),
    })
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderMoneyView {
    currency: MoneyCodeView,
    #[serde(deserialize_with = "deserialize_minor_opt")]
    minor: Option<i64>,
}

/// The company of an order, written from the purchasing unit the checkout admitted under its lock.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderCompanyView {
    company_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderProjectionInput {
    id: String,
    model_id: Option<String>,
    money: OrderMoneyView,
    b2b: Option<OrderCompanyView>,
}

impl DraftSelection {
    /// Derive a canonical Ring-0 DraftSelection from the userland cart and placed order snapshot.
    pub fn from_cart_and_order(
        tenant: &str,
        cart: &StoredCart,
        order: &Value,
        default_model_id: &str,
    ) -> Self {
        let parsed: OrderProjectionInput = view(order);
        let company = parsed.b2b.as_ref().map(|b2b| b2b.company_id.as_str());
        let buyer_ref = economic_party(cart, company).reference();
        let currency = if !parsed.money.currency.code.is_empty() {
            parsed.money.currency.code
        } else if !cart.data.currency.is_empty() {
            cart.data.currency.clone()
        } else {
            "EUR".into()
        };
        let total_minor = parsed.money.minor.unwrap_or(0).max(0);
        let model_id = parsed
            .model_id
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| default_model_id.to_string());
        let items = cart
            .data
            .items
            .iter()
            .map(|it| DraftSelectionItem {
                id: it.id.clone(),
                quantity: i64::from(it.quantity),
            })
            .collect();
        Self {
            tenant: tenant.to_string(),
            cart_id: cart.id.clone(),
            order_id: parsed.id,
            model_id,
            buyer_ref,
            currency,
            total_minor,
            items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DraftSelection;
    use serde_json::json;
    use veyndo_shop::types::cart::{Cart, StoredCart};

    #[test]
    fn from_cart_and_order_extracts_integer_money_minor() {
        let data: Cart =
            serde_json::from_value(json!({"items": [], "group": "default", "session": "sess-1"}))
                .unwrap();
        let cart = StoredCart {
            id: "c1".into(),
            tenant: "t".into(),
            token: "t1".into(),
            revision: 1,
            status: "open".into(),
            data,
        };
        let order = json!({
            "id": "ord-1",
            "money": { "minor": 3998, "currency": { "code": "EUR", "scale": 2 } }
        });
        let draft = DraftSelection::from_cart_and_order("t", &cart, &order, "dtc-retail@1.0.0");
        assert_eq!(draft.total_minor, 3998);
        assert_eq!(draft.currency, "EUR");
        assert_eq!(draft.order_id, "ord-1");
        assert_eq!(draft.buyer_ref, "cart:c1");
        let company = json!({
            "id": "ord-1",
            "b2b": { "companyId": "acme", "unitId": "it" },
            "partyContext": { "economicParty": { "id": "sess-1" } }
        });
        let draft = DraftSelection::from_cart_and_order("t", &cart, &company, "dtc-retail@1.0.0");
        assert_eq!(draft.buyer_ref, "company:acme");
    }
}
