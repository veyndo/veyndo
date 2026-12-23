//! PaymentIntent lifecycle of one core attempt: request validation, idempotent creation on the connected account (direct charge, optional platform fee), observation after lost replies, delegated credentials and the embedded checkout session.
use crate::client::{Stripe, idempotency};
use crate::config::Environment;
use crate::failure::{Diagnostic, Failure, Outcome};
use crate::form::Form;
use crate::methods::{self, Method};
use crate::money;
use crate::receipts::{self, Capture, Invoice};
use crate::store::{self, Account, Intent};
use crate::tokens;
use serde_json::{Value, json};
use veyndo_connector_runtime::Store;

/// One authenticated execute request with its resolved account and stored PaymentIntent.
pub struct Call<'a> {
    pub store: &'a Store,
    pub env: &'a Environment,
    pub body: &'a Value,
    pub inv: Invoice,
    pub method: &'static Method,
    pub account: Account,
    pub account_id: String,
    pub stored: Option<Intent>,
}

impl Call<'_> {
    pub fn stripe(&self) -> Stripe<'_> {
        Stripe::connected(self.env, &self.account_id)
    }
    pub fn input(&self) -> &Value {
        &self.body["input"]
    }
    /// The credential an agent presented with this operation.
    pub fn credential(&self) -> Option<&Value> {
        self.input()
            .get("delegatedCredential")
            .filter(|d| d.is_object())
    }
    pub fn intent_id(&self) -> Outcome<&str> {
        self.stored
            .as_ref()
            .map(|s| s.intent_id.as_str())
            .ok_or(Failure::Conflict(
                "No PaymentIntent exists for this attempt yet",
            ))
    }
    /// The idempotency key of one mutation of this attempt.
    pub fn key(&self, operation: &str, extra: &str) -> String {
        idempotency(&[
            operation,
            &self.inv.tenant,
            &self.env.name,
            &self.inv.attempt,
            extra,
        ])
    }
}

/// The stable approval link of an attempt: it redirects to Stripe's next action or shows the payment page.
pub fn approval_link(env: &Environment, t: &str, attempt: &str) -> String {
    let token = tokens::sign(
        &env.service_token,
        "approval",
        &json!({"e":env.name,"t":t,"a":attempt}),
    );
    format!("{}/go/{token}", env.public_url)
}

/// The platform fee in Stripe units, rounded down to a chargeable unit; never the whole amount.
pub fn application_fee(env: &Environment, inv: &Invoice) -> Outcome<Option<i64>> {
    let fee = &env.application_fee;
    let amount = inv.stripe_amount()?;
    let fixed = fee.fixed_minor.get(&inv.currency).copied().unwrap_or(0);
    let fixed = money::to_stripe(fixed, &inv.currency, inv.scale).map_err(Failure::Rejected)?;
    let proportional = (i128::from(amount) * i128::from(fee.basis_points) / 10_000) as i64;
    let total = money::round_down(proportional + fixed, &inv.currency);
    if total == 0 {
        return Ok(None);
    }
    if total >= amount {
        return Err(Failure::Rejected(
            "Application fee must be below the charged amount",
        ));
    }
    Ok(Some(total))
}

/// The checkout language Stripe Elements should use, from the frozen order snapshot.
pub fn locale(order: &Value) -> String {
    [
        &order["language"],
        &order["locale"],
        &order["checkout"]["language"],
        &order["checkout"]["locale"],
    ]
    .into_iter()
    .find_map(Value::as_str)
    .map(|l| {
        l.split(['-', '_'])
            .next()
            .unwrap_or("auto")
            .to_ascii_lowercase()
    })
    .filter(|l| l.len() == 2 && l.bytes().all(|b| b.is_ascii_lowercase()))
    .unwrap_or_else(|| "auto".into())
}

