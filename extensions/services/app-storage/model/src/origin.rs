//! Licence and origin a package states about itself: an SPDX expression and the published release it was made from. Whether a stated publisher name may be used is a required host decision.
use crate::{Error, Result, declarations::identifier, manifest::Manifest};
use serde::{Deserialize, Serialize};

/// The release a package was made from. The digest is the SHA-256 of that release as its publisher ships it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Origin {
    pub publisher: String,
    pub name: String,
    pub version: String,
    pub digest: String,
}

/// Checks both statements and, in a signed package, that its publisher is the one who signs it.
pub fn validate(m: &Manifest) -> Result<()> {
    if m.license.as_deref().is_some_and(|text| !expression(text)) {
        return Err(Error::validation(
            "/license",
            "State the licence as an SPDX expression, for example MIT or LicenseRef-Example",
        ));
    }
    let Some(origin) = &m.origin else {
        return Ok(());
    };
    let named = !origin.name.trim().is_empty()
        && origin.name.chars().count() <= 80
        && !origin.name.chars().any(char::is_control);
    let digest = origin.digest.len() == 64
        && origin
            .digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    for (valid, field, message) in [
        (
            identifier(&origin.publisher) && origin.publisher.len() <= 16,
            "publisher",
            "Invalid publisher name",
        ),
        (named, "name", "The origin needs the name of the release"),
        (
            semver::Version::parse(&origin.version).is_ok(),
            "version",
            "The origin needs a semantic version",
        ),
        (
            digest,
            "digest",
            "The origin needs the SHA-256 digest of the release",
        ),
        (
            m.distribution
                .as_ref()
                .is_none_or(|d| d.publisher == origin.publisher),
            "publisher",
            "The stated publisher is not the one that signs this package",
        ),
    ] {
        if !valid {
            return Err(Error::validation(&format!("/origin/{field}"), message));
        }
    }
    Ok(())
}

/// The structure of an SPDX expression: licence identifiers joined by `AND`, `OR` and `WITH`, in balanced parentheses. The identifiers themselves are not looked up.
pub fn expression(text: &str) -> bool {
    let spaced = text.replace('(', " ( ").replace(')', " ) ");
    let mut depth = 0u8;
    // An operand is expected at the start, after an operator and after an opening parenthesis.
    let mut operand = true;
    for token in spaced.split_ascii_whitespace() {
        match token {
            "(" if operand => depth += 1,
            ")" if !operand && depth > 0 => depth -= 1,
            "AND" | "OR" | "WITH" if !operand => operand = true,
            "(" | ")" | "AND" | "OR" | "WITH" => return false,
            _ if operand => {
                let id = token.strip_suffix('+').unwrap_or(token);
                if !id.starts_with(|c: char| c.is_ascii_alphanumeric())
                    || !id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                {
                    return false;
                }
                operand = false;
            }
            _ => return false,
        }
    }
    !operand && depth == 0 && text.len() <= 160
}
