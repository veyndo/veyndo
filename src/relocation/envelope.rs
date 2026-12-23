//! The sealed envelope around the archive of a moving shop. It is encrypted for the public key of one target installation: a key agreement with a key made for this archive alone (X25519), a key derived from it (HKDF-SHA256) and authenticated pieces in a fixed order (AES-256-GCM). A piece that was changed, left out or put elsewhere is named by its number.
use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use veyndo_core::{Error, Result, StatusCode, bad};
use x25519_dalek::{PublicKey, StaticSecret};

/// The format of the archive; it is part of every derived key.
pub(super) const FORMAT: &str = "veyndo-shop-move/1";
/// Plain text in one sealed piece.
const PIECE: usize = 1024 * 1024;
/// The authentication tag of a piece.
const TAG: usize = 16;
/// The top bit of a length marks the last piece.
const LAST: u32 = 1 << 31;
/// The first line of the file, in the clear.
pub(super) const HEADER_LIMIT: usize = 4096;

/// The first line of an archive: which shop it carries and for whom it is sealed. Every piece is bound to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Header {
    pub format: String,
    pub shop: String,
    #[serde(rename = "move")]
    pub id: String,
    pub target_key: String,
    pub ephemeral_key: String,
}

/// Lower-case hexadecimal text.
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any key length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// One block of HKDF-SHA256 (RFC 5869).
fn derived(salt: &[u8], secret: &[u8], info: &[u8]) -> [u8; 32] {
    let extracted = hmac(salt, &[secret]);
    hmac(&extracted, &[info, &[1]])
}

/// The key of an installation that receives shops. Its secret half follows from the platform key, so nobody has to keep another one.
pub(super) struct TargetKey(StaticSecret);

impl TargetKey {
    pub(super) fn of(platform_key: &[u8]) -> Self {
        Self(StaticSecret::from(derived(
            b"veyndo",
            platform_key,
            b"veyndo-shop-move/1 target",
        )))
    }
    /// The public half as the operator hands it on: 64 digits and a short check against typing errors.
    pub(super) fn public(&self) -> String {
        shown(PublicKey::from(&self.0).as_bytes())
    }
}

fn shown(key: &[u8; 32]) -> String {
    let key = hex(key);
    let check = hex(&Sha256::digest(key.as_bytes())[..4]);
    format!("{key}-{check}")
}

/// Reads the public key of a target as an operator hands it on.
pub(super) fn public_key(text: &str) -> Result<[u8; 32]> {
    let text = text.trim().to_ascii_lowercase();
    text.split_once('-')
        .and_then(|(key, _)| unhex(key))
        .filter(|key| shown(key) == text)
        .ok_or_else(|| bad("This is not the key of an installation; copy it again from the target"))
}

fn cipher(shared: &[u8], ephemeral: &[u8; 32], target: &[u8; 32]) -> Aes256Gcm {
    let salt = [ephemeral.as_slice(), target.as_slice()].concat();
    let key = derived(&salt, shared, FORMAT.as_bytes());
    Aes256Gcm::new_from_slice(&key).expect("a key of 32 bytes")
}

fn nonce(index: u64, last: bool) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(&index.to_be_bytes());
    nonce[11] = u8::from(last);
    nonce
}

/// Seals plain text piece by piece.
pub(super) struct Sealer {
    cipher: Aes256Gcm,
    bound: [u8; 32],
    plain: Vec<u8>,
    index: u64,
}

impl Sealer {
    /// Starts an archive for `target`; returns the first line of the file with the sealer. `fresh` is the secret half of a key nobody uses again.
    pub(super) fn new(
        shop: &str,
        id: &str,
        target: &[u8; 32],
        fresh: [u8; 32],
    ) -> Result<(Vec<u8>, Self)> {
        let secret = StaticSecret::from(fresh);
        let ephemeral = PublicKey::from(&secret);
        let shared = secret.diffie_hellman(&PublicKey::from(*target));
        if !shared.was_contributory() {
            return Err(bad("The key of the target is not usable"));
        }
        let header = Header {
            format: FORMAT.into(),
            shop: shop.into(),
            id: id.into(),
            target_key: hex(target),
            ephemeral_key: hex(ephemeral.as_bytes()),
        };
        let mut line = serde_json::to_vec(&header).map_err(|e| bad(e.to_string()))?;
        line.push(b'\n');
        let sealer = Self {
            cipher: cipher(shared.as_bytes(), ephemeral.as_bytes(), target),
            bound: Sha256::digest(&line).into(),
            plain: Vec::with_capacity(PIECE),
            index: 0,
        };
        Ok((line, sealer))
    }

