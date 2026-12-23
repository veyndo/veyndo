//! What the shop that wants a capability does: read the offer, and take it over into one of its private environments
//! with values of its own. The document is read again from the shop that built it and must still be the version that
//! was offered. Nothing here asks a model; what arrives goes through the tests, reviews and release of this shop.
use super::{own_values, sources};
use crate::auth;
use crate::commerce;
use crate::developer::payment_actions;
use crate::foundation::App;
use crate::marketing::Configuration;
use crate::modular_commerce::sharing::{own_models, take_over as publish_model};
use crate::project;
use crate::staging;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_app_model::manifest::{Manifest, value_digest};
use veyndo_app_platform::service::app_builds::{self, Origin};
use veyndo_app_platform::service::build_lineage::{self, Author, Lineage};
use veyndo_app_platform::service::hook_builds;
use veyndo_app_platform::service::shared_capabilities::{self as catalogue, Taken};
use veyndo_app_platform::store::developer_reviews;
use veyndo_app_platform::store::shared_capabilities::{self as rows, Offer, Owned, Use};
use veyndo_app_storage::build_versions::digest as package_digest;
use veyndo_core::document::view;
use veyndo_core::document_release::{Decision, Kind, Own, fill, release, serves};
use veyndo_core::localized::Languages;
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, conflict, uid};
use veyndo_marketing::service::configuration_writes;
use veyndo_marketing::store::configuration_writes as flows;

fn kind(offer: &Offer) -> Result<Kind> {
    serde_json::from_value(json!(offer.kind)).map_err(|_| catalogue::unavailable())
}

/// The released document of an offer, projected again from where it lives. Another digest means that the shop no
/// longer has what it offered.
async fn document(a: &App, found: &Owned) -> Result<Value> {
    let offer = &found.offer;
    let kind = kind(offer)?;
    let decisions: Vec<Decision> =
        serde_json::from_value(offer.decisions.clone()).map_err(|_| catalogue::unavailable())?;
    let source = scoped(
        Scope::System,
        sources::read(
            a,
            &found.tenant,
            kind,
            &offer.source_id,
            &offer.source_version,
        ),
    )
    .await
    .map_err(|_| catalogue::unavailable())?;
    let released = release(kind, &source.document, &decisions, &Own::default()).document;
    let digest = match kind {
        Kind::App if released == source.document => source.digest,
        Kind::App => return Err(catalogue::unavailable()),
        _ => value_digest(&released),
    };
    if digest != offer.digest {
        return Err(catalogue::unavailable());
    }
    Ok(released)
}

/// What the offering shop released, without a word about which shop that is.
fn shown(offer: &Offer) -> Value {
    json!({"id": offer.id, "kind": offer.kind, "name": offer.name, "version": offer.version, "digest": offer.digest,
        "publisher": offer.publisher, "license": offer.license, "title": offer.title, "description": offer.description,
        "inputs": offer.inputs, "languages": offer.languages, "offeredAt": offer.offered_at})
}

/// An app without the text of its compiled component, which nobody can read.
fn readable(mut document: Value) -> Value {
    if let Some(source) = document.pointer_mut("/commerceHooks/source") {
        *source = json!("");
    }
    document
}

/// One offer with its complete released document.
pub(super) async fn detail(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    auth::permit(&h, "apps.read")?;
    let live = staging::live(&a, &h).await?;
    let found = catalogue::offered(&a.core, &live, &id).await?;
    let document = document(&a, &found).await?;
    Ok(Json(
        json!({"offer": shown(&found.offer), "document": readable(document)}),
    ))
}

/// The decision of the shop that takes a version over.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Take {
    environment: String,
    /// The version the person looked at.
    digest: String,
    /// Values of this shop for the named inputs.
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

/// What this shop has afterwards.
struct Arrived {
    target: String,
    digest: String,
    environment: String,
    /// Settings and secrets a person still enters, values nobody could look up, and capabilities this shop lacks.
    open: Vec<String>,
    /// Whether exactly this version was here before: from an attempt that ended without its record, or from one that
    /// runs at the same time. It keeps the values it has.
    before: bool,
}

