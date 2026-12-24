//! Merchant-managed firms, unit hierarchies, employee grants and tenant-bound catalogs with optimistic revisions. Member contacts and customer existence come from the records port, settings from the shop store.
use crate::ports::records;
use crate::types::events::{EmployeeChanged, OrganizationChanged};
use crate::types::model::{Company, Member, Unit};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::document::{lenient, view};
use veyndo_core::store::purchase_limits::{self, company_unit_limit};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};
use veyndo_shop::types::settings::MAX_NET_DAYS;
/// The shop's companies by id as list rows (at most 100).
pub async fn list(a: &State, t: &str) -> Result<Vec<Value>> {
    let companies=sqlx::query!("SELECT id,data,revision,created_at::text AS created FROM b2b_companies WHERE tenant=$1 ORDER BY id LIMIT 100", t).fetch_all(&a.db).await?;
    Ok(companies.iter().map(|r|json!({"id":r.id.clone(),"data":r.data.clone(),"revision":r.revision.clone(),"createdAt":r.created.clone()})).collect())
}
pub async fn detail(a: &State, t: &str, id: &str) -> Result<Value> {
    let company = sqlx::query!(
        "SELECT data,revision FROM b2b_companies WHERE tenant=$1 AND id=$2",
        t,
        id
    )
    .fetch_optional(&a.db)
    .await?
    .ok_or(Error(StatusCode::NOT_FOUND, "Company not found".into()))?;
    let units=sqlx::query!("SELECT id,parent_id,data,revision FROM b2b_units WHERE tenant=$1 AND company_id=$2 ORDER BY id LIMIT 100", t, id).fetch_all(&a.db).await?;
    // Every member references an existing customer (foreign key), so joining the contacts afterwards keeps the joined rows.
    let members=sqlx::query!("SELECT m.unit_id,m.customer_id,m.data,m.revision FROM b2b_members m JOIN b2b_units u ON u.tenant=m.tenant AND u.id=m.unit_id WHERE m.tenant=$1 AND u.company_id=$2 ORDER BY m.unit_id,m.customer_id LIMIT 500", t, id).fetch_all(&a.db).await?;
    let ids = members
        .iter()
        .map(|m| m.customer_id.clone())
        .collect::<Vec<_>>();
    let contacts = records()?.contacts(a, t, &ids).await?;
    let members = members
        .into_iter()
        .filter_map(|m| {
            let contact = contacts.iter().find(|c| c.id == m.customer_id)?;
            Some(json!({"unitId":m.unit_id,"customerId":m.customer_id,"data":m.data,"revision":m.revision,"email":contact.email,"profile":contact.profile}))
        })
        .collect::<Vec<_>>();
    let catalog=sqlx::query!("SELECT b.unit_id,b.product_id FROM b2b_catalog b JOIN b2b_units u ON u.tenant=b.tenant AND u.id=b.unit_id WHERE b.tenant=$1 AND u.company_id=$2 ORDER BY b.unit_id,b.product_id LIMIT 100000", t, id).fetch_all(&a.db).await?;
    Ok(
        json!({"id":id,"data":company.data.clone(),"revision":company.revision.clone(),"units":units.iter().map(|r|json!({"id":r.id.clone(),"parentId":r.parent_id.clone(),"catalogIds":catalog.iter().filter(|c|c.unit_id==r.id).map(|c|c.product_id.clone()).collect::<Vec<_>>(),"data":r.data.clone(),"revision":r.revision.clone()})).collect::<Vec<_>>(),"members":members}),
    )
}
pub fn name(
    values: &HashMap<String, String>,
    settings: &veyndo_shop::types::settings::Settings,
) -> Result<()> {
    if values.is_empty()
        || values.len() > 100
        || values.iter().any(|(k, v)| {
            v.len() > 200
                || v.trim().is_empty()
                || !settings
                    .locales
                    .iter()
                    .any(|l| l == k || l.split('-').next() == Some(k.as_str()))
        })
        || !values.keys().any(|k| {
            k == &settings.main_locale || settings.main_locale.split('-').next() == Some(k.as_str())
        })
    {
        return Err(bad(
            "Company/unit name needs the shop main language; use enabled languages only",
        ));
    }
    Ok(())
}
pub async fn save(a: &State, h: &RequestContext, op: &str, v: &Value) -> Result<Value> {
    let t = veyndo_identity::merchant(h)?;
    veyndo_identity::permit(h, "b2b.manage")?;
    let mut tx = a.db.begin().await?;
    veyndo_core::store::history_context::context(&mut tx, h, "b2b.organization").await?;
    let result = save_tx(&mut tx, &t, op, v).await?;
    tx.commit().await?;
    Ok(result)
}
/// A company or unit save: its ID, the revision it was edited at, its fields and, for a unit, its place.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrganizationSave {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    data: Value,
    #[serde(deserialize_with = "lenient")]
    company_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    parent_id: Option<String>,
}

/// An employee policy save for one customer in one unit.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MembershipSave {
    #[serde(deserialize_with = "lenient")]
    unit_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    customer_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    data: Value,
}

