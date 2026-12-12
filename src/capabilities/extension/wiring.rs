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
/// Use the same resolver used on actual app-to-app calls and at install time.
/// A package can only depend on a provider installed earlier in the transaction.
pub(super) fn order(
    req: &Request,
    ctx: &Context<'_>,
    candidates: &BTreeMap<String, Artifact>,
    gaps: &mut Vec<Value>,
) -> Result<(Vec<String>, Vec<Value>)> {
    let active = ctx.active;
    let mut orders = vec![];
    let mut bindings = vec![];
    let mut installed: Vec<_> = active
        .iter()
        .map(|(app, contract)| Installed { app, contract })
        .collect();
    let prior = installed.clone();
    let mut pending = BTreeSet::from_iter(candidates.keys());
    while !pending.is_empty() {
        let Some(id) = pending
            .iter()
            .find(|id| port_wiring::admit(id, &candidates[**id].contract, &installed).is_ok())
            .copied()
        else {
            for id in pending {
                gaps.push(json!({"kind":"missingIncompatibleOrCyclicDependency","app":id,"requires":candidates[id].contract.consumes}));
            }
            break;
        };
        pending.remove(id);
        orders.push(id.clone());
        installed.push(Installed {
            app: id,
            contract: &candidates[id].contract,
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
    Ok((orders, bindings))
}
