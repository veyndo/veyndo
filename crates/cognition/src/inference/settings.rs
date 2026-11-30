//! Shared operator settings; AES-GCM secrets are never part of merchant/operator read responses.
use super::{Inference, Value, env, json};
use veyndo_core::document::{lenient, view};

pub fn encryption_ready() -> bool {
    encryption_key().is_ok()
}
fn encryption_key() -> Result<Vec<u8>, String> {
    let raw =
        env::var("PLATFORM_SECRET_KEY").map_err(|_| "Platform secret storage is not configured")?;
    if raw.len() != 64 || !raw.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("PLATFORM_SECRET_KEY must contain 64 hexadecimal characters".into());
    }
    (0..64)
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&raw[i..i + 2], 16)
                .map_err(|_| "Invalid platform encryption key".into())
        })
        .collect()
}
fn cipher() -> Result<veyndo_app_authority::vault::Vault, String> {
    veyndo_app_authority::vault::Vault::new(&encryption_key()?)
}
pub fn seal(provider: &str, secret: &str) -> Result<String, String> {
    cipher()?.seal(provider, secret)
}
pub fn open(provider: &str, encoded: &str) -> Result<String, String> {
    cipher()?.open(provider, encoded)
}
pub fn valid_endpoint(value: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(value) else {
        return false;
    };
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    (url.scheme() == "https"
        || local && env::var("INFERENCE_ALLOW_LOOPBACK").as_deref() == Ok("true"))
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.host_str().is_some()
        && value.len() <= 300
}
/// Redact credentials accidentally embedded in private environment URLs before operator display.
fn safe_endpoint(value: &str) -> String {
    let Ok(mut url) = reqwest::Url::parse(value) else {
        return String::new();
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_query(None);
    url.set_fragment(None);
    url.to_string().trim_end_matches('/').to_string()
}
/// The operator's platform AI document, typed as the runtime reads it.
#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PlatformAi {
    #[serde(deserialize_with = "lenient")]
    default_provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    providers: serde_json::Map<String, Value>,
    sovereign: Value,
}

/// The provider entries of the stored platform AI document, rewritten when keys are opened.
#[derive(serde::Deserialize, serde::Serialize, Default)]
#[serde(default)]
struct StoredProviders {
    #[serde(deserialize_with = "lenient")]
    providers: serde_json::Map<String, Value>,
}

/// A provider key opened from its sealed secret.
#[derive(serde::Serialize)]
struct OpenedKey {
    key: String,
}

/// One provider entry of the platform AI document.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct ProviderRow {
    #[serde(deserialize_with = "lenient")]
    endpoint: Option<String>,
    #[serde(deserialize_with = "lenient")]
    model: Option<String>,
    #[serde(deserialize_with = "lenient")]
    key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    enabled: Option<bool>,
}