    /// Adds plain text; full pieces go to `out`.
    pub(super) fn push(&mut self, mut text: &[u8], out: &mut Vec<u8>) -> Result<()> {
        while !text.is_empty() {
            // A full piece waits until more text shows that it is not the last one.
            if self.plain.len() == PIECE {
                self.seal(false, out)?;
            }
            let taken = text.len().min(PIECE - self.plain.len());
            self.plain.extend_from_slice(&text[..taken]);
            text = &text[taken..];
        }
        Ok(())
    }

    pub(super) fn finish(mut self, out: &mut Vec<u8>) -> Result<()> {
        self.seal(true, out)
    }

    fn seal(&mut self, last: bool, out: &mut Vec<u8>) -> Result<()> {
        let sealed = self
            .cipher
            .encrypt(
                &Nonce::from(nonce(self.index, last)),
                Payload {
                    msg: &self.plain,
                    aad: &self.bound,
                },
            )
            .map_err(|_| {
                Error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "The archive could not be sealed".into(),
                )
            })?;
        let length = u32::try_from(sealed.len()).expect("a piece is small");
        out.extend_from_slice(&(length | if last { LAST } else { 0 }).to_be_bytes());
        out.extend_from_slice(&sealed);
        self.plain.clear();
        self.index += 1;
        Ok(())
    }
}

/// The header of an archive from its first bytes, if they contain the whole line.
pub(super) fn header(bytes: &[u8]) -> Result<Option<(Header, usize)>> {
    let Some(end) = bytes.iter().take(HEADER_LIMIT).position(|b| *b == b'\n') else {
        return if bytes.len() >= HEADER_LIMIT {
            Err(bad("This file is not the archive of a shop"))
        } else {
            Ok(None)
        };
    };
    let header: Header = serde_json::from_slice(&bytes[..end])
        .map_err(|_| bad("This file is not the archive of a shop"))?;
    if header.format != FORMAT {
        return Err(bad(format!(
            "This installation reads archives of the format {FORMAT}, not {}",
            header.format
        )));
    }
    Ok(Some((header, end + 1)))
}

/// Opens an archive piece by piece.
pub(super) struct Opener<'a> {
    key: &'a TargetKey,
    cipher: Option<(Aes256Gcm, [u8; 32])>,
    waiting: Vec<u8>,
    index: u64,
    offset: u64,
    finished: bool,
}

impl<'a> Opener<'a> {
    pub(super) fn new(key: &'a TargetKey) -> Self {
        Self {
            key,
            cipher: None,
            waiting: Vec::new(),
            index: 0,
            offset: 0,
            finished: false,
        }
    }

    /// Takes the next bytes of the file and gives the plain text they complete.
    pub(super) fn push(&mut self, bytes: &[u8]) -> Result<Vec<u8>> {
        self.waiting.extend_from_slice(bytes);
        let mut plain = Vec::new();
        if self.cipher.is_none() {
            let Some((header, length)) = header(&self.waiting)? else {
                return Ok(plain);
            };
            let own = PublicKey::from(&self.key.0);
            let ephemeral = unhex(&header.ephemeral_key)
                .ok_or_else(|| bad("This file is not the archive of a shop"))?;
            if unhex(&header.target_key) != Some(*own.as_bytes()) {
                return Err(bad(format!(
                    "The archive is sealed for another installation (key {}), this one has {}",
                    header.target_key,
                    hex(own.as_bytes())
                )));
            }
            let shared = self.key.0.diffie_hellman(&PublicKey::from(ephemeral));
            if !shared.was_contributory() {
                return Err(bad("This file is not the archive of a shop"));
            }
            let bound = Sha256::digest(&self.waiting[..length]).into();
            self.cipher = Some((cipher(shared.as_bytes(), &ephemeral, own.as_bytes()), bound));
            self.waiting.drain(..length);
            self.offset += length as u64;
        }
        let Some((cipher, bound)) = &self.cipher else {
            return Ok(plain);
        };
        let mut at = 0;
        while !self.finished && self.waiting.len() - at >= 4 {
            let marked = u32::from_be_bytes(self.waiting[at..at + 4].try_into().expect("4 bytes"));
            let (length, last) = ((marked & !LAST) as usize, marked & LAST != 0);
            let place = || {
                bad(format!(
                    "The archive was changed in piece {} (from byte {})",
                    self.index + 1,
                    self.offset + at as u64
                ))
            };
            if !(TAG..=PIECE + TAG).contains(&length) {
                return Err(place());
            }
            if self.waiting.len() - at - 4 < length {
                break;
            }
            let opened = cipher
                .decrypt(
                    &Nonce::from(nonce(self.index, last)),
                    Payload {
                        msg: &self.waiting[at + 4..at + 4 + length],
                        aad: bound,
                    },
                )
                .map_err(|_| place())?;
            plain.extend_from_slice(&opened);
            at += 4 + length;
            self.index += 1;
            self.finished = last;
        }
        self.waiting.drain(..at);
        self.offset += at as u64;
        if self.finished && !self.waiting.is_empty() {
            return Err(bad(format!(
                "The archive goes on after its end (from byte {})",
                self.offset
            )));
        }
        Ok(plain)
    }

