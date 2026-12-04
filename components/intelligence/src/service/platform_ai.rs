//! Operator-only platform inference administration: optimistic revision, encrypted write-only keys and an audit without secrets.
use crate::service::models::Models;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_cognition::inference::probe::{self, ProbeRoute};
use veyndo_cognition::inference::{BUILT_IN_OLLAMA, settings, sovereign};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};
use veyndo_kernel::verified_kernel;
use veyndo_shop::http::operator::actor;
use veyndo_shop::store::platform_ai as store;

/// The platform inference configuration as operators see it: stored overrides on the environment defaults, which keys are stored, and the effective providers.
pub async fn get(m: Models<'_>, h: &RequestContext) -> Result<Value> {
    actor(h)?;
    snapshot(m).await
}
async fn snapshot(m: Models<'_>) -> Result<Value> {
    let a = m.core;
    let row = store::read(&a.db).await?;
    let secrets = &row.secrets;
    let stored = &row.data;
    let environment = m.inference.environment_configuration();
    let visible = visible(environment.clone(), stored)?;
    let configured = view::<Configuration>(stored);
    Ok(json!({"revision":row.revision,"settings":visible,
        "stored":{"defaultProvider":stored.get("defaultProvider"),"providers":configured.providers},
        "environment":{"defaultProvider":environment.get("defaultProvider"),"providers":environment.get("providers"),
            "keys":{"openai":probe::environment_key("openai"),"anthropic":probe::environment_key("anthropic")},
            "ollama":probe::environment_ollama(),"loopbackAdmitted":probe::loopback_admitted()},
        "updatedAt":row.updated,"encryptedStorageReady":settings::encryption_ready(),
        "keyStored":{"ollama":secrets.get("ollama").is_some(),"openai":secrets.get("openai").is_some(),"anthropic":secrets.get("anthropic").is_some()},
        "readiness":m.inference.readiness().await.ok(),
        "effective":m.inference.public_providers().await.ok(),"inheritance":"all tenants; replica refresh within 5 seconds"}))
}
/// The environment configuration with the stored default provider, provider routes and sovereignty switch laid over it.
fn visible(mut visible: Value, stored: &Value) -> Result<Value> {
    if let Some(provider) = stored.get("defaultProvider") {
        merge(&mut visible, json!({ "defaultProvider": provider }))?;
    }
    let configured = view::<Configuration>(stored);
    let mut providers = view::<Configuration>(&visible).providers;
    for id in ["ollama", "openai", "anthropic"] {
        // A stored member overrides its inherited value; members left out keep inheriting.
        if let Some(provider) = configured.providers.get(id) {
            let mut merged = providers.remove(id).unwrap_or(Value::Null);
            merge(&mut merged, provider.clone())?;
            providers.insert(id.to_owned(), merged);
        }
    }
    merge(
        &mut visible,
        json!({ "providers": providers, "sovereign": configured.sovereign == true }),
    )?;
    Ok(visible)
}
/// A platform inference configuration save.
#[derive(Deserialize, Default)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
struct PlatformSettings {
    #[serde(deserialize_with = "lenient")]
    settings: SettingsInput,
    #[serde(deserialize_with = "lenient")]
    revision: Option<u64>,
    #[serde(deserialize_with = "lenient")]
    clear_keys: serde_json::Map<String, Value>,
    #[serde(deserialize_with = "lenient")]
    keys: serde_json::Map<String, Value>,
}

/// The stored or environment configuration as the snapshot and checks read it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Configuration {
    #[serde(deserialize_with = "lenient")]
    providers: serde_json::Map<String, Value>,
    sovereign: Value,
}

/// The saved platform configuration document.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredConfiguration {
    default_provider: String,
    providers: StoredRoutes,
    sovereign: bool,
}

/// The saved route of every supported provider, in the order the operator form lists them.
#[derive(Serialize)]
struct StoredRoutes {
    ollama: StoredRoute,
    openai: StoredRoute,
    anthropic: StoredRoute,
}

/// One saved provider route; a left-out model or endpoint inherits the environment value.
#[derive(Serialize)]
struct StoredRoute {
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    endpoint: Option<String>,
    enabled: bool,
}

/// The submitted settings: default provider, per-provider routes and the sovereignty switch.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SettingsInput {
    #[serde(deserialize_with = "lenient")]
    default_provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    providers: serde_json::Map<String, Value>,
    #[serde(deserialize_with = "lenient")]
    sovereign: Option<bool>,
}

/// One provider route.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProviderSettings {
    #[serde(deserialize_with = "lenient")]
    model: Option<String>,
    #[serde(deserialize_with = "lenient")]
    endpoint: Option<String>,
    #[serde(deserialize_with = "lenient")]
    enabled: Option<bool>,
}

