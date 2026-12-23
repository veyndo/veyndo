//! What other shops of this installation offer for a need: found by the words of the released texts and by their
//! meaning, so that the language of the question does not matter. An offer of the asking shop is never among them,
//! and nothing says how many offers there are, how near they came or whose they are.
use crate::apps::need_match::Need;
use crate::commerce;
use crate::foundation::App;
use crate::project;
use serde::Serialize;
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::HashMap;
use veyndo_app_platform::service::shared_capabilities::catalogue;
use veyndo_app_platform::store::shared_capabilities::{Offer, Owned};
use veyndo_core::Result;
use veyndo_core::document_release::serves;
use veyndo_core::store::environments::live_parent;
use veyndo_intelligence::knowledge::vectors::{Near, nearest_shared};
use veyndo_intelligence::service::indexing::query_embedding;
use veyndo_intelligence::service::models::embedding_model;

/// How near a text has to come to a need to count as its meaning. Measured with the default embedding model over
/// needs in four languages: texts that met a need reached 0.67, others 0.54.
const MEANS: f32 = 0.6;
/// How far behind the best answer another one may be.
const BEHIND: f32 = 0.12;
/// The part of a reciprocal rank that keeps one list from outvoting the other.
const RANK: f32 = 60.0;
/// The prefix of a shared entry in the system index.
pub(crate) const PREFIX: &str = "shared.";

/// A shared capability in the system index: released fields only.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Shared {
    /// The name a verdict uses.
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) version: String,
    pub(crate) digest: String,
    availability: &'static str,
    pub(crate) title: Value,
    pub(crate) description: Value,
    pub(crate) publisher: String,
    license: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    languages: Option<Vec<String>>,
}
impl Shared {
    fn of(offer: Offer) -> Self {
        Self {
            name: format!("{PREFIX}{}", offer.id),
            id: offer.id,
            kind: offer.kind,
            version: offer.version,
            digest: offer.digest,
            availability: "shared",
            title: offer.title,
            description: offer.description,
            publisher: offer.publisher,
            license: offer.license,
            languages: offer.languages,
        }
    }
    /// A released text in this language, else in English, else in any.
    pub(crate) fn said<'a>(texts: &'a Value, locale: &str) -> &'a str {
        let text = |wanted: &str| {
            let base = |locale: &str| locale.split('-').next().map(str::to_owned);
            texts
                .as_object()?
                .iter()
                .find(|(l, _)| base(l) == base(wanted))
                .and_then(|(_, text)| text.as_str())
        };
        text(locale)
            .or_else(|| text("en"))
            .or_else(|| texts.as_object()?.values().next()?.as_str())
            .unwrap_or_default()
    }
}

/// The offers this shop could take over, the newest first: those whose texts have its main language. An app it already
/// has is no answer any more.
async fn open_to(a: &App, shop: &str) -> Result<Vec<Owned>> {
    let main = commerce::config(a, shop).await?.0.main_locale.clone();
    let mut tx = a.core.db.begin().await?;
    let live = live_parent(&mut tx, shop).await?;
    tx.commit().await?;
    let mut offers = catalogue(&a.core, live.as_deref().unwrap_or(shop)).await?;
    offers.retain(|found| serves(found.offer.languages.as_deref(), &main));
    if offers.iter().any(|found| found.offer.kind == "app") {
        let packages = project::packages(a, shop).await?;
        offers.retain(|found| {
            found.offer.kind != "app" || packages.iter().all(|p| p.manifest.id != found.offer.name)
        });
    }
    Ok(offers)
}

/// The nearest offers by meaning. Without an index or a model the words alone decide.
async fn near(
    a: &App,
    shop: &str,
    need: &str,
    known: Option<Vec<f32>>,
    offers: &[&str],
) -> Vec<Near> {
    let vector = match known {
        Some(vector) => Ok(vector),
        None => query_embedding(a.models(), shop, need).await,
    };
    let Ok(vector) = vector else {
        return vec![];
    };
    nearest_shared(&embedding_model(), &vector, offers)
        .await
        .unwrap_or_default()
}

/// Orders the offers that meet a need by their place in both lists.
fn ranked(offers: Vec<Owned>, need: &Need, near: &[Near]) -> Vec<Offer> {
    let mut worded: Vec<_> = offers
        .iter()
        .map(|found| {
            (
                need.fit("", found.offer.sentences.iter().map(String::as_str)),
                &found.offer.id,
            )
        })
        .filter(|(fit, _)| need.met(*fit))
        .collect();
    worded.sort_by_key(|(fit, _)| Reverse(*fit));
    let current = |near: &Near| {
        offers
            .iter()
            .any(|found| found.offer.id == near.id && found.offer.digest == near.digest)
    };
    let mut meant: Vec<_> = near
        .iter()
        .filter(|near| near.score >= MEANS && current(near))
        .collect();
    meant.sort_by(|a, b| b.score.total_cmp(&a.score));
    let best = meant.first().map_or(0.0, |near| near.score);
    meant.retain(|near| near.score + BEHIND >= best);
    let mut score: HashMap<String, f32> = HashMap::new();
    let lists = [
        worded
            .iter()
            .map(|(_, id)| (*id).clone())
            .collect::<Vec<_>>(),
        meant.iter().map(|near| near.id.clone()).collect(),
    ];
    for list in lists {
        for (place, id) in (0u16..).zip(list) {
            *score.entry(id).or_default() += 1.0 / (RANK + f32::from(place));
        }
    }
    let mut met: Vec<_> = offers
        .into_iter()
        .filter_map(|found| Some((score.get(&found.offer.id).copied()?, found.offer)))
        .collect();
    met.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    met.into_iter().map(|(_, offer)| offer).collect()
}

