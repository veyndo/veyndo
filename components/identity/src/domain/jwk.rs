//! Public-key signature checks for the JWK key types agent protocols use: Ed25519 (OKP), ECDSA P-256 (EC) and RSA-PSS (RSA); no key is ever trusted for being embedded in a message.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, ED25519, RSA_PSS_2048_8192_SHA256, RSA_PSS_2048_8192_SHA512,
    RsaPublicKeyComponents, UnparsedPublicKey,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A public JWK as a registry or a mandate header holds it; private members are never read.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Jwk {
    pub kty: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub crv: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub x: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub y: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub n: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub e: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kid: String,
}

/// Decodes base64url without padding, tolerating standard base64 as RFC 9421 byte sequences use it.
pub fn b64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD
        .decode(s.trim_end_matches('='))
        .ok()
        .or_else(|| STANDARD.decode(s).ok())
}

/// SHA-256 of `input` as unpadded base64url: an RFC 7638 thumbprint or an RFC 7636 `S256` PKCE challenge.
pub fn sha256_b64url(input: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(input))
}

/// The algorithm family a signature names, normalised across JOSE (`EdDSA`, `ES256`, `PS256`) and RFC 9421 (`ed25519`, `ecdsa-p256-sha256`, `rsa-pss-sha512`) spellings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Ed25519,
    EcdsaP256,
    RsaPss256,
    RsaPss512,
}

impl Algorithm {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "ed25519" | "eddsa" => Some(Self::Ed25519),
            "es256" | "ecdsa-p256-sha256" => Some(Self::EcdsaP256),
            "ps256" | "rsa-pss-sha256" => Some(Self::RsaPss256),
            "ps512" | "rsa-pss-sha512" => Some(Self::RsaPss512),
            _ => None,
        }
    }
}

impl Jwk {
    /// Verifies `signature` over `message` with this key; a key type that does not fit the algorithm fails.
    pub fn verify(&self, alg: Algorithm, message: &[u8], signature: &[u8]) -> bool {
        match (alg, self.kty.as_str()) {
            (Algorithm::Ed25519, "OKP") if self.crv == "Ed25519" => {
                b64(&self.x).filter(|k| k.len() == 32).is_some_and(|k| {
                    UnparsedPublicKey::new(&ED25519, k)
                        .verify(message, signature)
                        .is_ok()
                })
            }
            (Algorithm::EcdsaP256, "EC") if self.crv == "P-256" => {
                let (Some(x), Some(y)) = (b64(&self.x), b64(&self.y)) else {
                    return false;
                };
                if x.len() != 32 || y.len() != 32 {
                    return false;
                }
                let point = [&[4u8][..], &x, &y].concat();
                UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
                    .verify(message, signature)
                    .is_ok()
            }
            (Algorithm::RsaPss256 | Algorithm::RsaPss512, "RSA") => {
                let (Some(n), Some(e)) = (b64(&self.n), b64(&self.e)) else {
                    return false;
                };
                let params = if alg == Algorithm::RsaPss256 {
                    &RSA_PSS_2048_8192_SHA256
                } else {
                    &RSA_PSS_2048_8192_SHA512
                };
                RsaPublicKeyComponents { n, e }
                    .verify(params, message, signature)
                    .is_ok()
            }
            _ => false,
        }
    }

    /// The RFC 7638 thumbprint, base64url; identifies a key independent of its `kid`.
    pub fn thumbprint(&self) -> String {
        let canonical = match self.kty.as_str() {
            "OKP" => format!(r#"{{"crv":"{}","kty":"OKP","x":"{}"}}"#, self.crv, self.x),
            "EC" => format!(
                r#"{{"crv":"{}","kty":"EC","x":"{}","y":"{}"}}"#,
                self.crv, self.x, self.y
            ),
            _ => format!(r#"{{"e":"{}","kty":"RSA","n":"{}"}}"#, self.e, self.n),
        };
        URL_SAFE_NO_PAD.encode(Sha256::digest(canonical.as_bytes()))
    }

    /// The key is a well-formed public key of a supported type.
    pub fn usable(&self) -> bool {
        match self.kty.as_str() {
            "OKP" => self.crv == "Ed25519" && b64(&self.x).is_some_and(|k| k.len() == 32),
            "EC" => {
                self.crv == "P-256"
                    && b64(&self.x).is_some_and(|k| k.len() == 32)
                    && b64(&self.y).is_some_and(|k| k.len() == 32)
            }
            "RSA" => b64(&self.n).is_some_and(|n| n.len() >= 256) && b64(&self.e).is_some(),
            _ => false,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Algorithm, Jwk};
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair};

    /// A fixed Ed25519 test key and its public JWK.
    pub(crate) fn ed25519() -> (Ed25519KeyPair, Jwk) {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).unwrap();
        let jwk = Jwk {
            kty: "OKP".into(),
            crv: "Ed25519".into(),
            x: URL_SAFE_NO_PAD.encode(pair.public_key().as_ref()),
            kid: "agent-key-1".into(),
            ..Jwk::default()
        };
        (pair, jwk)
    }

    #[test]
    fn ed25519_and_p256_signatures_verify_only_with_their_key() {
        let (pair, jwk) = ed25519();
        let sig = pair.sign(b"message");
        assert!(jwk.usable());
        assert!(jwk.verify(Algorithm::Ed25519, b"message", sig.as_ref()));
        assert!(!jwk.verify(Algorithm::Ed25519, b"messagf", sig.as_ref()));
        assert!(!jwk.verify(Algorithm::EcdsaP256, b"message", sig.as_ref()));
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let ec = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let point = ec.public_key().as_ref();
        let ejwk = Jwk {
            kty: "EC".into(),
            crv: "P-256".into(),
            x: URL_SAFE_NO_PAD.encode(&point[1..33]),
            y: URL_SAFE_NO_PAD.encode(&point[33..65]),
            ..Jwk::default()
        };
        let esig = ec.sign(&rng, b"message").unwrap();
        assert!(ejwk.verify(Algorithm::EcdsaP256, b"message", esig.as_ref()));
        assert!(!ejwk.verify(Algorithm::EcdsaP256, b"other", esig.as_ref()));
        assert_ne!(jwk.thumbprint(), ejwk.thumbprint());
        assert_eq!(Algorithm::parse("EdDSA"), Some(Algorithm::Ed25519));
        assert_eq!(Algorithm::parse("RS256"), None);
    }
}
