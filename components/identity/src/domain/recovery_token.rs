//! Signed links that let the owner of an account's mailbox set a new password: bound to the account, its credential revision and an end time, so a link works once and never after another credential change.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// How long a link stays usable at least, in minutes.
pub const MINUTES: i64 = 30;
/// Requests within one window produce the same link, so repeated requests cannot flood a mailbox.
pub const WINDOW_SECONDS: i64 = 600;
/// Separates this use of the installation's secret key from every other one.
const PURPOSE: &[u8] = b"veyndo account recovery v1";

/// The signing key derived from the installation's secret key.
pub struct Key([u8; 32]);

impl Key {
    /// Derives the key; an installation key that is not 64 hexadecimal characters gives none.
    pub fn derive(secret: &str) -> Option<Self> {
        if secret.len() != 64 || !secret.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
        mac.update(PURPOSE);
        Some(Self(mac.finalize().into_bytes().into()))
    }
    fn mac(&self, payload: &str) -> Option<Hmac<Sha256>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).ok()?;
        mac.update(payload.as_bytes());
        Some(mac)
    }
}

/// The start of the request window `now` falls into.
pub fn window(now: i64) -> i64 {
    now - now.rem_euclid(WINDOW_SECONDS)
}

/// The token for an account at its current credential revision.
pub fn issue(key: &Key, user: &str, revision: i64, now: i64) -> Option<String> {
    let end = window(now) + WINDOW_SECONDS + MINUTES * 60;
    let payload = URL_SAFE_NO_PAD.encode(format!("{end}.{revision}.{user}"));
    let signature = key.mac(&payload)?.finalize().into_bytes();
    Some(format!("{payload}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// The account and credential revision a valid, unexpired token names.
pub fn read(key: &Key, token: &str, now: i64) -> Option<(String, i64)> {
    if token.len() > 600 {
        return None;
    }
    let (payload, signature) = token.split_once('.')?;
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    key.mac(payload)?.verify_slice(&signature).ok()?;
    let text = String::from_utf8(URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    let mut parts = text.splitn(3, '.');
    let end: i64 = parts.next()?.parse().ok()?;
    let revision: i64 = parts.next()?.parse().ok()?;
    let user = parts.next()?;
    (now < end && !user.is_empty()).then(|| (user.to_owned(), revision))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: &str) -> Key {
        Key::derive(&c.repeat(64)).unwrap()
    }

    #[test]
    fn a_link_names_its_account_and_revision_until_it_ends() {
        let token = issue(&key("a"), "user.one", 7, 1000).unwrap();
        assert_eq!(read(&key("a"), &token, 1000), Some(("user.one".into(), 7)));
        let last = window(1000) + WINDOW_SECONDS + MINUTES * 60 - 1;
        assert!(last >= 1000 + MINUTES * 60 - 1);
        assert!(read(&key("a"), &token, last).is_some());
        assert_eq!(read(&key("a"), &token, last + 1), None);
    }

    #[test]
    fn another_key_a_changed_text_and_a_missing_signature_are_refused() {
        let token = issue(&key("a"), "one", 7, 1000).unwrap();
        assert_eq!(read(&key("b"), &token, 1000), None);
        let (_, signature) = token.split_once('.').unwrap();
        let other = URL_SAFE_NO_PAD.encode("99999999999.7.two");
        assert_eq!(read(&key("a"), &format!("{other}.{signature}"), 1000), None);
        assert_eq!(read(&key("a"), &format!("{other}."), 1000), None);
        assert_eq!(read(&key("a"), &other, 1000), None);
    }

    #[test]
    fn one_window_gives_one_link_and_a_weak_key_gives_none() {
        let first = issue(&key("a"), "one", 7, 600).unwrap();
        assert_eq!(issue(&key("a"), "one", 7, 1199).unwrap(), first);
        assert_ne!(issue(&key("a"), "one", 7, 1200).unwrap(), first);
        assert!(Key::derive("short").is_none());
        assert!(Key::derive(&"z".repeat(64)).is_none());
    }
}
