//! The name and the short description of an offer in the content languages of the shop.
//!
//! They belong to the version of the offer, not to the model: a published model and its digest stay as they are, a new name
//! is a new version like a new price, and the texts go wherever the offer goes, into a sandbox, a release and another
//! installation. An order keeps the name its cart showed.
use super::sale::{of_version, offer_id};
use super::{canonical_sha256, internal, map_kernel_err};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use veyndo_checkout::domain::cart_quote::OfferTerms;
use veyndo_core::document::{lenient, lenient_list, merge};
use veyndo_core::localized::{Languages, Text, pick, validate_texts};
use veyndo_core::{Result, State, bad};
use veyndo_kernel::references::is_contact_data;
use veyndo_kernel::store::PgKernelStore;
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_pricing::domain::cart::Item;
use veyndo_pricing::domain::offer::{ChargeKind, OfferLineRef};

/// The parameter of an offer version that holds its texts.
pub(super) const TRANSLATIONS: &str = "translations";

/// Name and description by content language. A missing text inherits the one of the main language.
pub(super) type Texts = HashMap<String, Text>;

/// The parameters of an offer version.
type Parameters = BTreeMap<String, Value>;

/// The languages a reader gets a text in: their own first, then the main language of the shop.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reader<'a> {
    pub locale: &'a str,
    pub main: &'a str,
}

/// The texts of an offer as one reader sees them.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Shown {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// The texts an offer version was published with.
pub(super) fn of(parameters: &Parameters) -> Texts {
    parameters
        .get(TRANSLATIONS)
        .and_then(|texts| serde_json::from_value(texts.clone()).ok())
        .unwrap_or_default()
}

pub(super) fn shown(parameters: &Parameters, reader: Reader<'_>) -> Shown {
    let texts = of(parameters);
    let text = |description| {
        pick(&texts, reader.locale, reader.main, description).map(ToString::to_string)
    };
    Shown {
        name: text(false),
        description: text(true),
    }
}

/// What these texts call an offer in the main language of the shop.
fn main_name<'a>(texts: &'a Texts, languages: Languages<'_>) -> Option<&'a str> {
    pick(texts, languages.main, languages.main, false)
}

/// Write the stated texts into the parameters of a new offer version. A stated language replaces what the offer had in it,
/// one without any text falls back to the main language, and languages left out stay.
pub(super) fn state(
    parameters: &mut Parameters,
    stated: &Texts,
    languages: Languages<'_>,
) -> Result<()> {
    if stated.is_empty() {
        return Ok(());
    }
    validate_texts(stated, languages.enabled).map_err(|_| {
        bad("An offer has a name of up to 200 characters and a description of up to 4000 in the content languages of the shop")
    })?;
    for text in stated.values() {
        if (text.name.as_ref()).is_some_and(|name| name.trim().is_empty()) {
            return Err(bad(
                "The name of an offer cannot be empty; leave it out to use the one of the main language",
            ));
        }
        if [&text.name, &text.description]
            .into_iter()
            .flatten()
            .any(|text| is_contact_data(text))
        {
            return Err(bad(
                "The name and the description of an offer stay on record with every sale, so they hold no e-mail address and no telephone number",
            ));
        }
    }
    let mut texts = of(parameters);
    for (language, text) in sorted(stated) {
        // `de` and `de-DE` are one language where the shop has no other German.
        let locale = languages.locale(language).unwrap_or(language);
        texts.retain(|key, _| languages.locale(key).unwrap_or(key) != locale);
        if text.name.is_some() || text.description.is_some() {
            texts.insert(languages.key(locale), text.clone());
        }
    }
    if !texts.is_empty() && main_name(&texts, languages).is_none() {
        return Err(bad("Name the offer in the main language of the shop first"));
    }
    keep(parameters, texts)
}

/// Refuse texts a setup states for an offer version that no buyer could read.
pub(super) fn admit(parameters: &Parameters, languages: Languages<'_>) -> Result<()> {
    let Some(stated) = parameters.get(TRANSLATIONS) else {
        return Ok(());
    };
    let stated = Texts::deserialize(stated).map_err(|e| bad(format!("{TRANSLATIONS}: {e}")))?;
    state(&mut Parameters::new(), &stated, languages)
}

/// The input of the native operations that name an offer.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "description": "The name and the short description buyers read, by content language of the shop such as de-DE. A language that states nothing uses the text of the shop's main language; an empty description stays empty.",
        "additionalProperties": {
            "type": "object",
            "properties": {
                "name": {"type": ["string", "null"], "minLength": 1, "maxLength": 200},
                "description": {"type": ["string", "null"], "maxLength": 4000}
            },
            "additionalProperties": false
        }
    })
}

