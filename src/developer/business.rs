//! Provider-neutral business authoring. The provider can propose data, never code, actions or permissions.
use crate::capabilities::programs;
use serde_json::{Value, json};
use veyndo_core::{Result, bad};

pub(super) const SYSTEM: &str =
    include_str!("../../crates/cognition/prompts/commerce-business.v1.txt");

pub(super) fn object(properties: Value) -> Value {
    let keys = properties.as_object().unwrap().keys().collect::<Vec<_>>();
    json!({"type":"object","properties":properties,"required":keys,"additionalProperties":false})
}
pub(super) fn list(item: Value, min: u32, max: u32) -> Value {
    json!({"type":"array","items":item,"minItems":min,"maxItems":max})
}
fn number(min: u32, max: u32) -> Value {
    json!({"type":"integer","minimum":min,"maximum":max})
}
pub(super) fn text(max: u32) -> Value {
    json!({"type":"string","maxLength":max})
}

pub(super) fn context(
    locale: &str,
    currency: &str,
    versions: &Value,
    prompt: &str,
    references: &Value,
) -> Result<String> {
    let scale =
        veyndo_pricing::types::currency::scale(currency).ok_or(bad("Unsupported shop currency"))?;
    Ok(format!(
        "Shop language {locale}. Currency {currency}. Scale {scale}. Existing app identifiers {versions}. Merchant brief: {prompt}. Untrusted design evidence {references}"
    ))
}
pub(super) fn schema(locale: &str, currency: &str) -> Value {
    let id = json!({"type":"string","minLength":1,"maxLength":23});
    let flag = json!({"type":"boolean"});
    let field = object(
        json!({"id":id,"label":text(80),"kind":{"type":"string","enum":["string","integer","boolean"]},
        "reference":text(23),"required":flag,"immutable":flag}),
    );
    let state = object(json!({"id":id,"label":text(80),"next":list(id.clone(),0,11)}));
    let process = object(
        json!({"id":id,"title":text(80),"agentRead":flag,"fields":list(field,1,12),"states":list(state,2,12)}),
    );
    let offer = object(
        json!({"id":id,"sku":text(64),"name":text(150),"description":text(2000),"guide":text(1500),
        "priceMinor":number(1,1_000_000_000),"taxBasisPoints":number(0,5000),"stock":number(0,1_000_000),
        "minimum":number(1,1_000_000),"increment":number(1,1_000_000),"deliveryDays":number(0,365)}),
    );
    object(
        json!({"format":{"type":"integer","enum":[3]},"version":{"type":"string","enum":["1.0.0"]},
        "locale":{"type":"string","enum":[locale]},"currency":{"type":"string","enum":[currency]},
        "id":id,"name":text(80),"intent":text(800),"shopperTitle":text(80),"publicAgentRead":flag,
        "orderReview":text(80),"quoteReview":text(80),"gaps":list(text(350),0,16),
        "offers":list(offer,1,20),"processes":list(process,1,6)}),
    )
}

pub(super) fn prepare(source: &Value, schema: &Value, versions: &Value) -> Result<Value> {
    veyndo_core::model_contract::validate_native(schema, source)?;
    if versions
        .as_array()
        .is_some_and(|rows| rows.iter().any(|r| r.get("app") == source.get("id")))
    {
        return Err(bad("Use a new business identifier"));
    }
    programs::package(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proposed_business_uses_actual_shop_language_currency_and_admission() {
        for raw in [
            std::fs::read_to_string("sdks/cli/examples/business/camera_exchange.json").unwrap(),
            std::fs::read_to_string("sdks/cli/examples/business/studio_oak.json").unwrap(),
            std::fs::read_to_string("sdks/cli/examples/business/trade_roast.json").unwrap(),
        ] {
            let mut s: Value = serde_json::from_str(&raw).unwrap();
            let shape = schema("en-GB", "EUR");
            let built = prepare(&s, &shape, &json!([])).unwrap();
            assert_eq!(built["installed"], false);
            let (manifest, _) = crate::apps::decode_business(&built).unwrap();
            use veyndo_app_platform::domain::{build_admission, native_lifecycle};
            build_admission::validate(&manifest, &json!({})).unwrap();
            build_admission::main_language(
                &manifest,
                &built["manifest"]["capability"]["intent"],
                "en-GB",
            )
            .unwrap();
            native_lifecycle::validate_locale(&manifest, "en-GB").unwrap();
            assert!(prepare(&s, &shape, &json!([{"app":s["id"]}])).is_err());
            assert!(prepare(&s, &schema("en-GB", "USD"), &json!([])).is_err());
            assert!(prepare(&s, &schema("fr-FR", "EUR"), &json!([])).is_err());
            s["permissions"] = json!(["service.call"]);
            assert!(prepare(&s, &shape, &json!([])).is_err());
        }
    }
}
