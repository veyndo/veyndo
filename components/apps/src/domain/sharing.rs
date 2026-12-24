//! A capability one shop offers to the other shops of this installation: which document it is, the card the owner
//! writes for it, what still holds it back, and the digests a decision is bound to. It reads and stores nothing.
use crate::domain::package_contract::apart;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_app_model::manifest::value_digest;
use veyndo_app_model::origin;
use veyndo_core::document_release::{Decision, Finding, Kind, Leaving, Own, Release, release};
use veyndo_core::localized::valid_locale_key;
use veyndo_core::{Error, Result, conflict};

/// Where the findings of the card stand, next to those of the document itself.
const CARD: &str = "/card";
/// Texts of one offer the search reads.
const SENTENCES: usize = 400;

/// The version of a document in its own shop. The document itself is read from where it lives, every time.
#[derive(Clone, Debug)]
pub struct Source {
    pub kind: Kind,
    /// The build of an app, the flow or the model, by its id in its own shop.
    pub id: String,
    pub version: String,
    /// What the document is called where it is taken over: the app or the model. A flow has no name of its own.
    pub name: Option<String>,
    pub digest: String,
    pub document: Value,
}

/// What the owner writes for the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Card {
    pub title: BTreeMap<String, String>,
    #[serde(default)]
    pub description: BTreeMap<String, String>,
    /// The name the owner chose to be seen under; nothing else says which shop offers it.
    pub publisher: String,
    pub license: String,
}
impl Card {
    /// The first place that is missing or wrong.
    fn check(&self, main: &str) -> Result<()> {
        let texts = |texts: &BTreeMap<String, String>, limit: usize| {
            texts.iter().all(|(locale, text)| {
                valid_locale_key(locale) && !text.trim().is_empty() && text.chars().count() <= limit
            })
        };
        let language = main.split('-').next().unwrap_or(main);
        let named = self
            .title
            .keys()
            .any(|locale| locale.split('-').next() == Some(language));
        let publisher = self.publisher.trim();
        for (valid, field, message) in [
            (
                named && texts(&self.title, 80),
                "title",
                "Name the capability in the main language of the shop, with at most 80 characters",
            ),
            (
                texts(&self.description, 600),
                "description",
                "A description has at most 600 characters",
            ),
            (
                (2..=60).contains(&publisher.chars().count())
                    && !publisher.chars().any(char::is_control),
                "publisher",
                "Choose the name other shops see, with 2 to 60 characters",
            ),
            (
                licensed(&self.license),
                "license",
                "State the licence as an SPDX expression, for example MIT or LicenseRef-Example",
            ),
        ] {
            if !valid {
                return Err(Error::validation(
                    &format!("{CARD}/{field}"),
                    message.into(),
                ));
            }
        }
        Ok(())
    }
}

/// Whether an app package could state this licence about itself; the contract of the packages owns the form.
fn licensed(license: &str) -> bool {
    let package = json!({"id": "card", "version": "1.0.0", "coreApi": "1", "runtime": "declarative", "name": {}, "permissions": [], "license": license});
    serde_json::from_value(package).is_ok_and(|package| origin::validate(&package).is_ok())
}

/// A document next to its card, everything that leaves with them and everything that holds them back.
pub struct Prepared {
    pub source: Source,
    pub card: Card,
    pub decisions: Vec<Decision>,
    pub document: Release,
    shown: Release,
    /// The digest of the released document. An app leaves unchanged, so its digest names its build; see [`app_digest`].
    pub digest: String,
}

/// The digest of an app as others get it: that of its build, and with a contract one over both. The reviews of the shop
/// that built it are bound to the build alone.
pub fn app_digest(build: &str, contract: Option<&Value>) -> String {
    match contract {
        Some(contract) => value_digest(&json!({"build": build, "contract": contract})),
        None => build.to_owned(),
    }
}

/// Projects a document and its card onto the written lists.
pub fn prepare(
    source: Source,
    card: Card,
    decisions: Vec<Decision>,
    main: &str,
    own: &Own,
) -> Result<Prepared> {
    card.check(main)?;
    if let Some(stated) = source.document.get("license").and_then(Value::as_str)
        && stated != card.license
    {
        return Err(Error::validation(
            &format!("{CARD}/license"),
            format!("The definition states the licence {stated}; offer it under the same one"),
        ));
    }
    let of_card: Vec<_> = decisions
        .iter()
        .filter_map(|decision| {
            Some(Decision {
                pointer: decision.pointer.strip_prefix(CARD)?.to_owned(),
                ..decision.clone()
            })
        })
        .collect();
    let shown = release(Kind::Card, &json!(card), &of_card, own);
    let document = release(source.kind, &source.document, &decisions, own);
    let digest = match source.kind {
        Kind::App => app_digest(&source.digest, apart(source.document.clone()).1.as_ref()),
        _ => value_digest(&document.document),
    };
    Ok(Prepared {
        source,
        card,
        decisions,
        document,
        shown,
        digest,
    })
}

/// What the owner sees before the decision.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview<'a> {
    pub kind: Kind,
    pub source: &'a str,
    pub version: &'a str,
    pub digest: &'a str,
    /// The digest of everything the decision covers; the publication has to name it.
    pub offer_digest: String,
    pub leaving: Vec<Leaving>,
    pub stays: &'a [String],
    pub findings: Vec<Finding>,
    pub inputs: &'a BTreeMap<String, String>,
    /// The languages all texts have. Shops with another main language cannot take the document over; without this
    /// member it holds no translated text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    /// How many findings are without a decision that lets the field leave.
    pub open: usize,
}