/// The texts in the order of their languages, so that their digest does not depend on how they were sent.
fn sorted(texts: &Texts) -> BTreeMap<&String, &Text> {
    texts.iter().collect()
}

/// Give the parameters exactly these texts.
fn keep(parameters: &mut Parameters, texts: Texts) -> Result<()> {
    if texts.is_empty() {
        parameters.remove(TRANSLATIONS);
    } else {
        let texts = serde_json::to_value(sorted(&texts)).map_err(internal)?;
        parameters.insert(TRANSLATIONS.into(), texts);
    }
    Ok(())
}

/// Let a new version of a model be sold under the texts the offer has now. They describe the offer, not that version.
pub(super) fn carry(parameters: &mut Parameters, before: &Parameters) -> Result<()> {
    keep(parameters, of(before))
}

/// What a person reviewed: the plan of the model and, once the offer has texts, those as well.
pub(super) fn reviewed(plan_digest: &str, stated: &Texts) -> Result<String> {
    if stated.is_empty() {
        return Ok(plan_digest.to_owned());
    }
    canonical_sha256(&(plan_digest, sorted(stated))).map_err(internal)
}

/// What the shop says about the offers a cart buys: their names in the reader's language and, for the lines that count usage,
/// the tariff they were published with. An offer without a name and a line without a tariff are left out.
pub(crate) async fn of_cart(
    conn: &mut PgConnection,
    tenant: &str,
    items: &[Item],
    locale: &str,
    main: &str,
) -> Result<OfferTerms> {
    let lines: Vec<&OfferLineRef> = items.iter().filter_map(|i| i.offer.as_ref()).collect();
    let mut terms = OfferTerms::default();
    if lines.is_empty() {
        return Ok(terms);
    }
    let ids: BTreeSet<String> = lines.iter().map(|line| offer_id(&line.offer_id)).collect();
    let ids: Vec<String> = ids.into_iter().collect();
    let versions = PgKernelStore::versions_of_offers_in_conn(&mut *conn, tenant, &ids)
        .await
        .map_err(map_kernel_err)?;
    let counts = |line: &&OfferLineRef| matches!(line.charge, ChargeKind::Metered { .. });
    let definitions = if lines.iter().any(counts) {
        list_model_definitions(&mut *conn, tenant).await?
    } else {
        Vec::new()
    };
    for version in versions {
        let bought: Vec<&OfferLineRef> = (lines.iter().copied())
            .filter(|line| {
                offer_id(&line.offer_id) == version.id
                    && i64::from(line.offer_version) == i64::from(version.offer_version)
            })
            .collect();
        if let Some(name) = shown(&version.parameters, Reader { locale, main }).name {
            let named = bought
                .iter()
                .map(|line| (line.offer_id.clone(), name.clone()));
            terms.names.extend(named);
        }
        let counted: Vec<&OfferLineRef> = bought.into_iter().filter(counts).collect();
        if counted.is_empty() {
            continue;
        }
        let Some(published) = of_version(&mut *conn, tenant, &definitions, version).await? else {
            continue;
        };
        for line in counted {
            if let Some(rule) = published.usage_rule(&line.line_id) {
                let part = (line.offer_id.clone(), line.line_id.clone());
                terms.usage.insert(part, rule);
            }
        }
    }
    Ok(terms)
}

