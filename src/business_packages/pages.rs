//! The pages a business made with Glass. A page leaves as the definition it is built from, never as the document this
//! installation signed. In the shop it arrives in, the definition stays with the origin of the business until a person
//! has the page built: that build writes actions, texts and document itself, the page verifier of that installation
//! measures the result, and only a promotion there puts it live.
use super::export::refusal;
use super::origin::{self, Base};
use super::review::refused;
use super::selection::Left;
use super::{Tx, understood};
use crate::foundation::{App, merchant};
use crate::glass_ops::{glass_signing_secret, promotion_state};
use crate::glass_ops_build::{
    BuildScope, RegionWishes, build_context, bundle_from_row, kept_regions, queue_derived,
};
use crate::glass_ops_checks::{ImportNote, QueuedRun, RunChecks};
use crate::glass_ops_quality::Verifier;
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_host::business_package::{Head, Package, Unit};
use veyndo_host::glass::{check_seal, synthesize_experience_bundle};
use veyndo_host::glass_definition::{Definition, Untold};
use veyndo_studio::store::glass::{
    GlassDeploymentRow, brought_run, get_artifact, get_build_run, list_active_deployments,
};
use veyndo_studio::store::glass_quality::Promotion;

/// How the key of a page starts; the surface it stands on follows.
pub(super) const SURFACE: &str = "surface:";
/// Why an arriving page waits: no page verifier belongs to this installation, so nobody can build and measure it.
pub(super) const BUILD_HOST: &str = "buildHost";

/// The live pages of a shop that can leave, by their keys, and those that stay.
#[derive(Default)]
pub(super) struct Pages {
    pub made: BTreeMap<String, Value>,
    pub left: Vec<Left>,
}

impl Pages {
    /// The pages of the business a package came from, whose `signed` units are given, or of the shop itself, as far as the
    /// shop still has the model they sell. A page of that business which nobody built here, or which another one stands in
    /// the place of, is still what its publisher signed.
    pub(super) fn selling(
        mut self,
        signed: Option<&BTreeMap<String, Value>>,
        has: impl Fn(&str) -> bool,
    ) -> Self {
        let id = |page: &Value| model(page).split('@').next().map(str::to_owned);
        let signed = signed.into_iter().flatten();
        for (key, page) in signed.filter(|(key, _)| key.starts_with(SURFACE)) {
            let own = self.made.get(key);
            if !own.is_some_and(|own| has(model(own)) && id(own) == id(page)) {
                self.made.insert(key.clone(), page.clone());
            }
        }
        self.made.retain(|key, page| {
            let sold = has(model(page));
            if !sold {
                let (key, reason) = (key.clone(), "unsold");
                self.left.push(Left { key, reason });
            }
            sold
        });
        self
    }
}

/// Reads the live pages of a shop. A page this installation did not seal exactly as it is stored says nothing about what
/// somebody built, so it stays.
pub(super) async fn made(a: &App, tx: &mut Tx<'_>, t: &str) -> Result<Pages> {
    let mut pages = Pages::default();
    let secret = glass_signing_secret(a).ok();
    for live in list_active_deployments(&mut *tx, t).await? {
        let key = format!("{SURFACE}{}", live.surface);
        match told(&mut *tx, t, &live, secret.as_deref()).await? {
            Ok(page) => {
                pages.made.insert(key, json!(page));
            }
            Err(reason) => pages.left.push(Left { key, reason }),
        }
    }
    Ok(pages)
}

async fn told(
    tx: &mut Tx<'_>,
    t: &str,
    live: &GlassDeploymentRow,
    secret: Option<&str>,
) -> Result<std::result::Result<Definition, &'static str>> {
    let Some(artifact) = get_artifact(&mut *tx, t, &live.active_digest).await? else {
        return Ok(Err("unsealed"));
    };
    let run = get_build_run(&mut *tx, t, &artifact.build_run_id).await?;
    let bundle = bundle_from_row(&artifact)?;
    let sealed = secret.is_some_and(|secret| check_seal(&bundle, t, secret).is_ok());
    let Some(run) = run.filter(|_| sealed) else {
        return Ok(Err("unsealed"));
    };
    Ok(
        Definition::of(&bundle, &run.model_lock_id).map_err(|reason| match reason {
            Untold::Undescribed => "undescribed",
            Untold::Unreadable => "unreadable",
        }),
    )
}

/// The model a page sells, as `id@version`.
pub(super) fn model(page: &Value) -> &str {
    page.get("model").and_then(Value::as_str).unwrap_or("")
}

