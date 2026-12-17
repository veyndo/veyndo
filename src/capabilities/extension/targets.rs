//! Derive the necessary module subset and verify versioned, readable ports in the current inventory.
use super::{Artifact, BTreeMap, BTreeSet, Context, Request, Result, Value, bad, digest, json};
use veyndo_app_platform::domain::{
    package_contract::ConsumedPort,
    port_wiring::{self, Installed},
};

/// Without explicit targets keep the original all-modules contract. When targets
/// are given, an unrelated training history must never cause an installation.
pub(super) fn required(req: &Request) -> BTreeSet<String> {
    if req.targets.is_empty() {
        return req.modules.iter().map(|m| m.port.clone()).collect();
    }
    let mut needed = BTreeSet::new();
    let mut pending = req
        .targets
        .iter()
        .map(|t| t.name.clone())
        .collect::<Vec<_>>();
    while let Some(port) = pending.pop() {
        if needed.insert(port.clone())
            && let Some(m) = req.modules.iter().find(|m| m.port == port)
        {
            pending.extend(m.consumes.iter().map(|p| p.name.clone()));
        }
    }
    needed
}

#[derive(serde::Serialize)]
pub(super) struct Provider {
    consumer: String,
    port: String,
    range: String,
    pub provider: String,
    pub version: String,
    pub action: String,
    schema: String,
    contract: String,
    installed: bool,
}

pub(super) struct Resolution {
    pub providers: Vec<Provider>,
    pub satisfied: bool,
}

/// Check the final catalogue, including transitive dependencies of active
/// providers. The app gateway remains responsible for authorization at call time.
pub(super) fn resolve(
    req: &Request,
    ctx: &Context<'_>,
    artifacts: &BTreeMap<String, Artifact>,
    gaps: &mut Vec<Value>,
) -> Result<Resolution> {
    let mut snapshot = ctx
        .active
        .iter()
        .map(|(app, contract)| Installed { app, contract })
        .collect::<Vec<_>>();
    snapshot.extend(artifacts.iter().map(|(app, a)| Installed {
        app,
        contract: &a.contract,
    }));
    let mut providers = Vec::new();
    let mut pending = req
        .targets
        .iter()
        .cloned()
        .map(|need| (String::new(), need))
        .collect::<Vec<_>>();
    let mut visited = BTreeSet::new();
    while let Some((consumer, need)) = pending.pop() {
        if !visited.insert((consumer.clone(), need.name.clone(), need.version.clone())) {
            continue;
        }
        if visited.len() > 128 {
            return Err(bad("Too many provider dependencies"));
        }
        let Some((id, p)) = port_wiring::resolve(&consumer, &need, &snapshot) else {
            gaps.push(json!({"kind":"missingPort","consumer":consumer,"requires":need}));
            continue;
        };
        let (manifest, contract, installed) = if let Some(a) = artifacts.get(id) {
            (a.manifest.clone(), &a.contract, false)
        } else {
            let contract = &ctx.active[id];
            (ctx.provider(id, contract)?, contract, true)
        };
        if !manifest
            .actions
            .iter()
            .any(|a| a.name == p.action && ctx.readable(a))
        {
            gaps.push(
                json!({"kind":"unavailableProviderAction","consumer":consumer,"port":need.name}),
            );
            continue;
        }
        // The resolver's winner must be the implementation that was actually tested.
        if let Some(m) = req.modules.iter().find(|m| m.port == p.name) {
            let expected = Artifact::build(m)?;
            if p.version != m.version
                || !expected.contract.provides.contains(p)
                || !manifest
                    .actions
                    .iter()
                    .any(|a| a.name == p.action && a.entity.as_deref() == Some(&m.entity))
                || contract.consumes != expected.contract.consumes
            {
                gaps.push(json!({"kind":"untestedBinding","port":need.name,"version":p.version}));
                continue;
            }
            if installed {
                let _ = super::evaluate(m, &manifest, &req.checks, gaps)?;
            }
        }
        providers.push(Provider {
            consumer,
            port: p.name.clone(),
            range: need.version,
            provider: id.into(),
            version: p.version.clone(),
            action: p.action.clone(),
            schema: digest(&json!([p.input_schema, p.output_schema])),
            contract: digest(&json!(contract)),
            installed,
        });
        pending.extend(
            contract
                .consumes
                .iter()
                .cloned()
                .map(|port: ConsumedPort| (id.to_owned(), port)),
        );
    }
    let satisfied =
        !req.targets.is_empty() && gaps.is_empty() && artifacts.is_empty() && !providers.is_empty();
    Ok(Resolution {
        providers,
        satisfied,
    })
}
