//! RFC 9421 HTTP message signatures as Visa Trusted Agent Protocol uses them: parse `Signature-Input`/`Signature`, enforce the eight-minute window and required parameters, rebuild the signature base and verify it with a registered key. Pure; key lookup and nonce replay belong to the store.
use super::jwk::{Algorithm, Jwk, b64};

/// The interaction tags a trusted agent declares.
pub const TAGS: &[&str] = &["agent-browser-auth", "agent-payer-auth"];
/// The longest validity window a signature may claim, in seconds.
pub const MAX_WINDOW: i64 = 480;
/// Tolerated clock skew for `created` lying slightly in the future.
const SKEW: i64 = 30;

/// One parsed signature of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSignature {
    pub label: String,
    pub components: Vec<String>,
    /// The serialized inner list and parameters exactly as received; the `@signature-params` value.
    pub params: String,
    pub created: i64,
    pub expires: i64,
    pub key_id: String,
    pub alg: String,
    pub nonce: String,
    pub tag: String,
    pub signature: Vec<u8>,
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
        }
    }
}

/// The request facts a signature can cover.
pub struct Covered<'a> {
    pub authority: &'a str,
    pub path: &'a str,
    pub method: &'a str,
}

fn unquote(v: &str) -> Option<&str> {
    v.strip_prefix('"')?.strip_suffix('"')
}

/// Parses the first TAP-tagged signature out of the two headers.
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
        .map(|c| unquote(c).map(str::to_string).ok_or(Refusal::Malformed))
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
    let (Some(created), Some(expires), Some(key_id), Some(alg), Some(nonce), Some(tag)) =
        (created, expires, key_id, alg, nonce, tag)
    else {
        return Err(Refusal::MissingParameter);
    };
    if !TAGS.contains(&tag.as_str()) {
        return Err(Refusal::MissingParameter);
    }
    if !components.iter().any(|c| c == "@authority") || !components.iter().any(|c| c == "@path") {
        return Err(Refusal::UnsupportedComponent);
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

/// The signature base string of RFC 9421 section 2.5 for the supported derived components.
pub fn base(s: &AgentSignature, covered: &Covered<'_>) -> Result<String, Refusal> {
    let mut lines = vec![];
    for c in &s.components {
        let value = match c.as_str() {
            "@authority" => covered.authority.to_ascii_lowercase(),
            "@path" => covered.path.to_string(),
            "@method" => covered.method.to_ascii_uppercase(),
            _ => return Err(Refusal::UnsupportedComponent),
        };
        lines.push(format!("\"{c}\": {value}"));
    }
    lines.push(format!("\"@signature-params\": {}", s.params));
    Ok(lines.join("\n"))
}

/// The time window is valid now and no longer than eight minutes.
pub fn window(s: &AgentSignature, now: i64) -> Result<(), Refusal> {
    if s.expires - s.created > MAX_WINDOW || s.expires <= s.created {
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
            path: "/acp/checkout_sessions",
            method: "POST",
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
}