const PROVIDERS: [&str; 3] = ["ollama", "openai", "anthropic"];
fn valid_model(s: &str) -> bool {
    s.len() <= 128 && s.is_ascii() && !s.chars().any(char::is_control)
}
/// The submitted routes as they are stored. Empty values and values equal to the environment
/// inherit it, so a placeholder shown in the form is never saved as configuration. A disabled
/// provider keeps only valid values; invalid ones revert to inheritance instead of blocking the save.
fn configuration(input: &SettingsInput, environment: &Value) -> Result<StoredConfiguration> {
    let provider = input
        .default_provider
        .as_deref()
        .filter(|v| PROVIDERS.contains(v))
        .ok_or(bad("Choose a supported default provider"))?;
    let inherited = view::<Configuration>(environment).providers;
    let mut routes = Vec::with_capacity(3);
    for id in PROVIDERS {
        let row: ProviderSettings = input.providers.get(id).map(view).unwrap_or_default();
        let base: ProviderSettings = inherited.get(id).map(view).unwrap_or_default();
        let enabled = row.enabled.ok_or(bad("Provider enabled state required"))?;
        if id == provider && !enabled {
            return Err(bad("The default provider must be enabled"));
        }
        let model = row
            .model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && Some(*s) != base.model.as_deref());
        let model = match model {
            Some(s) if valid_model(s) => Some(s.to_owned()),
            Some(_) if enabled => return Err(bad("Invalid model identifier")),
            _ => None,
        };
        let endpoint = row
            .endpoint
            .as_deref()
            .map(|s| s.trim().trim_end_matches('/'))
            .filter(|s| !s.is_empty());
        let endpoint = match endpoint {
            // The built-in loopback placeholder is only stored where loopback is admitted and typed on purpose.
            Some(s) if s == BUILT_IN_OLLAMA && id == "ollama" && settings::valid_endpoint(s) => {
                Some(s.to_owned())
            }
            Some(s) if Some(s) == base.endpoint.as_deref() => None,
            Some(s) if settings::valid_endpoint(s) => Some(s.to_owned()),
            Some(_) if enabled => {
                return Err(bad(
                    "Provider endpoint must be HTTPS without credentials, query or fragment",
                ));
            }
            _ => None,
        };
        routes.push(StoredRoute {
            model,
            endpoint,
            enabled,
        });
    }
    let [ollama, openai, anthropic]: [StoredRoute; 3] = routes
        .try_into()
        .map_err(|_| bad("Provider routes required"))?;
    Ok(StoredConfiguration {
        default_provider: provider.to_owned(),
        providers: StoredRoutes {
            ollama,
            openai,
            anthropic,
        },
        sovereign: input.sovereign.unwrap_or(false),
    })
}
/// The default provider must be usable after the save: a hosted provider needs a stored or
/// deployment key, Ollama an endpoint from the operator or `OLLAMA_URL`.
fn default_usable(c: &StoredConfiguration, key_stored: impl Fn(&str) -> bool) -> Result<()> {
    let missing = match c.default_provider.as_str() {
        "ollama" => c.providers.ollama.endpoint.is_none() && !probe::environment_ollama(),
        id => !key_stored(id) && !probe::environment_key(id),
    };
    if missing {
        return Err(Error(
            StatusCode::UNPROCESSABLE_ENTITY,
            if c.default_provider == "ollama" {
                "The default provider Ollama has no endpoint; enter your Ollama server URL or choose another default provider".into()
            } else {
                "The default provider has no API key; enter a key or choose another default provider".into()
            },
        ));
    }
    Ok(())
}
/// Saves the platform inference configuration at its revision; keys are sealed write-only and the audit never holds secrets.
pub async fn save(m: Models<'_>, h: &RequestContext, v: &Value) -> Result<Value> {
    let a = m.core;
    let actor = actor(h)?;
    let input: PlatformSettings = view(v);
    let configuration = configuration(&input.settings, &m.inference.environment_configuration())?;
    let provider = configuration.default_provider.clone();
    let sovereign = configuration.sovereign;
    let ollama_endpoint = configuration
        .providers
        .ollama
        .endpoint
        .clone()
        .or_else(|| {
            view::<Configuration>(&m.inference.environment_configuration())
                .providers
                .get("ollama")
                .map(view::<ProviderSettings>)
                .and_then(|p| p.endpoint)
        })
        .unwrap_or_default();
    // Refuse a switch that would only fail closed later: every configured model route must be self-operated.
    if sovereign || sovereign::locked() {
        let blockers = m.inference.sovereign_blockers(&ollama_endpoint);
        if !blockers.is_empty() {
            return Err(Error(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "Sovereign AI mode needs self-hosted endpoints for: {}",
                    blockers.join(", ")
                ),
            ));
        }
    }
    let mut tx = a.db.begin().await?;
    let row = store::lock(&mut *tx).await?;
    if !verified_kernel::revision_admissible(
        input
            .revision
            .filter(|r| *r > 0)
            .ok_or(bad("Positive revision required"))?,
        row.revision as u64,
    ) {
        return Err(conflict("AI configuration changed; reload before saving"));
    }
    let mut secrets = row.secrets;
    for id in ["ollama", "openai", "anthropic"] {
        if input.clear_keys.get(id).and_then(Value::as_bool) == Some(true) {
            secrets.as_object_mut().unwrap().remove(id);
        }
        if let Some(key) = input
            .keys
            .get(id)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            if key.len() > 4096 || key.chars().any(char::is_control) {
                return Err(bad("Invalid provider key"));
            }
            merge(
                &mut secrets,
                json!({ id: settings::seal(id, key).map_err(bad)? }),
            )?;
        }
    }
    default_usable(&configuration, |id| secrets.get(id).is_some())?;
    let data = json!(configuration);
    store::save(
        &mut tx,
        &data,
        &secrets,
        actor,
        &json!({"defaultProvider":provider,"sovereign":sovereign}),
    )
    .await?;
    tx.commit().await?;
    m.inference.invalidate().await;
    snapshot(m).await
}

