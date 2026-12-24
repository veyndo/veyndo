//! Price rules of a shop: registering its Wasm code, loading it from PostgreSQL after a restart, and choosing the rule that prices a quote or a period.
use super::{EvaluatorSummary, default_name, port_mcp_tool_name};
use crate::binding::ModelLock;
use crate::store::PgKernelStore;
#[cfg(feature = "wasm")]
use crate::store::StoredEvaluator;
use crate::traits::{KernelError, KernelRegistry, PortRuntimeKind, ValuationPort, VersionedPortId};
#[cfg(feature = "wasm")]
use crate::wasm::{WasmResourceBudget, WasmValuationPort};
#[cfg(feature = "wasm")]
use serde::Deserialize;
#[cfg(feature = "wasm")]
use serde_json::Value;
use serde_json::json;
#[cfg(feature = "wasm")]
use sqlx::PgConnection;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock, RwLockReadGuard};

/// Compiled price rules of every shop and of the host.
pub type SharedRegistry = Arc<RwLock<KernelRegistry>>;

#[derive(Debug, Default, Deserialize)]
#[cfg(feature = "wasm")]
#[serde(default, rename_all = "camelCase")]
struct PersistedWasmMetadata {
    source_wat: String,
}

fn read(registry: &SharedRegistry) -> Result<RwLockReadGuard<'_, KernelRegistry>, KernelError> {
    registry
        .read()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))
}

impl EvaluatorSummary {
    /// Name, version, runtime and digest of the rule this entry describes.
    pub fn rule(&self) -> VersionedPortId {
        VersionedPortId {
            port_id: self.port_id.clone(),
            version: self.version.clone(),
            runtime_kind: if self.runtime_kind == "wasm" {
                PortRuntimeKind::WasmComponent
            } else {
                PortRuntimeKind::NativeRust
            },
            digest: self.artifact_digest.clone(),
        }
    }

    fn answers_to(&self, name: &str) -> bool {
        self.id == name || self.port_id == name || self.mcp_tool_name == name
    }
}

/// Compile the price code of a shop. A native rule keeps its name in every shop, so its name is refused first.
#[cfg(feature = "wasm")]
fn compiled_rule(
    registry: &SharedRegistry,
    port_id: &str,
    version: &str,
    source_wat: &str,
) -> Result<Arc<WasmValuationPort>, KernelError> {
    if read(registry)?.is_native_rule(port_id) {
        return Err(KernelError::conflict(format!(
            "price rule name '{port_id}' belongs to a rule of the host; choose another name"
        )));
    }
    Ok(Arc::new(WasmValuationPort::from_wat(
        port_id,
        version,
        source_wat,
        WasmResourceBudget::default(),
    )?))
}

/// Compile a shop's Wasm price rule and store it inside the caller's transaction. The running registry loads it
/// from PostgreSQL with the first quote after the commit, so a rolled back transaction leaves no rule behind.
#[cfg(feature = "wasm")]
pub async fn store_wasm_evaluator_in_conn(
    conn: &mut PgConnection,
    registry: &SharedRegistry,
    tenant: &str,
    port_id: &str,
    version: &str,
    source_wat: &str,
    unit_schema: Value,
) -> Result<(), KernelError> {
    let port = compiled_rule(registry, port_id, version, source_wat)?;
    PgKernelStore::register_evaluator_in_conn(
        conn,
        tenant,
        port.port_id(),
        unit_schema,
        json!({ "sourceWat": source_wat }),
    )
    .await
}

