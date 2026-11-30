//! Operator readiness and connection tests: route problems are named before a model call fails, and a test only lists models (no prompt, no paid request); keys never leave the server.
use super::{Inference, Value, env, json};
use std::time::{Duration, Instant};

const PROVIDERS: [&str; 3] = ["ollama", "openai", "anthropic"];
const TIMEOUT: Duration = Duration::from_secs(8);
/// A model list larger than this is not read; the test then reports the model as unknown.
const LIST_LIMIT: usize = 4 << 20;

/// Unsaved form values the operator wants to test instead of the saved route.
#[derive(Default)]
pub struct ProbeRoute<'a> {
    pub endpoint: Option<&'a str>,
    pub model: Option<&'a str>,
    pub key: Option<&'a str>,
}

/// One provider route as the runtime would use it.
struct Route {
    endpoint: String,
    key: Option<String>,
    model: String,
}

/// Loopback means "this host or container": correct beside a local model server, a placeholder in a hosted deployment.
fn loopback(endpoint: &str) -> bool {
    reqwest::Url::parse(endpoint).is_ok_and(|url| {
        url.host_str().is_some_and(|host| {
            let host = host.trim_matches(['[', ']']).to_ascii_lowercase();
            host == "localhost"
                || host.ends_with(".localhost")
                || host
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|address| address.is_loopback())
        })
    })
}
fn host(endpoint: &str) -> Option<String> {
    reqwest::Url::parse(endpoint)
        .ok()?
        .host_str()
        .map(str::to_owned)
}
/// Model identifiers listed by Ollama (`models[].name`) or OpenAI/Anthropic (`data[].id`).
fn listed(body: &Value) -> Option<Vec<&str>> {
    if body.get("has_more") == Some(&Value::Bool(true)) {
        return None;
    }
    let (rows, field) = match body.get("models") {
        Some(rows) => (rows, "name"),
        None => (body.get("data")?, "id"),
    };
    Some(
        rows.as_array()?
            .iter()
            .filter_map(|row| row.get(field).and_then(Value::as_str))
            .collect(),
    )
}
/// Ollama lists `name:latest` for a model requested without a tag.
fn available(models: &[&str], model: &str) -> bool {
    models
        .iter()
        .any(|m| *m == model || m.strip_suffix(":latest") == Some(model))
}
fn outcome(id: &str, route: &Route, reason: &str) -> Value {
    json!({"provider":id,"reachable":false,"reason":reason,"model":route.model,"host":host(&route.endpoint)})
}

/// A deployment credential (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`) the provider falls back to without a stored key.
pub fn environment_key(id: &str) -> bool {
    let name = match id {
        "openai" => "OPENAI_API_KEY",
        "anthropic" => "ANTHROPIC_API_KEY",
        _ => return false,
    };
    env::var(name).is_ok_and(|v| !v.is_empty())
}
/// `OLLAMA_URL` names the deployment's Ollama server; without it only the built-in loopback placeholder remains.
pub fn environment_ollama() -> bool {
    env::var("OLLAMA_URL").is_ok_and(|v| !v.is_empty())
}
/// Whether this deployment admits loopback model endpoints (`INFERENCE_ALLOW_LOOPBACK=true`, local development).
pub fn loopback_admitted() -> bool {
    env::var("INFERENCE_ALLOW_LOOPBACK").as_deref() == Ok("true")
}