/// A connection test request: the provider and optional unsaved form values.
#[derive(Deserialize, Default)]
#[serde(default)]
struct TestInput {
    #[serde(deserialize_with = "lenient")]
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    endpoint: Option<String>,
    #[serde(deserialize_with = "lenient")]
    model: Option<String>,
    #[serde(deserialize_with = "lenient")]
    key: Option<String>,
}

/// Tests one provider over the saved route or unsaved form values with a model-list request; the
/// operator sees host, status and model availability, never a key. Nothing is stored.
pub async fn test(m: Models<'_>, h: &RequestContext, v: &Value) -> Result<Value> {
    actor(h)?;
    let input: TestInput = view(v);
    let id = input
        .provider
        .as_deref()
        .filter(|v| PROVIDERS.contains(v))
        .ok_or(bad("Choose a supported provider"))?;
    let base: ProviderSettings = view::<Configuration>(&m.inference.environment_configuration())
        .providers
        .get(id)
        .map(view)
        .unwrap_or_default();
    let endpoint = input
        .endpoint
        .as_deref()
        .map(|s| s.trim().trim_end_matches('/'))
        .filter(|s| !s.is_empty());
    if endpoint.is_some_and(|e| !settings::valid_endpoint(e) && Some(e) != base.endpoint.as_deref())
    {
        return Err(bad(
            "Provider endpoint must be HTTPS without credentials, query or fragment",
        ));
    }
    let model = input
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if model.is_some_and(|s| !valid_model(s)) {
        return Err(bad("Invalid model identifier"));
    }
    let key = input.key.as_deref().filter(|s| !s.is_empty());
    if key.is_some_and(|k| k.len() > 4096 || k.chars().any(char::is_control)) {
        return Err(bad("Invalid provider key"));
    }
    m.inference
        .probe(
            id,
            ProbeRoute {
                endpoint,
                model,
                key,
            },
        )
        .await
        .map_err(|e| Error(StatusCode::SERVICE_UNAVAILABLE, e))
}

#[cfg(test)]
mod tests {
    use super::{
        BUILT_IN_OLLAMA, SettingsInput, StoredConfiguration, StoredRoute, StoredRoutes,
        configuration, settings, visible,
    };
    use serde_json::{Value, json};
    use veyndo_core::document::view;

    /// The stored Ollama route for a typed built-in endpoint: kept only where the process admits
    /// loopback (`INFERENCE_ALLOW_LOOPBACK=true`, as in the integration environment), else inherited.
    fn built_in_ollama(enabled: bool) -> Value {
        if settings::valid_endpoint(BUILT_IN_OLLAMA) {
            json!({"endpoint":BUILT_IN_OLLAMA,"enabled":enabled})
        } else {
            json!({"enabled":enabled})
        }
    }

    fn route(model: &str, endpoint: &str, enabled: bool) -> StoredRoute {
        StoredRoute {
            model: Some(model.into()),
            endpoint: Some(endpoint.into()),
            enabled,
        }
    }
    fn environment() -> Value {
        json!({"defaultProvider":"ollama","providers":{
            "ollama":{"endpoint":"http://127.0.0.1:11434","model":"qwen3.6:35b","enabled":true},
            "openai":{"endpoint":"https://api.openai.com/v1","model":"gpt-6-sol","enabled":true},
            "anthropic":{"endpoint":"https://api.anthropic.com/v1","model":"claude-sonnet-5-5","enabled":true}}})
    }
    fn input(settings: Value) -> SettingsInput {
        view(&settings)
    }