impl Inference {
    pub fn with_database(mut self, db: crate::scoped_pool::ScopedPool) -> Self {
        self.budget_db = Some(db.clone());
        self.db = Some(db);
        self
    }
    pub async fn invalidate(&self) {
        *self.settings.lock().await = None;
    }
    pub async fn resolved(&self) -> Result<Self, String> {
        let Some(db) = &self.db else {
            return Ok(self.clone());
        };
        let mut cache = self.settings.lock().await;
        if cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed().as_secs() >= 5)
        {
            let row = crate::tenant_scope::scoped(crate::tenant_scope::Scope::System, async {
                let host = crate::ports::host().ok_or("Platform AI configuration unavailable")?;
                host.platform_ai(db).await.map_err(|e| e.1)
            })
            .await
            .map_err(|_| "Platform AI configuration unavailable")?;
            let mut data = row.data;
            for id in ["ollama", "openai", "anthropic"] {
                if let Some(secret) = row.secrets.get(id).and_then(Value::as_str) {
                    // The opened key joins the provider entry; other provider members stay as stored.
                    let mut stored: StoredProviders = view(&data);
                    let mut entry = stored.providers.remove(id).unwrap_or(Value::Null);
                    let key = OpenedKey {
                        key: open(id, secret)?,
                    };
                    veyndo_core::document::merge(&mut entry, key).map_err(|e| e.1)?;
                    stored.providers.insert(id.into(), entry);
                    veyndo_core::document::merge(&mut data, stored).map_err(|e| e.1)?;
                }
            }
            *cache = Some((std::time::Instant::now(), data));
        }
        let data: PlatformAi = view(&cache.as_ref().unwrap().1);
        let mut runtime = self.clone();
        runtime.db = None;
        if let Some(provider) = data.default_provider.as_deref() {
            runtime.default_provider = serde_json::from_value(json!(provider))
                .map_err(|_| "Invalid default AI provider")?;
        }
        let mut stored_ollama = false;
        for id in ["ollama", "openai", "anthropic"] {
            let row: ProviderRow = data.providers.get(id).map(view).unwrap_or_default();
            let (endpoint, model, key) = match id {
                "ollama" => (
                    &mut runtime.ollama,
                    &mut runtime.local_model,
                    &mut runtime.ollama_key,
                ),
                "openai" => (
                    &mut runtime.openai_url,
                    &mut runtime.openai_model,
                    &mut runtime.openai_key,
                ),
                _ => (
                    &mut runtime.anthropic_url,
                    &mut runtime.anthropic_model,
                    &mut runtime.anthropic_key,
                ),
            };
            if let Some(value) = row.endpoint {
                // A round-tripped built-in placeholder is not a configured Ollama server.
                stored_ollama |= id == "ollama"
                    && (value != super::BUILT_IN_OLLAMA || super::probe::loopback_admitted());
                *endpoint = value;
            }
            if let Some(value) = row.model {
                *model = value;
            }
            if let Some(value) = row.key {
                *key = Some(value);
            }
            if row.enabled == Some(false) {
                runtime.disabled.push(id.to_string());
            }
        }
        runtime.ollama_explicit |= stored_ollama;
        runtime.apply_sovereign(data.sovereign == true);
        Ok(runtime)
    }
    pub async fn public_providers(&self) -> Result<Value, String> {
        Ok(self.resolved().await?.providers())
    }
    /// Operator-visible environment defaults; key material is deliberately excluded.
    pub fn environment_configuration(&self) -> Value {
        json!({"defaultProvider":self.default_provider,"providers":{
            "ollama":{"endpoint":safe_endpoint(&self.ollama),"model":self.local_model,"enabled":true},
            "openai":{"endpoint":safe_endpoint(&self.openai_url),"model":self.openai_model,"enabled":true},
            "anthropic":{"endpoint":safe_endpoint(&self.anthropic_url),"model":self.anthropic_model,"enabled":true}}})
    }
    /// Private server adapter for embeddings/images; never returned by an HTTP route.
    pub async fn connection(&self, id: &str) -> Result<(String, Option<String>, String), String> {
        let r = self.resolved().await?;
        if r.disabled.iter().any(|v| v == id) {
            return Err("Provider is disabled by the platform operator".into());
        }
        let endpoint = match id {
            "openai" => &r.openai_url,
            "anthropic" => &r.anthropic_url,
            _ => &r.ollama,
        };
        r.admit(id, endpoint)?;
        match id {
            "openai" => Ok((r.openai_url, r.openai_key, r.openai_model)),
            "anthropic" => Ok((r.anthropic_url, r.anthropic_key, r.anthropic_model)),
            "ollama" => Ok((r.ollama, r.ollama_key, r.local_model)),
            _ => Err("Unknown inference provider".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes_gcm::{
        Aes256Gcm, KeyInit,
        aead::{Aead, AeadCore, OsRng, Payload},
    };
    #[test]
    fn encrypted_payload_authenticates_provider_and_rejects_damage() {
        // No environment secrets in tests: use the same AEAD primitive with a synthetic in-memory key.
        let cipher = Aes256Gcm::new_from_slice(&[7; 32]).unwrap();
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let bytes = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: b"synthetic",
                    aad: b"openai",
                },
            )
            .unwrap();
        assert_eq!(
            cipher
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &bytes,
                        aad: b"openai"
                    }
                )
                .unwrap(),
            b"synthetic"
        );
        assert!(
            cipher
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &bytes,
                        aad: b"anthropic"
                    }
                )
                .is_err()
        );
        assert!(!valid_endpoint("https://key@api.openai.com/v1"));
        assert!(!valid_endpoint("file:///tmp/secrets"));
        assert!(!valid_endpoint("https://api.openai.com/v1?key=secret"));
        assert!(valid_endpoint("https://api.openai.com/v1"));
        assert_eq!(
            safe_endpoint("https://key:secret@example.test/v1?token=secret#private"),
            "https://example.test/v1"
        );
    }
}
