//! RFC 9421 HTTP message signatures of agents in two profiles: Visa Trusted Agent Protocol (`agent-browser-auth`/`agent-payer-auth`, eight-minute window, nonce required) and Web Bot Auth (`web-bot-auth`, draft-ietf-webbotauth-httpsig-protocol-01: covered `Signature-Agent`, thumbprint key ids, optional nonce). Parse `Signature-Input`/`Signature`, enforce the profile's window and parameters, rebuild the signature base and verify it with a key. Pure; key lookup, directories and nonce replay belong to the service and store.
use super::jwk::{Algorithm, Jwk, b64};

/// The interaction tags a Visa trusted agent declares.
pub const TAGS: &[&str] = &["agent-browser-auth", "agent-payer-auth"];
/// The tag of a Web Bot Auth signature.
pub const WEB_BOT_AUTH: &str = "web-bot-auth";
/// The longest validity window a Visa TAP signature may claim, in seconds.
pub const MAX_WINDOW: i64 = 480;
/// The longest validity window this server accepts for a Web Bot Auth signature (the draft recommends at most a day; replay without a nonce stays bounded to an hour here).
pub const WEB_BOT_AUTH_WINDOW: i64 = 3600;
/// Tolerated clock skew for `created` lying slightly in the future.
const SKEW: i64 = 30;

/// One covered component: its name and the `key` parameter that selects a dictionary member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    pub name: String,
    pub key: Option<String>,
    /// The component identifier exactly as serialized in `Signature-Input`.
    pub raw: String,
}

/// One parsed signature of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSignature {
    pub label: String,
    pub components: Vec<Component>,
    /// The serialized inner list and parameters exactly as received; the `@signature-params` value.
    pub params: String,
    pub created: i64,
    pub expires: i64,
    pub key_id: String,
    pub alg: String,
    /// Required for Visa TAP; optional for Web Bot Auth, where a present nonce is still checked once.
    pub nonce: Option<String>,
    pub tag: String,
    pub signature: Vec<u8>,
}

impl AgentSignature {
    /// The signature is a Web Bot Auth signature.
    pub fn web_bot_auth(&self) -> bool {
        self.tag == WEB_BOT_AUTH
    }
    /// The longest window the signature's profile admits.
    pub fn max_window(&self) -> i64 {
        if self.web_bot_auth() {
            WEB_BOT_AUTH_WINDOW
        } else {
            MAX_WINDOW
        }
    }
}

/// Why a signature was refused; the code is returned to the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Missing,
    Malformed,
    MissingParameter,
    UnsupportedComponent,
    UnsupportedAlgorithm,
    NotYetValid,
    Expired,
    WindowTooLong,
    UnknownKey,
    Replayed,
    Invalid,
    SignatureAgent,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Missing => "agent_signature_missing",
            Self::Malformed => "agent_signature_malformed",
            Self::MissingParameter => "agent_signature_parameter_missing",
            Self::UnsupportedComponent => "agent_signature_component_unsupported",
            Self::UnsupportedAlgorithm => "agent_signature_algorithm_unsupported",
            Self::NotYetValid => "agent_signature_not_yet_valid",
            Self::Expired => "agent_signature_expired",
            Self::WindowTooLong => "agent_signature_window_too_long",
            Self::UnknownKey => "agent_key_unknown",
            Self::Replayed => "agent_signature_replayed",
            Self::Invalid => "agent_signature_invalid",
            Self::SignatureAgent => "agent_signature_agent_invalid",
        }
    }
}

/// The request facts a signature can cover.
pub struct Covered<'a> {
    pub authority: &'a str,
    pub path: &'a str,
    pub method: &'a str,
    /// The raw `Signature-Agent` header, when the request carries one.
    pub signature_agent: Option<&'a str>,
}

fn unquote(v: &str) -> Option<&str> {
    v.strip_prefix('"')?.strip_suffix('"')
}

