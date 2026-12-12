//! Exercise the real cursor, receipt replay and cart pricing with in-memory carts. No database or provider.
use super::{Approved, Batch, Journal, drive};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_checkout::domain::cart_quote::quote;
use veyndo_commerce_ir::{business::Release, digest};
use veyndo_core::{Result, bad, conflict, document::merge};
use veyndo_pricing::{catalog::Product, service::conversion::amount};
use veyndo_shop::{
    Settings,
    types::cart::{Item, StoredCart},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    #[serde(default)]
    items: Vec<Item>,
    cart_token: Option<String>,
    revision: Option<i64>,
}
#[derive(Deserialize)]
struct ProductWire {
    id: String,
    commerce: veyndo_catalog::types::product_fields::ProductFields,
    extra: Value,
}
fn products(release: &Release) -> Result<Vec<Product>> {
    release.offers.iter().map(|offer|{
        let p:ProductWire=serde_json::from_value(offer.product.clone()).map_err(|_|bad("Invalid trial product"))?;
        let fields=p.commerce;
        serde_json::from_value(json!({"id":p.id,"name":p.id,"category":"","description":"","extra":p.extra,
            "price":fields.price,"tax_rate":fields.tax_rate,"stock":fields.stock,"revision":1,
            "min_purchase":fields.min_purchase,"purchase_steps":fields.purchase_steps,
            "advanced_prices":[],"options":{},"media":[],"properties":{},"delivery_days":fields.delivery_days
        })).map_err(|_|bad("Invalid trial product fields"))
    }).collect()
}
struct Local {
    products: Vec<Product>,
    settings: Settings,
    currency: String,
    cart: Option<StoredCart>,
    saved: BTreeMap<String, (String, Value)>,
    calls: usize,
    stop: Option<usize>,
}
impl Journal for Local {
    async fn guard(&self, _: &Batch) -> Result<()> {
        if self.stop == Some(self.saved.len()) {
            return Err(conflict("Simulated interruption"));
        }
        Ok(())
    }
    async fn load(&self, key: &str, binding: &str) -> Result<Option<Value>> {
        match self.saved.get(key) {
            Some((tag, row)) if binding == tag => Ok(Some(row.clone())),
            Some(_) => Err(conflict("Receipt for a different call")),
            None => Ok(None),
        }
    }
    async fn save(&mut self, key: &str, binding: &str, row: &Value) -> Result<()> {
        if self
            .saved
            .insert(key.into(), (binding.into(), row.clone()))
            .is_some()
        {
            return Err(conflict("Repeated step"));
        }
        Ok(())
    }
    async fn dispatch(&mut self, _: &str, name: &str, args: &Value, _: bool) -> Result<Value> {
        self.calls += 1;
        let input: Input =
            serde_json::from_value(args.clone()).map_err(|_| bad("Invalid cart call"))?;
        if name == "cart.create" {
            self.cart = Some(StoredCart {
                id: format!("basket{}", self.calls),
                tenant: "rehearsal".into(),
                token: format!("session{}", self.calls),
                revision: 1,
                status: "open".into(),
                data: serde_json::from_value(
                    json!({"items":[],"group":"consumer","currency":self.currency,"session":"trial",
                    "email":null,"buyer":null,"order":null,"company":null}),
                )
                .map_err(|_| bad("Invalid trial context"))?,
            });
        }
        let cart = self.cart.as_mut().ok_or(bad("Missing cart"))?;
        if name != "cart.create" && input.cart_token.as_ref() != Some(&cart.token) {
            return Err(bad("Wrong cart"));
        }
        match name {
            "cart.replace" if input.revision == Some(cart.revision) => {
                cart.data.items = input.items;
                cart.revision += 1;
            }
            "cart.create" | "cart.quote" => {}
            _ => return Err(bad("Unexpected trial action or stale revision")),
        }
        let mut result = quote(cart, &self.products, &self.settings)?;
        let currency = self.settings.currencies.selected(&self.currency)?;
        let price = result.get_mut("price").ok_or(bad("Missing price"))?;
        let total = price
            .get("totalPrice")
            .and_then(Value::as_f64)
            .ok_or(bad("Missing cart total"))?;
        let minor = amount(total, &currency.code, currency.scale)?.minor();
        merge(price, json!({"totalMinor":minor.to_string()}))?;
        Ok(result)
    }
}

/// Interrupt at every committed receipt, discard the cursor and start it again from the journal.
pub(crate) async fn run(source: Value, settings: Value) -> Result<Value> {
    let package = crate::capabilities::programs::package(&source)?;
    let release: Release = serde_json::from_value(
        package
            .get("business")
            .cloned()
            .ok_or(bad("Business source required"))?,
    )
    .map_err(|_| bad("Invalid business release"))?;
    let journeys = veyndo_commerce_ir::trials::from_release("rehearsal", &release).map_err(bad)?;
    let batch:Batch=serde_json::from_value(json!({"scope":"rehearsal","actor":"offline","channel":"default",
        "locale":release.locale,"settingsRevision":0,"requestId":"offline","sourceLock":digest(&source),"journeys":journeys}))
        .map_err(|_|bad("Invalid trial program"))?;
    let plans = batch.plans(None)?;
    let job = Approved {
        digest: batch.review(&plans),
        calls: 3 * plans.len(),
        batch,
    };
    let mut local = Local {
        products: products(&release)?,
        currency: release.currency,
        settings: serde_json::from_value(settings).map_err(|_| bad("Invalid shop settings"))?,
        cart: None,
        saved: BTreeMap::new(),
        calls: 0,
        stop: None,
    };
    for stop in 1..=job.calls {
        local.stop = Some(stop);
        match drive(&mut local, "offline", &job, &plans).await {
            Err(e) if e.1 == "Simulated interruption" && local.calls == stop => {}
            Err(e) => return Err(e),
            _ => return Err(conflict("Unexpected trial replay")),
        }
    }
    local.stop = None;
    let report = drive(&mut local, "offline", &job, &plans).await?;
    if local.calls != job.calls {
        return Err(conflict("Duplicate dispatch after recovery"));
    }
    Ok(
        json!({"report":report,"dispatched":local.calls,"restarts":job.calls,"storage":"memory","pricing":"nativeCartQuote","database":false,"model":false}),
    )
}
