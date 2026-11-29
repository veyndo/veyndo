//! AP2 mandates of the UCP `dev.ucp.common.payment.ap2_mandate` extension: JCS canonicalisation, the shop's detached merchant authorization, SD-JWT+kb checkout mandates and the payment mandate, each checked against the current checkout before payment. Pure; keys come from the caller's resolvers.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_identity::domain::jwk::{Algorithm, Jwk, b64};

/// The UCP extension name and version.
pub const EXTENSION: &str = "dev.ucp.common.payment.ap2_mandate";

/// The refusal codes of the extension.
pub mod code {
    pub const REQUIRED: &str = "mandate_required";
    pub const MISSING_KEY: &str = "agent_missing_key";
    pub const SIGNATURE: &str = "mandate_invalid_signature";
    pub const EXPIRED: &str = "mandate_expired";
    pub const SCOPE: &str = "mandate_scope_mismatch";
    pub const MERCHANT_INVALID: &str = "merchant_authorization_invalid";
    pub const MERCHANT_MISSING: &str = "merchant_authorization_missing";
    pub const REPLAYED: &str = "mandate_replayed";
}

/// Checks the shop's own signature: `(alg, kid, signing input, signature)`.
pub type MerchantCheck = dyn Fn(&str, &str, &[u8], &[u8]) -> bool;

