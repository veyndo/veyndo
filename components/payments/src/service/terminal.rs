//! Provider-neutral card terminals: readers registered at a POS channel's provider account, and the in-person payment steps (collect on a reader, cancel the reader action) as durable jobs of the sale's attempt; capture, refund and void stay the ledger's ordinary operations.
use crate::domain::disputes::opaque;
use crate::ports::Gateway;
use crate::service::account_rpc::{self, Bound};
use crate::store::{attempts, commands, terminal_readers as store};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};
use veyndo_identity::{merchant, permit};

/// A reader as the provider reports it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reader {
    pub id: String,
    pub label: String,
    pub device_type: String,
    pub status: String,
    #[serde(default)]
    pub serial_number: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
}

impl Reader {
    pub fn validate(&self) -> Result<()> {
        if !opaque(&self.id)
            || self.label.is_empty()
            || self.label.chars().count() > 100
            || self.device_type.is_empty()
            || self.device_type.len() > 64
            || !["online", "offline"].contains(&self.status.as_str())
            || self
                .serial_number
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.len() > 64)
            || self.location.as_ref().is_some_and(|s| s.len() > 100)
        {
            return Err(bad("Invalid provider reader"));
        }
        Ok(())
    }
}

/// The provider's answer naming one reader.
#[derive(Deserialize)]
struct OneReader {
    reader: Reader,
}

/// The provider's reader list.
#[derive(Deserialize)]
struct Readers {
    readers: Vec<Reader>,
}

/// The JSON fields of a reader command.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReaderInput {
    #[serde(deserialize_with = "lenient")]
    registration_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    location: Option<String>,
    #[serde(deserialize_with = "lenient")]
    reader_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
}

async fn account(a: &State, t: &str, channel: &str) -> Result<Bound> {
    account_rpc::one(a, t, "terminal", None, Some(channel)).await
}

fn project(r: &store::Row) -> Value {
    json!({"id":r.id,"label":r.label,"deviceType":r.device_type,"status":r.status,"serialNumber":r.serial_number,"provider":r.provider,"channel":r.channel,"updatedAt":r.updated_at})
}

/// The channel's readers; with `refresh` the provider's list updates their status first.
pub async fn readers(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    channel: &str,
    refresh: bool,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "pos.use")?;
    if refresh {
        let b = account(a, &t, channel).await?;
        let answer = account_rpc::call(
            gateway,
            &t,
            &b,
            "terminal",
            "list_readers",
            &veyndo_core::uid(),
            &json!({}),
        )
        .await?;
        let list: Readers =
            serde_json::from_value(answer).map_err(|_| bad("Invalid provider readers"))?;
        if list.readers.len() > 100 {
            return Err(bad("Too many readers"));
        }
        let mut tx = a.db.begin().await?;
        for r in &list.readers {
            r.validate()?;
            store::observe(&mut tx, &t, &b, &r.id, &r.status).await?;
        }
        tx.commit().await?;
    }
    let rows = store::list(&a.db, &t, channel).await?;
    Ok(json!({"readers":rows.iter().map(project).collect::<Vec<_>>()}))
}

/// Registers a reader with its pairing code at the channel's provider account.
pub async fn register(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    channel: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "pos.use")?;
    permit(h, "payments.manage")?;
    let args: ReaderInput = view(input);
    let code = args
        .registration_code
        .filter(|c| !c.is_empty() && c.len() <= 64)
        .ok_or(bad("Registration code required"))?;
    let label = args
        .label
        .filter(|l| !l.trim().is_empty() && l.chars().count() <= 100)
        .ok_or(bad("Reader label required"))?;
    let key = args
        .request_key
        .filter(|k| (8..=128).contains(&k.len()))
        .ok_or(bad("requestKey required"))?;
    let b = account(a, &t, channel).await?;
    let answer = account_rpc::call(
        gateway,
        &t,
        &b,
        "terminal",
        "register_reader",
        &key,
        &json!({"registrationCode":code,"label":label,"location":args.location}),
    )
    .await?;
    let one: OneReader =
        serde_json::from_value(answer).map_err(|_| bad("Invalid provider reader"))?;
    one.reader.validate()?;
    let mut tx = a.db.begin().await?;
    let row = store::register(&mut tx, &t, &b, &one.reader).await?;
    tx.commit().await?;
    Ok(project(&row))
}

/// Removes a reader at the provider and from the channel.
pub async fn remove(
    gateway: &dyn Gateway,
    a: &State,
    h: &RequestContext,
    channel: &str,
    input: &Value,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "pos.use")?;
    permit(h, "payments.manage")?;
    let args: ReaderInput = view(input);
    let id = args.reader_id.ok_or(bad("readerId required"))?;
    let key = args
        .request_key
        .filter(|k| (8..=128).contains(&k.len()))
        .ok_or(bad("requestKey required"))?;
    let r = store::get(&a.db, &t, &id)
        .await?
        .filter(|r| r.channel == channel)
        .ok_or(Error(StatusCode::NOT_FOUND, "Reader not found".into()))?;
    let b = account(a, &t, channel).await?;
    let answer = account_rpc::call(
        gateway,
        &t,
        &b,
        "terminal",
        "remove_reader",
        &key,
        &json!({"readerId":r.reader_ref}),
    )
    .await?;
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Removed {
        #[serde(deserialize_with = "lenient")]
        removed: Option<bool>,
        #[serde(deserialize_with = "lenient")]
        reader_id: Option<String>,
    }
    let removed: Removed = view(&answer);
    if removed.removed != Some(true) || removed.reader_id.as_deref() != Some(&r.reader_ref) {
        return Err(bad("Provider did not confirm reader removal"));
    }
    let mut tx = a.db.begin().await?;
    store::remove(&mut tx, &t, &id).await?;
    tx.commit().await?;
    Ok(json!({"id":id,"removed":true}))
}

/// Queues `terminal_collect` (present the sale's amount on the reader) or `terminal_cancel` for a sale's attempt.
pub async fn command(
    a: &State,
    h: &RequestContext,
    attempt: &str,
    op: &str,
    reader: &str,
    key: &str,
) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "pos.use")?;
    if !["terminal_collect", "terminal_cancel"].contains(&op) {
        return Err(bad("Unknown terminal operation"));
    }
    let p = attempts::find(&a.db, &t, attempt)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Payment not found".into()))?;
    let ctx = p.ctx();
    if !ctx.can("terminal") || ctx.checkout != "terminal" {
        return Err(bad("Payment method is not a card terminal"));
    }
    if !["pending", "ready"].contains(&p.state.as_str()) {
        return Err(conflict("Payment is no longer waiting for the card"));
    }
    let r = store::get(&a.db, &t, reader)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Reader not found".into()))?;
    if r.removed
        || r.provider != p.provider
        || r.environment != p.environment
        || Some(r.account_ref.as_str()) != ctx.account_ref.as_str()
        || Some(r.channel.as_str()) != ctx.channel.as_str()
    {
        return Err(bad("Reader belongs to another account or register"));
    }
    commands::enqueue(a, h, attempt, op, key, &json!({"readerId":r.reader_ref})).await
}

/// The operations a terminal attempt admits in the durable job ledger.
pub const OPERATIONS: [&str; 2] = ["terminal_collect", "terminal_cancel"];
