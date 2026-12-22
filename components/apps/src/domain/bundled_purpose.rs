//! What each bundled package is for, in the interface languages. Its manifest keeps its digest; a need is searched here.
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// A sentence by language.
pub type Purpose = BTreeMap<String, String>;

static PURPOSES: LazyLock<BTreeMap<String, Purpose>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("bundled-purposes.json")).expect("Bundled purposes")
});

/// What the bundled package with this ID is for.
pub fn purpose(id: &str) -> Option<&'static Purpose> {
    PURPOSES.get(id)
}

#[cfg(test)]
mod tests {
    use super::PURPOSES;
    use crate::domain::approval::bundled_ids;
    use std::collections::BTreeSet;

    #[test]
    fn every_bundled_package_says_what_it_is_for_in_every_interface_language() {
        let described: BTreeSet<_> = PURPOSES.keys().map(String::as_str).collect();
        assert_eq!(described, bundled_ids().collect());
        for (id, purpose) in PURPOSES.iter() {
            let languages: Vec<_> = purpose.keys().map(String::as_str).collect();
            assert_eq!(languages, ["de", "en", "es", "fr"], "{id}");
            assert!(purpose.values().all(|text| !text.trim().is_empty()), "{id}");
        }
    }
}