/// Refuses a page no build of this installation would accept, and one that sells what the package does not bring.
pub(super) fn sound(key: &str, value: &Value, package: &Package) -> Result<()> {
    let refuse = |place: &str, detail: String| {
        let place = format!("{key}#{place}");
        refused(
            StatusCode::BAD_REQUEST,
            "invalid",
            &place,
            format!("{place}: {detail}"),
        )
    };
    let page: Definition =
        serde_json::from_value(value.clone()).map_err(|wrong| refuse("", wrong.to_string()))?;
    let brought = package.units.contains_key(&format!("model:{}", page.model));
    let mut sold = package.head.sells.iter();
    if !brought && !sold.any(|sold| format!("{}@{}", sold.id, sold.version) == page.model) {
        let detail = format!("the package neither brings nor sells {}", page.model);
        return Err(refuse("/model", detail));
    }
    page.check().map_err(|detail| refuse("", detail))
}

/// The pages of a business as its head names them.
fn named(head: &Head) -> impl Iterator<Item = &Unit> {
    let units = head.units.iter();
    units.filter(|unit| unit.key.starts_with(SURFACE))
}

/// A page a business brought into a shop, with the last build of it here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Brought {
    publisher: String,
    name: String,
    version: String,
    /// The digest of the definition; a build repeats it.
    digest: String,
    definition: Definition,
    run: Option<Run>,
    promotion: Option<Promotion>,
    /// Whether that build is the page that is live.
    live: bool,
    /// What is live on that surface; the promotion repeats it.
    active_digest: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    state: String,
    error: Option<String>,
    candidate_digest: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Listed {
    pages: Vec<Brought>,
    verifier: Verifier,
}

/// `GET /api/business-packages/pages`: every page a business brought into this shop, with its sources, the last build of
/// it and whether that is live.
pub(super) async fn list_http(State(a): State<App>, h: RequestContext) -> Result<Json<Listed>> {
    let t = merchant(&a, &h)?;
    let mut tx = a.core.db.begin().await?;
    let mut live: BTreeMap<String, String> = BTreeMap::new();
    for page in list_active_deployments(&mut tx, &t).await? {
        live.insert(page.surface, page.active_digest);
    }
    let mut pages = Vec::new();
    for known in origin::all(&mut tx, &t).await? {
        let Some(base) = origin::of(&mut tx, &t, &known.publisher, &known.name).await? else {
            continue;
        };
        for unit in named(&base.head) {
            let definition = defined(&base, &unit.key)?;
            let run = brought_run(&mut tx, &t, &unit.digest).await?;
            let candidate = run.as_ref().and_then(|run| run.candidate_digest.as_deref());
            let promotion = match candidate {
                Some(digest) => promotion_state(&mut tx, &t, digest).await?,
                None => None,
            };
            let active_digest = live.get(&definition.surface).cloned();
            pages.push(Brought {
                publisher: known.publisher.clone(),
                name: known.name.clone(),
                version: known.version.clone(),
                digest: unit.digest.clone(),
                live: candidate.is_some() && candidate == active_digest.as_deref(),
                run: run.map(|run| Run {
                    id: run.id,
                    state: run.state,
                    error: run.error,
                    candidate_digest: run.candidate_digest,
                }),
                definition,
                promotion,
                active_digest,
            });
        }
    }
    tx.commit().await?;
    let verifier = Verifier::state(&a).await?;
    Ok(Json(Listed { pages, verifier }))
}