/// The part of the answer of a save that is kept: the definition as it was stored.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Stored {
    data: Value,
}

/// The requesting person inside one of their private environments.
fn inside(h: &RequestContext, environment: &str) -> Result<(RequestContext, Scope)> {
    let mut there = h.clone();
    there.insert(
        "x-tenant",
        environment
            .parse()
            .map_err(|_| conflict("Invalid environment"))?,
    );
    there.principal.tenant = Some(environment.into());
    let actor = header(h, "x-rac-user").unwrap_or("credential").to_owned();
    let scope = Scope::Personal {
        tenant: environment.into(),
        actor,
    };
    Ok((there, scope))
}

/// Whether the private environment still has what arrived there. Versions of apps and models stay for good, a flow can
/// be deleted.
async fn kept(a: &App, used: &Use) -> Result<bool> {
    if used.kind != Kind::Flow.name() {
        return Ok(true);
    }
    let mut tx = a.core.db.begin().await?;
    let id = std::slice::from_ref(&used.target_id);
    let found = veyndo_marketing::store::references::known(&mut tx, &used.environment, id).await?;
    tx.commit().await?;
    Ok(!found.is_empty())
}

/// What this shop already has of this version. A version of an app exists once per shop, whatever the environment.
async fn arrived_before(
    a: &App,
    offer: &Offer,
    asked: &Take,
    known: &[Taken],
) -> Result<Option<Taken>> {
    let same = |used: &Use| {
        (&used.kind, &used.name, &used.digest) == (&offer.kind, &offer.name, &offer.digest)
            && (used.environment == asked.environment || used.kind == Kind::App.name())
    };
    let Some(there) = known.iter().find(|taken| same(&taken.used)) else {
        return Ok(None);
    };
    Ok(kept(a, &there.used).await?.then(|| there.clone()))
}

/// Refuses an app or a model whose id this shop uses for something else: for its own work, or for what a third shop
/// offered. The next version of an id replaces the one before, so both have to come from the same shop.
async fn free_id(a: &App, live: &str, asked: &Take, found: &Owned, known: &[Taken]) -> Result<()> {
    let offer = &found.offer;
    let same_id: Vec<&Taken> = known
        .iter()
        .filter(|there| (&there.used.kind, &there.used.name) == (&offer.kind, &offer.name))
        .collect();
    // After a move nobody here knows the offers of the other installation. Identical content replaces nothing, and its
    // record ties the id to a shop again.
    let ties_again = same_id
        .iter()
        .all(|there| !there.running && !there.withdrawn)
        && same_id
            .iter()
            .any(|there| there.used.digest == offer.digest);
    let earlier: Vec<String> = same_id
        .iter()
        .map(|there| there.used.capability.clone())
        .collect();
    let used = match kind(offer)? {
        // A flow is named after its digest.
        Kind::Flow => false,
        _ if ties_again => false,
        _ if !earlier.is_empty() => {
            scoped(Scope::System, async {
                let mut tx = a.core.db.begin().await?;
                let others = rows::of_others(&mut tx, &earlier, &found.tenant).await?;
                tx.commit().await?;
                Ok::<_, Error>(others)
            })
            .await?
        }
        Kind::App => own_app(a, live, offer).await?,
        Kind::Model => own_model(a, &[live, &asked.environment], offer, known).await?,
        _ => return Err(catalogue::unavailable()),
    };
    if !used {
        return Ok(());
    }
    Err(conflict(&format!(
        "This shop already has an {} with the id {}",
        if offer.kind == Kind::App.name() {
            "app"
        } else {
            "own model"
        },
        offer.name
    )))
}
async fn own_app(a: &App, live: &str, offer: &Offer) -> Result<bool> {
    let mut tx = a.core.db.begin().await?;
    let used = developer_reviews::has_builds(&mut tx, live, &offer.name).await?;
    // A version that arrived without its record gets the record now. It is read after the question above, so that one
    // which arrives in between is seen as what it is.
    let written = rows::studio_version(&mut tx, live, &offer.name, &offer.version).await?;
    tx.commit().await?;
    let arrived = written.is_some_and(|build| build.digest == offer.digest);
    let installed = project::packages(a, live).await?;
    Ok(used && !arrived || installed.iter().any(|p| p.manifest.id == offer.name))
}
/// Whether the shop or the environment published another version of this model. The same version with other content is
/// refused where it is published.
async fn own_model(a: &App, places: &[&str], offer: &Offer, known: &[Taken]) -> Result<bool> {
    let mut tx = a.core.db.begin().await?;
    let mut used = false;
    for place in places {
        let versions = own_models(&mut tx, place).await?;
        used |= versions
            .iter()
            .any(|(id, version)| *id == offer.name && *version != offer.version);
    }
    tx.commit().await?;
    Ok(used && !sources::parts(a, known).await?.contains(&offer.name))
}