/// RFC 8785 canonical JSON: sorted keys (UTF-16 order), no whitespace, serde's minimal escapes.
pub fn jcs(v: &Value) -> String {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let body: Vec<String> = keys
                .iter()
                .map(|k| format!("{}:{}", Value::String((*k).clone()), jcs(&map[*k])))
                .collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(items) => format!("[{}]", items.iter().map(jcs).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// The checkout without its `ap2` member and cart capability, as the merchant authorization covers it.
fn unsigned(checkout: &Value) -> Value {
    let mut c = checkout.clone();
    if let Some(o) = c.as_object_mut() {
        o.remove("ap2");
        // The cart capability is returned once on creation and is never part of the signed terms.
        o.remove("context_token");
    }
    c
}

/// The protected header and the JWS signing input of a merchant authorization (RFC 7515 Appendix F).
pub fn merchant_signing_input(checkout: &Value, alg: &str, kid: &str) -> (String, String) {
    let header = URL_SAFE_NO_PAD.encode(jcs(&serde_json::json!({"alg":alg,"kid":kid})).as_bytes());
    let payload = URL_SAFE_NO_PAD.encode(jcs(&unsigned(checkout)).as_bytes());
    let input = format!("{header}.{payload}");
    (header, input)
}

/// `<header>..<signature>`.
pub fn detached(header: &str, signature: &[u8]) -> String {
    format!("{header}..{}", URL_SAFE_NO_PAD.encode(signature))
}

/// A compact JWS split into its decoded parts.
struct Jws {
    header: Value,
    payload: Value,
    input: String,
    signature: Vec<u8>,
}

fn compact(token: &str) -> Option<Jws> {
    let mut parts = token.split('.');
    let (h, p, s) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(Jws {
        header: serde_json::from_slice(&b64(h)?).ok()?,
        payload: serde_json::from_slice(&b64(p)?).ok()?,
        input: format!("{h}.{p}"),
        signature: b64(s)?,
    })
}

fn verified(jws: &Jws, key: &Jwk) -> bool {
    jws.header
        .get("alg")
        .and_then(Value::as_str)
        .and_then(Algorithm::parse)
        .is_some_and(|alg| key.verify(alg, jws.input.as_bytes(), &jws.signature))
}

/// Verifies the shop's merchant authorization embedded in a checkout; `merchant(alg, kid, input, signature)` checks the shop's own key.
pub fn verify_merchant_authorization(
    checkout: &Value,
    merchant: &MerchantCheck,
) -> Result<(), &'static str> {
    let auth = checkout
        .pointer("/ap2/merchant_authorization")
        .and_then(Value::as_str)
        .ok_or(code::MERCHANT_MISSING)?;
    let (header, signature) = auth.split_once("..").ok_or(code::MERCHANT_INVALID)?;
    let parsed: Value = b64(header)
        .and_then(|h| serde_json::from_slice(&h).ok())
        .ok_or(code::MERCHANT_INVALID)?;
    let alg = parsed.get("alg").and_then(Value::as_str).unwrap_or("");
    let kid = parsed.get("kid").and_then(Value::as_str).unwrap_or("");
    let signature = b64(signature).ok_or(code::MERCHANT_INVALID)?;
    let input = format!(
        "{header}.{}",
        URL_SAFE_NO_PAD.encode(jcs(&unsigned(checkout)).as_bytes())
    );
    if merchant(alg, kid, input.as_bytes(), &signature) {
        Ok(())
    } else {
        Err(code::MERCHANT_INVALID)
    }
}

/// The checkout fields the terms are read from.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CheckoutView {
    id: Value,
    currency: Value,
    #[serde(deserialize_with = "lenient_list")]
    totals: Vec<TotalView>,
    #[serde(deserialize_with = "lenient_list")]
    line_items: Vec<LineView>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TotalView {
    #[serde(rename = "type")]
    kind: Value,
    amount: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LineView {
    #[serde(deserialize_with = "lenient")]
    item: ItemView,
    quantity: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ItemView {
    id: Value,
}

/// The purchase terms a mandate must carry: checkout id, currency, total and the exact lines.
#[derive(Debug, PartialEq, Eq)]
pub struct Terms {
    pub id: Option<String>,
    pub currency: Option<String>,
    pub total: Option<i64>,
    lines: Vec<(String, String)>,
}

pub fn terms(checkout: &Value) -> Terms {
    let c: CheckoutView = view(checkout);
    let mut lines: Vec<(String, String)> = c
        .line_items
        .iter()
        .map(|l| (jcs(&l.item.id), jcs(&l.quantity)))
        .collect();
    lines.sort();
    Terms {
        id: c.id.as_str().map(str::to_string),
        currency: c.currency.as_str().map(str::to_string),
        total: c
            .totals
            .iter()
            .find(|t| t.kind == "total")
            .and_then(|t| t.amount.as_i64()),
        lines,
    }
}

/// The key-binding JWT claims.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Binding {
    sd_hash: Value,
    aud: Value,
    nonce: Value,
    iat: Value,
}

/// The payment claims of a payment mandate.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymentClaims {
    payee: Value,
    amount: Value,
    currency: Value,
}

/// The verified facts of a checkout mandate.
#[derive(Debug, PartialEq, Eq)]
pub struct CheckoutMandate {
    pub digest: String,
    pub signer: String,
    pub expires_at: i64,
    pub mandate_id: String,
}

/// Merges disclosed claims into the issuer payload after checking each digest is listed in `_sd`.
fn disclose(payload: &mut Value, disclosures: &[&str]) -> Result<(), &'static str> {
    let listed: Vec<String> = payload
        .get("_sd")
        .and_then(Value::as_array)
        .map(|d| {
            d.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let object = payload.as_object_mut().ok_or(code::SIGNATURE)?;
    for d in disclosures {
        let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(d.as_bytes()));
        if !listed.contains(&hash) {
            return Err(code::SIGNATURE);
        }
        let parts: Vec<Value> = b64(d)
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .ok_or(code::SIGNATURE)?;
        let [_, Value::String(name), value] = parts.as_slice() else {
            return Err(code::SIGNATURE);
        };
        object.insert(name.clone(), value.clone());
    }
    object.remove("_sd");
    object.remove("_sd_alg");
    Ok(())
}

/// What a checkout mandate is checked against.
pub struct Expected<'a> {
    /// The shop the key-binding JWT must name as audience.
    pub audience: &'a str,
    /// The current UCP checkout document.
    pub checkout: &'a Value,
    pub now: i64,
}

