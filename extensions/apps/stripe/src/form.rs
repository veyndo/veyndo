//! Stripe's bracketed form encoding built from ordered key/value pairs; every request parameter passes through here.

/// Ordered form parameters of one Stripe request.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Form(pub Vec<(String, String)>);

impl Form {
    pub fn new() -> Self {
        Self::default()
    }
    /// Adds `key=value`; keys use Stripe's bracket notation such as `metadata[veyndo_tenant]`.
    pub fn set(&mut self, key: impl Into<String>, value: impl ToString) -> &mut Self {
        self.0.push((key.into(), value.to_string()));
        self
    }
    /// Adds the value only when present.
    pub fn maybe(&mut self, key: &str, value: Option<impl ToString>) -> &mut Self {
        if let Some(v) = value {
            self.set(key, v);
        }
        self
    }
    /// Appends `key[]=value` entries in order.
    pub fn list(&mut self, key: &str, values: &[&str]) -> &mut Self {
        for v in values {
            self.set(format!("{key}[]"), v);
        }
        self
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    /// The `application/x-www-form-urlencoded` body.
    pub fn encode(&self) -> String {
        let mut s = reqwest::Url::parse("https://form.invalid/").unwrap();
        s.query_pairs_mut().extend_pairs(self.0.iter());
        s.query().unwrap_or("").to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::Form;

    #[test]
    fn brackets_lists_and_reserved_characters_are_encoded() {
        let mut f = Form::new();
        f.set("amount", 1999)
            .set("metadata[veyndo_tenant]", "shop & co")
            .list("expand", &["latest_charge"])
            .maybe("description", None::<&str>);
        assert_eq!(
            f.encode(),
            "amount=1999&metadata%5Bveyndo_tenant%5D=shop+%26+co&expand%5B%5D=latest_charge"
        );
        assert_eq!(f.get("amount"), Some("1999"));
    }
}
