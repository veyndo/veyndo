//! Buyer and merchant pages on the service's separate origin: the Payment Element frame with server-side confirmation, the stable approval link, Connect onboarding links, OAuth return and completion pages.
use crate::client::{Stripe, idempotency};
use crate::config::{Config, Environment};
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::intents::approval_link;
use crate::store::{self, Intent};
use crate::tokens;
use serde_json::{Value, json};
use veyndo_connector_runtime::Store;

/// The interface text of the service pages; Stripe localizes the Payment Element itself.
pub struct Text {
    pub lang: &'static str,
    pub title: &'static str,
    pub pay: &'static str,
    pub processing: &'static str,
    pub redirect: &'static str,
    pub done: &'static str,
    pub declined: &'static str,
    pub error: &'static str,
    pub connected: &'static str,
    pub connected_hint: &'static str,
    pub failed: &'static str,
    pub failed_hint: &'static str,
}

const EN: Text = Text {
    lang: "en",
    title: "Secure payment",
    pay: "Pay now",
    processing: "Processing payment…",
    redirect: "Continuing with your payment provider…",
    done: "Payment submitted. The shop is confirming it.",
    declined: "The payment was declined. Try another payment method.",
    error: "The payment form could not be loaded. Reload and try again.",
    connected: "Stripe account connected",
    connected_hint: "Return to Veyndo Studio and refresh the payment account status.",
    failed: "Connection failed",
    failed_hint: "The authorization failed or expired. Start again in Veyndo Studio.",
};
const DE: Text = Text {
    lang: "de",
    title: "Sichere Zahlung",
    pay: "Jetzt bezahlen",
    processing: "Zahlung wird verarbeitet …",
    redirect: "Weiter zu deinem Zahlungsanbieter …",
    done: "Zahlung übermittelt. Der Shop bestätigt sie gerade.",
    declined: "Die Zahlung wurde abgelehnt. Versuche eine andere Zahlungsart.",
    error: "Das Zahlungsformular konnte nicht geladen werden. Lade neu und versuche es erneut.",
    connected: "Stripe-Konto verbunden",
    connected_hint: "Kehre ins Veyndo Studio zurück und aktualisiere den Status des Zahlungskontos.",
    failed: "Verbindung fehlgeschlagen",
    failed_hint: "Die Freigabe ist fehlgeschlagen oder abgelaufen. Starte erneut im Veyndo Studio.",
};
const ES: Text = Text {
    lang: "es",
    title: "Pago seguro",
    pay: "Pagar ahora",
    processing: "Procesando el pago…",
    redirect: "Continuando con tu proveedor de pago…",
    done: "Pago enviado. La tienda lo está confirmando.",
    declined: "El pago fue rechazado. Prueba con otro método de pago.",
    error: "No se pudo cargar el formulario de pago. Recarga e inténtalo de nuevo.",
    connected: "Cuenta de Stripe conectada",
    connected_hint: "Vuelve a Veyndo Studio y actualiza el estado de la cuenta de pago.",
    failed: "Conexión fallida",
    failed_hint: "La autorización falló o caducó. Vuelve a empezar en Veyndo Studio.",
};
const FR: Text = Text {
    lang: "fr",
    title: "Paiement sécurisé",
    pay: "Payer maintenant",
    processing: "Traitement du paiement…",
    redirect: "Poursuite chez votre prestataire de paiement…",
    done: "Paiement envoyé. La boutique le confirme.",
    declined: "Le paiement a été refusé. Essayez un autre moyen de paiement.",
    error: "Le formulaire de paiement n’a pas pu être chargé. Rechargez et réessayez.",
    connected: "Compte Stripe connecté",
    connected_hint: "Revenez dans Veyndo Studio et actualisez le statut du compte de paiement.",
    failed: "Échec de connexion",
    failed_hint: "L’autorisation a échoué ou expiré. Recommencez dans Veyndo Studio.",
};

