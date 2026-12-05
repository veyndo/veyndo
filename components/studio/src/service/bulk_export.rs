//! Bulk exports on the catalogue import worker lane: each step leases the least recently advanced job, rechecks its creator's current rights, reads one bounded keyset page through the owning component and commits the encoded chunk with the cursor and counts, so a restart resumes after the last committed batch.
use crate::store::bulk_exports::{self as jobs, Batch, Export};
use serde_json::Value;
use veyndo_core::{RequestContext, Result, State, uid};
use veyndo_runtime::tenant_scope::{self, Scope};

/// Rows per batch: one keyset page, one chunk, one transaction.
pub const BATCH: i64 = 500;
/// Queued or running exports per shop.
pub const MAX_ACTIVE: i64 = 3;
/// The exportable resources.
pub const RESOURCES: [&str; 5] = ["products", "variants", "categories", "customers", "orders"];

/// The rights the creator must hold, at creation and before every batch and download.
pub fn rights(resource: &str) -> &'static [&'static str] {
    match resource {
        "customers" => &["customers.read", "customers.pii"],
        "orders" => &["orders.read", "customers.pii"],
        _ => &["catalog.read"],
    }
}

/// The custom-type resource a filter applies to.
pub fn custom_resource(resource: &str) -> &'static str {
    match resource {
        "products" => "product",
        "variants" => "variant",
        "categories" => "category",
        "customers" => "customer",
        _ => "order",
    }
}

/// CSV columns in order; nested values are written as JSON.
pub fn columns(resource: &str) -> &'static [&'static str] {
    match resource {
        "products" => &[
            "id",
            "productNumber",
            "name",
            "description",
            "category",
            "active",
            "price",
            "taxRate",
            "listPrice",
            "stock",
            "minPurchase",
            "purchaseSteps",
            "maxPurchase",
            "deliveryDays",
            "properties",
            "media",
            "extra",
            "revision",
            "createdAt",
            "custom",
        ],
        "variants" => &[
            "id",
            "parentId",
            "productNumber",
            "name",
            "active",
            "price",
            "taxRate",
            "listPrice",
            "stock",
            "options",
            "properties",
            "media",
            "revision",
            "createdAt",
            "custom",
        ],
        "categories" => &["id", "parentId", "position", "data", "revision", "custom"],
        "customers" => &[
            "id",
            "customerNumber",
            "email",
            "company",
            "group",
            "profile",
            "active",
            "salesChannelId",
            "languageId",
            "createdAt",
            "lastLogin",
            "revision",
            "custom",
        ],
        _ => &["id", "cartId", "createdAt", "order", "custom"],
    }
}

/// One CSV field: quoted when needed; a leading formula character is neutralized for spreadsheets.
fn field(v: &Value) -> String {
    let raw = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let raw = if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) && !matches!(v, Value::Number(_))
    {
        format!("'{raw}")
    } else {
        raw
    };
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw
    }
}