/// Verifies an SD-JWT+kb checkout mandate: issuer signature by a trusted key, disclosures, key binding to this shop and checkout, expiry, the shop's own merchant authorization and the exact current terms.
pub fn verify_checkout_mandate(
    raw: &str,
    issuer: &dyn Fn(&str) -> Option<Jwk>,
    merchant: &MerchantCheck,
    expected: &Expected<'_>,
) -> Result<CheckoutMandate, &'static str> {
    if raw.len() > 65536 {
        return Err(code::SIGNATURE);
    }
    let segments: Vec<&str> = raw.split('~').collect();
    let (Some(first), Some(kb)) = (segments.first(), segments.last()) else {
        return Err(code::SIGNATURE);
    };
    if segments.len() < 2 || kb.is_empty() {
        return Err(code::SIGNATURE);
    }
    let disclosures = &segments[1..segments.len() - 1];
    let jwt = compact(first).ok_or(code::SIGNATURE)?;
    let kid = jwt.header.get("kid").and_then(Value::as_str).unwrap_or("");
    let key = issuer(kid).ok_or(code::MISSING_KEY)?;
    if !verified(&jwt, &key) {
        return Err(code::SIGNATURE);
    }
    let mut claims = jwt.payload.clone();
    disclose(&mut claims, disclosures)?;
    let holder: Jwk = claims
        .pointer("/cnf/jwk")
        .and_then(|k| serde_json::from_value(k.clone()).ok())
        .filter(Jwk::usable)
        .ok_or(code::MISSING_KEY)?;
    let binding = compact(kb).ok_or(code::SIGNATURE)?;
    if !verified(&binding, &holder) {
        return Err(code::SIGNATURE);
    }
    let presented = &raw[..raw.len() - kb.len()];
    let sd_hash = URL_SAFE_NO_PAD.encode(Sha256::digest(presented.as_bytes()));
    let checkout = claims.get("checkout").ok_or(code::SCOPE)?;
    let claimed: Binding = view(&binding.payload);
    if claimed.sd_hash != sd_hash.as_str()
        || claimed.aud != expected.audience
        || claimed.nonce.as_str() != terms(expected.checkout).id.as_deref()
    {
        return Err(code::SCOPE);
    }
    let expires_at = claims
        .get("exp")
        .and_then(Value::as_i64)
        .ok_or(code::EXPIRED)?;
    if expires_at <= expected.now
        || claimed
            .iat
            .as_i64()
            .is_none_or(|iat| iat > expected.now + 60 || iat < expected.now - 600)
    {
        return Err(code::EXPIRED);
    }
    verify_merchant_authorization(checkout, merchant)?;
    if terms(checkout) != terms(expected.checkout) {
        return Err(code::SCOPE);
    }
    let digest = format!("sha256:{:x}", Sha256::digest(raw.as_bytes()));
    let mandate_id = claims
        .get("jti")
        .and_then(Value::as_str)
        .filter(|j| !j.is_empty() && j.len() <= 200)
        .map_or_else(|| digest.clone(), str::to_string);
    Ok(CheckoutMandate {
        digest,
        signer: if kid.is_empty() {
            key.thumbprint()
        } else {
            kid.into()
        },
        expires_at,
        mandate_id,
    })
}

/// A checkout mandate is accepted once per shop; `seen` answers whether its ID was already used.
pub fn first_use(m: &CheckoutMandate, seen: &dyn Fn(&str) -> bool) -> Result<(), &'static str> {
    if seen(&m.mandate_id) || seen(&m.digest) {
        Err(code::REPLAYED)
    } else {
        Ok(())
    }
}

