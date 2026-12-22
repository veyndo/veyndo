//! App Studio builds live in the apps component; this module supplies the shop main language and the payment provider actions.
use super::routes;
use crate::commerce;
use crate::foundation::App;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_app_platform::service::app_builds::{self, Origin};
use veyndo_app_platform::service::build_lineage::{self, Ancestor, Author, Lineage, Started};
use veyndo_app_storage::Scope;
use veyndo_core::document::{lenient, view};
use veyndo_core::{RequestContext, Result, bad};
use veyndo_identity::person;

/// The definition a build is saved with.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Definition {
    manifest: Value,
}

/// A model's answer with the provider that gave it and the design evidence it saw.
pub(super) struct Answer<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    pub evidence: &'a Value,
}

/// Saves a model's proposal merged with the definition the person sent along.
pub(super) async fn propose(
    a: &App,
    t: &str,
    v: &Value,
    answer: &Answer<'_>,
    ancestor: &Ancestor,
    human: &Value,
) -> Result<Value> {
    let (settings, _) = commerce::config(a, t).await?;
    let payment = routes::payment_actions();
    // A first version has nothing to keep; an empty definition lets every member of the proposal arrive.
    let empty = Value::Object(Default::default());
    let human = if human.is_object() { human } else { &empty };
    let output = view::<Definition>(v).manifest;
    let proposal = build_lineage::proposal(ancestor, human, &output, &payment)?;
    app_builds::propose(
        &a.core,
        t,
        v,
        &Origin {
            provider: answer.provider,
            model: Some(answer.model),
            evidence: Some(answer.evidence),
            main: &settings.main_locale,
            payment: &payment,
            author: Author::Model,
            parent: ancestor.parent.as_deref(),
            // The run that writes a program has no place for an example; the contract run states the meaning anew.
            frozen: false,
        },
        proposal,
        human,
        &BTreeSet::new(),
    )
    .await
}

/// What an import says about its author and the work it was made on.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Import {
    manifest: Value,
    /// `person` for a version saved from the visual editor in a personal session; anything else is a coding agent.
    #[serde(deserialize_with = "lenient")]
    origin: Option<String>,
    #[serde(flatten)]
    started: Started,
    /// The definition the agent worked on, when it is not the parent version itself.
    current: Value,
}

/// Refuses a draft without the examples of the newest version when no person sends it: a model would otherwise
/// write its program against the examples the caller left over.
pub(super) async fn admit_draft(a: &App, t: &str, h: &RequestContext, draft: &Value) -> Result<()> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Named {
        #[serde(deserialize_with = "lenient")]
        id: Option<String>,
    }
    let Some(app) = view::<Named>(draft).id.filter(|_| !person(h)) else {
        return Ok(());
    };
    let mut tx = a.core.db.begin().await?;
    build_lineage::keeps_examples(
        &mut tx,
        Scope {
            tenant: t,
            app: &app,
        },
        draft,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Saves an imported definition. A person's version keeps the base of its draft. An agent's version is merged
/// when it names what it started from; without that it is stored exactly as sent. Whether a person writes is the
/// caller's knowledge about the session, never only the word of the request.
pub(super) async fn import(a: &App, t: &str, v: &Value, by_person: bool) -> Result<Value> {
    let input: Import = view(v);
    if input.current.to_string().len() > 65536 {
        return Err(bad(
            "Current app definition exceeds the model context limit",
        ));
    }
    let (settings, _) = commerce::config(a, t).await?;
    let payment = routes::payment_actions();
    let (app, _) = build_lineage::identity(&build_lineage::prepared(&input.manifest, &payment)?)?;
    let ancestor = build_lineage::ancestor(a, t, &app, &input.started, &payment).await?;
    let origin = |author| Origin {
        provider: "external-agent",
        model: None,
        evidence: None,
        main: &settings.main_locale,
        payment: &payment,
        author,
        parent: ancestor.parent.as_deref(),
        frozen: author != Author::Person,
    };
    if input.origin.as_deref() == Some("person") && by_person {
        let lineage = Lineage {
            base: ancestor.base.clone(),
            ..Lineage::default()
        };
        return app_builds::save(&a.core, t, v, &origin(Author::Person), &lineage).await;
    }
    let started = input.current.is_object() || input.started.parent.is_some();
    let read = if input.current.is_object() {
        input.current
    } else {
        ancestor.manifest.clone().unwrap_or_default()
    };
    if read.is_object()
        && build_lineage::identity(&build_lineage::prepared(&read, &payment)?)?.0 != app
    {
        return Err(bad(
            "The definition the agent worked on belongs to another app",
        ));
    }
    let empty = Value::Object(Default::default());
    let human = if read.is_object() { &read } else { &empty };
    let proposal = build_lineage::proposal(&ancestor, human, &input.manifest, &payment)?;
    let origin = origin(Author::Agent);
    if started {
        app_builds::propose(&a.core, t, v, &origin, proposal, human, &BTreeSet::new()).await
    } else {
        app_builds::save(&a.core, t, v, &origin, &Lineage::from(proposal)).await
    }
}

/// Merges a stored proposal with the current definition of the editor again.
pub(super) async fn merge(
    a: &App,
    t: &str,
    h: &RequestContext,
    id: &str,
    v: &Value,
) -> Result<Value> {
    let (settings, _) = commerce::config(a, t).await?;
    app_builds::merge_again(
        &a.core,
        t,
        id,
        v,
        &settings.main_locale,
        &routes::payment_actions(),
        !person(h),
    )
    .await
}