/// Takes an offered version over. The same version again in the same environment answers with what is there.
pub(super) async fn take(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(asked): Json<Take>,
) -> Result<Json<Value>> {
    auth::permit(&h, "developer.manage")?;
    let live = staging::live(&a, &h).await?;
    staging::owned(&a, &live, &asked.environment).await?;
    let found = catalogue::offered(&a.core, &live, &id).await?;
    let offer = &found.offer;
    if offer.digest != asked.digest {
        return Err(conflict("Read the offer again before you take it over"));
    }
    let main = commerce::config(&a, &live).await?.0.main_locale.clone();
    if !serves(offer.languages.as_deref(), &main) {
        return Err(conflict(
            "Its texts lack the main language of this shop; the shop that offers it has to add it in a new version",
        ));
    }
    let known = catalogue::taken(&a.core, &live).await?;
    if let Some(mut there) = arrived_before(&a, offer, &asked, &known).await? {
        if !there.running && there.used.capability != id {
            // The same version is offered again, so the record follows the offer that runs.
            let mut tx = a.core.db.begin().await?;
            rows::follow_offer(&mut tx, &live, &there.used.id, &id).await?;
            tx.commit().await?;
            there.used.capability = id;
        }
        return Ok(Json(json!({"taken": there.used, "replayed": true})));
    }
    free_id(&a, &live, &asked, &found, &known).await?;
    let document = document(&a, &found).await?;
    let arrived = match kind(offer)? {
        Kind::App => app(&a, &h, &live, &asked, offer, document).await?,
        Kind::Flow => flow(&a, &h, &asked, offer, document).await?,
        Kind::Model => model(&a, &h, &asked, offer, document).await?,
        _ => return Err(catalogue::unavailable()),
    };
    let mut used = Use {
        id: uid(),
        capability: id,
        kind: offer.kind.clone(),
        name: offer.name.clone(),
        version: offer.version.clone(),
        digest: offer.digest.clone(),
        publisher: offer.publisher.clone(),
        license: offer.license.clone(),
        title: offer.title.clone(),
        environment: arrived.environment,
        target_id: arrived.target,
        target_digest: arrived.digest,
        open_inputs: json!(arrived.open),
        taken_by: header(&h, "x-rac-user").unwrap_or("credential").into(),
        taken_at: String::new(),
    };
    let mut tx = a.core.db.begin().await?;
    used.id = rows::insert_use(&mut tx, &live, &used).await?;
    tx.commit().await?;
    Ok(Json(json!({"taken": used, "replayed": arrived.before})))
}

