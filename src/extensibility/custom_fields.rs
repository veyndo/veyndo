//! Custom types and custom field values over HTTP: composes the core type registry and validator with the owning component's `custom` column, its current rights and its typed change event in one transaction.
use axum::Json;
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use veyndo_app_model::manifest::Manifest;
use veyndo_core::custom_fields::{self, Definition, MAX_LINE_ITEMS, MAX_TYPES};
use veyndo_core::localized::Languages;
use veyndo_core::store::custom_types::{self, New, Row};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};
use veyndo_identity::{merchant, permit};

/// The resource a custom value belongs to, with the rights that read and write it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Resource {
    Product,
    Variant,
    Category,
    Customer,
    Cart,
    Order,
}

impl Resource {
    pub(crate) fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "product" => Self::Product,
            "variant" => Self::Variant,
            "category" => Self::Category,
            "customer" => Self::Customer,
            "cart" => Self::Cart,
            "order" => Self::Order,
            _ => return Err(bad("Unknown custom field resource")),
        })
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::Variant => "variant",
            Self::Category => "category",
            Self::Customer => "customer",
            Self::Cart => "cart",
            Self::Order => "order",
        }
    }
    /// The current rights a read needs.
    pub(crate) fn read_rights(self) -> &'static [&'static str] {
        match self {
            Self::Product | Self::Variant | Self::Category => &["catalog.read"],
            Self::Customer => &["customers.read", "customers.pii"],
            Self::Cart | Self::Order => &["orders.read"],
        }
    }
    /// The current rights a write needs, in addition to reading.
    fn write_rights(self) -> &'static [&'static str] {
        match self {
            Self::Product | Self::Variant | Self::Category => &["catalog.write"],
            Self::Customer => &["customers.write"],
            Self::Cart | Self::Order => &["orders.write"],
        }
    }
    fn has_line_items(self) -> bool {
        matches!(self, Self::Cart | Self::Order)
    }
}

fn require(h: &RequestContext, rights: &[&str]) -> Result<()> {
    rights.iter().try_for_each(|r| permit(h, r))
}

/// The shop's main and enabled content languages.
async fn languages(a: &veyndo_core::State, t: &str) -> Result<(String, Vec<String>)> {
    let (settings, _) = veyndo_shop::service::read_cache::settings(a, t, "default").await?;
    Ok((settings.main_locale.clone(), settings.locales.clone()))
}

fn type_view(r: &Row) -> Value {
    json!({"id":r.id,"resources":r.resources,"definition":r.definition,"source":r.source,"revision":r.revision,"createdAt":r.created_at,"updatedAt":r.updated_at,"editable":true})
}

/// App models that extend native objects: the fields an app manifest declares, read-only here.
fn app_types(manifests: &[Manifest], resource: Option<&str>) -> Vec<Value> {
    let mut out = vec![];
    for m in manifests {
        for e in &m.entities {
            let Some(x) = &e.extends else { continue };
            let object = match x.object {
                veyndo_app_model::Object::Product => "product",
                veyndo_app_model::Object::Customer => "customer",
                veyndo_app_model::Object::Order => "order",
                veyndo_app_model::Object::Company => "company",
            };
            if resource.is_some_and(|r| r != object) {
                continue;
            }
            let fields = e
                .fields
                .iter()
                .filter(|f| f.name != x.field)
                .map(|f| json!({"name":f.name,"kind":f.kind,"label":f.label,"localized":f.translatable,"indexed":f.indexed,"required":f.required}))
                .collect::<Vec<_>>();
            out.push(json!({"id":format!("app:{}:{}",m.id,e.name),"resources":[object],"definition":{"label":e.label,"fields":fields},"source":format!("app:{}",m.id),"editable":false}));
        }
    }
    out
}

#[derive(Deserialize)]
pub(crate) struct TypeQuery {
    resource: Option<String>,
}

/// The shop's custom types and the app models that extend native objects.
pub(crate) async fn list_types(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Query(q): Query<TypeQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    if let Some(r) = q.resource.as_deref()
        && r != "line-item"
    {
        Resource::parse(r)?;
    }
    let mut tx = a.db.begin().await?;
    let rows = custom_types::list(&mut tx, &t, q.resource.as_deref()).await?;
    tx.commit().await?;
    let manifests = veyndo_app_platform::store::packages::active_manifests(&a, &h).await?;
    let (main, locales) = languages(&a, &t).await?;
    Ok(Json(json!({
        "mainLocale": main,
        "locales": locales,
        "types": rows.iter().map(type_view).collect::<Vec<_>>(),
        "appTypes": app_types(&manifests, q.resource.as_deref()),
        "limits": {"types": MAX_TYPES, "fields": custom_fields::MAX_FIELDS, "indexed": custom_fields::MAX_INDEXED, "public": custom_fields::MAX_PUBLIC, "valueBytes": custom_fields::MAX_VALUE_BYTES}
    })))
}