/// The PaymentIntent parameters of a new attempt, without customer or credential parts.
pub fn intent_form(
    env: &Environment,
    inv: &Invoice,
    method: &Method,
    order: &Value,
) -> Outcome<Form> {
    let capture = methods::capture_method(method, &inv.intent).map_err(Failure::Rejected)?;
    let mut f = Form::new();
    f.set("amount", inv.stripe_amount()?)
        .set("currency", inv.currency.to_ascii_lowercase())
        .set("capture_method", capture)
        .set("metadata[veyndo_tenant]", &inv.tenant)
        .set("metadata[veyndo_attempt]", &inv.attempt)
        .set("metadata[veyndo_order]", &inv.order)
        .set("metadata[veyndo_channel]", &inv.channel)
        .set("metadata[veyndo_environment]", &env.name)
        .set("metadata[veyndo_version]", &inv.adapter_version);
    if method.types.is_empty() {
        f.set("automatic_payment_methods[enabled]", "true");
    } else {
        f.list("payment_method_types", method.types);
    }
    if let Some(number) = order["number"].as_str().or(order["orderNumber"].as_str()) {
        f.set(
            "description",
            format!("Order {}", number.chars().take(80).collect::<String>()),
        );
    }
    if method.card {
        f.maybe(
            "statement_descriptor_suffix",
            env.statement_descriptor_suffix.as_deref(),
        );
        if capture == "manual" {
            for (feature, option) in [
                ("multicapture", "request_multicapture"),
                ("incremental", "request_incremental_authorization"),
                ("extended", "request_extended_authorization"),
            ] {
                if env.card_feature(feature) {
                    f.set(
                        format!("payment_method_options[card][{option}]"),
                        "if_available",
                    );
                }
            }
        }
    }
    f.maybe("application_fee_amount", application_fee(env, inv)?);
    Ok(f)
}

/// Resolves and checks account and PaymentIntent of an execute body, then runs the operation.
pub async fn handle(store: &Store, env: &Environment, body: &Value) -> Outcome<Value> {
    let inv = Invoice::parse(body)?;
    let method =
        methods::find(&inv.method).ok_or(Failure::Diagnostic(Diagnostic::MethodUnavailable))?;
    let mut tx = store.tx(&inv.tenant).await?;
    let account = store::account_by_ref(&mut tx, &inv.tenant, &env.name, &inv.account_ref)
        .await?
        .ok_or(Failure::Rejected("Unknown Stripe account for this shop"))?;
    let account_id = account
        .account_id
        .clone()
        .ok_or(Failure::Diagnostic(Diagnostic::ConfigurationRequired))?;
    let stored = store::intent_of(&mut tx, &inv.tenant, &env.name, &inv.attempt).await?;
    drop(tx);
    if stored
        .as_ref()
        .is_some_and(|s| s.account_ref != inv.account_ref || s.account_id != account_id)
    {
        return Err(Failure::Rejected(
            "PaymentIntent belongs to another account",
        ));
    }
    if inv
        .reference
        .as_ref()
        .is_some_and(|r| stored.as_ref().is_none_or(|s| &s.intent_id != r))
    {
        return Err(Failure::Rejected("Unknown PaymentIntent reference"));
    }
    let c = Call {
        store,
        env,
        body,
        inv,
        method,
        account,
        account_id,
        stored,
    };
    match c.inv.operation.as_str() {
        "create" => create(&c).await,
        "reconcile" => crate::effects::reconcile(&c).await,
        "authorize" => observe(&c, None).await,
        "checkout_session" => session(&c).await,
        "capture" => crate::operations::capture(&c).await,
        "void" | "cancel" => crate::operations::cancel(&c).await,
        "refund" => crate::operations::refund(&c).await,
        "inspect" => crate::operations::inspect(&c).await,
        "instructions" => crate::operations::instructions(&c).await,
        "vault_revoke" => crate::operations::vault_revoke(&c).await,
        "increment_authorization" => crate::operations::increment(&c).await,
        "dispute_sync" | "dispute_evidence" | "dispute_accept" => crate::disputes::handle(&c).await,
        "terminal_collect" | "terminal_cancel" => crate::terminal::execute(&c).await,
        _ => Err(Failure::Rejected("Unsupported payment operation")),
    }
}

