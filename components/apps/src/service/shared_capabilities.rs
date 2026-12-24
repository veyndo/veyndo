//! Offers of one shop to the other shops of its installation. An offer needs the decision of the owner, a decision
//! about every held field, and five reviews of exactly this version. Other shops see offers through `catalogue`,
//! which never says whose they are.
use crate::domain::release_review::{Conclusion, Role, State as Standing, release, standing};
use crate::domain::shared_review::INSTRUCTION;
use crate::domain::sharing::{Prepared, Source};
use crate::service::release_reviews;
use crate::store::developer_reviews::Review;
use crate::store::locks;
use crate::store::shared_capabilities::{self as rows, Offer, Owned, Subject, Use};
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use std::collections::{BTreeSet, HashMap};
use veyndo_core::document_release::Kind;
use veyndo_core::{Error, Result, State, StatusCode, conflict, uid};
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// Offers of the installation one search reads, the newest first.
const CATALOGUE: i64 = 1000;
/// Keeps the lock over the offers of one version apart from others.
const OFFERS: i64 = 7341;

/// Where one area of a version stands.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standpoint {
    pub role: Role,
    pub state: Standing,
    pub review: Option<Review>,
}

/// The five reviews of exactly one version.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reviews {
    pub digest: String,
    pub releasable: bool,
    pub reviews: Vec<Standpoint>,
}

/// Reads the stored reviews of a version: those of the build for an app, the shared reviews for a flow or a model.
pub async fn reviews(conn: &mut PgConnection, t: &str, source: &Source) -> Result<Reviews> {
    let reviews: Vec<_> = if source.kind == Kind::App {
        release_reviews::overview(conn, t, &source.id)
            .await?
            .reviews
            .into_iter()
            .map(|found| Standpoint {
                role: found.role,
                state: found.state,
                review: found.review,
            })
            .collect()
    } else {
        let mut stored = rows::latest_reviews(conn, t, source.kind.name(), &source.digest).await?;
        Role::ALL
            .into_iter()
            .map(|role| {
                let review = stored
                    .iter()
                    .position(|r| r.role == role.name())
                    .map(|at| stored.swap_remove(at));
                let known = review
                    .as_ref()
                    .map(|r| (r.outcome.as_str(), r.instruction_sha256.as_str()));
                Standpoint {
                    role,
                    state: standing(&INSTRUCTION, known, false),
                    review,
                }
            })
            .collect()
    };
    let states: Vec<_> = reviews.iter().map(|r| (r.role, r.state)).collect();
    Ok(Reviews {
        digest: source.digest.clone(),
        releasable: release(&states).is_ok(),
        reviews,
    })
}

/// Stores the conclusions of the five areas over one version of a flow or a model.
pub async fn record(
    conn: &mut PgConnection,
    t: &str,
    source: &Source,
    concluded: &[(Role, Conclusion)],
    requested_by: &str,
) -> Result<()> {
    let about = Subject {
        kind: source.kind.name(),
        id: &source.id,
        version: &source.version,
    };
    for (role, found) in concluded {
        let review = Review {
            id: uid(),
            build_digest: source.digest.clone(),
            role: role.name().into(),
            outcome: found.outcome().into(),
            judged_by: found.judge.name().into(),
            reviewer: found.reviewer.clone(),
            // Nothing records who or what wrote a flow or a model, so every version needs its reviews.
            author: "shop".into(),
            instruction: INSTRUCTION.id.into(),
            instruction_sha256: INSTRUCTION.sha256(),
            findings: json!(found.findings),
            evidence: found.evidence.clone(),
            requested_by: requested_by.into(),
            created_at: String::new(),
        };
        rows::insert_review(conn, t, &about, &review).await?;
    }
    Ok(())
}

/// Refuses what this shop got from another one: only the shop that built a capability offers it.
async fn own_work(conn: &mut PgConnection, t: &str, source: &Source) -> Result<()> {
    let name = source.name.as_deref().unwrap_or(&source.id);
    if rows::came_from_outside(conn, t, source.kind.name(), name).await? {
        return Err(from_outside());
    }
    Ok(())
}
/// The refusal to offer something this shop got from another one.
pub fn from_outside() -> Error {
    conflict("This shop took this capability over; only the shop that built it can offer it")
}

/// Whether two offers of one version say and ask the same. A decision holds for its place, whatever the order.
fn same(one: &Offer, other: &Offer) -> bool {
    let decided = |offer: &Offer| -> BTreeSet<String> {
        let all = offer.decisions.as_array().into_iter().flatten();
        all.map(ToString::to_string).collect()
    };
    let said = |offer: &Offer| {
        json!([
            offer.digest,
            offer.publisher,
            offer.license,
            offer.title,
            offer.description,
            offer.inputs
        ])
    };
    said(one) == said(other) && decided(one) == decided(other)
}