/// The page text for a language tag or `Accept-Language` value; English otherwise.
pub fn text(language: &str) -> &'static Text {
    match language
        .split([',', '-', '_', ';'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "de" => &DE,
        "es" => &ES,
        "fr" => &FR,
        _ => &EN,
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A strictly validated browser origin, safe for a CSP header and an attribute.
pub fn origin(value: &str, fixture: bool) -> Option<String> {
    let u = reqwest::Url::parse(value).ok()?;
    let serialized = u.origin().ascii_serialization();
    let allowed = u.scheme() == "https"
        || (fixture
            && u.scheme() == "http"
            && ["127.0.0.1", "localhost"].contains(&u.host_str().unwrap_or("")));
    (allowed
        && serialized == value.trim_end_matches('/')
        && serialized
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/.-[]".contains(&b)))
    .then_some(serialized)
}

/// The Content-Security-Policy of the payment page; only Stripe's own hosts may load or frame content.
pub fn policy(parent: Option<&str>) -> String {
    format!(
        "default-src 'none'; script-src 'self' https://js.stripe.com https://*.js.stripe.com; frame-src https://js.stripe.com https://*.js.stripe.com https://hooks.stripe.com; connect-src 'self' https://api.stripe.com https://*.stripe.com; img-src https://*.stripe.com data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors {}",
        parent.unwrap_or("'none'")
    )
}

/// The payment page: an embedded frame bound to `parent`, or a standalone page with its own session.
pub fn checkout_page(t: &Text, base: &str, parent: Option<&str>, session: Option<&str>) -> String {
    format!(
        "<!doctype html><html lang='{lang}'><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>{title}</title><style>body{{font:16px system-ui,sans-serif;margin:0;padding:16px;color:#1a1f36}}button{{margin-top:16px;width:100%;padding:12px;border:0;border-radius:8px;background:#172e51;color:#fff;font:600 16px system-ui}}button:disabled{{opacity:.6}}#status{{min-height:1.4em;margin-top:12px}}</style><main id='veyndo-stripe' data-parent='{parent}' data-standalone='{standalone}' data-session='{session}' data-text-processing='{processing}' data-text-redirect='{redirect}' data-text-done='{done}' data-text-declined='{declined}' data-text-error='{error}' data-base='{base}'><div id='element'></div><button id='pay' type='button' hidden>{pay}</button><p id='status' role='status'></p></main><script src='https://js.stripe.com/v3/'></script><script src='{base}/checkout.js'></script></html>",
        lang = t.lang,
        title = escape(t.title),
        parent = escape(parent.unwrap_or("")),
        standalone = parent.is_none(),
        session = escape(session.unwrap_or("")),
        processing = escape(t.processing),
        redirect = escape(t.redirect),
        done = escape(t.done),
        declined = escape(t.declined),
        error = escape(t.error),
        pay = escape(t.pay),
        base = escape(base),
    )
}

/// A merchant completion page after Connect onboarding or OAuth.
pub fn completion(t: &Text, ok: bool) -> String {
    let (title, hint) = if ok {
        (t.connected, t.connected_hint)
    } else {
        (t.failed, t.failed_hint)
    };
    format!(
        "<!doctype html><html lang='{}'><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>{}</title><style>body{{font:17px system-ui;background:#edf3ff;color:#172e51;display:grid;min-height:100vh;place-items:center}}main{{max-width:480px;background:white;padding:48px;border-radius:24px}}p{{line-height:1.6}}</style><main><small>Veyndo Studio</small><h1>{}</h1><p>{}</p></main></html>",
        t.lang,
        escape(title),
        escape(title),
        escape(hint)
    )
}

/// The attempt, account and environment a buyer session or approval token names.
pub struct Bound<'a> {
    pub env: &'a Environment,
    pub intent: Intent,
}

/// The environment a token names and its verified claims; the claim selects only which key verifies it.
fn verified<'a>(cfg: &'a Config, purpose: &str, token: &str) -> Outcome<(&'a Environment, Value)> {
    let unverified: Value = token
        .split_once('.')
        .and_then(|(b, _)| {
            base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, b).ok()
        })
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(Failure::Unauthorized)?;
    let env = cfg
        .environment(unverified["e"].as_str().unwrap_or(""))
        .ok_or(Failure::Unauthorized)?;
    let claims = tokens::verify(&env.service_token, purpose, token).ok_or(Failure::Unauthorized)?;
    if claims["e"] != env.name.as_str() {
        return Err(Failure::Unauthorized);
    }
    Ok((env, claims))
}