/// Checks the payment mandate as far as the merchant can: a signed JWT by a trusted key, unexpired, naming this shop and the exact total. The PSP verifies the rest per AP2.
pub fn check_payment_mandate(
    raw: &str,
    issuer: &dyn Fn(&str) -> Option<Jwk>,
    payee: &str,
    amount_minor: i64,
    currency: &str,
    now: i64,
) -> Result<i64, &'static str> {
    let first = raw.split('~').next().unwrap_or("");
    let jwt = compact(first).ok_or(code::SIGNATURE)?;
    let kid = jwt.header.get("kid").and_then(Value::as_str).unwrap_or("");
    let key = issuer(kid).ok_or(code::MISSING_KEY)?;
    if !verified(&jwt, &key) {
        return Err(code::SIGNATURE);
    }
    let mut claims = jwt.payload;
    let disclosures: Vec<&str> = raw
        .split('~')
        .skip(1)
        .filter(|d| d.len() > 20 && !d.contains('.'))
        .collect();
    disclose(&mut claims, &disclosures)?;
    let expires_at = claims.get("exp").and_then(Value::as_i64).unwrap_or(0);
    if expires_at <= now {
        return Err(code::EXPIRED);
    }
    let payment: PaymentClaims = claims.get("payment").map(view).unwrap_or_default();
    if payment.payee != payee
        || payment.amount != amount_minor
        || !payment
            .currency
            .as_str()
            .is_some_and(|c| c.eq_ignore_ascii_case(currency))
    {
        return Err(code::SCOPE);
    }
    Ok(expires_at)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{
        Expected, check_payment_mandate, code, detached, first_use, jcs, merchant_signing_input,
        verify_checkout_mandate,
    };
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use veyndo_identity::domain::jwk::{Algorithm, Jwk};

    fn pair(seed: u8, kid: &str) -> (Ed25519KeyPair, Jwk) {
        let p = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
        let jwk = Jwk {
            kty: "OKP".into(),
            crv: "Ed25519".into(),
            x: URL_SAFE_NO_PAD.encode(p.public_key().as_ref()),
            kid: kid.into(),
            ..Jwk::default()
        };
        (p, jwk)
    }

    fn jwt(key: &Ed25519KeyPair, header: Value, payload: &Value) -> String {
        let h = URL_SAFE_NO_PAD.encode(header.to_string());
        let p = URL_SAFE_NO_PAD.encode(payload.to_string());
        let s = key.sign(format!("{h}.{p}").as_bytes());
        format!("{h}.{p}.{}", URL_SAFE_NO_PAD.encode(s.as_ref()))
    }

    fn checkout(total: i64) -> Value {
        json!({"id":"cart-1","currency":"EUR","totals":[{"type":"subtotal","amount":total},{"type":"total","amount":total}],
            "line_items":[{"id":"l1","item":{"id":"lamp","title":"Lamp","price":total},"quantity":1,"totals":[]}]})
    }

    /// The shop signs its checkout as the merchant authorization.
    fn authorized(shop: &Ed25519KeyPair, total: i64) -> Value {
        let mut c = checkout(total);
        let (header, input) = merchant_signing_input(&c, "EdDSA", "shop-key");
        c["ap2"] = json!({"merchant_authorization":detached(&header, shop.sign(input.as_bytes()).as_ref())});
        c
    }

    /// A platform-issued SD-JWT whose checkout claim is a selective disclosure, bound to the holder key.
    pub(crate) fn mandate(total: i64, exp: i64, aud: &str, nonce: &str, jti: &str) -> String {
        let (shop, _) = pair(1, "shop-key");
        let (platform, _) = pair(2, "platform-key");
        let (holder, holder_jwk) = pair(3, "");
        let disclosure = URL_SAFE_NO_PAD
            .encode(json!(["salt", "checkout", authorized(&shop, total)]).to_string());
        let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(disclosure.as_bytes()));
        let issued = jwt(
            &platform,
            json!({"alg":"EdDSA","kid":"platform-key","typ":"vc+sd-jwt"}),
            &json!({"iss":"https://platform.example","exp":exp,"jti":jti,"_sd":[digest],"_sd_alg":"sha-256","cnf":{"jwk":holder_jwk}}),
        );
        let presented = format!("{issued}~{disclosure}~");
        let sd_hash = URL_SAFE_NO_PAD.encode(Sha256::digest(presented.as_bytes()));
        let kb = jwt(
            &holder,
            json!({"alg":"EdDSA","typ":"kb+jwt"}),
            &json!({"iat":1000,"aud":aud,"nonce":nonce,"sd_hash":sd_hash}),
        );
        format!("{presented}{kb}")
    }

    fn issuer(kid: &str) -> Option<Jwk> {
        (kid == "platform-key").then(|| pair(2, "platform-key").1)
    }

    fn merchant(alg: &str, kid: &str, input: &[u8], sig: &[u8]) -> bool {
        alg == "EdDSA"
            && kid == "shop-key"
            && pair(1, "shop-key").1.verify(Algorithm::Ed25519, input, sig)
    }

    #[test]
    fn jcs_sorts_keys_and_drops_whitespace() {
        assert_eq!(
            jcs(&json!({"b":1,"a":[true,null,"x"],"c":{"z":1,"y":2}})),
            r#"{"a":[true,null,"x"],"b":1,"c":{"y":2,"z":1}}"#
        );
    }

    #[test]
    fn a_checkout_mandate_verifies_and_negative_controls_are_refused() {
        let now = 1000;
        let current = checkout(5990);
        let ok = Expected {
            audience: "shop",
            checkout: &current,
            now,
        };
        let good = mandate(5990, 2000, "shop", "cart-1", "m-1");
        let verdict = verify_checkout_mandate(&good, &issuer, &merchant, &ok).unwrap();
        assert_eq!(verdict.mandate_id, "m-1");
        assert_eq!(verdict.signer, "platform-key");
        // Replayed: the same mandate a second time.
        assert_eq!(first_use(&verdict, &|_| false), Ok(()));
        assert_eq!(first_use(&verdict, &|id| id == "m-1"), Err(code::REPLAYED));
        // Altered amount: the mandate covers a different total than the cart now has.
        let altered = mandate(4990, 2000, "shop", "cart-1", "m-2");
        assert_eq!(
            verify_checkout_mandate(&altered, &issuer, &merchant, &ok),
            Err(code::SCOPE)
        );
        // Wrong seller: bound to another shop's audience.
        let wrong_seller = mandate(5990, 2000, "other-shop", "cart-1", "m-3");
        assert_eq!(
            verify_checkout_mandate(&wrong_seller, &issuer, &merchant, &ok),
            Err(code::SCOPE)
        );
        // Expired.
        let expired = mandate(5990, 999, "shop", "cart-1", "m-4");
        assert_eq!(
            verify_checkout_mandate(&expired, &issuer, &merchant, &ok),
            Err(code::EXPIRED)
        );
        // Unknown issuer key.
        assert_eq!(
            verify_checkout_mandate(&good, &|_| None, &merchant, &ok),
            Err(code::MISSING_KEY)
        );
        // Merchant authorization by another key.
        assert_eq!(
            verify_checkout_mandate(&good, &issuer, &|_, _, _, _| false, &ok),
            Err(code::MERCHANT_INVALID)
        );
        // Tampered disclosure.
        let mut parts: Vec<String> = good.split('~').map(str::to_string).collect();
        parts[1] = URL_SAFE_NO_PAD.encode(json!(["salt", "checkout", checkout(1)]).to_string());
        assert_eq!(
            verify_checkout_mandate(&parts.join("~"), &issuer, &merchant, &ok),
            Err(code::SIGNATURE)
        );
        // A cart that changed after the mandate was signed.
        let changed = checkout(6990);
        let later = Expected {
            checkout: &changed,
            ..ok
        };
        assert_eq!(
            verify_checkout_mandate(&good, &issuer, &merchant, &later),
            Err(code::SCOPE)
        );
    }

    #[test]
    fn a_payment_mandate_must_name_this_shop_and_the_exact_total() {
        let (platform, _) = pair(2, "platform-key");
        let pm = |payee: &str, amount: i64, exp: i64| {
            jwt(
                &platform,
                json!({"alg":"EdDSA","kid":"platform-key"}),
                &json!({"exp":exp,"payment":{"payee":payee,"amount":amount,"currency":"EUR"}}),
            )
        };
        assert_eq!(
            check_payment_mandate(&pm("shop", 5990, 2000), &issuer, "shop", 5990, "EUR", 1000),
            Ok(2000)
        );
        assert_eq!(
            check_payment_mandate(&pm("shop", 5991, 2000), &issuer, "shop", 5990, "EUR", 1000),
            Err(code::SCOPE)
        );
        assert_eq!(
            check_payment_mandate(&pm("evil", 5990, 2000), &issuer, "shop", 5990, "EUR", 1000),
            Err(code::SCOPE)
        );
        assert_eq!(
            check_payment_mandate(&pm("shop", 5990, 900), &issuer, "shop", 5990, "EUR", 1000),
            Err(code::EXPIRED)
        );
        assert_eq!(
            check_payment_mandate(
                &pm("shop", 5990, 2000),
                &|_| None,
                "shop",
                5990,
                "EUR",
                1000
            ),
            Err(code::MISSING_KEY)
        );
    }
}