/// Encodes one page; the first CSV chunk starts with the header.
pub fn encode(resource: &str, format: &str, first: bool, docs: &[Value]) -> String {
    let mut out = String::new();
    if format == "csv" {
        let cols = columns(resource);
        if first {
            out.push_str(&cols.join(","));
            out.push_str("\r\n");
        }
        for d in docs {
            out.push_str(
                &cols
                    .iter()
                    .map(|c| field(&d[*c]))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push_str("\r\n");
        }
    } else {
        for d in docs {
            out.push_str(&d.to_string());
            out.push('\n');
        }
    }
    out
}

/// Whether the member still holds every right the resource requires.
pub async fn permitted(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    actor: &str,
    resource: &str,
) -> Result<bool> {
    let Some(m) = veyndo_identity::store::job_members::membership(conn, tenant, actor).await?
    else {
        return Ok(false);
    };
    let mut h = RequestContext::new();
    h.principal.user = Some(actor.to_owned());
    h.principal.role = Some(m.role);
    h.principal.permissions = (!m.permissions.is_null()).then(|| m.permissions.to_string());
    Ok(rights(resource)
        .iter()
        .all(|r| veyndo_identity::domain::permissions::allowed(&h, r)))
}

/// Reads one keyset page through the owning component.
async fn page(conn: &mut sqlx::PgConnection, job: &Export) -> Result<Vec<(String, Value)>> {
    let after = job.cursor.as_deref().unwrap_or("");
    let custom = job.filter.get("custom").filter(|v| v.is_object());
    let t = job.tenant.as_str();
    Ok(match job.resource.as_str() {
        "products" => veyndo_catalog::store::export_pages::products(conn, t, after, BATCH, custom)
            .await?
            .into_iter()
            .map(|r| (r.id, r.doc))
            .collect(),
        "variants" => veyndo_catalog::store::export_pages::variants(conn, t, after, BATCH, custom)
            .await?
            .into_iter()
            .map(|r| (r.id, r.doc))
            .collect(),
        "categories" => {
            veyndo_catalog::store::export_pages::categories(conn, t, after, BATCH, custom)
                .await?
                .into_iter()
                .map(|r| (r.id, r.doc))
                .collect()
        }
        "customers" => {
            veyndo_customers::store::export_pages::customers(conn, t, after, BATCH, custom)
                .await?
                .into_iter()
                .map(|r| (r.id, r.doc))
                .collect()
        }
        _ => veyndo_orders::store::export_pages::orders(conn, t, after, BATCH, custom)
            .await?
            .into_iter()
            .map(|r| (r.id, r.doc))
            .collect(),
    })
}

/// Advances one batch of one job.
async fn step(a: &State, job: &Export, lease: &str) -> Result<()> {
    let mut tx = a.db.begin().await?;
    if !permitted(&mut tx, &job.tenant, &job.actor, &job.resource).await? {
        jobs::fail(
            &mut tx,
            &job.tenant,
            &job.id,
            lease,
            "The export's creator no longer holds the rights to read this resource",
        )
        .await?;
        return Ok(tx.commit().await?);
    }
    let rows = page(&mut tx, job).await?;
    let done = (rows.len() as i64) < BATCH;
    let docs: Vec<Value> = rows.iter().map(|(_, d)| d.clone()).collect();
    let body = encode(
        &job.resource,
        &job.format,
        job.chunks == 0 && job.cursor.is_none(),
        &docs,
    );
    let advanced = jobs::advance(
        &mut tx,
        &job.tenant,
        &job.id,
        lease,
        Batch {
            rows: rows.len() as i32,
            body: &body,
            cursor: rows.last().map(|(id, _)| id.as_str()),
            done,
        },
    )
    .await?;
    if advanced {
        tx.commit().await?;
    }
    Ok(())
}

/// One worker step; false when no export was runnable.
pub async fn once(a: &State) -> Result<bool> {
    let lease = uid();
    let leased = tenant_scope::scoped(Scope::System, async {
        let mut tx = a.db.begin().await?;
        let job = jobs::lease(&mut tx, &lease).await?;
        if job.is_none() {
            jobs::expire(&mut tx).await?;
        }
        tx.commit().await?;
        Result::Ok(job)
    })
    .await?;
    let Some(job) = leased else {
        return Ok(false);
    };
    let scope = Scope::Actor {
        tenant: job.tenant.clone(),
        actor: job.actor.clone(),
    };
    let result = tenant_scope::scoped(scope.clone(), step(a, &job, &lease)).await;
    tenant_scope::scoped(scope, async {
        let mut tx = a.db.begin().await?;
        jobs::release(&mut tx, &job.tenant, &job.id, &lease, result.is_err()).await?;
        tx.commit().await?;
        Result::Ok(())
    })
    .await?;
    result.map(|_| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn csv_quotes_neutralizes_formulas_and_writes_the_header_once() {
        let docs = [
            json!({"id":"a,b","cartId":"=HYPERLINK(1)","createdAt":null,"order":{"x":1},"custom":"say \"hi\""}),
        ];
        let first = encode("orders", "csv", true, &docs);
        assert!(first.starts_with("id,cartId,createdAt,order,custom\r\n"));
        assert!(first.contains("\"a,b\",'=HYPERLINK(1),,\"{\"\"x\"\":1}\",\"say \"\"hi\"\"\""));
        assert!(!encode("orders", "csv", false, &docs).starts_with("id,"));
        assert_eq!(encode("orders", "ndjson", true, &docs).lines().count(), 1);
    }

    #[test]
    fn personal_data_requires_pii_rights() {
        assert!(rights("orders").contains(&"customers.pii"));
        assert!(rights("customers").contains(&"customers.pii"));
        assert_eq!(rights("products"), &["catalog.read"]);
    }
}
