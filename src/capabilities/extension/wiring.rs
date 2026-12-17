//! Validate every selected provider against current trust and admission before
//! proposing a stable dependency order to the merchant.
use super::{
    Artifact, BTreeMap, BTreeSet, Context, Contract, Manifest, Request, Result, Value, bad, digest,
    json, package_contract,
};
use veyndo_app_platform::domain::{
    action_admission, manifest_validation,
    port_wiring::{self, Installed},
};

impl Context<'_> {
    pub(super) fn provider(&self, id: &str, c: &Contract) -> Result<Manifest> {
        let manifest: Manifest = serde_json::from_value(
            self.registered
                .get(id)
                .ok_or(bad("Missing active provider"))?
                .clone(),
        )
        .map_err(|_| bad("Invalid provider"))?;
        manifest_validation::validate(&manifest, self.keys)?;
        package_contract::validate(&manifest, c, self.keys)?;
        Ok(manifest)
    }
    pub(super) fn readable(&self, action: &veyndo_app_model::Action) -> bool {
        !action.public
            && action.handler == "list"
            && self
                .actor
                .is_none_or(|h| action_admission::authorized(h, action))
    }
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
enum Requirement {
    Package(String),
    Port {
        consumer: String,
        name: String,
        range: String,
    },
}

pub(super) struct Wiring {
    pub order: Vec<String>,
    pub bindings: Vec<Value>,
    pub derivation: Value,
}

/// Resolve version ranges with the production resolver before synthesizing the
/// installation DAG. Installed providers are immutable leaves of this transaction.
fn compose(
    ctx: &Context<'_>,
    candidates: &BTreeMap<String, Artifact>,
    prior: &[Installed<'_>],
) -> (Vec<String>, Value) {
    use veyndo_commerce_ir::synthesis::{Rule, solve};
    let mut snapshot = prior.to_vec();
    snapshot.extend(candidates.iter().map(|(id, a)| Installed {
        app: id,
        contract: &a.contract,
    }));
    let mut rules = BTreeMap::new();
    let mut goals = BTreeSet::new();
    for (id, a) in candidates {
        let own = Requirement::Package(id.clone());
        goals.insert(own.clone());
        let mut needs = BTreeSet::new();
        let mut imports = vec![];
        for port in &a.contract.consumes {
            if let Some((provider, p)) = port_wiring::resolve(id, port, &snapshot) {
                imports.push(json!([
                    provider,
                    p,
                    ctx.active.get(provider).map(|c| digest(&json!(c)))
                ]));
                if candidates.contains_key(provider) {
                    needs.insert(Requirement::Package(provider.into()));
                }
            } else {
                needs.insert(Requirement::Port {
                    consumer: id.clone(),
                    name: port.name.clone(),
                    range: port.version.clone(),
                });
            }
        }
        let revision = digest(&json!([a.contract, a.manifest, imports]));
        rules.insert(
            id.clone(),
            Rule {
                revision,
                needs,
                yields: BTreeSet::from([own]),
            },
        );
    }
    let mut resolution = solve(
        &digest(&ctx.target),
        &rules,
        goals,
        candidates.len(),
        512,
        |_| Ok(()),
    );
    let proof = resolution.choices.pop().map(|c| c.0);
    let order = proof
        .iter()
        .flat_map(|p| p.nodes.iter().map(|n| n.id.clone()))
        .collect();
    (
        order,
        json!({"proof":proof,"diagnostics":resolution.diagnostics}),
    )
}

/// Use the same resolver used on actual app-to-app calls and at install time.
/// A package can only depend on a provider installed earlier in the transaction.
pub(super) fn order(
    req: &Request,
    ctx: &Context<'_>,
    candidates: &BTreeMap<String, Artifact>,
    gaps: &mut Vec<Value>,
) -> Result<Wiring> {
    let active = ctx.active;
    let mut orders = vec![];
    let mut bindings = vec![];
    let mut installed: Vec<_> = active
        .iter()
        .map(|(app, contract)| Installed { app, contract })
        .collect();
    let prior = installed.clone();
    let (schedule, derivation) = compose(ctx, candidates, &prior);
    if schedule.len() != candidates.len() {
        gaps.push(json!({"kind":"missingIncompatibleOrCyclicDependency","diagnostics":derivation.get("diagnostics")}));
    }
    for id in schedule {
        let (key, artifact) = candidates
            .get_key_value(&id)
            .ok_or(bad("Unknown provider"))?;
        if port_wiring::admit(key, &artifact.contract, &installed).is_err() {
            gaps.push(json!({"kind":"providerAdmissionFailed","app":key}));
            break;
        }
        orders.push(id);
        installed.push(Installed {
            app: key,
            contract: &artifact.contract,
        });
    }
    // A later provider can change which compatible version wins. Pin final wiring.
    for consumer in &installed {
        for need in &consumer.contract.consumes {
            if let Some((provider, p)) = port_wiring::resolve(consumer.app, need, &installed) {
                if active.contains_key(consumer.app) {
                    if port_wiring::resolve(consumer.app, need, &prior).map(|p| p.0)
                        != Some(provider)
                    {
                        gaps.push(json!({"kind":"existingBindingWouldChange","consumer":consumer.app,"port":need.name}));
                    }
                    continue;
                }
                // The runtime resolves the greatest compatible version. A different
                // winner must not silently replace the provider whose checks ran.
                if let Some(expected) = req.modules.iter().find(|m| m.port == p.name)
                    && expected.version != p.version
                {
                    gaps.push(json!({"kind":"untestedBinding","consumer":consumer.app,"provider":provider,"port":p.name,"version":p.version}));
                }
                if let Some(contract) = active.get(provider) {
                    let manifest = ctx.provider(provider, contract)?;
                    if !manifest
                        .actions
                        .iter()
                        .any(|a| a.name == p.action && ctx.readable(a))
                    {
                        gaps.push(json!({"kind":"unavailableProviderAction","consumer":consumer.app,"port":p.name}));
                    }
                }
                bindings.push(json!({"consumer":consumer.app,"provider":provider,"port":p.name,"version":p.version,
                    "action":p.action,"schema":digest(&json!([p.input_schema,p.output_schema]))}));
            }
        }
    }
    Ok(Wiring {
        order: orders,
        bindings,
        derivation,
    })
}
