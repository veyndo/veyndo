//! The named inputs of a shop: put in place for a definition that names them, added when a save names a value, and emptied when they hold the address of a person who is forgotten.
use crate::domain::inputs::{self, Input, Inputs};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::{Result, bad};

/// The most inputs one shop keeps.
const LIMIT: usize = 500;

/// Every input of the shop.
pub async fn of_shop(conn: &mut PgConnection, tenant: &str) -> Result<Inputs> {
    let rows = sqlx::query!(
        "SELECT id,data FROM automation_inputs WHERE tenant=$1",
        tenant
    )
    .fetch_all(conn)
    .await?;
    rows.into_iter()
        .map(|row| Ok((row.id, Input::read(&row.data)?)))
        .collect()
}

/// The inputs a definition names, as far as the shop has them; without a name nothing is read.
async fn for_definition(
    conn: &mut PgConnection,
    tenant: &str,
    definition: &Value,
) -> Result<Inputs> {
    if inputs::named(definition)?.is_empty() {
        return Ok(Inputs::new());
    }
    of_shop(conn, tenant).await
}

/// Puts the values of the shop in place and returns the names that have none.
pub async fn resolve(
    conn: &mut PgConnection,
    tenant: &str,
    definition: &mut Value,
) -> Result<BTreeSet<String>> {
    let values = for_definition(conn, tenant, definition).await?;
    Ok(inputs::resolve(definition, &values))
}

/// The definition as it can be checked before every input has a value.
pub async fn filled(conn: &mut PgConnection, tenant: &str, definition: &Value) -> Result<Value> {
    let values = for_definition(conn, tenant, definition).await?;
    inputs::agree(&inputs::named(definition)?, &values)?;
    Ok(inputs::filled(definition, &values))
}

/// An input a save has just added.
pub struct Added {
    pub id: String,
    pub input: Input,
}

/// Names the shop-specific values a definition spells out and adds what is new to the shop: such a value under its
/// name, and a name the shop does not know yet without a value.
pub async fn adopt(
    conn: &mut PgConnection,
    tenant: &str,
    definition: &mut Value,
) -> Result<Vec<Added>> {
    let known = of_shop(&mut *conn, tenant).await?;
    let stated = inputs::named(definition)?;
    inputs::agree(&stated, &known)?;
    let unknown = stated
        .into_iter()
        .filter(|(name, _)| !known.contains_key(name))
        .map(|(name, kind)| (name, Input { kind, value: None }));
    let mut all: Inputs = known.clone();
    all.extend(unknown);
    let named = inputs::name_literals(definition, &all);
    all.extend(named);
    if all.len() > LIMIT {
        return Err(bad(format!("A shop keeps at most {LIMIT} named inputs")));
    }
    let mut added = Vec::new();
    for (id, input) in all {
        if known.contains_key(&id) {
            continue;
        }
        sqlx::query!(
            "INSERT INTO automation_inputs(tenant,id,data) VALUES($1,$2,$3)",
            tenant,
            id,
            json!(input)
        )
        .execute(&mut *conn)
        .await?;
        added.push(Added { id, input });
    }
    Ok(added)
}

/// Refuses a definition that names an input the shop does not have, so a release takes both.
pub async fn require(conn: &mut PgConnection, tenant: &str, definition: &Value) -> Result<()> {
    let known = for_definition(conn, tenant, definition).await?;
    let stated: BTreeMap<_, _> = inputs::named(definition)?;
    inputs::agree(&stated, &known)?;
    let absent: Vec<&str> = stated
        .keys()
        .map(String::as_str)
        .filter(|name| !known.contains_key(*name))
        .collect();
    if absent.is_empty() {
        return Ok(());
    }
    Err(bad(format!(
        "This shop has no input {}; publish it as well",
        absent.join(", ")
    )))
}

/// Takes the address of a person out of every input and returns the names of those that held it. An input without
/// another address is left without a value, so what names it stops and says so.
pub async fn forget(conn: &mut PgConnection, tenant: &str, address: &str) -> Result<Vec<String>> {
    let rows = sqlx::query!(
        r#"SELECT id,data FROM automation_inputs
           WHERE tenant=$1 AND strpos(replace(lower(data->>'value'),'%40','@'),lower($2))>0 FOR UPDATE"#,
        tenant,
        address
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut held = Vec::new();
    for row in rows {
        let Some(input) = inputs::without_address(&Input::read(&row.data)?, address) else {
            continue;
        };
        sqlx::query!(
            "UPDATE automation_inputs SET data=$3,revision=revision+1 WHERE tenant=$1 AND id=$2",
            tenant,
            row.id,
            json!(input)
        )
        .execute(&mut *conn)
        .await?;
        held.push(row.id);
    }
    Ok(held)
}

/// The flows of the shop that name an input, with every value of the shop or a stand-in in place.
pub async fn flows_naming(
    conn: &mut PgConnection,
    tenant: &str,
    input: &str,
) -> Result<Vec<Value>> {
    let values = of_shop(&mut *conn, tenant).await?;
    let flows = sqlx::query_scalar!("SELECT data FROM commerce_flows WHERE tenant=$1", tenant)
        .fetch_all(conn)
        .await?;
    Ok(flows
        .into_iter()
        .filter(|flow| inputs::names(flow, input))
        .map(|flow| inputs::filled(&flow, &values))
        .collect())
}