/// One custom type.
pub(crate) async fn get_type(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut tx = a.db.begin().await?;
    let row = custom_types::get(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Custom type not found".into()))?;
    Ok(Json(type_view(&row)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TypeInput {
    definition: Value,
    revision: Option<i64>,
    #[serde(default)]
    source: Option<String>,
}

fn definition(v: &Value, main: &str, locales: &[String]) -> Result<Definition> {
    let d: Definition =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("Invalid custom type: {e}")))?;
    d.validate(Languages {
        main,
        enabled: locales,
    })
    .map_err(bad)?;
    Ok(d)
}

fn source(input: &TypeInput) -> Result<&str> {
    match input.source.as_deref().unwrap_or("api") {
        s @ ("api" | "studio" | "mcp") => Ok(s),
        _ => Err(bad("Unknown custom type source")),
    }
}

/// Creates a custom type.
pub(crate) async fn create_type(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Json(input): Json<TypeInput>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "developer.manage")?;
    let (main, locales) = languages(&a, &t).await?;
    let d = definition(&input.definition, &main, &locales)?;
    let source = source(&input)?;
    let stored = serde_json::to_value(&d).map_err(|_| bad("Invalid custom type"))?;
    let mut tx = a.db.begin().await?;
    custom_types::lock(&mut tx, &t).await?;
    if custom_types::count(&mut tx, &t).await? >= MAX_TYPES {
        return Err(bad(format!("At most {MAX_TYPES} custom types per shop")));
    }
    let created = custom_types::insert(
        &mut tx,
        New {
            tenant: &t,
            id: &d.id,
            resources: &d.resources,
            definition: &stored,
            source,
            created_by: h.principal.user.as_deref(),
        },
    )
    .await?;
    if !created {
        return Err(conflict("A custom type with this id exists"));
    }
    let row = custom_types::get(&mut tx, &t, &d.id)
        .await?
        .ok_or(bad("Custom type missing"))?;
    tx.commit().await?;
    rebuild_listing(&a, &t, &d).await;
    Ok(Json(type_view(&row)))
}

/// Replaces a custom type with a compatible definition at its current revision.
pub(crate) async fn update_type(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<TypeInput>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "developer.manage")?;
    let (main, locales) = languages(&a, &t).await?;
    let next = definition(&input.definition, &main, &locales)?;
    let revision = input.revision.ok_or(bad("Revision required"))?;
    let mut tx = a.db.begin().await?;
    custom_types::lock(&mut tx, &t).await?;
    let current = custom_types::get(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Custom type not found".into()))?;
    let old: Definition = serde_json::from_value(current.definition.clone())
        .map_err(|_| bad("Stored type unreadable"))?;
    old.compatible(&next).map_err(bad)?;
    let stored = serde_json::to_value(&next).map_err(|_| bad("Invalid custom type"))?;
    custom_types::update(&mut tx, &t, &id, &next.resources, &stored, revision)
        .await?
        .ok_or(conflict("The custom type changed; reload it"))?;
    let row = custom_types::get(&mut tx, &t, &id)
        .await?
        .ok_or(bad("Custom type missing"))?;
    tx.commit().await?;
    rebuild_listing(&a, &t, &next).await;
    Ok(Json(type_view(&row)))
}

#[derive(Deserialize)]
pub(crate) struct RevisionQuery {
    revision: i64,
}

/// Deletes a custom type that no object uses any more.
pub(crate) async fn delete_type(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<RevisionQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "developer.manage")?;
    let mut tx = a.db.begin().await?;
    custom_types::lock(&mut tx, &t).await?;
    let used = veyndo_catalog::store::custom_values::product_type_in_use(&mut tx, &t, &id).await?
        || veyndo_catalog::store::custom_values::category_type_in_use(&mut tx, &t, &id).await?
        || veyndo_customers::store::custom_values::customer_type_in_use(&mut tx, &t, &id).await?
        || veyndo_orders::store::custom_values::order_type_in_use(&mut tx, &t, &id).await?
        || veyndo_checkout::store::custom_values::cart_type_in_use(&mut tx, &t, &id).await?;
    if used {
        return Err(conflict(
            "Objects still store values of this type; remove them first",
        ));
    }
    if !custom_types::delete(&mut tx, &t, &id, q.revision).await? {
        return Err(conflict("The custom type changed or does not exist"));
    }
    tx.commit().await?;
    Ok(Json(json!({"deleted": id})))
}