/// Compile a shop's Wasm price rule and store it for that shop, in PostgreSQL and in the running registry.
#[cfg(feature = "wasm")]
pub async fn register_wasm_evaluator_persistent(
    store: &PgKernelStore,
    registry: &SharedRegistry,
    tenant: &str,
    port_id: &str,
    version: &str,
    source_wat: &str,
    unit_schema: Value,
) -> Result<EvaluatorSummary, KernelError> {
    let port = compiled_rule(registry, port_id, version, source_wat)?;
    let rule = port.port_id().clone();
    store
        .register_evaluator_with_metadata(
            tenant,
            &rule,
            unit_schema.clone(),
            json!({ "sourceWat": source_wat }),
        )
        .await?;
    registry
        .write()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
        .register_shop_valuation(tenant, port)
        .map_err(|e| KernelError::conflict(e.0))?;
    Ok(EvaluatorSummary {
        id: format!("{}@{}", rule.port_id, rule.version),
        mcp_tool_name: port_mcp_tool_name(&rule.port_id, &rule.version),
        port_id: rule.port_id,
        version: rule.version,
        runtime_kind: "wasm".into(),
        artifact_digest: rule.digest,
        unit_schema,
        status: "active".into(),
    })
}

/// Load a stored Wasm rule of a shop into the registry unless this exact code is there.
#[cfg(feature = "wasm")]
fn load_stored_rule(
    registry: &SharedRegistry,
    tenant: &str,
    row: &StoredEvaluator,
    rule: &VersionedPortId,
) -> Result<(), KernelError> {
    if read(registry)?.valuation(tenant, rule).is_some() {
        return Ok(());
    }
    let source = serde_json::from_value::<PersistedWasmMetadata>(row.metadata.clone())
        .unwrap_or_default()
        .source_wat;
    if source.trim().is_empty() {
        return Ok(());
    }
    let port = Arc::new(WasmValuationPort::from_wat(
        &row.port_id,
        &row.version,
        &source,
        WasmResourceBudget::default(),
    )?);
    if port.port_id().digest != row.artifact_digest {
        return Err(KernelError::conflict(format!(
            "persisted Wasm evaluator '{}' digest mismatch against verified binary",
            row.id
        )));
    }
    registry
        .write()
        .map_err(|_| KernelError::internal("kernel registry lock poisoned"))?
        .register_shop_valuation(tenant, port)
        .map_err(|e| KernelError::conflict(e.0))
}

/// The price rules of a shop: its own from PostgreSQL, loaded into the registry when this process does not have them yet, and the native ones.
pub async fn sync_and_collect_evaluators(
    store: &PgKernelStore,
    registry: &SharedRegistry,
    tenant: &str,
) -> Result<Vec<EvaluatorSummary>, KernelError> {
    let mut out: Vec<EvaluatorSummary> = Vec::new();
    for row in store.list_evaluators(tenant).await? {
        let summary = EvaluatorSummary {
            mcp_tool_name: port_mcp_tool_name(&row.port_id, &row.version),
            id: row.id.clone(),
            port_id: row.port_id.clone(),
            version: row.version.clone(),
            runtime_kind: row.runtime_kind.clone(),
            artifact_digest: row.artifact_digest.clone(),
            unit_schema: row.unit_schema.clone(),
            status: row.status.clone(),
        };
        if summary.runtime_kind == "wasm" {
            // Code stored under the name of a native rule never priced anything and does not start to.
            if read(registry)?.is_native_rule(&row.port_id) {
                continue;
            }
            #[cfg(feature = "wasm")]
            load_stored_rule(registry, tenant, &row, &summary.rule())?;
        } else if read(registry)?.valuation(tenant, &summary.rule()).is_none() {
            continue;
        }
        out.push(summary);
    }
    let guard = read(registry)?;
    for rule in guard.valuations_for(tenant) {
        let id = format!("{}@{}", rule.port_id, rule.version);
        if out.iter().any(|known| known.id == id) {
            continue;
        }
        out.push(EvaluatorSummary {
            mcp_tool_name: port_mcp_tool_name(&rule.port_id, &rule.version),
            id,
            port_id: rule.port_id,
            version: rule.version,
            runtime_kind: match rule.runtime_kind {
                PortRuntimeKind::NativeRust => "rust".into(),
                PortRuntimeKind::WasmComponent => "wasm".into(),
            },
            artifact_digest: rule.digest,
            unit_schema: json!({}),
            status: "active".into(),
        });
    }
    Ok(out)
}