/// Shared validated writer for HTTP, history restore and selective staging publication.
pub async fn save_tx(conn: &mut sqlx::PgConnection, t: &str, op: &str, v: &Value) -> Result<Value> {
    let input: OrganizationSave = view(v);
    let id = input
        .id
        .as_deref()
        .filter(|s| veyndo_app_model::declarations::identifier(s))
        .ok_or(bad("Valid company/unit ID required"))?;
    let expected = input
        .revision
        .filter(|n| *n >= 0)
        .ok_or(bad("Expected revision required (zero creates)"))?;
    let settings = veyndo_shop::domain::defaults::decode(
        veyndo_shop::store::settings::basis_for_update(conn, t).await?,
    )?;
    let data = if op == "company.save" {
        let company: Company = serde_json::from_value(input.data.clone())
            .map_err(|_| bad("Invalid company fields"))?;
        name(&company.name, &settings)?;
        if company.vat_id.len() > 100 || company.external_id.len() > 100 {
            return Err(bad("Company identifiers are too long"));
        }
        if company
            .payment_net_days
            .is_some_and(|days| days > MAX_NET_DAYS)
        {
            return Err(bad("The payment term of a company is 0 to 365 days"));
        }
        json!(company)
    } else {
        let unit: Unit =
            serde_json::from_value(input.data.clone()).map_err(|_| bad("Invalid unit fields"))?;
        unit.validate()?;
        name(&unit.name, &settings)?;
        settings.currencies.selected(&unit.currency)?;
        if unit
            .allowed_shipping
            .iter()
            .any(|id| !settings.shipping.iter().any(|m| &m.id == id))
            || unit
                .allowed_payments
                .iter()
                .any(|id| !settings.payments.iter().any(|m| &m.id == id))
        {
            return Err(bad("Unit references unknown shipping/payment methods"));
        }
        json!(unit)
    };
    let table = if op == "company.save" {
        "b2b_companies"
    } else {
        "b2b_units"
    };
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        format!("b2b:{t}:{table}:{id}")
    )
    .execute(&mut *conn)
    .await?;
    // Serialize hierarchy changes for the whole company before taking unit row locks.
    // Per-unit locks alone permit two concurrent edits to introduce a cycle.
    if op == "unit.save" {
        let company = input.company_id.as_deref().ok_or(bad("Company required"))?;
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            format!("b2b:hierarchy:{t}:{company}")
        )
        .execute(&mut *conn)
        .await?;
    }
    let current = if op == "company.save" {
        sqlx::query_scalar!(
            "SELECT revision FROM b2b_companies WHERE tenant=$1 AND id=$2 FOR UPDATE",
            t,
            id
        )
        .fetch_optional(&mut *conn)
        .await?
    } else {
        sqlx::query_scalar!(
            "SELECT revision FROM b2b_units WHERE tenant=$1 AND id=$2 FOR UPDATE",
            t,
            id
        )
        .fetch_optional(&mut *conn)
        .await?
    };
    if current.unwrap_or(0) != expected {
        return Err(conflict("Company/unit changed; reload before saving"));
    }
    if op == "company.save" {
        sqlx::query!("INSERT INTO b2b_companies(tenant,id,data) VALUES($1,$2,$3) ON CONFLICT(tenant,id) DO UPDATE SET data=excluded.data,revision=b2b_companies.revision+1", t, id, data).execute(&mut *conn).await?;
    } else {
        let company = input.company_id.as_deref().ok_or(bad("Company required"))?;
        let parent = input.parent_id.as_deref();
        let exists: bool = sqlx::query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM b2b_companies WHERE tenant=$1 AND id=$2) AS "v!""#,
            t,
            company
        )
        .fetch_one(&mut *conn)
        .await?;
        if !exists {
            return Err(Error(StatusCode::NOT_FOUND, "Company not found".into()));
        }
        if let Some(parent) = parent {
            let valid:bool=sqlx::query_scalar!(r#"WITH RECURSIVE ancestors AS (SELECT id,parent_id FROM b2b_units WHERE tenant=$1 AND company_id=$2 AND id=$3 UNION ALL SELECT u.id,u.parent_id FROM b2b_units u JOIN ancestors a ON u.id=a.parent_id WHERE u.tenant=$1 AND u.company_id=$2) SELECT EXISTS(SELECT 1 FROM ancestors) AND NOT EXISTS(SELECT 1 FROM ancestors WHERE id=$4) AS "v!""#, t, company, parent, id).fetch_one(&mut *conn).await?;
            if !valid {
                return Err(bad(
                    "Unit parent is missing, belongs to another company or creates a cycle",
                ));
            }
        }
        // Currency/period changes cannot erase already reserved spending. Cancel/release or use a new unit.
        let budget: BudgetTerms = view(&data);
        let changed:bool=sqlx::query_scalar!(r#"SELECT EXISTS(SELECT 1 FROM b2b_units u WHERE u.tenant=$1 AND u.id=$2 AND (u.data->>'currency' IS DISTINCT FROM $3::text OR u.data->>'budgetPeriod' IS DISTINCT FROM $4::text)) AS "v!""#, t, id, budget.currency.as_str(), budget.budget_period.as_str()).fetch_one(&mut *conn).await?;
        if changed && purchase_limits::used(conn, t, &company_unit_limit(id)).await? {
            return Err(conflict(
                "Currency and budget period cannot change while spending allocations remain active",
            ));
        }
        // Existing units cannot move companies: historical grants/approvals remain bound to their owner.
        let previous: Option<String> = sqlx::query_scalar!(
            "SELECT company_id FROM b2b_units WHERE tenant=$1 AND id=$2",
            t,
            id
        )
        .fetch_optional(&mut *conn)
        .await?;
        if previous.as_deref().is_some_and(|p| p != company) {
            return Err(bad("A purchasing unit cannot move to another company"));
        }
        sqlx::query!("INSERT INTO b2b_units(tenant,id,company_id,parent_id,data) VALUES($1,$2,$3,$4,$5) ON CONFLICT(tenant,id) DO UPDATE SET parent_id=excluded.parent_id,data=excluded.data,revision=b2b_units.revision+1", t, id, company, parent, data).execute(&mut *conn).await?;
    }
    let changed = OrganizationChanged {
        id,
        kind: table,
        revision: expected + 1,
    };
    event(conn, t, &changed).await?;
    Ok(json!({"id":id,"revision":expected+1}))
}
pub async fn member(a: &State, h: &RequestContext, v: &Value) -> Result<Value> {
    let t = veyndo_identity::merchant(h)?;
    veyndo_identity::permit(h, "b2b.manage")?;
    veyndo_identity::permit(h, "customers.write")?;
    let mut tx = a.db.begin().await?;
    veyndo_core::store::history_context::context(&mut tx, h, "b2b.membership").await?;
    let result = member_tx(&mut tx, &t, v).await?;
    tx.commit().await?;
    Ok(result)
}
pub async fn member_tx(conn: &mut sqlx::PgConnection, t: &str, v: &Value) -> Result<Value> {
    let input: MembershipSave = view(v);
    let unit = input.unit_id.as_deref().ok_or(bad("Unit required"))?;
    let customer = input
        .customer_id
        .as_deref()
        .ok_or(bad("Customer required"))?;
    let expected = input.revision.ok_or(bad("Revision required"))?;
    let member: Member =
        serde_json::from_value(input.data).map_err(|_| bad("Invalid employee policy"))?;
    member.validate()?;
    let found: Option<String> = sqlx::query_scalar!(
        "SELECT id FROM b2b_units WHERE tenant=$1 AND id=$2 FOR UPDATE",
        t,
        unit
    )
    .fetch_optional(&mut *conn)
    .await?;
    let exists = records()?.customer_exists(conn, t, customer).await?;
    if found.is_none() || !exists {
        return Err(Error(
            StatusCode::NOT_FOUND,
            "Unit or customer not found".into(),
        ));
    }
    let current:Option<i64>=sqlx::query_scalar!("SELECT revision FROM b2b_members WHERE tenant=$1 AND unit_id=$2 AND customer_id=$3 FOR UPDATE", t, unit, customer).fetch_optional(&mut *conn).await?;
    if current.unwrap_or(0) != expected {
        return Err(conflict("Employee grant changed; reload before saving"));
    }
    sqlx::query!("INSERT INTO b2b_members(tenant,unit_id,customer_id,data) VALUES($1,$2,$3,$4) ON CONFLICT(tenant,unit_id,customer_id) DO UPDATE SET data=excluded.data,revision=b2b_members.revision+1", t, unit, customer, json!(member)).execute(&mut *conn).await?;
    let changed = EmployeeChanged {
        unit_id: unit,
        customer_id: customer,
        revision: expected + 1,
    };
    event(conn, t, &changed).await?;
    Ok(json!({"revision":expected+1}))
}
/// Ends every membership of a customer; the rows stay because approvals and quotes refer to them.
pub async fn leave(conn: &mut sqlx::PgConnection, t: &str, customer: &str) -> Result<()> {
    let left = sqlx::query!(
        r#"UPDATE b2b_members SET data=jsonb_set(data,'{active}','false'),revision=revision+1 WHERE tenant=$1 AND customer_id=$2 AND data->>'active' IS DISTINCT FROM 'false' RETURNING unit_id AS "unit_id!",revision AS "revision!""#,
        t,
        customer
    )
    .fetch_all(&mut *conn)
    .await?;
    for membership in left {
        let changed = EmployeeChanged {
            unit_id: &membership.unit_id,
            customer_id: customer,
            revision: membership.revision,
        };
        event(&mut *conn, t, &changed).await?;
    }
    Ok(())
}
/// Publishes a b2b event in the caller's transaction.
pub async fn event<E: veyndo_core::events::Event>(
    conn: &mut sqlx::PgConnection,
    t: &str,
    event: &E,
) -> Result<()> {
    veyndo_core::events::emit(conn, t, event).await
}

/// The budget terms of a unit that reserved spending fixes.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct BudgetTerms {
    currency: Value,
    budget_period: Value,
}
