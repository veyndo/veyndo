//! App Studio builds live in the apps component; this module supplies the shop main language and the payment provider actions.
use super::routes;
use crate::commerce;
use crate::foundation::App;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_app_platform::domain::generation_hook;
use veyndo_app_platform::service::app_builds::{self, Origin};
use veyndo_app_platform::service::build_lineage::{self, Ancestor, Author, Lineage, Started};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, bad, conflict};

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
    /// `person` for a version saved from the visual editor; anything else is a coding agent.
    #[serde(deserialize_with = "lenient")]
    origin: Option<String>,
    #[serde(flatten)]
    started: Started,
    /// The definition the agent worked on, when it is not the parent version itself.
    current: Value,
}

/// How an import reached the server.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Channel {
    Http,
    /// The agent endpoint; whatever arrives there was written by an agent.
    Agent,
}

/// Saves an imported definition. A person's version keeps the base of its draft. An agent's version is merged
/// when it names what it started from; without that it is stored exactly as sent.
pub(super) async fn import(a: &App, t: &str, v: &Value, channel: Channel) -> Result<Value> {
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
    };
    if input.origin.as_deref() == Some("person") && channel == Channel::Http {
        let lineage = Lineage {
            base: ancestor.base.clone(),
            ..Lineage::default()
        };
        return app_builds::save(&a.core, t, v, &origin(Author::Person), &lineage).await;
    }
    let before = match &ancestor.manifest {
        Some(manifest) => Some(manifest.clone()),
        None => build_lineage::newest(a, t, &app).await?,
    };
    if before.is_some_and(|before| generation_hook::rewrites_examples(&before, &input.manifest)) {
        return Err(conflict(
            "The examples are frozen for the author of the code. Keep every example of the version you started from and add new ones, or let a person change them in App Studio",
        ));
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
pub(super) async fn merge(a: &App, t: &str, id: &str, v: &Value) -> Result<Value> {
    let (settings, _) = commerce::config(a, t).await?;
    app_builds::merge_again(
        &a.core,
        t,
        id,
        v,
        &settings.main_locale,
        &routes::payment_actions(),
    )
    .await
}