/// Stores the unchanged definition as a build of this shop. It has the digest the offering shop reviewed; the reviews
/// of this shop start from nothing.
async fn app(
    a: &App,
    h: &RequestContext,
    live: &str,
    asked: &Take,
    offer: &Offer,
    document: Value,
) -> Result<Arrived> {
    let payment = payment_actions();
    let manifest: Manifest = serde_json::from_value(build_lineage::prepared(&document, &payment)?)
        .map_err(|_| catalogue::unavailable())?;
    if package_digest(&json!(manifest)) != offer.digest {
        return Err(conflict(
            "This installation stores the definition differently than the shop that offers it; it cannot be taken over",
        ));
    }
    let program = manifest
        .commerce_hooks
        .as_ref()
        .and_then(|c| c.program.as_ref());
    let open: Vec<String> = manifest
        .settings
        .iter()
        .filter(|setting| setting.required)
        .map(|setting| setting.key.clone())
        .collect();
    if let Some(there) = stored(a, live, offer, &open).await? {
        return Ok(there);
    }
    if let Some(program) = program {
        // The component runs here only when this shop has the measured build of the released text.
        let actor = header(h, "x-rac-user").unwrap_or("credential");
        hook_builds::build(&a.core, live, program, actor).await?;
    }
    let (settings, _) = commerce::config(a, live).await?;
    let title = text(&offer.title, &settings.main_locale);
    let mut summary: Map<String, Value> = Map::new();
    // The words of the offer describe the build where it states a language; the name of the app covers the others.
    for texts in [
        document.get("name"),
        Some(&offer.title),
        Some(&offer.description),
    ] {
        for (locale, text) in texts.and_then(Value::as_object).into_iter().flatten() {
            summary.insert(locale.clone(), text.clone());
        }
    }
    let request = json!({"environment": asked.environment, "manifest": document, "summary": summary,
        "prompt": format!("{title} {} - {}, {}", offer.version, offer.publisher, offer.license)});
    let saved = app_builds::save(
        &a.core,
        live,
        &request,
        &Origin {
            provider: "shared-capability",
            model: None,
            evidence: None,
            main: &settings.main_locale,
            payment: &payment,
            author: Author::Shared,
            frozen: false,
            parent: None,
        },
        &Lineage {
            base: Some(document.clone()),
            ..Lineage::default()
        },
    )
    .await;
    let saved = match saved {
        Ok(saved) => saved,
        // Another request can have stored this version since it was looked for.
        Err(refused) => return stored(a, live, offer, &open).await?.ok_or(refused),
    };
    let field = |name: &str| saved[name].as_str().unwrap_or_default().to_owned();
    Ok(Arrived {
        target: field("id"),
        digest: field("digest"),
        environment: asked.environment.clone(),
        open,
        before: false,
    })
}
/// The version of an app this shop has already, if it is exactly the offered one.
async fn stored(a: &App, live: &str, offer: &Offer, open: &[String]) -> Result<Option<Arrived>> {
    let mut tx = a.core.db.begin().await?;
    let there = rows::studio_version(&mut tx, live, &offer.name, &offer.version).await?;
    tx.commit().await?;
    Ok(there
        .filter(|build| build.digest == offer.digest)
        .map(|there| Arrived {
            target: there.id,
            digest: there.digest,
            environment: there.environment,
            open: open.to_vec(),
            before: true,
        }))
}

/// A localized text in the main language, or any other one it has.
fn text(texts: &Value, main: &str) -> String {
    let base = main.split('-').next().unwrap_or(main);
    [main, base]
        .iter()
        .find_map(|locale| texts.get(*locale)?.as_str())
        .or_else(|| texts.as_object()?.values().next()?.as_str())
        .unwrap_or_default()
        .to_owned()
}

/// Puts the values of this shop in and refuses while one is missing or names nothing here. Returns the inputs a person
/// still checks.
async fn filled(a: &App, document: &mut Value, offer: &Offer, asked: &Take) -> Result<Vec<String>> {
    let missing = fill(document, &asked.inputs);
    if missing.is_empty() {
        let kinds =
            serde_json::from_value(offer.inputs.clone()).map_err(|_| catalogue::unavailable())?;
        return own_values::chosen(a, &asked.environment, &kinds, &asked.inputs).await;
    }
    let named: Vec<_> = missing.into_iter().collect();
    let mut error = Error::validation(
        "/inputs",
        format!("Choose a value of this shop for: {}", named.join(", ")),
    );
    error.0 = veyndo_core::StatusCode::CONFLICT;
    Err(error)
}