/// What other shops offer for a need, best answer first; without a need everything this shop could take over.
/// `vector` is the need as the caller already embedded it.
pub(crate) async fn find(
    a: &App,
    shop: &str,
    need: Option<&str>,
    vector: Option<Vec<f32>>,
    limit: usize,
) -> Result<Vec<Shared>> {
    let offers = open_to(a, shop).await?;
    let Some(need) = need else {
        let all = offers.into_iter().take(limit);
        return Ok(all.map(|found| Shared::of(found.offer)).collect());
    };
    let model = embedding_model();
    let indexed: Vec<_> = offers
        .iter()
        .filter(|found| found.indexed.as_deref() == Some(&model))
        .map(|found| found.offer.id.as_str())
        .collect();
    let near = if indexed.is_empty() {
        vec![]
    } else {
        near(a, shop, need, vector, &indexed).await
    };
    let met = ranked(offers, &Need::new(need), &near);
    Ok(met.into_iter().take(limit).map(Shared::of).collect())
}

/// Those of these entries that this shop can still take over, in the given order.
pub(crate) async fn still(a: &App, shop: &str, names: &[String]) -> Result<Vec<Shared>> {
    if names.is_empty() {
        return Ok(vec![]);
    }
    let mut open: HashMap<String, Shared> = open_to(a, shop)
        .await?
        .into_iter()
        .map(|found| Shared::of(found.offer))
        .map(|shared| (shared.name.clone(), shared))
        .collect();
    Ok(names.iter().filter_map(|name| open.remove(name)).collect())
}

#[cfg(test)]
mod tests {
    //! Words and meaning find an offer; what is far, changed or unknown does not.
    use super::{Near, Need, Offer, Owned, Shared, ranked};
    use serde_json::json;

    fn offered(id: &str, sentences: &[&str]) -> Owned {
        Owned {
            tenant: "shop-a".into(),
            indexed: None,
            offer: Offer {
                id: id.into(),
                kind: "flow".into(),
                source_id: "secret-source".into(),
                source_version: "7".into(),
                source_digest: "s".into(),
                name: "shared_1".into(),
                version: "1".into(),
                digest: "d".into(),
                publisher: "Studio North".into(),
                license: "MIT".into(),
                title: json!({"en":"Packing checklist","de-DE":"Packliste"}),
                description: json!({}),
                inputs: json!([]),
                decisions: json!([{"pointer":"/x"}]),
                sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
                languages: Some(vec!["en".into()]),
                state: "shared".into(),
                offered_by: "person-1".into(),
                offered_at: "now".into(),
                withdrawn_at: None,
            },
        }
    }
    fn near(id: &str, digest: &str, score: f32) -> Near {
        Near {
            id: id.into(),
            digest: digest.into(),
            score,
        }
    }
    fn names(found: Vec<Offer>) -> Vec<String> {
        found.into_iter().map(|offer| offer.id).collect()
    }

    #[test]
    fn words_and_meaning_answer_together_and_a_far_text_does_not() {
        let offers = || {
            vec![
                offered("a", &["Checklist for packing gift orders"]),
                offered("b", &["Mark large orders"]),
                offered("c", &["Sell heat by the hour"]),
            ]
        };
        let need = Need::new("a checklist for packing gifts");
        assert_eq!(names(ranked(offers(), &need, &[])), ["a"]);
        // Another language shares no word; its meaning is near enough, and a little less near is still named.
        let need = Need::new("lista para embalar regalos");
        let found = [
            near("a", "d", 0.71),
            near("b", "d", 0.62),
            near("c", "d", 0.4),
        ];
        assert_eq!(names(ranked(offers(), &need, &found)), ["a", "b"]);
        assert!(ranked(offers(), &need, &[near("a", "d", 0.55)]).is_empty());
        // A point of an earlier version, and one of an offer this shop cannot have, say nothing.
        let stale = [near("a", "old", 0.9), near("own-offer", "d", 0.9)];
        assert!(ranked(offers(), &need, &stale).is_empty());
    }

    #[test]
    fn an_entry_holds_released_fields_only() {
        let entry = json!(Shared::of(offered("a", &["x"]).offer));
        let keys: Vec<_> = entry.as_object().unwrap().keys().cloned().collect();
        assert_eq!(
            keys,
            [
                "availability",
                "description",
                "digest",
                "id",
                "kind",
                "languages",
                "license",
                "name",
                "publisher",
                "title",
                "version"
            ]
        );
        for hidden in ["shop-a", "secret-source", "person-1"] {
            assert!(!entry.to_string().contains(hidden));
        }
        let title = json!({"en":"Packing checklist","de-DE":"Packliste"});
        assert_eq!(Shared::said(&title, "de-AT"), "Packliste");
        assert_eq!(Shared::said(&title, "es-ES"), "Packing checklist");
        assert_eq!(Shared::said(&json!({}), "es-ES"), "");
    }
}