/// A product type with public fields changes the storefront facets: rebuild the shop's listing.
async fn rebuild_listing(a: &veyndo_core::State, t: &str, d: &Definition) {
    if (d.applies("product") || d.applies("variant"))
        && d.fields.iter().any(|f| f.public)
        && let Err(e) = veyndo_catalog::service::listing::rebuild(a, t).await
    {
        eprintln!("custom type listing rebuild status={}", e.0.as_u16());
    }
}

/// The current custom value document of an object, locked; `None` when the object does not exist.
async fn current(
    tx: &mut sqlx::PgConnection,
    r: Resource,
    t: &str,
    id: &str,
) -> Result<Option<Option<Value>>> {
    use veyndo_catalog::store::custom_values as catalog;
    match r {
        Resource::Product => catalog::product_custom(tx, t, id).await,
        Resource::Variant => catalog::variant_custom(tx, t, id).await,
        Resource::Category => catalog::category_custom(tx, t, id).await,
        Resource::Customer => {
            veyndo_customers::store::custom_values::customer_custom(tx, t, id).await
        }
        Resource::Cart => veyndo_checkout::store::custom_values::cart_custom(tx, t, id).await,
        Resource::Order => veyndo_orders::store::custom_values::order_custom(tx, t, id).await,
    }
}

async fn store(
    tx: &mut sqlx::PgConnection,
    r: Resource,
    t: &str,
    id: &str,
    v: Option<&Value>,
) -> Result<()> {
    use veyndo_catalog::store::custom_values as catalog;
    match r {
        Resource::Product => catalog::set_product_custom(tx, t, id, v).await,
        Resource::Variant => catalog::set_variant_custom(tx, t, id, v).await,
        Resource::Category => catalog::set_category_custom(tx, t, id, v).await,
        Resource::Customer => {
            veyndo_customers::store::custom_values::set_customer_custom(tx, t, id, v).await
        }
        Resource::Cart => {
            veyndo_checkout::store::custom_values::set_cart_custom(tx, t, id, v).await
        }
        Resource::Order => {
            veyndo_orders::store::custom_values::set_order_custom(tx, t, id, v).await
        }
    }
}

/// What changed on one object.
struct Changed<'a> {
    id: &'a str,
    line: Option<&'a str>,
    type_id: Option<&'a str>,
    revision: i64,
    custom: Value,
}