    /// The file is over: its last piece must have been seen.
    pub(super) fn finish(&self) -> Result<()> {
        if self.finished {
            return Ok(());
        }
        Err(bad(format!(
            "The archive ends early, after piece {} (byte {})",
            self.index, self.offset
        )))
    }
}

/// A code two installations can agree on without speaking to each other: it follows from the platform key of the source and names one move.
pub(super) fn code(key: &[u8], purpose: &str, shop: &str, id: &str) -> String {
    hex(&hmac(
        key,
        &[
            b"veyndo-shop-move/1 ",
            purpose.as_bytes(),
            b"\n",
            shop.as_bytes(),
            b"\n",
            id.as_bytes(),
        ],
    )[..16])
}

/// Compares two codes in the same time wherever they differ.
pub(super) fn same(given: &str, expected: &str) -> bool {
    let given = given.trim().to_ascii_lowercase();
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0, |d, (a, b)| d | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sealed(text: &[u8]) -> (TargetKey, Vec<u8>) {
        let key = TargetKey::of(&[7; 32]);
        let target = public_key(&key.public()).unwrap();
        let (mut file, mut sealer) =
            Sealer::new("shop", &"a".repeat(32), &target, [9; 32]).unwrap();
        for part in text.chunks(300_000) {
            sealer.push(part, &mut file).unwrap();
        }
        sealer.finish(&mut file).unwrap();
        (key, file)
    }

    fn opened(key: &TargetKey, file: &[u8]) -> Result<Vec<u8>> {
        let mut opener = Opener::new(key);
        let mut text = Vec::new();
        for part in file.chunks(700_001) {
            text.extend(opener.push(part)?);
        }
        opener.finish()?;
        Ok(text)
    }

    #[test]
    fn an_archive_opens_with_the_key_it_was_sealed_for() {
        for length in [0, 5, PIECE, PIECE * 2 + 17] {
            let text: Vec<u8> = (0..length).map(|i| (i % 251) as u8).collect();
            let (key, file) = sealed(&text);
            assert_eq!(opened(&key, &file).unwrap(), text);
            let refused = opened(&TargetKey::of(&[8; 32]), &file).unwrap_err();
            assert!(refused.1.contains("another installation"), "{}", refused.1);
        }
    }

    #[test]
    fn a_changed_missing_or_added_piece_is_named() {
        let text = vec![b'x'; PIECE * 2 + 17];
        let (key, file) = sealed(&text);
        let first = file.iter().position(|b| *b == b'\n').unwrap() + 1;
        let second = first + 4 + PIECE + TAG;
        let mut changed = file.clone();
        changed[second + 100] ^= 1;
        assert!(opened(&key, &changed).unwrap_err().1.contains("piece 2"));
        let without = [&file[..first], &file[second..]].concat();
        assert!(opened(&key, &without).unwrap_err().1.contains("piece 1"));
        assert!(
            opened(&key, &file[..second])
                .unwrap_err()
                .1
                .contains("ends early, after piece 1")
        );
        let longer = [&file[..], b"more"].concat();
        assert!(
            opened(&key, &longer)
                .unwrap_err()
                .1
                .contains("after its end")
        );
        let mut renamed = file.clone();
        let place = renamed.windows(4).position(|w| w == b"shop").unwrap();
        renamed[place] = b'c';
        assert!(opened(&key, &renamed).is_err());
    }

    #[test]
    fn a_key_with_a_typing_error_is_refused() {
        let key = TargetKey::of(&[7; 32]).public();
        assert!(public_key(&format!(" {} ", key.to_uppercase())).is_ok());
        let wrong = format!(
            "{}{}",
            if key.starts_with('0') { '1' } else { '0' },
            &key[1..]
        );
        assert!(public_key(&wrong).is_err());
        assert!(public_key("").is_err());
    }

    #[test]
    fn codes_differ_by_purpose_shop_and_move() {
        let code = |p, s, m| super::code(&[1; 32], p, s, m);
        let one = code("arrival", "a", "1");
        assert_ne!(one, code("opening", "a", "1"));
        assert_ne!(one, code("arrival", "b", "1"));
        assert_ne!(one, code("arrival", "a", "2"));
        assert!(same(&format!(" {} ", one.to_uppercase()), &one));
        assert!(!same(&one[1..], &one));
    }
}
