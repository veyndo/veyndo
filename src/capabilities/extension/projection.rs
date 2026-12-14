//! Pin one reviewed identifier from a versioned managed read. Raw app rows never enter the program.
use super::{
    BTreeMap, Catalogue, Context, RequestContext, Result, Value, bad, digest, json, request,
    targets,
};
use crate::{apps, auth};
use serde::{Deserialize, Serialize};
use veyndo_app_platform::{
    domain::{action_admission, core_extensions, mcp_views},
    store::{locks, package_contracts, package_fence, records, staging},
};
use veyndo_core::conflict;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Selection {
    port: String,
    version: String,
    record: String,
    revision: i64,
    field: String,
    semantic: String,
    expected_id: String,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pin {
    select: Selection,
    provider: String,
    version: String,
    action: String,
    binding: String,
    permissions: Vec<String>,
}
pub(crate) type Pins = BTreeMap<String, Pin>;

impl Selection {
    fn validate(&self, name: &str) -> Result<()> {
        if !name.starts_with("installed.")
            || name.len() <= 10
            || name.len() > 96
            || !name[10..]
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || self.revision < 1
            || self.expected_id.trim().is_empty()
            || self.expected_id.len() > 128
            || self.record.is_empty()
            || self.record.len() > 100
            || !matches!(self.semantic.as_str(), "source.id" | "product.id")
        {
            return Err(bad("Expected a bounded installed identifier projection"));
        }
        Ok(())
    }
}

impl Pin {
    /// This contract covers the equality-checked projection only. The underlying
    /// action retains its own risk, permission and privacy policy in the gateway.
    pub(crate) fn contract(&self, name: &str) -> Value {
        json!({"name":name,"commitment":digest(&json!(self)),"readOnly":true,"requiresApproval":false,"cost":"low",
          "preconditions":{"expectedRevision":false,"idempotencyKey":false,"explicitApproval":false},
          "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
          "outputSchema":{"type":"object","properties":{"id":{"type":"string","enum":[self.select.expected_id]}},"required":["id"],"additionalProperties":false},
          "ports":{"inputs":{},"outputs":{"/id":self.select.semantic}},
          "facts":{"requires":[],"permissions":self.permissions,"effects":[],"conditions":[],"writes":false,"audience":"internal",
            "risk":"low","reversibility":{"kind":"reversible"},"data":{"pii":false,"stock":false,"money":false,"entities":[]}}})
    }

    fn project(&self, row: &Value) -> Result<Value> {
        let id = row.get(&self.select.field).and_then(Value::as_str);
        if row.get("id") != Some(&json!(self.select.record))
            || row.get("revision") != Some(&json!(self.select.revision))
            || id != Some(self.select.expected_id.as_str())
        {
            return Err(conflict("Installed reference or its revision changed"));
        }
        Ok(json!({"id":id}))
    }
    pub(crate) async fn invoke(
        &self,
        a: &crate::foundation::App,
        h: &RequestContext,
    ) -> Result<Value> {
        let result = apps::invoke_app(a, h, &self.provider, &self.action, &json!({})).await?;
        let mut rows = result
            .get("elements")
            .and_then(Value::as_array)
            .ok_or(bad("Missing managed records"))?
            .iter()
            .filter(|row| {
                row.get("id").and_then(Value::as_str) == Some(self.select.record.as_str())
            });
        let row = rows
            .next()
            .ok_or(conflict("Reviewed record not in bounded gateway response"))?;
        if rows.next().is_some() {
            return Err(conflict("Ambiguous record identity"));
        }
        self.project(row)
    }
}

/// Resolve against authoritative installed contracts. Lock the selected records
/// during a dependent write, including a write following authenticated replay.
async fn resolve(
    conn: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    h: &RequestContext,
    scope: &str,
    selections: BTreeMap<String, Selection>,
    lock: bool,
) -> Result<Pins> {
    if selections.is_empty() {
        return Ok(Pins::new());
    }
    auth::permit(h, "apps.read")?;
    auth::permit(h, "environments.read")?;
    if selections.len() > 8 || veyndo_identity::merchant(h)? != scope {
        return Err(bad("Invalid provider count or scope"));
    }
    locks::tenant_scope(conn, scope).await?;
    locks::review_timeouts(conn).await?;
    let registered = staging::active_manifests(conn, scope)
        .await?
        .into_iter()
        .filter_map(|m| Some((m.get("id")?.as_str()?.to_owned(), m)))
        .collect();
    let active: Catalogue = package_contracts::active(&mut **conn, scope)
        .await?
        .into_iter()
        .collect();
    let ctx = Context {
        keys: &crate::runtime_config::get().publishers,
        active: &active,
        registered: &registered,
        target: Value::Null,
        actor: Some(h),
        tools: BTreeMap::new(),
    };
    let mut pins = Pins::new();
    for (name, select) in selections {
        select.validate(&name)?;
        let doc = json!({"format":4,"goal":"Resolve a reviewed reference","modules":[],"checks":[],
            "targets":[{"name":select.port,"version":select.version}]});
        let mut gaps = vec![];
        let found = targets::resolve(&request(&doc)?, &ctx, &BTreeMap::new(), &mut gaps)?;
        if !found.satisfied {
            return Err(conflict("Provider or dependency no longer admitted"));
        }
        if lock {
            for item in &found.providers {
                let id = item.provider.as_str();
                let expected = &active[id];
                let manifest = ctx.provider(id, expected)?;
                package_fence::lock_package_write(conn, scope, &manifest).await?;
                if package_contracts::of_app(&mut **conn, scope, id)
                    .await?
                    .as_ref()
                    != Some(expected)
                {
                    return Err(conflict(
                        "Installed port changed while acquiring the package lock",
                    ));
                }
            }
        }
        let root = &found.providers[0];
        let provider = root.provider.as_str();
        let manifest = ctx.provider(provider, &active[provider])?;
        let action = manifest
            .actions
            .iter()
            .find(|a| root.action == a.name && a.mcp == Some(true) && a.read_only)
            .ok_or(bad("Managed read is not exposed"))?;
        if manifest.runtime != "declarative"
            || action.output_schema.as_ref().is_none_or(|s| {
                s.pointer("/properties/elements/items/type") != Some(&json!("object"))
                    || s.pointer("/properties/elements/type") != Some(&json!("array"))
                    || s.get("required")
                        .and_then(Value::as_array)
                        .is_none_or(|r| !r.contains(&json!("elements")))
            })
        {
            return Err(bad("A typed managed list is required"));
        }
        mcp_views::admit_tool(h, &manifest, action, scope, mcp_views::Mode::read(None))?;
        action_admission::check(h, action, &json!({}))?;
        let entity = manifest
            .entities
            .iter()
            .find(|e| Some(&e.name) == action.entity.as_ref())
            .ok_or(bad("Missing entity"))?;
        core_extensions::access(entity, h, false)?;
        if !entity.fields.iter().any(|f| {
            f.name == select.field
                && f.required
                && f.kind == "string"
                && !f.translatable
                && f.choices.is_empty()
                && f.references.is_none()
                && f.core_reference.is_none()
        }) {
            return Err(bad("Expected a required scalar identifier field"));
        }
        let mut permissions = vec!["apps.read".to_owned(), "environments.read".to_owned()];
        permissions.extend(
            action
                .permission
                .iter()
                .chain(&action.required_permissions)
                .cloned(),
        );
        let manifests = found
            .providers
            .iter()
            .map(|p| registered.get(&p.provider).map(digest))
            .collect::<Vec<_>>();
        let binding = digest(&json!([scope, found.providers, manifests]));
        let pin = Pin {
            select,
            provider: provider.into(),
            version: root.version.clone(),
            action: action.name.clone(),
            binding,
            permissions,
        };
        let row = records::get(
            conn,
            scope,
            provider,
            &entity.name,
            &pin.select.record,
            lock,
        )
        .await?
        .ok_or(conflict("Reviewed provider row unavailable"))?;
        pin.project(&row)?;
        pins.insert(name, pin);
    }
    Ok(pins)
}

pub(crate) async fn verify(
    conn: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    h: &RequestContext,
    scope: &str,
    pins: &Pins,
    lock: bool,
) -> Result<()> {
    let selections = pins
        .iter()
        .map(|(name, p)| (name.clone(), p.select.clone()))
        .collect();
    if &resolve(conn, h, scope, selections, lock).await? != pins {
        return Err(conflict("Reviewed provider identity or version changed"));
    }
    Ok(())
}

/// Only the authenticated host resolves installed ports. The pure compiler
/// receives a fixed set of projected contracts with no gateway authority.
pub(crate) async fn extract(
    a: &crate::foundation::App,
    h: &RequestContext,
    scope: &str,
    document: &mut Value,
) -> Result<Pins> {
    if document.to_string().len() > 65536 {
        return Err(bad("Intent exceeds 64 KiB"));
    }
    let Some(raw) = document.as_object_mut().and_then(|d| d.remove("providers")) else {
        return Ok(Pins::new());
    };
    let selections = serde_json::from_value(raw).map_err(|_| bad("Invalid provider projection"))?;
    let mut tx = a.db.begin().await?;
    let result = resolve(&mut tx, h, scope, selections, false).await?;
    tx.commit().await?;
    Ok(result)
}