/// Offers a prepared version. The same offer again answers with the running one; another card or other decisions about
/// a version that is on offer need its withdrawal first, so that nobody believes a change others do not see.
pub async fn offer(
    conn: &mut PgConnection,
    t: &str,
    prepared: &Prepared,
    actor: &str,
) -> Result<String> {
    let source = &prepared.source;
    own_work(conn, t, source).await?;
    prepared.admit()?;
    let reviews = reviews(conn, t, source).await?;
    let states: Vec<_> = reviews.reviews.iter().map(|r| (r.role, r.state)).collect();
    release(&states)?;
    let offer = Offer {
        id: uid(),
        kind: source.kind.name().into(),
        source_id: source.id.clone(),
        source_version: source.version.clone(),
        source_digest: source.digest.clone(),
        name: prepared.name(),
        // The revision of a flow is a number of this shop; for the others every offer is its first version.
        version: if source.kind == Kind::Flow {
            "1".into()
        } else {
            source.version.clone()
        },
        digest: prepared.digest.clone(),
        publisher: prepared.card.publisher.trim().into(),
        license: prepared.card.license.clone(),
        title: json!(prepared.card.title),
        description: json!(prepared.card.description),
        inputs: json!(prepared.document.inputs),
        decisions: json!(prepared.decisions),
        sentences: prepared.sentences(),
        languages: prepared.document.languages(),
        state: "shared".into(),
        offered_by: actor.into(),
        offered_at: String::new(),
        withdrawn_at: None,
    };
    // Two people can decide at the same time; the second finds the offer of the first.
    let (digest, source) = (&offer.digest, &offer.source_digest);
    let one = if offer.kind == Kind::App.name() {
        source
    } else {
        digest
    };
    let version = format!("{t}:{}:{one}", offer.kind);
    locks::advisory(conn, &version, OFFERS).await?;
    match rows::running(conn, t, &offer.kind, digest, source).await? {
        Some(running) if same(&running, &offer) => Ok(running.id),
        Some(_) => Err(conflict(
            "This version is on offer with another card, contract or other decisions; withdraw that offer first",
        )),
        None => {
            rows::insert(conn, t, &offer).await?;
            Ok(offer.id)
        }
    }
}

/// Ends an offer of this shop. New shops cannot take it any more; the others keep what they have.
pub async fn withdraw(conn: &mut PgConnection, t: &str, id: &str, actor: &str) -> Result<()> {
    if rows::withdraw(conn, t, id, actor).await? {
        return Ok(());
    }
    Err(Error(
        StatusCode::NOT_FOUND,
        "This shop has no running offer of that id".into(),
    ))
}

/// Everything other shops offer to `live`, with the shop each offer belongs to. Only this service and the take-over
/// read that shop; no answer to a caller may contain it.
pub async fn catalogue(a: &State, live: &str) -> Result<Vec<Owned>> {
    running(a, live, None).await
}

/// One offer of another shop, however old it is.
pub async fn offered(a: &State, live: &str, id: &str) -> Result<Owned> {
    running(a, live, Some(id))
        .await?
        .pop()
        .ok_or_else(unavailable)
}

async fn running(a: &State, live: &str, id: Option<&str>) -> Result<Vec<Owned>> {
    let mut found = scoped(Scope::System, async {
        let mut tx = a.db.begin().await?;
        let found = rows::everywhere(&mut tx, id, CATALOGUE).await?;
        tx.commit().await?;
        Ok::<_, Error>(found)
    })
    .await?;
    found.retain(|offered| offered.tenant != live);
    Ok(found)
}

/// The refusal for an offer that does not exist for this shop, whatever the cause: never made, withdrawn, or its own.
pub fn unavailable() -> Error {
    Error(
        StatusCode::NOT_FOUND,
        "This capability is not offered to this shop".into(),
    )
}

/// A capability this shop took over, with what became of its offer.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Taken {
    #[serde(flatten)]
    pub used: Use,
    /// The shop that offered it withdrew this version. What was taken keeps working.
    pub withdrawn: bool,
    /// Whether its offer is open to other shops. An offer of another installation is neither running nor withdrawn here.
    #[serde(skip)]
    pub running: bool,
}

/// Everything a shop took over.
pub async fn taken(a: &State, live: &str) -> Result<Vec<Taken>> {
    let mut tx = a.db.begin().await?;
    let uses = rows::uses(&mut tx, live).await?;
    tx.commit().await?;
    let ids: Vec<_> = uses.iter().map(|used| used.capability.clone()).collect();
    let known: HashMap<String, bool> = scoped(Scope::System, async {
        let mut tx = a.db.begin().await?;
        let found = rows::offer_states(&mut tx, &ids).await?;
        tx.commit().await?;
        Ok::<_, Error>(found)
    })
    .await?
    .into_iter()
    .collect();
    Ok(uses
        .into_iter()
        .map(|used| Taken {
            withdrawn: known.get(&used.capability) == Some(&false),
            running: known.get(&used.capability) == Some(&true),
            used,
        })
        .collect())
}