async fn bound<'a>(
    store: &Store,
    cfg: &'a Config,
    purpose: &str,
    token: &str,
) -> Outcome<Bound<'a>> {
    let (env, claims) = verified(cfg, purpose, token)?;
    let (t, attempt) = (
        claims["t"].as_str().unwrap_or(""),
        claims["a"].as_str().unwrap_or(""),
    );
    let mut tx = store.tx(t).await?;
    let intent = store::intent_of(&mut tx, t, &env.name, attempt)
        .await?
        .ok_or(Failure::Unauthorized)?;
    Ok(Bound { env, intent })
}

fn open(pi: &Value) -> bool {
    ["requires_payment_method", "requires_confirmation"]
        .contains(&pi["status"].as_str().unwrap_or(""))
}

/// `POST /session`: what the page needs to render the Payment Element for its PaymentIntent.
pub async fn session(store: &Store, cfg: &Config, token: &str) -> Outcome<Value> {
    let b = bound(store, cfg, "session", token).await?;
    let stripe = Stripe::connected(b.env, &b.intent.account_id);
    let pi = stripe
        .get(
            &format!("/v1/payment_intents/{}", b.intent.intent_id),
            &Form::new(),
        )
        .await?;
    let data = &b.intent.data;
    let mut v = json!({"publishableKey":b.env.publishable_key,"stripeAccount":b.intent.account_id,"locale":data["locale"].as_str().unwrap_or("auto"),"returnUrl":data["returnUrl"],"approvalUrl":approval_link(b.env, &b.intent.tenant, &b.intent.attempt)});
    if pi["status"] == "requires_action" && pi["next_action"]["type"] == "use_stripe_sdk" {
        // A pending 3DS step (also of an off-session renewal) finishes in this page with Stripe.js.
        v["action"] = json!("sdk");
        v["clientSecret"] = pi["client_secret"].clone();
        return Ok(v);
    }
    if !open(&pi) {
        v["complete"] = json!(true);
        return Ok(v);
    }
    v["amount"] = pi["amount"].clone();
    v["currency"] = pi["currency"].clone();
    v["captureMethod"] = pi["capture_method"].clone();
    if let Some(usage) = pi["setup_future_usage"].as_str() {
        v["setupFutureUsage"] = json!(usage);
    }
    if pi["automatic_payment_methods"]["enabled"] != true {
        v["paymentMethodTypes"] = pi["payment_method_types"].clone();
    }
    Ok(v)
}

/// `POST /confirm`: confirms the attempt's PaymentIntent with the buyer's ConfirmationToken on the server.
pub async fn confirm(
    store: &Store,
    cfg: &Config,
    token: &str,
    confirmation: &str,
) -> Outcome<Value> {
    if !confirmation.starts_with("ctoken_") || confirmation.len() > 200 {
        return Err(Failure::Rejected("ConfirmationToken required"));
    }
    let b = bound(store, cfg, "session", token).await?;
    let stripe = Stripe::connected(b.env, &b.intent.account_id);
    let mut f = Form::new();
    f.set("confirmation_token", confirmation)
        .maybe("return_url", b.intent.data["returnUrl"].as_str());
    let key = idempotency(&[
        "confirm",
        &b.intent.tenant,
        &b.env.name,
        &b.intent.attempt,
        confirmation,
    ]);
    let pi = match stripe
        .post(
            &format!("/v1/payment_intents/{}/confirm", b.intent.intent_id),
            &f,
            &key,
        )
        .await
    {
        Ok(pi) => pi,
        Err(Failure::Stripe { status: 402, .. }) => return Ok(json!({"next":"retry"})),
        Err(e) => return Err(e),
    };
    Ok(
        match (
            pi["status"].as_str().unwrap_or(""),
            pi["next_action"]["type"].as_str().unwrap_or(""),
        ) {
            ("requires_action", "redirect_to_url") => json!({"next":"redirect"}),
            ("requires_action", _) => json!({"next":"sdk","clientSecret":pi["client_secret"]}),
            ("requires_payment_method", _) => json!({"next":"retry"}),
            _ => json!({"next":"done"}),
        },
    )
}