impl Prepared {
    fn findings(&self) -> impl Iterator<Item = Finding> {
        let of_card = self.shown.findings.iter().map(|finding| Finding {
            pointer: format!("{CARD}{}", finding.pointer),
            ..finding.clone()
        });
        of_card.chain(self.document.findings.iter().cloned())
    }
    /// Changes with the document, the card, the licence, every decision and every rule that found something.
    pub fn offer_digest(&self) -> String {
        value_digest(&json!({
            "kind": self.source.kind,
            "source": [self.source.id, self.source.version, self.source.digest],
            "digest": self.digest,
            "card": self.card,
            "findings": self.findings().collect::<Vec<_>>(),
            "stays": self.document.stays,
        }))
    }
    pub fn preview(&self) -> Preview<'_> {
        let of_card = self.shown.leaving.iter().map(|field| Leaving {
            pointer: format!("{CARD}{}", field.pointer),
            ..field.clone()
        });
        let findings: Vec<_> = self.findings().collect();
        Preview {
            kind: self.source.kind,
            source: &self.source.id,
            version: &self.source.version,
            digest: &self.digest,
            offer_digest: self.offer_digest(),
            leaving: of_card
                .chain(self.document.leaving.iter().cloned())
                .collect(),
            stays: &self.document.stays,
            open: findings.iter().filter(|f| f.choice.is_none()).count(),
            findings,
            inputs: &self.document.inputs,
            languages: self.document.languages(),
        }
    }
    /// Refuses a publication while a place is without a decision, and names every one of them.
    pub fn admit(&self) -> Result<()> {
        if self.document.languages().is_some_and(|l| l.is_empty()) {
            return Err(conflict(
                "The texts have no language in common, so no other shop could show all of them; complete one language first",
            ));
        }
        let open: Vec<_> = self
            .findings()
            .filter(|finding| finding.choice.is_none())
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        let reason = |finding: &Finding| {
            json!(finding.reason)
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let named: Vec<_> = open
            .iter()
            .map(|finding| format!("{} ({})", finding.pointer, reason(finding)))
            .collect();
        Err(Error::conflict_because(
            format!(
                "Nothing leaves the shop while a field is undecided: {}",
                named.join(", ")
            ),
            &open,
        ))
    }
    /// The released words another shop can search for.
    pub fn sentences(&self) -> Vec<String> {
        let mut found: Vec<_> = self.card.title.values().cloned().collect();
        found.extend(self.card.description.values().cloned());
        found.extend(self.document.sentences());
        let mut seen = std::collections::BTreeSet::new();
        found.retain(|text| seen.insert(text.clone()));
        found.truncate(SENTENCES);
        found
    }
    /// The name the document has where it is taken over.
    pub fn name(&self) -> String {
        self.source
            .name
            .clone()
            .unwrap_or_else(|| format!("shared_{}", &self.digest[..12]))
    }
}

#[cfg(test)]
mod tests {
    //! The licence, the card and the digest a decision is bound to.
    use super::{Card, Kind, Own, Source, prepare};
    use serde_json::{Value, json};
    use veyndo_core::document_release::{Choice, Decision, Reason};

    fn source(document: Value) -> Source {
        Source {
            kind: Kind::App,
            id: "build-1".into(),
            version: "1.0.0".into(),
            name: Some("length_check".into()),
            digest: "a".repeat(64),
            document,
        }
    }
    fn card(description: &str) -> Card {
        serde_json::from_value(
            json!({"title":{"de":"Längenprüfung"},"description":{"de":description},
            "publisher":"Werkstatt","license":"MIT"}),
        )
        .unwrap()
    }
    fn app() -> Value {
        json!({"id":"length_check","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"de":"Längenprüfung"},
            "license":"MIT","permissions":[],"entities":[],"actions":[],"slots":[],"events":[]})
    }

    #[test]
    fn a_card_needs_a_title_in_the_main_language_a_publisher_and_the_licence_of_the_definition() {
        let refused = |change: fn(&mut Card)| {
            let mut card = card("Prüft die Länge");
            change(&mut card);
            let refused = prepare(source(app()), card, vec![], "de-DE", &Own::default());
            refused.err().unwrap().problem()["pointer"].clone()
        };
        assert_eq!(refused(|c| c.title.clear()), "/card/title");
        assert_eq!(refused(|c| c.publisher = " ".into()), "/card/publisher");
        assert_eq!(refused(|c| c.license = "a b".into()), "/card/license");
        assert_eq!(refused(|c| c.license = "ISC".into()), "/card/license");
    }

    #[test]
    fn a_decision_covers_the_exact_offer_and_the_card_is_checked_like_the_document() {
        let own = Own::default();
        let clean = prepare(source(app()), card("Prüft"), vec![], "de-DE", &own).unwrap();
        clean.admit().unwrap();
        assert_eq!(clean.digest, "a".repeat(64));
        assert_eq!(clean.name(), "length_check");
        assert_eq!(clean.sentences(), ["Längenprüfung", "Prüft"]);
        let described = "Fragen an anna@werkstatt.test";
        let open = prepare(source(app()), card(described), vec![], "de-DE", &own).unwrap();
        assert_ne!(open.offer_digest(), clean.offer_digest());
        let refused = open.admit().unwrap_err();
        assert_eq!(refused.0.as_u16(), 409);
        assert!(
            refused.1.contains("/card/description/de (mailAddress)"),
            "{}",
            refused.1
        );
        assert_eq!(
            refused.problem()["reasons"][0]["pointer"],
            "/card/description/de"
        );
        let decision = Decision {
            pointer: "/card/description/de".into(),
            reason: Reason::MailAddress,
            choice: Choice::Release,
        };
        let decided = prepare(
            source(app()),
            card(described),
            vec![decision],
            "de-DE",
            &own,
        )
        .unwrap();
        decided.admit().unwrap();
        assert_ne!(decided.offer_digest(), open.offer_digest());
    }
}