/// The rules a model pins for its prices. A pin of an effect adapter is no price rule.
pub(super) fn pinned_rules(
    registry: &SharedRegistry,
    lock: Option<&ModelLock>,
) -> Result<Vec<VersionedPortId>, KernelError> {
    let pins: BTreeMap<String, VersionedPortId> = lock
        .and_then(|lock| lock.definition.parameters.get("_pinnedPorts"))
        .map(|raw| serde_json::from_value(raw.clone()))
        .transpose()
        .map_err(|e| KernelError::internal(format!("decode pinned ports failed: {e}")))?
        .unwrap_or_default();
    let guard = read(registry)?;
    let mut rules: Vec<VersionedPortId> = pins
        .into_values()
        .filter(|pin| guard.effect_adapter(&pin.port_id).is_none())
        .collect();
    rules.sort();
    rules.dedup();
    Ok(rules)
}

/// The rule with exactly the agreed digest, also when it is retired. Missing code is an error, never a reason to price with another rule.
pub fn agreed_rule(
    registry: &SharedRegistry,
    tenant: &str,
    rule: &VersionedPortId,
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    read(registry)?.valuation(tenant, rule).ok_or_else(|| {
        KernelError::conflict(format!(
            "the code of price rule '{}@{}' with digest {} is missing; register it again for this shop",
            rule.port_id, rule.version, rule.digest
        ))
    })
}

/// The rule a published model is priced with when nobody names one: the one it pins, else the host's default.
pub fn published_rule(
    registry: &SharedRegistry,
    tenant: &str,
    lock: &ModelLock,
    evaluators: &[EvaluatorSummary],
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    quote_rule(registry, tenant, Some(lock), None, evaluators)
}

/// The rule a merchant's quote uses: the named one, else the one the model pins, else the host's default.
pub(super) fn quote_rule(
    registry: &SharedRegistry,
    tenant: &str,
    lock: Option<&ModelLock>,
    requested: Option<&str>,
    evaluators: &[EvaluatorSummary],
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    let pinned = pinned_rules(registry, lock)?;
    let pinned_rule = |rule: &VersionedPortId| {
        if evaluators
            .iter()
            .any(|e| e.status != "active" && e.rule() == *rule)
        {
            return Err(KernelError::validation(format!(
                "price rule '{}@{}' is retired and takes no new quotes",
                rule.port_id, rule.version
            )));
        }
        agreed_rule(registry, tenant, rule)
    };
    let Some(name) = requested.map(str::trim).filter(|name| !name.is_empty()) else {
        return match pinned.as_slice() {
            [only] => pinned_rule(only),
            [] => default_rule(registry, tenant, lock),
            _ => Err(KernelError::validation(
                "valuationPortId required: the model pins several price rules",
            )),
        };
    };
    if let Some(pin) = pinned
        .iter()
        .find(|pin| pin.port_id == name || format!("{}@{}", pin.port_id, pin.version) == name)
    {
        return pinned_rule(pin);
    }
    let named: Vec<&EvaluatorSummary> = evaluators
        .iter()
        .filter(|e| e.status == "active" && e.answers_to(name))
        .collect();
    match named.as_slice() {
        [only] => agreed_rule(registry, tenant, &only.rule()),
        [] => Err(KernelError::validation(format!(
            "missing binding: valuation port '{name}' is not registered"
        ))),
        _ => Err(KernelError::validation(format!(
            "'{name}' has several active versions; name one as '{name}@<version>'"
        ))),
    }
}

/// The native rule that prices a model without a pin of its own.
fn default_rule(
    registry: &SharedRegistry,
    tenant: &str,
    lock: Option<&ModelLock>,
) -> Result<Arc<dyn ValuationPort>, KernelError> {
    let guard = read(registry)?;
    let name = default_name(lock);
    guard
        .valuations_for(tenant)
        .iter()
        .find(|rule| (rule.port_id.as_str(), rule.version.as_str()) == name)
        .and_then(|rule| guard.valuation(tenant, rule))
        .ok_or_else(|| KernelError::validation("no active ValuationPort registered"))
}