/// `GET /go/{token}`: Stripe's pending redirect, the standalone payment page, or back to the shop.
pub enum Approval {
    Redirect(String),
    Page(String),
}

pub async fn approval(
    store: &Store,
    cfg: &Config,
    token: &str,
    language: &str,
) -> Outcome<Approval> {
    let b = bound(store, cfg, "approval", token).await?;
    let stripe = Stripe::connected(b.env, &b.intent.account_id);
    let pi = stripe
        .get(
            &format!("/v1/payment_intents/{}", b.intent.intent_id),
            &Form::new(),
        )
        .await?;
    let next = &pi["next_action"];
    let target = next["redirect_to_url"]["url"]
        .as_str()
        .or(next["display_bank_transfer_instructions"]["hosted_instructions_url"].as_str());
    if pi["status"] == "requires_action"
        && let Some(url) = target.filter(|u| u.starts_with("https://"))
    {
        return Ok(Approval::Redirect(url.to_owned()));
    }
    if open(&pi) || pi["status"] == "requires_action" {
        let session = tokens::sign(
            &b.env.service_token,
            "session",
            &json!({"e":b.env.name,"t":b.intent.tenant,"a":b.intent.attempt,"n":"standalone","p":"","exp":tokens::now()+600}),
        );
        let lang = b.intent.data["locale"]
            .as_str()
            .filter(|l| *l != "auto")
            .unwrap_or(language);
        return Ok(Approval::Page(checkout_page(
            text(lang),
            &b.env.public_path(),
            None,
            Some(&session),
        )));
    }
    let back = b.intent.data["returnUrl"]
        .as_str()
        .filter(|u| u.starts_with("https://") || u.starts_with("http://127.0.0.1"))
        .ok_or(Failure::Rejected("No return address"))?;
    Ok(Approval::Redirect(back.to_owned()))
}

/// `GET /connect/{token}`: a fresh Account Link, or the OAuth authorization of an existing account.
pub async fn connect(store: &Store, cfg: &Config, token: &str, language: &str) -> Outcome<String> {
    let (env, claims) = verified(cfg, "connect", token)?;
    let t = claims["t"].as_str().unwrap_or("");
    let mut tx = store.tx(t).await?;
    let a = store::account_by_ref(&mut tx, t, &env.name, claims["r"].as_str().unwrap_or(""))
        .await?
        .filter(|a| a.state != "disconnected")
        .ok_or(Failure::Unauthorized)?;
    let lang = text(language).lang;
    if let Some(id) = &a.account_id {
        drop(tx);
        let mut f = Form::new();
        f.set("account", id)
            .set("type", "account_onboarding")
            .set("refresh_url", format!("{}/connect/{token}", env.public_url))
            .set(
                "return_url",
                format!("{}/connect/return?lang={lang}", env.public_url),
            );
        let link = Stripe::platform(env)
            .post(
                "/v1/account_links",
                &f,
                &idempotency(&["account_link", t, &env.name, id, &tokens::now().to_string()]),
            )
            .await?;
        return link["url"]
            .as_str()
            .filter(|u| u.starts_with("https://") || env.name == "contract-fixture")
            .map(str::to_owned)
            .ok_or(Failure::Rejected(
                "Stripe did not return an onboarding link",
            ));
    }
    let client = env
        .connect_client_id
        .as_deref()
        .ok_or(Failure::Rejected("OAuth client not configured"))?;
    let state = format!(
        "{}{}",
        tokens::digest(&["oauth", t, &a.reference, &tokens::now().to_string()]),
        &tokens::digest(&[token])[..16]
    );
    sqlx::query("INSERT INTO connector_oauth(digest,tenant,app,data,expires_at) VALUES($1,$2,$3,$4,now()+interval '600 seconds')")
        .bind(veyndo_connector_runtime::digest(state.as_bytes()))
        .bind(t)
        .bind(&cfg.app)
        .bind(store.crypto.seal(t, &cfg.app, &json!({"environment":env.name,"ref":a.reference}))?)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut url = reqwest::Url::parse(&format!("{}/oauth/authorize", env.connect_base))
        .map_err(|_| Failure::Rejected("Invalid Connect URL"))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client)
        .append_pair("scope", "read_write")
        .append_pair("state", &state)
        .append_pair("redirect_uri", &format!("{}/connect/oauth", env.public_url));
    Ok(url.into())
}