impl Inference {
    fn route(&self, id: &str) -> Option<Route> {
        let (endpoint, key, model) = match id {
            "ollama" => (&self.ollama, &self.ollama_key, &self.local_model),
            "openai" => (&self.openai_url, &self.openai_key, &self.openai_model),
            "anthropic" => (
                &self.anthropic_url,
                &self.anthropic_key,
                &self.anthropic_model,
            ),
            _ => return None,
        };
        Some(Route {
            endpoint: endpoint.trim_end_matches('/').to_owned(),
            key: key.clone(),
            model: model.clone(),
        })
    }
    /// Why each provider would fail before any request leaves: disabled, no key, no configured
    /// Ollama route, or a loopback endpoint where loopback is not admitted (a hosted deployment).
    pub async fn readiness(&self) -> Result<Value, String> {
        let r = self.resolved().await?;
        let hosted = !loopback_admitted();
        let mut report = serde_json::Map::new();
        for id in PROVIDERS {
            let route = r.route(id).expect("a supported provider");
            let mut issues = vec![];
            if r.disabled.iter().any(|v| v == id) {
                issues.push("disabled");
            }
            if id == "ollama" && !r.ollama_explicit {
                issues.push("notConfigured");
            }
            if id != "ollama" && route.key.is_none() {
                issues.push("keyMissing");
            }
            if hosted && loopback(&route.endpoint) {
                issues.push("loopback");
            }
            report.insert(
                id.into(),
                json!({"ready":issues.is_empty(),"issues":issues,"host":host(&route.endpoint),
                    "keyAvailable":route.key.is_some(),"model":route.model}),
            );
        }
        Ok(Value::Object(report))
    }
    /// Lists the provider's models over the saved route or the given unsaved values. A stored key is
    /// only sent to the saved endpoint; another endpoint needs its own key in the request.
    pub async fn probe(&self, id: &str, input: ProbeRoute<'_>) -> Result<Value, String> {
        let r = self.resolved().await?;
        let mut route = r.route(id).ok_or("Unknown inference provider")?;
        if let Some(endpoint) = input
            .endpoint
            .map(|e| e.trim_end_matches('/'))
            .filter(|e| *e != route.endpoint)
        {
            route.key = None;
            route.endpoint = endpoint.to_owned();
        }
        if let Some(model) = input.model.filter(|m| !m.is_empty()) {
            model.clone_into(&mut route.model);
        }
        if let Some(key) = input.key.filter(|k| !k.is_empty()) {
            route.key = Some(key.to_owned());
        }
        if r.admit(id, &route.endpoint).is_err() {
            return Ok(outcome(id, &route, "sovereignRefused"));
        }
        let request = match (id, &route.key) {
            ("ollama", key) => {
                let request = r.http.get(format!("{}/api/tags", route.endpoint));
                match key {
                    Some(key) => request.bearer_auth(key),
                    None => request,
                }
            }
            (_, None) => return Ok(outcome(id, &route, "keyMissing")),
            ("openai", Some(key)) => r
                .http
                .get(format!("{}/models", route.endpoint))
                .bearer_auth(key),
            (_, Some(key)) => r
                .http
                .get(format!("{}/models?limit=1000", route.endpoint))
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01"),
        };
        let started = Instant::now();
        let response = match request.timeout(TIMEOUT).send().await {
            Ok(response) => response,
            Err(e) => {
                return Ok(outcome(
                    id,
                    &route,
                    if e.is_timeout() {
                        "timeout"
                    } else {
                        "unreachable"
                    },
                ));
            }
        };
        let latency = started.elapsed().as_millis() as u64;
        let status = response.status();
        let reason = match status.as_u16() {
            200..=299 => None,
            401 | 403 => Some("unauthorized"),
            404 => Some("notFound"),
            _ => Some("httpError"),
        };
        let models = match reason {
            None if response.content_length().unwrap_or(0) as usize <= LIST_LIMIT => response
                .bytes()
                .await
                .ok()
                .filter(|b| b.len() <= LIST_LIMIT)
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok()),
            _ => None,
        };
        let available = models
            .as_ref()
            .and_then(listed)
            .map(|models| available(&models, &route.model));
        let reason = reason.unwrap_or(if available == Some(false) {
            "modelMissing"
        } else {
            "ok"
        });
        Ok(
            json!({"provider":id,"reachable":true,"status":status.as_u16(),"reason":reason,
            "modelAvailable":available,"model":route.model,"host":host(&route.endpoint),"latencyMs":latency}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_names_this_host_only() {
        for own in [
            "http://127.0.0.1:11434",
            "http://localhost:11434",
            "http://[::1]:11434",
            "http://models.localhost",
        ] {
            assert!(loopback(own), "{own}");
        }
        for other in [
            "https://api.openai.com/v1",
            "http://ollama:11434",
            "http://10.0.0.4",
        ] {
            assert!(!loopback(other), "{other}");
        }
    }
    #[test]
    fn model_lists_of_every_protocol_are_read() {
        let ollama = json!({"models":[{"name":"qwen3.6:35b"},{"name":"llama:latest"}]});
        let models = listed(&ollama).unwrap();
        assert!(available(&models, "qwen3.6:35b") && available(&models, "llama"));
        assert!(!available(&models, "qwen3.6"));
        let openai = json!({"data":[{"id":"gpt-6-sol"}]});
        assert!(available(&listed(&openai).unwrap(), "gpt-6-sol"));
        // A further page may hold the model: unknown, not missing.
        assert!(listed(&json!({"data":[],"has_more":true})).is_none());
        assert!(listed(&json!({"unexpected":true})).is_none());
    }
}
