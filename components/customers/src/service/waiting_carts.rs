//! The carts a browser keeps beside the open one. They follow the buyer: a sign-in and a sign-out name them, and both do with them what they do with the open cart.
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad};

/// How many carts wait beside the open one at most.
const LIMIT: usize = 5;

/// The context tokens of the waiting carts in a sign-in or sign-out.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct WaitingCarts {
    #[serde(deserialize_with = "lenient")]
    waiting_carts: Option<Vec<String>>,
}

/// The waiting carts a request names, each once, without the open cart.
pub fn named(v: &Value, open: Option<&str>) -> Result<Vec<String>> {
    let mut tokens: Vec<String> = Vec::new();
    for token in view::<WaitingCarts>(v).waiting_carts.unwrap_or_default() {
        if Some(token.as_str()) != open && !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    if tokens.len() > LIMIT {
        return Err(bad(format!(
            "At most {LIMIT} carts wait beside the open one"
        )));
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_waiting_cart_is_named_once_and_never_the_open_one() {
        let named = |v: Value| named(&v, Some("open"));
        assert_eq!(
            named(json!({"waitingCarts": ["b", "open", "a", "b"]})).unwrap(),
            ["b", "a"]
        );
        assert!(named(json!({})).unwrap().is_empty());
        assert!(named(json!({"waitingCarts": ["1", "2", "3", "4", "5"]})).is_ok());
        assert!(named(json!({"waitingCarts": ["1", "2", "3", "4", "5", "6"]})).is_err());
    }
}