fn defined(base: &Base, key: &str) -> Result<Definition> {
    let page = base.units.get(key).ok_or_else(origin::unreadable)?;
    serde_json::from_value(page.clone()).map_err(|_| origin::unreadable())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Building {
    publisher: String,
    name: String,
    surface: String,
    /// The digest of the definition the person looked at.
    digest: String,
    approve: bool,
    /// The name on the page; that of the publisher when it is left out.
    brand_name: Option<String>,
    /// Whether what somebody locked on the page that is live here gives way. The right to change a lock decides.
    #[serde(default)]
    replace: bool,
}

fn conflicts(reason: &str, name: &str, detail: String) -> Error {
    refused(StatusCode::CONFLICT, reason, name, detail)
}

/// The definition of a page of a business, as long as it is the one the person looked at.
fn chosen(base: Option<&Base>, asked: &Building) -> Result<Definition> {
    let key = format!("{SURFACE}{}", asked.surface);
    let base = base.filter(|base| {
        named(&base.head).any(|unit| unit.key == key && unit.digest == asked.digest)
    });
    let base = base.ok_or_else(|| {
        let detail = format!(
            "{}/{} brought no such page {key} into this shop; look at its pages again",
            asked.publisher, asked.name
        );
        conflicts("page", &key, detail)
    })?;
    if !asked.approve {
        return Err(Error::conflict_at(
            &refusal("review", &key),
            "Look at the page and approve its build".into(),
        ));
    }
    defined(base, &key)
}

/// `POST /api/business-packages/pages`: builds a page of an imported business for this shop and queues it for the page
/// verifier, which reaches the live shop only. What is live stays live.
pub(super) async fn build_http(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Value>,
) -> Result<Json<QueuedRun>> {
    let t = merchant(&a, &h)?;
    let asked: Building = understood(asked)?;
    let mut tx = a.core.db.begin().await?;
    let base = origin::of(&mut tx, &t, &asked.publisher, &asked.name).await?;
    let page = chosen(base.as_ref(), &asked)?;
    // The page verifier has no session, and nobody without one reaches a private sandbox.
    if h.access.as_ref().is_some_and(|shop| shop.parent.is_some()) {
        return Err(conflicts(
            "live",
            &format!("{SURFACE}{}", page.surface),
            "The page verifier measures pages of the live shop only; release the sandbox and build the page there".into(),
        ));
    }
    if !Verifier::configured() {
        return Err(conflicts(
            "buildHost",
            &format!("{SURFACE}{}", page.surface),
            "No page verifier belongs to this installation, so nobody can build and measure this page".into(),
        ));
    }
    let protected = page.protected();
    let place = (&*t, &*page.surface);
    let wishes = RegionWishes::bringing(&mut tx, place, &protected, asked.replace).await?;
    let (mut regions, region_override) =
        kept_regions(&mut tx, &h, &t, &page.surface, &wishes).await?;
    tx.commit().await?;
    regions.extend(protected);
    let scope = BuildScope {
        tenant: &t,
        model_lock_id: &page.model,
        surface: &page.surface,
        principal: None,
        agreement: None,
    };
    let context = build_context(&a, &h, scope).await?;
    let mut input = context.input(
        &t,
        &page.surface,
        &page.direction,
        Some(asked.brand_name.unwrap_or(page.brand_name)),
        Some(page.locale),
    );
    input.regions = regions;
    input.custom_files = page.files;
    let secret = glass_signing_secret(&a)?;
    let built = synthesize_experience_bundle(&input, &secret).map_err(bad)?;
    let checks = RunChecks {
        region_override,
        imported_from: base.map(|base| ImportNote {
            bundle: base.origin.digest,
            digest: asked.digest,
        }),
        ..RunChecks::default()
    };
    Ok(Json(
        queue_derived(&a, &t, &context, &input, &built, checks).await?,
    ))
}

#[cfg(test)]
mod tests {
    //! Which page of a shop stands for the one a business brought.
    use super::*;

    #[test]
    fn a_page_built_here_leaves_in_the_place_of_the_signed_one_as_long_as_it_sells_the_same_model()
    {
        let pages = |of: &[(&str, &str, &str)]| -> BTreeMap<String, Value> {
            let of = of.iter().map(|(surface, model, brand)| {
                let page = json!({"model": model, "brandName": brand});
                (format!("{SURFACE}{surface}"), page)
            });
            of.collect()
        };
        let made = pages(&[
            ("storefront", "hire@1.1.0", "own"),
            ("embed", "press@1.0.0", "own"),
        ]);
        let signed = pages(&[
            ("storefront", "hire@1.0.0", "signed"),
            ("embed", "hire@1.0.0", "signed"),
            ("admin", "gone@1.0.0", "signed"),
        ]);
        let here = || Pages {
            made: made.clone(),
            left: Vec::new(),
        };
        let sold = |model: &str| !model.starts_with("gone");
        let again = here().selling(Some(&signed), sold);
        let brands = again
            .made
            .iter()
            .map(|(key, page)| (key.as_str(), page["brandName"].as_str().unwrap()));
        let brands: Vec<_> = brands.collect();
        assert_eq!(
            brands,
            [("surface:embed", "signed"), ("surface:storefront", "own")]
        );
        let left: Vec<_> = again.left.iter().map(|l| (&*l.key, l.reason)).collect();
        assert_eq!(left, [("surface:admin", "unsold")]);
        assert_eq!(here().selling(None, sold).made, made);
    }
}