    #[test]
    fn disabled_providers_are_saved_beside_an_enabled_default() {
        // The form's round trip of every visible value: Ollama and Claude switched off, OpenAI default.
        let mut settings = environment();
        settings["defaultProvider"] = json!("openai");
        settings["providers"]["ollama"]["enabled"] = json!(false);
        settings["providers"]["anthropic"]["enabled"] = json!(false);
        let saved = json!(configuration(&input(settings.clone()), &environment()).unwrap());
        assert_eq!(
            saved,
            json!({"defaultProvider":"openai","providers":{"ollama":built_in_ollama(false),
                "openai":{"enabled":true},"anthropic":{"enabled":false}},"sovereign":false})
        );
        // A disabled provider's unusable leftovers revert to inheritance instead of blocking the save.
        settings["providers"]["ollama"]["endpoint"] = json!("http://ollama.example.test");
        settings["providers"]["anthropic"]["model"] = json!("bad\u{7}model");
        let saved = json!(configuration(&input(settings.clone()), &environment()).unwrap());
        assert_eq!(saved["providers"]["ollama"], json!({"enabled":false}));
        assert_eq!(saved["providers"]["anthropic"], json!({"enabled":false}));
        // Switching off the default itself is still refused.
        settings["defaultProvider"] = json!("ollama");
        assert_eq!(
            configuration(&input(settings), &environment())
                .err()
                .unwrap()
                .1,
            "The default provider must be enabled"
        );
    }

    #[test]
    fn placeholders_inherit_and_typed_values_are_stored() {
        let settings = json!({"defaultProvider":"ollama","providers":{
            "ollama":{"endpoint":"http://127.0.0.1:11434/","model":"","enabled":true},
            "openai":{"endpoint":"https://proxy.example.test/v1/","model":"gpt-custom","enabled":true},
            "anthropic":{"enabled":true}}});
        let saved = json!(configuration(&input(settings), &environment()).unwrap());
        // The built-in loopback value inherits unless this process admits loopback endpoints.
        assert_eq!(saved["providers"]["ollama"], built_in_ollama(true));
        assert_eq!(
            saved["providers"]["openai"],
            json!({"model":"gpt-custom","endpoint":"https://proxy.example.test/v1","enabled":true})
        );
        assert_eq!(saved["providers"]["anthropic"], json!({"enabled":true}));
        // An enabled provider with an unusable endpoint is refused.
        let wrong = json!({"defaultProvider":"openai","providers":{
            "ollama":{"enabled":true},"openai":{"endpoint":"http://plain.example.test","enabled":true},
            "anthropic":{"enabled":true}}});
        assert!(configuration(&input(wrong), &environment()).is_err());
    }

    #[test]
    fn stored_configuration_keeps_the_indexed_shape() {
        let mut old = json!({"defaultProvider":"openai","providers":{}});
        old["providers"]["ollama"] = json!({"model":"m1","endpoint":"http://o","enabled":true});
        old["providers"]["openai"] = json!({"model":"m2","endpoint":"https://a","enabled":true});
        old["providers"]["anthropic"] =
            json!({"model":"m3","endpoint":"https://b","enabled":false});
        old["sovereign"] = json!(false);
        let new = json!(StoredConfiguration {
            default_provider: "openai".into(),
            providers: StoredRoutes {
                ollama: route("m1", "http://o", true),
                openai: route("m2", "https://a", true),
                anthropic: route("m3", "https://b", false),
            },
            sovereign: false,
        });
        assert_eq!(new.to_string(), old.to_string());
    }

    #[test]
    fn visible_configuration_lays_stored_members_over_the_environment() {
        let environment = json!({"defaultProvider":"ollama","providers":{
            "ollama":{"endpoint":"http://o","model":"l","enabled":true},
            "openai":{"endpoint":"https://a","model":"g","enabled":true},
            "anthropic":{"endpoint":"https://b","model":"c","enabled":true}}});
        for stored in [
            json!({}),
            json!({"defaultProvider":"openai","providers":{"openai":{"model":"x"}},"sovereign":true}),
            json!({"providers":{"anthropic":{"enabled":false},"other":{}},"sovereign":"yes"}),
        ] {
            let mut old = environment.clone();
            if let Some(provider) = stored.get("defaultProvider") {
                old["defaultProvider"] = provider.clone();
            }
            for id in ["ollama", "openai", "anthropic"] {
                if let Some(provider) = stored["providers"].get(id) {
                    for (field, value) in provider.as_object().unwrap() {
                        old["providers"][id][field] = value.clone();
                    }
                }
            }
            old["sovereign"] = json!(stored["sovereign"] == true);
            let new = visible(environment.clone(), &stored).unwrap();
            assert_eq!(new, old);
        }
    }
}
