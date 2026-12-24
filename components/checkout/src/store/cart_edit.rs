//! Optimistic cart edits: normalized quantities, the expected revision, an optional review fingerprint and the locked write.
use crate::domain::cart_quote::normalized_quantity;
use crate::ports::policy;
use crate::ports::procurement::guard_conn;
use crate::ports::{CartEdits, Quotes};
use crate::store::cart_load;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use veyndo_core::document::view;
use veyndo_core::{RequestContext, Result, State, bad, conflict};
use veyndo_shop::domain::cart_lines::validate as validate_items;
use veyndo_shop::service::language::language_context;
use veyndo_shop::service::read_cache::settings;
use veyndo_shop::types::cart::{Item, StoredCart};

/// One edit of the request's cart; everything but the lines is optional.
#[derive(Default)]
pub struct Edit<'a> {
    pub items: Vec<Item>,
    pub expected: Option<i64>,
    pub buyer: Option<Option<Value>>,
    pub currency: Option<&'a str>,
    pub review: Option<&'a str>,
}

/// The fingerprint of a reviewed quote: a precondition for a conditional edit, never a credential or a source of prices.
/// The quote parts a cart review digest binds.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ReviewedParts {
    line_items: Value,
    price: Value,
    checkout: Value,
    shipping_costs: Value,
    deliveries: Value,
}

pub fn review_digest(c: &StoredCart, quote: &Value) -> String {
    let quote: ReviewedParts = view(quote);
    format!(
        "{:x}",
        Sha256::digest(
            json!([
                c.id,
                c.revision,
                quote.line_items,
                quote.price,
                quote.checkout,
                quote.shipping_costs,
                quote.deliveries
            ])
            .to_string()
        )
    )
}

/// The cart with the new lines and normalized quantities, checked before any cart lock is taken.
pub async fn candidate(
    a: &State,
    quotes: &dyn Quotes,
    h: &RequestContext,
    items: Vec<Item>,
    expected: Option<i64>,
) -> Result<StoredCart> {
    validate_items(&items)?;
    for i in &items {
        policy()?.admit_product(a, h, &i.id).await?;
    }
    // Validate the candidate before taking a cart lock. These helpers use the
    // pool: holding one connection per edit while requesting another can exhaust
    // the pool and deadlock concurrent edits. The revision is checked again below.
    let mut c = cart_load::load(a, h).await?;
    if c.status != "open" {
        return Err(conflict("Cart is terminal"));
    }
    if expected.is_some_and(|v| v != c.revision) {
        return Err(conflict("Cart revision changed; reload before editing"));
    }
    // Every way into the cart ends here, so this is the one place that looks at the cart an edit results in.
    policy()?
        .admit_lines(a, &c.tenant, &c.data.items, &items)
        .await?;
    let (locale, chain) = language_context(a, h).await?;
    let ps = quotes.products(&c.tenant, &chain, &items).await?;
    c.data.items = items
        .into_iter()
        .map(|mut item| {
            let p = ps
                .iter()
                .find(|p| p.id == item.id)
                .ok_or(bad("Unknown product"))?;
            item.quantity = normalized_quantity(p, item.quantity)?;
            Ok(item)
        })
        .collect::<Result<Vec<_>>>()?;
    c.data.locale = locale;
    Ok(c)
}

/// The offer subjects of the stored lines that the edited cart has no more.
fn removed_subjects(stored: Option<Value>, cart: &StoredCart) -> Vec<String> {
    let mut subjects: Vec<String> = stored
        .and_then(|subjects| serde_json::from_value(subjects).ok())
        .unwrap_or_default();
    subjects.retain(|subject| {
        !cart
            .data
            .items
            .iter()
            .filter_map(|item| item.offer.as_ref())
            .any(|offer| offer.subject.id == *subject)
    });
    subjects
}

/// Writes the edit when the cart is still open at the expected revision and the reviewed quote still holds.
pub async fn commit(
    a: &State,
    quotes: &dyn Quotes,
    edits: &dyn CartEdits,
    h: &RequestContext,
    edit: Edit<'_>,
) -> Result<StoredCart> {
    let mut c = candidate(a, quotes, h, edit.items, edit.expected).await?;
    if let Some(currency) = edit.currency {
        let (settings, _) = settings(a, &c.tenant, &c.data.sales_channel).await?;
        c.data.currency = settings.currencies.selected(currency)?.code.clone();
    }
    if let Some(b) = edit.buyer {
        c.data.buyer = b;
    }
    edits.configure(&mut c).await?;
    let quote = edits.view(&c).await?;
    if edit
        .review
        .is_some_and(|value| value != review_digest(&c, &quote))
    {
        return Err(conflict(
            "Cart quote changed; review price and delivery again",
        ));
    }
    let mut tx = a.db.begin().await?;
    let locked = sqlx::query!(
        "SELECT revision,status,jsonb_path_query_array(data,'$.items[*].offer.subject.id') AS subjects FROM carts WHERE tenant=$1 AND token=$2 FOR UPDATE",
        c.tenant,
        c.token
    )
    .fetch_one(&mut *tx)
    .await?;
    if locked.status != "open" {
        return Err(conflict("Cart is terminal"));
    }
    if locked.revision != c.revision {
        return Err(conflict("Cart revision changed; reload before editing"));
    }
    guard_conn(&mut tx, h, &c).await?;
    edits.locked(&mut tx, &c).await?;
    c.revision += 1;
    sqlx::query!(
        "UPDATE carts SET data=$1,revision=$2 WHERE id=$3",
        json!(c.data),
        c.revision,
        c.id
    )
    .execute(&mut *tx)
    .await?;
    edits
        .committed(&mut tx, &c, &removed_subjects(locked.subjects, &c))
        .await?;
    tx.commit().await?;
    Ok(c)
}