/// Keeps the languages this shop has, under the names it stores them.
fn spoken(texts: &mut Value, languages: Languages<'_>) {
    let Some(map) = texts.as_object_mut() else {
        return;
    };
    let kept: Map<String, Value> = std::mem::take(map)
        .into_iter()
        .filter_map(|(locale, text)| {
            let own = languages.enabled.iter().find(|known| {
                **known == locale || known.split('-').next() == locale.split('-').next()
            })?;
            Some((languages.key(own), text))
        })
        .collect();
    *map = kept;
}

/// Saves the flow switched off, with the values of this shop.
async fn flow(
    a: &App,
    h: &RequestContext,
    asked: &Take,
    offer: &Offer,
    mut document: Value,
) -> Result<Arrived> {
    let (there, scope) = inside(h, &asked.environment)?;
    let id = offer.name.clone();
    scoped(scope, async {
        let open = filled(a, &mut document, offer, asked).await?;
        let (settings, _) = commerce::config(a, &asked.environment).await?;
        let languages = settings.languages();
        for pointer in ["/name", "/instruction"] {
            if let Some(texts) = document.pointer_mut(pointer) {
                spoken(texts, languages);
            }
        }
        let steps = document.pointer_mut("/pipeline/nodes");
        for step in steps.and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(texts) = step.pointer_mut("/config/instruction") {
                spoken(texts, languages);
            }
        }
        if let Some(fields) = document.as_object_mut() {
            fields.insert("active".into(), json!(false));
            let spoken = |locale: &Value| {
                locale
                    .as_str()
                    .is_some_and(|locale| settings.locales.iter().any(|l| l == locale))
            };
            if !fields.get("locale").is_some_and(spoken) {
                fields.insert("locale".into(), json!(settings.main_locale));
            }
        }
        // Its name comes from its digest, so a flow of this name is this one, left without its record.
        let mut stored = saved_flow(a, &asked.environment, &id).await?;
        let mut before = stored.is_some();
        if stored.is_none() {
            // Saving gives the values of this shop names of its own; what was stored is what arrived.
            let saved = configuration_writes::save(
                &Configuration(a),
                &there,
                ("flows", &id),
                &json!({"data": document, "revision": 0}),
            )
            .await;
            stored = Some(match saved {
                Ok(saved) => view::<Stored>(&saved).data,
                // Another request can have saved it since it was looked for.
                Err(refused) => {
                    before = true;
                    let other = saved_flow(a, &asked.environment, &id).await?;
                    other.ok_or(refused)?
                }
            });
        }
        Ok(Arrived {
            target: id.clone(),
            digest: value_digest(&stored.unwrap_or_default()),
            environment: asked.environment.clone(),
            open,
            before,
        })
    })
    .await
}

async fn saved_flow(a: &App, environment: &str, id: &str) -> Result<Option<Value>> {
    let mut tx = a.core.db.begin().await?;
    let stored = flows::definition(&mut tx, environment, "flows", id).await?;
    tx.commit().await?;
    Ok(stored.map(|stored| stored.data))
}

/// Publishes the model in the private environment, with the products and resources of this shop.
async fn model(
    a: &App,
    h: &RequestContext,
    asked: &Take,
    offer: &Offer,
    mut document: Value,
) -> Result<Arrived> {
    auth::permit(h, "settings.write")?;
    let (there, scope) = inside(h, &asked.environment)?;
    scoped(scope, async {
        let mut open = filled(a, &mut document, offer, asked).await?;
        let taken = publish_model(a, &there, &asked.environment, &document).await?;
        open.extend(taken.missing);
        Ok(Arrived {
            target: taken.name,
            digest: taken.digest,
            environment: asked.environment.clone(),
            open,
            before: taken.before,
        })
    })
    .await
}