/// Parses the first signature with a known tag (Visa TAP or Web Bot Auth) out of the two headers.
pub fn parse(input: Option<&str>, signature: Option<&str>) -> Result<AgentSignature, Refusal> {
    let (Some(input), Some(signature)) = (input, signature) else {
        return Err(Refusal::Missing);
    };
    if input.len() > 4096 || signature.len() > 4096 {
        return Err(Refusal::Malformed);
    }
    let mut last = Refusal::MissingParameter;
    for member in split_members(input) {
        match parse_member(member, signature) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Splits a structured dictionary at top-level commas (outside quotes and parentheses).
fn split_members(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut quoted, mut start) = (vec![], 0, false, 0);
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

fn parse_member(member: &str, signatures: &str) -> Result<AgentSignature, Refusal> {
    let (label, value) = member.split_once('=').ok_or(Refusal::Malformed)?;
    let label = label.trim();
    let value = value.trim();
    let close = value.find(')').ok_or(Refusal::Malformed)?;
    let list = value
        .strip_prefix('(')
        .ok_or(Refusal::Malformed)?
        .get(..close - 1)
        .ok_or(Refusal::Malformed)?;
    let components = list
        .split_whitespace()
        .map(component)
        .collect::<Result<Vec<_>, _>>()?;
    let (mut created, mut expires) = (None, None);
    let (mut key_id, mut alg, mut nonce, mut tag) = (None, None, None, None);
    for param in value[close + 1..]
        .split(';')
        .filter(|p| !p.trim().is_empty())
    {
        let (k, v) = param.trim().split_once('=').ok_or(Refusal::Malformed)?;
        match k {
            "created" => created = v.parse::<i64>().ok(),
            "expires" => expires = v.parse::<i64>().ok(),
            "keyid" | "keyId" => key_id = unquote(v).map(str::to_string),
            "alg" => alg = unquote(v).map(str::to_string),
            "nonce" => nonce = unquote(v).map(str::to_string),
            "tag" => tag = unquote(v).map(str::to_string),
            _ => {}
        }
    }
    let (Some(created), Some(expires), Some(key_id), Some(alg), Some(tag)) =
        (created, expires, key_id, alg, tag)
    else {
        return Err(Refusal::MissingParameter);
    };
    let covers = |name: &str| components.iter().any(|c| c.name == name);
    if tag == WEB_BOT_AUTH {
        // The draft requires `@authority` (or `@target-uri`, unsupported here) and the covered Signature-Agent member.
        if !covers("@authority") || !covers("signature-agent") {
            return Err(Refusal::UnsupportedComponent);
        }
    } else if TAGS.contains(&tag.as_str()) {
        if nonce.is_none() {
            return Err(Refusal::MissingParameter);
        }
        if !covers("@authority") || !covers("@path") {
            return Err(Refusal::UnsupportedComponent);
        }
    } else {
        return Err(Refusal::MissingParameter);
    }
    let signature = split_members(signatures)
        .into_iter()
        .find_map(|m| {
            let (l, v) = m.split_once('=')?;
            (l.trim() == label).then(|| v.trim().strip_prefix(':')?.strip_suffix(':'))?
        })
        .and_then(b64)
        .ok_or(Refusal::Malformed)?;
    Ok(AgentSignature {
        label: label.into(),
        components,
        params: value.into(),
        created,
        expires,
        key_id,
        alg,
        nonce,
        tag,
        signature,
    })
}

/// One covered component identifier: a quoted name with an optional `key` parameter.
fn component(item: &str) -> Result<Component, Refusal> {
    let (name, params) = match item.split_once(';') {
        Some((name, params)) => (name, Some(params)),
        None => (item, None),
    };
    let name = unquote(name).ok_or(Refusal::Malformed)?.to_string();
    let key = match params {
        None => None,
        Some(params) => {
            let (k, v) = params.split_once('=').ok_or(Refusal::Malformed)?;
            if k != "key" || params.contains(';') {
                return Err(Refusal::UnsupportedComponent);
            }
            Some(unquote(v).ok_or(Refusal::Malformed)?.to_string())
        }
    };
    Ok(Component {
        name,
        key,
        raw: item.to_string(),
    })
}

/// The `Signature-Agent` URL of a signature label: the dictionary member keyed by the label (draft-01), or the legacy bare string. Only absolute `https` URLs without member parameters count.
pub fn signature_agent(header: &str, label: &str) -> Option<String> {
    let header = header.trim();
    let url = if header.starts_with('"') {
        unquote(header)?.to_string()
    } else {
        split_members(header).into_iter().find_map(|m| {
            let (k, v) = m.split_once('=')?;
            (k.trim() == label).then(|| unquote(v.trim()).map(str::to_string))?
        })?
    };
    let parsed = reqwest::Url::parse(&url).ok()?;
    (parsed.scheme() == "https"
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && url.len() <= 512)
        .then_some(url)
}

/// The value of the covered `signature-agent` component: the serialized member for `key`, else the whole field.
fn signature_agent_value(header: &str, key: Option<&str>) -> Result<String, Refusal> {
    let header = header.trim();
    match key {
        None => Ok(header.to_string()),
        Some(key) => split_members(header)
            .into_iter()
            .find_map(|m| {
                let (k, v) = m.split_once('=')?;
                (k.trim() == key).then(|| v.trim().to_string())
            })
            .ok_or(Refusal::SignatureAgent),
    }
}

/// A Web Bot Auth signature covers the Signature-Agent member of its own label (or the legacy single string) and the member is a valid https URL.
pub fn attributed_agent(s: &AgentSignature, header: Option<&str>) -> Result<String, Refusal> {
    let header = header.ok_or(Refusal::SignatureAgent)?;
    let own = s.components.iter().any(|c| {
        c.name == "signature-agent"
            && match &c.key {
                Some(key) => *key == s.label,
                None => header.trim().starts_with('"'),
            }
    });
    if !own {
        return Err(Refusal::SignatureAgent);
    }
    signature_agent(header, &s.label).ok_or(Refusal::SignatureAgent)
}

/// The signature base string of RFC 9421 section 2.5 for the supported components.
pub fn base(s: &AgentSignature, covered: &Covered<'_>) -> Result<String, Refusal> {
    let mut lines = vec![];
    for c in &s.components {
        let value = match (c.name.as_str(), &c.key) {
            ("@authority", None) => covered.authority.to_ascii_lowercase(),
            ("@path", None) => covered.path.to_string(),
            ("@method", None) => covered.method.to_ascii_uppercase(),
            ("signature-agent", key) => signature_agent_value(
                covered.signature_agent.ok_or(Refusal::SignatureAgent)?,
                key.as_deref(),
            )?,
            _ => return Err(Refusal::UnsupportedComponent),
        };
        lines.push(format!("{}: {value}", c.raw));
    }
    lines.push(format!("\"@signature-params\": {}", s.params));
    Ok(lines.join("\n"))
}

/// The time window is valid now and no longer than the profile admits (eight minutes for Visa TAP).
pub fn window(s: &AgentSignature, now: i64) -> Result<(), Refusal> {
    if s.expires - s.created > s.max_window() || s.expires <= s.created {
        return Err(Refusal::WindowTooLong);
    }
    if s.created > now + SKEW {
        return Err(Refusal::NotYetValid);
    }
    if s.expires <= now {
        return Err(Refusal::Expired);
    }
    Ok(())
}

/// Checks window, algorithm and signature with the registered key; replay is checked by the caller's nonce store.
pub fn verify(
    s: &AgentSignature,
    covered: &Covered<'_>,
    key: &Jwk,
    now: i64,
) -> Result<(), Refusal> {
    window(s, now)?;
    let alg = Algorithm::parse(&s.alg).ok_or(Refusal::UnsupportedAlgorithm)?;
    let base = base(s, covered)?;
    if key.verify(alg, base.as_bytes(), &s.signature) {
        Ok(())
    } else {
        Err(Refusal::Invalid)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Covered, Refusal, base, parse, verify};
    use crate::domain::jwk::tests::ed25519;
    use base64::{Engine, engine::general_purpose::STANDARD};

    /// Signs a request the way a TAP agent does and returns the two headers.
    pub(crate) fn sign(
        authority: &str,
        path: &str,
        created: i64,
        expires: i64,
        nonce: &str,
    ) -> (String, String) {
        let (pair, jwk) = ed25519();
        let params = format!(
            "(\"@authority\" \"@path\");created={created};expires={expires};keyid=\"{}\";alg=\"Ed25519\";nonce=\"{nonce}\";tag=\"agent-payer-auth\"",
            jwk.kid
        );
        let base = format!(
            "\"@authority\": {authority}\n\"@path\": {path}\n\"@signature-params\": {params}"
        );
        let sig = STANDARD.encode(pair.sign(base.as_bytes()).as_ref());
        (format!("sig2={params}"), format!("sig2=:{sig}:"))
    }

    #[test]
    fn a_tap_signature_verifies_and_every_alteration_is_refused() {
        let now = 1_764_000_000;
        let (_, key) = ed25519();
        let (input, signature) = sign(
            "shop.example",
            "/acp/checkout_sessions",
            now - 10,
            now + 300,
            "n1",
        );
        let s = parse(Some(&input), Some(&signature)).unwrap();
        let c = Covered {
            authority: "shop.example",
            path: "/acp/checkout_sessions",
            method: "POST",
            signature_agent: None,
        };
        assert_eq!(s.key_id, "agent-key-1");
        assert_eq!(s.tag, "agent-payer-auth");
        assert!(base(&s, &c).unwrap().ends_with("tag=\"agent-payer-auth\""));
        assert_eq!(verify(&s, &c, &key, now), Ok(()));
        let other_path = Covered {
            path: "/acp/checkout_sessions/x/complete",
            ..c
        };
        assert_eq!(verify(&s, &other_path, &key, now), Err(Refusal::Invalid));
        let other_host = Covered {
            authority: "evil.example",
            ..c
        };
        assert_eq!(verify(&s, &other_host, &key, now), Err(Refusal::Invalid));
        assert_eq!(verify(&s, &c, &key, now + 400), Err(Refusal::Expired));
        assert_eq!(verify(&s, &c, &key, now - 100), Err(Refusal::NotYetValid));
        let (long, long_sig) = sign("shop.example", "/p", now, now + 3600, "n2");
        let l = parse(Some(&long), Some(&long_sig)).unwrap();
        assert_eq!(super::window(&l, now + 1), Err(Refusal::WindowTooLong));
        let tampered = input.replace("n1", "n9");
        let t = parse(Some(&tampered), Some(&signature)).unwrap();
        assert_eq!(verify(&t, &c, &key, now), Err(Refusal::Invalid));
        assert_eq!(parse(None, Some(&signature)), Err(Refusal::Missing));
        let untagged = input.replace("agent-payer-auth", "other");
        assert_eq!(
            parse(Some(&untagged), Some(&signature)),
            Err(Refusal::MissingParameter)
        );
        let no_path = input.replace(" \"@path\"", "");
        assert_eq!(
            parse(Some(&no_path), Some(&signature)),
            Err(Refusal::UnsupportedComponent)
        );
    }

    /// Signs a Web Bot Auth request covering `@authority` and the Signature-Agent member of `sig1`.
    pub(crate) fn sign_web_bot_auth(
        authority: &str,
        agent: &str,
        created: i64,
        expires: i64,
        keyid: &str,
    ) -> (String, String, String) {
        let (pair, _) = ed25519();
        let header = format!("sig1=\"{agent}\"");
        let params = format!(
            "(\"@authority\" \"signature-agent\";key=\"sig1\");created={created};expires={expires};keyid=\"{keyid}\";alg=\"ed25519\";tag=\"web-bot-auth\""
        );
        let base = format!(
            "\"@authority\": {authority}\n\"signature-agent\";key=\"sig1\": \"{agent}\"\n\"@signature-params\": {params}"
        );
        let sig = STANDARD.encode(pair.sign(base.as_bytes()).as_ref());
        (format!("sig1={params}"), format!("sig1=:{sig}:"), header)
    }

    #[test]
    fn a_web_bot_auth_signature_binds_its_signature_agent_and_refuses_alterations() {
        use super::{attributed_agent, signature_agent};
        let now = 1_764_000_000;
        let (_, key) = ed25519();
        let thumb = key.thumbprint();
        let agent = "https://agent.example/.well-known/http-message-signatures-directory";
        let (input, signature, header) =
            sign_web_bot_auth("shop.example", agent, now - 5, now + 600, &thumb);
        let s = parse(Some(&input), Some(&signature)).unwrap();
        assert!(s.web_bot_auth() && s.nonce.is_none());
        let c = Covered {
            authority: "shop.example",
            path: "/mcp",
            method: "POST",
            signature_agent: Some(&header),
        };
        assert_eq!(verify(&s, &c, &key, now), Ok(()));
        assert_eq!(attributed_agent(&s, Some(&header)).as_deref(), Ok(agent));
        // Another Signature-Agent value, another host or a missing header never verify.
        let forged = "sig1=\"https://evil.example/keys\"";
        let other = Covered {
            signature_agent: Some(forged),
            ..c
        };
        assert_eq!(verify(&s, &other, &key, now), Err(Refusal::Invalid));
        let host = Covered {
            authority: "evil.example",
            ..c
        };
        assert_eq!(verify(&s, &host, &key, now), Err(Refusal::Invalid));
        let none = Covered {
            signature_agent: None,
            ..c
        };
        assert_eq!(verify(&s, &none, &key, now), Err(Refusal::SignatureAgent));
        // Web Bot Auth admits up to an hour, never more.
        assert_eq!(verify(&s, &c, &key, now + 700), Err(Refusal::Expired));
        let (long, long_sig, _) = sign_web_bot_auth("shop.example", agent, now, now + 7200, &thumb);
        let l = parse(Some(&long), Some(&long_sig)).unwrap();
        assert_eq!(super::window(&l, now + 1), Err(Refusal::WindowTooLong));
        // The Signature-Agent component is required, and only https URLs are attributed.
        let uncovered = input.replace(" \"signature-agent\";key=\"sig1\"", "");
        assert_eq!(
            parse(Some(&uncovered), Some(&signature)),
            Err(Refusal::UnsupportedComponent)
        );
        assert_eq!(
            signature_agent("sig1=\"http://agent.example/k\"", "sig1"),
            None
        );
        assert_eq!(
            signature_agent("\"https://agent.example/k\"", "sig1").as_deref(),
            Some("https://agent.example/k")
        );
        assert_eq!(
            signature_agent("sig2=\"https://agent.example/k\"", "sig1"),
            None
        );
        let other_member = input.replace("key=\"sig1\"", "key=\"sig2\"");
        let o = parse(Some(&other_member), Some(&signature)).unwrap();
        assert_eq!(
            attributed_agent(
                &o,
                Some("sig1=\"https://a.example/k\", sig2=\"https://b.example/k\"")
            ),
            Err(Refusal::SignatureAgent)
        );
        // A TAP signature still needs its nonce.
        let (tap, tap_sig) = sign("shop.example", "/p", now, now + 60, "n");
        let no_nonce = tap.replace(";nonce=\"n\"", "");
        assert_eq!(
            parse(Some(&no_nonce), Some(&tap_sig)),
            Err(Refusal::MissingParameter)
        );
    }
}