/// The current PaymentIntent with its charge, payment method and balance transaction.
pub async fn retrieve(c: &Call<'_>) -> Outcome<Value> {
    let id = c.intent_id()?;
    let mut q = Form::new();
    q.list(
        "expand",
        &["latest_charge.balance_transaction", "payment_method"],
    );
    let pi = c
        .stripe()
        .get(&format!("/v1/payment_intents/{id}"), &q)
        .await?;
    if pi["id"].as_str() != Some(id) {
        return Err(Failure::Rejected("Stripe returned another PaymentIntent"));
    }
    Ok(pi)
}

pub async fn recorded(c: &Call<'_>) -> Outcome<Vec<Capture>> {
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    Ok(store::operations(
        &mut tx,
        &c.inv.tenant,
        &c.env.name,
        &c.inv.attempt,
        "capture",
    )
    .await?
    .into_iter()
    .map(|o| Capture {
        id: o.object_id,
        amount: o.amount,
        request_key: Some(o.request_key),
    })
    .collect())
}

pub async fn refunds(c: &Call<'_>, pi: &Value) -> Outcome<Vec<Value>> {
    if pi["amount_received"].as_i64().unwrap_or(0) == 0 {
        return Ok(vec![]);
    }
    let mut q = Form::new();
    q.set("payment_intent", c.intent_id()?).set("limit", 100);
    let list = c.stripe().get("/v1/refunds", &q).await?;
    Ok(list["data"].as_array().cloned().unwrap_or_default())
}

/// The receipt of the PaymentIntent as Stripe reports it now (reconcile after any lost reply).
pub async fn observe(c: &Call<'_>, current: Option<Value>) -> Outcome<Value> {
    let pi = match current {
        Some(pi) => pi,
        None => retrieve(c).await?,
    };
    let recorded = recorded(c).await?;
    let refunds = refunds(c, &pi).await?;
    let link = approval_link(c.env, &c.inv.tenant, &c.inv.attempt);
    let mut v = receipts::financial(&c.inv, &pi, &recorded, &refunds, Some(&link))?;
    decorate(c, &pi, &mut v).await?;
    Ok(v)
}

/// Adds the delegated credential echo, the saved-method handle and reported disputes to a receipt.
async fn decorate(c: &Call<'_>, pi: &Value, v: &mut Value) -> Outcome<()> {
    let data = c
        .stored
        .as_ref()
        .map(|s| s.data.clone())
        .unwrap_or(Value::Null);
    if let Some(d) = data.get("delegated").filter(|d| d.is_object()) {
        crate::delegated::echo(v, d, pi);
    }
    let success = ["captured", "authorized", "partially_captured"]
        .contains(&v["status"].as_str().unwrap_or(""));
    let funding = &data["funding"];
    if success
        && funding["save"] == true
        && let (Some(pm), Some(customer)) =
            (pi["payment_method"]["id"].as_str(), pi["customer"].as_str())
    {
        let consent = funding["consentId"]
            .as_str()
            .ok_or(Failure::Rejected("Consent identity missing"))?;
        let reference = format!(
            "svh_{}",
            &tokens::digest(&["vault", &c.inv.tenant, &c.env.name, consent])[..32]
        );
        let mut tx = c.store.tx(&c.inv.tenant).await?;
        store::insert_instrument(
            &mut tx,
            &c.inv.tenant,
            &c.env.name,
            &store::Instrument {
                reference: reference.clone(),
                account_id: c.account_id.clone(),
                customer_id: customer.into(),
                payment_method_id: pm.into(),
                consent_id: consent.into(),
                state: "active".into(),
            },
        )
        .await?;
        tx.commit().await?;
        let card = &pi["payment_method"]["card"];
        let mut vault =
            json!({"reference":reference,"customerId":funding["customerId"],"consentId":consent});
        if let Some(brand) = card["brand"].as_str() {
            vault["brand"] = json!(brand);
        }
        if let Some(last4) = card["last4"].as_str().filter(|l| l.len() == 4) {
            vault["last4"] = json!(last4);
        }
        v["vault"] = vault;
    }
    if success && let Some(present) = crate::terminal::card_present(pi) {
        v["cardPresent"] = present;
    }
    if pi["latest_charge"]["disputed"] == true {
        v["disputes"] = json!(crate::disputes::list(c, pi).await?);
    }
    Ok(())
}