/// The typed change event of the owning component, in the writing transaction.
async fn emit(tx: &mut sqlx::PgConnection, r: Resource, t: &str, c: Changed<'_>) -> Result<()> {
    let Changed {
        id,
        line,
        type_id,
        revision,
        custom,
    } = c;
    let kind = format!("{}.custom_fields_changed", r.name());
    let resource = r.name();
    match r {
        Resource::Product | Resource::Variant | Resource::Category => {
            let e = veyndo_catalog::types::events::CustomFieldsChanged {
                resource,
                id,
                line_item: line,
                type_id,
                revision,
                custom,
            };
            veyndo_core::events::emit_as(&mut *tx, t, &kind, &e).await
        }
        Resource::Customer => {
            let e = veyndo_customers::types::events::CustomFieldsChanged {
                resource,
                id,
                line_item: line,
                type_id,
                revision,
                custom,
            };
            veyndo_core::events::emit_as(&mut *tx, t, &kind, &e).await
        }
        Resource::Cart => {
            let e = veyndo_checkout::types::events::CustomFieldsChanged {
                resource,
                id,
                line_item: line,
                type_id,
                revision,
                custom,
            };
            veyndo_core::events::emit_as(&mut *tx, t, &kind, &e).await
        }
        Resource::Order => {
            let e = veyndo_orders::types::events::CustomFieldsChanged {
                resource,
                id,
                line_item: line,
                type_id,
                revision,
                custom,
            };
            veyndo_core::events::emit_as(&mut *tx, t, &kind, &e).await
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ValueQuery {
    line_item: Option<String>,
}

/// The custom values of one object (and its line items).
pub(crate) async fn get_values(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path((resource, id)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let r = Resource::parse(&resource)?;
    require(&h, r.read_rights())?;
    let mut tx = a.db.begin().await?;
    let v = current(&mut tx, r, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Object not found".into()))?;
    tx.rollback().await?;
    Ok(Json(json!({"resource": r.name(), "id": id, "custom": v})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ValueInput {
    /// The custom type; `null` removes the values.
    #[serde(rename = "type")]
    type_id: Option<String>,
    #[serde(default)]
    fields: Value,
    /// The revision the caller last read; absent or 0 when the object had none.
    revision: Option<i64>,
}

/// Sets (or removes) the custom values of one object or one of its line items at the revision the caller read.
pub(crate) async fn set_values(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path((resource, id)): Path<(String, String)>,
    Query(q): Query<ValueQuery>,
    Json(input): Json<ValueInput>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let r = Resource::parse(&resource)?;
    require(&h, r.read_rights())?;
    require(&h, r.write_rights())?;
    let line = q.line_item.as_deref();
    if line.is_some() && !r.has_line_items() {
        return Err(bad("Only carts and orders have line items"));
    }
    if line.is_some_and(|l| l.is_empty() || l.len() > 100) {
        return Err(bad("Invalid line item"));
    }
    let target = if line.is_some() {
        "line-item"
    } else {
        r.name()
    };
    let (main, locales) = languages(&a, &t).await?;
    let mut tx = a.db.begin().await?;
    let stored = current(&mut tx, r, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Object not found".into()))?;
    if let Some(l) = line {
        let items = match r {
            Resource::Cart => {
                veyndo_checkout::store::custom_values::cart_line_items(&mut tx, &t, &id).await?
            }
            _ => veyndo_orders::store::custom_values::order_line_items(&mut tx, &t, &id).await?,
        };
        if !items.iter().any(|i| i == l) {
            return Err(bad("The object has no such line item"));
        }
    }
    let mut doc: Stored = stored
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| bad("Stored custom values unreadable"))?
        .unwrap_or_default();
    let had = match line {
        Some(l) => doc
            .line_items
            .get(l)
            .and_then(|v| Stored::deserialize(v).ok())
            .and_then(|s| s.revision)
            .unwrap_or(0),
        None => doc.revision.unwrap_or(0),
    };
    if input.revision.unwrap_or(0) != had {
        return Err(conflict("The custom values changed; reload them"));
    }
    let next = match &input.type_id {
        None => None,
        Some(type_id) => {
            let row = custom_types::get(&mut tx, &t, type_id)
                .await?
                .ok_or(bad("Unknown custom type"))?;
            let d: Definition = serde_json::from_value(row.definition)
                .map_err(|_| bad("Stored type unreadable"))?;
            if !d.applies(target) {
                return Err(bad(format!(
                    "Custom type {type_id} does not apply to {target}"
                )));
            }
            let fields = d
                .values(
                    &input.fields,
                    Languages {
                        main: &main,
                        enabled: &locales,
                    },
                )
                .map_err(bad)?;
            Some(custom_fields::document(type_id, fields, had + 1).map_err(bad)?)
        }
    };
    let revision = had + 1;
    match (line, next) {
        (Some(l), next) => {
            match next {
                Some(n) => {
                    doc.line_items.insert(l.into(), n);
                }
                None => {
                    doc.line_items.remove(l);
                }
            }
            if doc.line_items.len() > MAX_LINE_ITEMS {
                return Err(bad(format!(
                    "At most {MAX_LINE_ITEMS} line items carry custom values"
                )));
            }
        }
        (None, Some(n)) => {
            let n: Stored = serde_json::from_value(n).map_err(|_| bad("Invalid custom values"))?;
            (doc.type_id, doc.fields, doc.revision) = (n.type_id, n.fields, n.revision);
        }
        (None, None) => (doc.type_id, doc.fields, doc.revision) = (None, None, None),
    }
    let doc = serde_json::to_value(&doc).map_err(|_| bad("Invalid custom values"))?;
    let empty = doc.as_object().is_none_or(Map::is_empty);
    if doc.to_string().len() > 4 * custom_fields::MAX_VALUE_BYTES {
        return Err(bad("Custom values of this object exceed 64 KiB"));
    }
    let saved = (!empty).then_some(&doc);
    store(&mut tx, r, &t, &id, saved).await?;
    let changed = Changed {
        id: &id,
        line,
        type_id: input.type_id.as_deref(),
        revision,
        custom: saved.cloned().unwrap_or(Value::Null),
    };
    emit(&mut tx, r, &t, changed).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"resource": r.name(), "id": id, "lineItem": line, "custom": saved, "revision": revision}),
    ))
}

/// A stored custom value document: the object's own values and those of its line items.
#[derive(Deserialize, Serialize, Default)]
struct Stored {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    type_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fields: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<i64>,
    #[serde(rename = "lineItems", default, skip_serializing_if = "Map::is_empty")]
    line_items: Map<String, Value>,
}

#[derive(Deserialize)]
pub(crate) struct SearchQuery {
    #[serde(rename = "type")]
    type_id: String,
    filter: String,
    #[serde(default)]
    after: String,
    limit: Option<i64>,
}

/// The objects whose indexed custom fields equal the filter, by id with a keyset cursor.
pub(crate) async fn search(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(resource): Path<String>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let r = Resource::parse(&resource)?;
    require(&h, r.read_rights())?;
    let limit = q.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) || q.after.len() > 254 {
        return Err(bad("Limit must be 1..200"));
    }
    let mut tx = a.db.begin().await?;
    let filter = custom_types::admit_filter(&mut tx, &t, r.name(), &q.type_id, &q.filter).await?;
    use veyndo_catalog::store::custom_values as catalog;
    let rows = match r {
        Resource::Product => {
            catalog::product_custom_page(&mut tx, &t, &filter, &q.after, limit + 1).await?
        }
        Resource::Variant => {
            catalog::variant_custom_page(&mut tx, &t, &filter, &q.after, limit + 1).await?
        }
        Resource::Category => {
            catalog::category_custom_page(&mut tx, &t, &filter, &q.after, limit + 1).await?
        }
        Resource::Customer => {
            veyndo_customers::store::custom_values::customer_custom_page(
                &mut tx,
                &t,
                &filter,
                &q.after,
                limit + 1,
            )
            .await?
        }
        Resource::Cart => {
            veyndo_checkout::store::custom_values::cart_custom_page(
                &mut tx,
                &t,
                &filter,
                &q.after,
                limit + 1,
            )
            .await?
        }
        Resource::Order => {
            veyndo_orders::store::custom_values::order_custom_page(
                &mut tx,
                &t,
                &filter,
                &q.after,
                limit + 1,
            )
            .await?
        }
    };
    tx.rollback().await?;
    let more = rows.len() > limit as usize;
    let elements = rows
        .iter()
        .take(limit as usize)
        .map(|(id, custom)| json!({"id": id, "custom": custom}))
        .collect::<Vec<_>>();
    let next = more
        .then(|| rows.get(limit as usize - 1).map(|(id, _)| id.clone()))
        .flatten();
    Ok(Json(
        json!({"elements": elements, "hasMore": more, "nextCursor": next}),
    ))
}

/// MCP input of the custom-field operations; each reuses its HTTP handler and checks.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ToolInput {
    resource: Option<String>,
    id: Option<String>,
    line_item: Option<String>,
    #[serde(rename = "type")]
    type_id: Option<String>,
    fields: Value,
    definition: Value,
    revision: Option<i64>,
    filter: Value,
    after: Option<String>,
    limit: Option<i64>,
}

/// The `merchant.custom.*` MCP operations.
pub(crate) async fn invoke(
    a: &crate::foundation::App,
    h: &RequestContext,
    name: &str,
    v: &Value,
) -> Result<Value> {
    let input: ToolInput =
        serde_json::from_value(v.clone()).map_err(|e| bad(format!("Invalid input: {e}")))?;
    let core = State(a.core.clone());
    let h = h.clone();
    let need = |s: &Option<String>, what: &str| s.clone().ok_or(bad(format!("{what} required")));
    let Json(out) = match name {
        "merchant.custom.types" => {
            list_types(
                core,
                h,
                Query(TypeQuery {
                    resource: input.resource,
                }),
            )
            .await?
        }
        "merchant.custom.type.save" => {
            let body = TypeInput {
                definition: input.definition.clone(),
                revision: input.revision,
                source: Some("mcp".into()),
            };
            match (input.id.clone(), input.revision) {
                (Some(id), Some(_)) => update_type(core, h, Path(id), Json(body)).await?,
                _ => create_type(core, h, Json(body)).await?,
            }
        }
        "merchant.custom.values" => {
            get_values(
                core,
                h,
                Path((need(&input.resource, "resource")?, need(&input.id, "id")?)),
            )
            .await?
        }
        "merchant.custom.values.set" => {
            let body = ValueInput {
                type_id: input.type_id.clone(),
                fields: input.fields.clone(),
                revision: input.revision,
            };
            set_values(
                core,
                h,
                Path((need(&input.resource, "resource")?, need(&input.id, "id")?)),
                Query(ValueQuery {
                    line_item: input.line_item.clone(),
                }),
                Json(body),
            )
            .await?
        }
        "merchant.custom.search" => {
            let q = SearchQuery {
                type_id: need(&input.type_id, "type")?,
                filter: input.filter.to_string(),
                after: input.after.clone().unwrap_or_default(),
                limit: input.limit,
            };
            search(core, h, Path(need(&input.resource, "resource")?), Query(q)).await?
        }
        _ => return Err(bad("Unknown custom field operation")),
    };
    Ok(out)
}