/// The offers an answer of the kernel is about: a list of them, or the one of a quote or an agreement.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    #[serde(deserialize_with = "lenient_list")]
    offers: Vec<Listed>,
    #[serde(deserialize_with = "lenient")]
    quote: Option<Pinned>,
    #[serde(deserialize_with = "lenient")]
    agreement: Option<Pinned>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Listed {
    offer: Stated,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Stated {
    id: String,
    parameters: Parameters,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pinned {
    offer_id: String,
    offer_version: i32,
}

/// The texts of the offers in an answer, by offer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Names {
    offer_names: BTreeMap<String, Shown>,
}

/// Tell an agent or a surface what the offers are called that an answer of the kernel names by their ID. An offer without a
/// name is left out.
pub(super) async fn name_answer(
    a: &State,
    tenant: &str,
    answer: &mut Value,
    reader: Reader<'_>,
) -> Result<()> {
    let about = Answer::deserialize(&*answer).unwrap_or_default();
    let mut found: Vec<(String, Shown)> = about
        .offers
        .iter()
        .map(|listed| {
            let texts = shown(&listed.offer.parameters, reader);
            (listed.offer.id.clone(), texts)
        })
        .collect();
    if let Some(pinned) = about.quote.or(about.agreement) {
        let mut conn = a.db.begin().await?;
        let ids = [pinned.offer_id];
        found.extend(
            PgKernelStore::versions_of_offers_in_conn(&mut conn, tenant, &ids)
                .await
                .map_err(map_kernel_err)?
                .into_iter()
                .filter(|offer| offer.offer_version == pinned.offer_version)
                .map(|offer| (offer.id, shown(&offer.parameters, reader))),
        );
    }
    found.retain(|(_, texts)| texts.name.is_some());
    if found.is_empty() {
        return Ok(());
    }
    let offer_names = found.into_iter().collect();
    merge(answer, Names { offer_names })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(value: Value) -> Texts {
        serde_json::from_value(value).unwrap()
    }
    fn stated(before: Value, stated: Value) -> Result<Parameters> {
        let mut parameters: Parameters =
            serde_json::from_value(json!({"unitMinor": 900, "translations": before})).unwrap();
        let enabled = ["de-DE", "en-GB", "es-ES"].map(String::from);
        let languages = Languages {
            main: "de-DE",
            enabled: &enabled,
        };
        state(&mut parameters, &texts(stated), languages).map(|()| parameters)
    }
    fn read(parameters: &Parameters, locale: &str) -> Shown {
        shown(
            parameters,
            Reader {
                locale,
                main: "de-DE",
            },
        )
    }

    #[test]
    fn a_text_inherits_from_the_main_language_and_an_empty_description_stays_empty() {
        let named = stated(
            json!({}),
            json!({
                "de-DE": {"name": "Werkstatttag", "description": "Ein Tag am eigenen Platz"},
                "en-GB": {"name": "Workshop day", "description": null},
                "es-ES": {"name": null, "description": ""}
            }),
        )
        .unwrap();
        let both = |name: &str, description: &str| Shown {
            name: Some(name.into()),
            description: Some(description.into()),
        };
        assert_eq!(
            read(&named, "de-DE"),
            both("Werkstatttag", "Ein Tag am eigenen Platz")
        );
        assert_eq!(
            read(&named, "en-GB"),
            both("Workshop day", "Ein Tag am eigenen Platz")
        );
        assert_eq!(read(&named, "es-ES"), both("Werkstatttag", ""));
        assert_eq!(read(&named, "fr-FR"), read(&named, "de-DE"));
        assert_eq!(read(&Parameters::new(), "de-DE"), Shown::default());
    }

    #[test]
    fn a_stated_language_replaces_its_texts_and_the_others_stay() {
        let before = json!({"de-DE": {"name": "Werkstatttag"}, "en-GB": {"name": "Workshop day"}});
        let next = stated(
            before.clone(),
            json!({"en-GB": {"name": "Day in the workshop"}}),
        )
        .unwrap();
        assert_eq!(read(&next, "en-GB").name.unwrap(), "Day in the workshop");
        assert_eq!(read(&next, "de-DE").name.unwrap(), "Werkstatttag");
        assert_eq!(next["unitMinor"], 900);
        let short = stated(before.clone(), json!({"en": {"name": "Workshop"}})).unwrap();
        assert_eq!(read(&short, "en-GB").name.unwrap(), "Workshop");
        // A language without any text inherits again, and an offer without a language has no texts.
        let inherits = stated(before.clone(), json!({"en-GB": {}})).unwrap();
        assert_eq!(read(&inherits, "en-GB").name.unwrap(), "Werkstatttag");
        let none = stated(before.clone(), json!({"en-GB": {}, "de-DE": {}})).unwrap();
        assert!(!none.contains_key(TRANSLATIONS));
        assert!(stated(before, json!({"de-DE": {}})).is_err());
    }

    #[test]
    fn a_name_no_buyer_could_read_is_refused() {
        for refused in [
            json!({"de-DE": {"name": " "}}),
            json!({"en-GB": {"name": "Workshop day"}}),
            json!({"de-DE": {"name": "Werkstatttag"}, "fr-FR": {"name": "Journée"}}),
            json!({"de-DE": {"name": "x".repeat(201)}}),
            json!({"de-DE": {"name": "Werkstatttag", "description": "Fragen an info@example.com"}}),
        ] {
            assert!(stated(json!({}), refused.clone()).is_err(), "{refused}");
        }
    }

    #[test]
    fn what_was_reviewed_includes_the_texts() {
        let written = json!({"de-DE": {"name": "Werkstatttag"}, "en-GB": {"name": "Workshop day"},
            "es-ES": {"name": "Día de taller"}});
        let named = texts(written.clone());
        let other = texts(json!({"de-DE": {"name": "Werkstattnacht"}}));
        let of = |stated: &Texts| reviewed("plan", stated).unwrap();
        assert_eq!(of(&Texts::new()), "plan");
        assert!(of(&named) != "plan" && of(&named) != of(&other));
        assert_eq!(of(&named), of(&texts(written)));
    }
}