fn order_snapshot(body: &Value) -> &Value {
    &body["order"]
}

async fn customer(c: &Call<'_>, core_customer: Option<&str>) -> Outcome<String> {
    let mut f = Form::new();
    f.set("metadata[veyndo_tenant]", &c.inv.tenant)
        .maybe("metadata[veyndo_customer]", core_customer);
    let created = c
        .stripe()
        .post(
            "/v1/customers",
            &f,
            &c.key("customer", core_customer.unwrap_or(&c.inv.attempt)),
        )
        .await?;
    created["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or(Failure::Rejected("Stripe did not return a customer"))
}

/// The funding, saved method and delegated credential parts of a PaymentIntent created at the time `now`.
async fn funding(c: &Call<'_>, now: i64, f: &mut Form, data: &mut Value) -> Outcome<()> {
    let funding = &c.body["funding"];
    let core_customer = funding["customerId"].as_str();
    if let Some(reference) = funding["reference"].as_str() {
        let mut tx = c.store.tx(&c.inv.tenant).await?;
        let saved = store::instrument(&mut tx, &c.inv.tenant, &c.env.name, reference).await?;
        let saved = saved
            .filter(|s| s.state == "active" && s.account_id == c.account_id)
            .ok_or(Failure::Diagnostic(Diagnostic::SavedMethodsUnavailable))?;
        f.set("customer", &saved.customer_id)
            .set("payment_method", &saved.payment_method_id)
            .set("confirm", "true");
        if funding["offSession"] == true {
            f.set("off_session", "true");
        } else if let Some(url) = c.body["returnUrl"].as_str() {
            f.set("return_url", url);
        }
        data["funding"] = json!({"reference":reference,"offSession":funding["offSession"]==true});
    } else if funding["save"] == true {
        let usage = if funding["consentScope"] == "off_session"
            || funding["setupFutureUsage"] == "off_session"
        {
            "off_session"
        } else {
            "on_session"
        };
        f.set("customer", customer(c, core_customer).await?)
            .set("setup_future_usage", usage);
        data["funding"] = json!({"save":true,"customerId":funding["customerId"],"consentId":funding["consentId"],"usage":usage});
    } else if c.method.needs_customer {
        f.set("customer", customer(c, None).await?);
    }
    if c.method.needs_customer {
        // EU bank transfers need the country of the virtual IBAN; Stripe offers a fixed set.
        let billing = order_snapshot(c.body)["billingAddress"]["country"]
            .as_str()
            .unwrap_or("DE");
        let country = if ["BE", "DE", "ES", "FR", "IE", "NL"].contains(&billing) {
            billing
        } else {
            "DE"
        };
        f.set("payment_method_data[type]", "customer_balance")
            .set("confirm", "true")
            .set(
                "payment_method_options[customer_balance][funding_type]",
                "bank_transfer",
            );
        let kind = match c.inv.currency.as_str() {
            "EUR" => "eu_bank_transfer",
            "GBP" => "gb_bank_transfer",
            "JPY" => "jp_bank_transfer",
            "MXN" => "mx_bank_transfer",
            _ => "us_bank_transfer",
        };
        f.set(
            "payment_method_options[customer_balance][bank_transfer][type]",
            kind,
        );
        if kind == "eu_bank_transfer" {
            f.set("payment_method_options[customer_balance][bank_transfer][eu_bank_transfer][country]", country);
        }
    }
    if let Some(d) = c.credential() {
        crate::delegated::apply(c, d, now, f, data)?;
    }
    Ok(())
}

/// Creates the attempt's PaymentIntent once; a repeated create returns the same intent's state.
pub async fn create(c: &Call<'_>) -> Outcome<Value> {
    if c.stored.is_some() {
        return observe(c, None).await;
    }
    if c.account.state != "connected" {
        return Err(Failure::Diagnostic(Diagnostic::ConfigurationRequired));
    }
    let (f, data) = match (prepared(c, tokens::now()).await, c.credential()) {
        // Nothing reaches Stripe for a credential that does not cover the payment.
        (Err(Failure::Credential(refusal)), Some(d)) => {
            let receipt = c.inv.echo(Some(&format!("unissued:{}", c.inv.attempt)));
            return Ok(crate::delegated::refused(receipt, d, refusal));
        }
        (prepared, _) => prepared?,
    };
    let created = c
        .stripe()
        .post("/v1/payment_intents", &f, &c.key("create", ""))
        .await;
    let pi = match created {
        Ok(pi) => pi,
        // A refused confirmation (off-session decline, refused credential) still created the intent.
        Err(Failure::Stripe {
            intent,
            code,
            decline,
            ..
        }) if !intent.is_empty() => {
            let failed = record(c, &intent, data)
                .await
                .map_err(|_| Failure::Uncertain)?;
            return declined(c, &intent, (&code, &decline), &failed.data).await;
        }
        Err(e) => return Err(e),
    };
    // The charge exists from here on: a failure below leaves its result unknown to the core.
    let id = pi["id"].as_str().ok_or(Failure::Uncertain)?;
    let stored = record(c, id, data).await.map_err(|_| Failure::Uncertain)?;
    let c = Call {
        stored: Some(stored),
        account: c.account.clone(),
        account_id: c.account_id.clone(),
        inv: c.inv.clone(),
        ..*c
    };
    observe(&c, Some(pi)).await.map_err(|_| Failure::Uncertain)
}

/// The parameters of a PaymentIntent created at the time `now` and what the service keeps about it.
pub async fn prepared(c: &Call<'_>, now: i64) -> Outcome<(Form, Value)> {
    let mut f = intent_form(c.env, &c.inv, c.method, order_snapshot(c.body))?;
    let mut data = json!({"method":c.method.id,"returnUrl":c.body["returnUrl"],"cancelUrl":c.body["cancelUrl"],"locale":locale(order_snapshot(c.body))});
    funding(c, now, &mut f, &mut data).await?;
    if let Some(reader) = c.input()["terminal"]["readerId"].as_str() {
        data["terminal"] = json!({"readerId":reader});
    }
    Ok((f, data))
}

/// Keeps the PaymentIntent of the attempt.
pub async fn record(c: &Call<'_>, intent: &str, data: Value) -> Outcome<Intent> {
    let i = Intent {
        tenant: c.inv.tenant.clone(),
        attempt: c.inv.attempt.clone(),
        intent_id: intent.to_owned(),
        account_ref: c.inv.account_ref.clone(),
        account_id: c.account_id.clone(),
        adapter_version: c.inv.adapter_version.clone(),
        data,
    };
    let mut tx = c.store.tx(&c.inv.tenant).await?;
    store::insert_intent(&mut tx, &c.env.name, &i).await?;
    tx.commit().await?;
    Ok(i)
}

/// What a refused confirmation means for the attempt. No buyer is there to authenticate an agent's credential or to choose
/// another card: the PaymentIntent is closed, so nothing charges it later, and the attempt is over.
pub async fn declined(
    c: &Call<'_>,
    intent: &str,
    codes: (&str, &str),
    data: &Value,
) -> Outcome<Value> {
    let Some(credential) = data.get("delegated").filter(|d| d.is_object()) else {
        return Ok(charged(c, intent, codes));
    };
    let mut f = Form::new();
    f.set("cancellation_reason", "abandoned");
    let path = format!("/v1/payment_intents/{intent}/cancel");
    let closed = c.stripe().post(&path, &f, &c.key("cancel", "")).await;
    if !closed.is_ok_and(|pi| pi["status"] == "canceled") {
        return Err(Failure::Uncertain);
    }
    let refusal = crate::delegated::refusal(codes.0, codes.1);
    Ok(crate::delegated::refused(
        c.inv.echo(Some(intent)),
        credential,
        refusal,
    ))
}

/// The decline of an off-session confirmation in the shape the contract defines.
fn charged(c: &Call<'_>, reference: &str, (code, decline): (&str, &str)) -> Value {
    let mut v = c.inv.echo(Some(reference));
    if code == "authentication_required" {
        v["status"] = json!("ready");
        v["authenticationRequired"] = json!(true);
        v["approvalUrl"] = json!(approval_link(c.env, &c.inv.tenant, &c.inv.attempt));
    } else {
        let reason = [decline, code]
            .into_iter()
            .find(|s| {
                [
                    "insufficient_funds",
                    "card_declined",
                    "expired_card",
                    "processing_error",
                    "do_not_honor",
                ]
                .contains(s)
            })
            .unwrap_or("other");
        v["status"] = json!("failed");
        v["declineCode"] = json!(reason);
        v["retryable"] = json!(
            ["insufficient_funds", "processing_error", "do_not_honor"].contains(&reason)
                || decline == "try_again_later"
        );
    }
    v
}

/// Payment method domains are registered once per process and connected account (Apple Pay, Google Pay, Link).
static DOMAINS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

async fn register_domains(c: &Call<'_>, parent: &str) {
    for origin in [parent, &c.env.public_origin()] {
        let Some(host) = reqwest::Url::parse(origin)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
        else {
            continue;
        };
        if host == "127.0.0.1" || host == "localhost" {
            continue;
        }
        let key = format!("{}:{}:{host}", c.env.name, c.account_id);
        if DOMAINS.lock().is_ok_and(|d| d.contains(&key)) {
            continue;
        }
        let mut f = Form::new();
        f.set("domain_name", &host);
        // An already registered domain is refused as a duplicate; both outcomes mean registered.
        if matches!(
            c.stripe()
                .post(
                    "/v1/payment_method_domains",
                    &f,
                    &idempotency(&["domain", &key])
                )
                .await,
            Ok(_) | Err(Failure::Stripe { .. })
        ) && let Ok(mut d) = DOMAINS.lock()
        {
            d.push(key);
        }
    }
}

/// The short-lived embedded checkout session bound to the server-validated parent origin and nonce.
pub async fn session(c: &Call<'_>) -> Outcome<Value> {
    c.intent_id()?;
    let nonce = c.input()["nonce"]
        .as_str()
        .filter(|n| !n.is_empty() && n.len() <= 200)
        .ok_or(Failure::Rejected("nonce required"))?;
    let parent = c.input()["parentOrigin"]
        .as_str()
        .ok_or(Failure::Rejected("parentOrigin required"))?;
    let parsed =
        reqwest::Url::parse(parent).map_err(|_| Failure::Rejected("Invalid parent origin"))?;
    if parsed.origin().ascii_serialization() != parent || parent == c.env.public_origin() {
        return Err(Failure::Rejected("Parent must be a separate origin"));
    }
    register_domains(c, parent).await;
    let token = tokens::sign(
        &c.env.service_token,
        "session",
        &json!({"e":c.env.name,"t":c.inv.tenant,"a":c.inv.attempt,"n":nonce,"p":parent,"exp":tokens::now()+600}),
    );
    let lang = c
        .stored
        .as_ref()
        .and_then(|s| s.data["locale"].as_str())
        .unwrap_or("auto")
        .to_owned();
    let mut ui = reqwest::Url::parse(&format!("{}/checkout", c.env.public_url))
        .map_err(|_| Failure::Rejected("Invalid public URL"))?;
    ui.query_pairs_mut()
        .append_pair("parent", parent)
        .append_pair("lang", &lang);
    let mut v = c.inv.echo(c.stored.as_ref().map(|s| s.intent_id.as_str()));
    v["status"] = json!("ready");
    v["uiUrl"] = json!(ui.as_str());
    v["sessionToken"] = json!(token);
    v["nonce"] = json!(nonce);
    v["expiresIn"] = json!(600);
    v["readySignal"] = json!(true);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipts::tests::{body, invoice};

    fn env() -> Environment {
        Environment::parse("sandbox", &crate::config::tests::sandbox()).unwrap()
    }

    #[test]
    fn a_new_intent_is_a_direct_charge_with_attempt_metadata() {
        let f = intent_form(
            &env(),
            &invoice(),
            methods::find("card").unwrap(),
            &json!({"number":"10042"}),
        )
        .unwrap();
        for (k, v) in [
            ("amount", "1999"),
            ("currency", "eur"),
            ("capture_method", "automatic_async"),
            ("metadata[veyndo_attempt]", "att1"),
            ("metadata[veyndo_tenant]", "workshop"),
            ("payment_method_types[]", "card"),
            ("description", "Order 10042"),
        ] {
            assert_eq!(f.get(k), Some(v), "{k}");
        }
        assert!(f.get("application_fee_amount").is_none());
        let auto = intent_form(
            &env(),
            &invoice(),
            methods::find("checkout").unwrap(),
            &Value::Null,
        )
        .unwrap();
        assert_eq!(auto.get("automatic_payment_methods[enabled]"), Some("true"));
        assert!(auto.get("payment_method_types[]").is_none());
    }

    #[test]
    fn authorization_requests_only_the_card_features_the_operator_enabled() {
        let mut b = body();
        b["intent"] = json!("authorize");
        let inv = Invoice::parse(&b).unwrap();
        let mut e = env();
        let f = intent_form(&e, &inv, methods::find("card").unwrap(), &Value::Null).unwrap();
        assert_eq!(f.get("capture_method"), Some("manual"));
        assert!(
            f.get("payment_method_options[card][request_multicapture]")
                .is_none()
        );
        e.card_features = vec!["multicapture".into(), "incremental".into()];
        let f = intent_form(&e, &inv, methods::find("card").unwrap(), &Value::Null).unwrap();
        assert_eq!(
            f.get("payment_method_options[card][request_multicapture]"),
            Some("if_available")
        );
        assert_eq!(
            f.get("payment_method_options[card][request_incremental_authorization]"),
            Some("if_available")
        );
        assert!(intent_form(&e, &inv, methods::find("ideal").unwrap(), &Value::Null).is_err());
    }

    #[test]
    fn the_platform_fee_is_proportional_plus_fixed_and_bounded() {
        let mut e = env();
        e.application_fee.basis_points = 250;
        e.application_fee.fixed_minor.insert("EUR".into(), 25);
        assert_eq!(application_fee(&e, &invoice()).unwrap(), Some(49 + 25));
        let f = intent_form(&e, &invoice(), methods::find("card").unwrap(), &Value::Null).unwrap();
        assert_eq!(f.get("application_fee_amount"), Some("74"));
        e.application_fee.basis_points = 10_000;
        assert!(application_fee(&e, &invoice()).is_err());
        let mut b = body();
        b["currency"] = json!("KWD");
        b["currencyScale"] = json!(3);
        b["amountMinor"] = json!(10_000);
        e.application_fee.basis_points = 333;
        e.application_fee.fixed_minor.clear();
        // 333 fils would be finer than Stripe's KWD unit; the fee rounds down to 330.
        assert_eq!(
            application_fee(&e, &Invoice::parse(&b).unwrap()).unwrap(),
            Some(330)
        );
    }

    #[test]
    fn locales_come_from_the_order_snapshot() {
        assert_eq!(locale(&json!({"language":"de-DE"})), "de");
        assert_eq!(locale(&json!({"checkout":{"locale":"es_ES"}})), "es");
        assert_eq!(locale(&Value::Null), "auto");
        assert_eq!(locale(&json!({"language":"<script>"})), "auto");
    }

    #[test]
    fn approval_links_are_stable_per_attempt() {
        let e = env();
        assert_eq!(
            approval_link(&e, "workshop", "att1"),
            approval_link(&e, "workshop", "att1")
        );
        assert_ne!(
            approval_link(&e, "workshop", "att1"),
            approval_link(&e, "workshop", "att2")
        );
    }
}