/// `GET /connect/oauth`: exchanges a single-use OAuth code and binds the authorized account.
pub async fn oauth(store: &Store, cfg: &Config, state: &str, code: &str) -> Outcome<()> {
    if state.len() < 32 || code.is_empty() || code.len() > 200 {
        return Err(Failure::Unauthorized);
    }
    let digest = veyndo_connector_runtime::digest(state.as_bytes());
    let mut tx = store.system().await?;
    let row: Option<(String, Vec<u8>)> = sqlx::query_as("DELETE FROM connector_oauth WHERE digest=$1 AND app=$2 AND expires_at>now() RETURNING tenant,data")
        .bind(&digest)
        .bind(&cfg.app)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    let (t, sealed) = row.ok_or(Failure::Unauthorized)?;
    let data = store.crypto.open(&t, &cfg.app, &sealed)?;
    let env = cfg
        .environment(data["environment"].as_str().unwrap_or(""))
        .ok_or(Failure::Unauthorized)?;
    let mut f = Form::new();
    f.set("grant_type", "authorization_code").set("code", code);
    let granted = Stripe::platform(env).connect("/oauth/token", &f).await?;
    let id = granted["stripe_user_id"]
        .as_str()
        .filter(|s| s.starts_with("acct_"))
        .ok_or(Failure::Unauthorized)?;
    if granted["livemode"] != env.livemode() {
        return Err(Failure::Rejected(
            "Authorized account belongs to another mode",
        ));
    }
    let mut tx = store.tx(&t).await?;
    let mut a = store::account_by_ref(&mut tx, &t, &env.name, data["ref"].as_str().unwrap_or(""))
        .await?
        .ok_or(Failure::Unauthorized)?;
    a.account_id = Some(id.to_owned());
    a.state = "pending".into();
    store::update_account(&mut tx, &env.name, &a).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_are_strict_and_loopback_needs_the_fixture() {
        assert_eq!(
            origin("https://shop.example.test", false).as_deref(),
            Some("https://shop.example.test")
        );
        assert!(origin("https://shop.example.test/path", false).is_none());
        assert!(origin("https://shop.example.test;script-src *", false).is_none());
        assert!(origin("http://shop.example.test", false).is_none());
        assert!(origin("http://127.0.0.1:8787", false).is_none());
        assert_eq!(
            origin("http://127.0.0.1:8787", true).as_deref(),
            Some("http://127.0.0.1:8787")
        );
    }

    #[test]
    fn the_frame_may_only_be_embedded_by_its_parent_and_loads_only_stripe_code() {
        let p = policy(Some("https://shop.example.test"));
        assert!(p.ends_with("frame-ancestors https://shop.example.test"));
        assert!(p.contains("script-src 'self' https://js.stripe.com"));
        assert!(policy(None).ends_with("frame-ancestors 'none'"));
    }

    #[test]
    fn pages_are_localized_and_escape_their_attributes() {
        let page = checkout_page(
            text("de-DE,de;q=0.9"),
            "/payments/stripe",
            Some("https://shop.example.test"),
            None,
        );
        assert!(
            page.contains("lang='de'")
                && page.contains("Jetzt bezahlen")
                && page.contains("data-standalone='false'")
        );
        let standalone = checkout_page(text("es"), "/payments/stripe", None, Some("a'b"));
        assert!(
            standalone.contains("data-session='a&#39;b'") && standalone.contains("Pagar ahora")
        );
        assert!(standalone.contains("src='/payments/stripe/checkout.js'"));
        assert!(completion(text("fr"), true).contains("Compte Stripe connecté"));
        assert!(completion(text("xx"), false).contains("Connection failed"));
    }
}
