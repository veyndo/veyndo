//! Rate-limited, redacted 4xx diagnostics: route, tenant, kind, JSON pointer and a scrubbed detail; never field values or personal data.
use axum::body::{Body, HttpBody};
use axum::http::{Method, header};
use axum::response::Response;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Safe context a domain failure attaches to its response for the access log.
#[derive(Clone, Debug)]
pub struct Rejection {
    pub kind: &'static str,
    pub pointer: Option<String>,
    pub detail: String,
}

const WINDOW: Duration = Duration::from_secs(60);
/// At most this many rejection lines per process and window ...
const PER_WINDOW: u32 = 120;
/// ... and at most this many for one route template, so one noisy client cannot hide the rest.
const PER_ROUTE: u32 = 20;
/// Framework rejections (malformed JSON, wrong content type) are read only up to this size.
const MAX_FRAMEWORK_BODY: u64 = 4096;
const MAX_DETAIL: usize = 240;

struct Window {
    started: Instant,
    emitted: u32,
    per_route: HashMap<String, u32>,
    suppressed: u64,
}

/// Fixed-window limiter; suppressed lines are counted and reported on the next emitted line.
pub struct Limiter {
    window: Mutex<Window>,
    suppressed_total: AtomicU64,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            window: Mutex::new(Window {
                started: Instant::now(),
                emitted: 0,
                per_route: HashMap::new(),
                suppressed: 0,
            }),
            suppressed_total: AtomicU64::new(0),
        }
    }
}

impl Limiter {
    /// `Some(n)` admits a line and returns how many were suppressed since the last admitted one.
    pub fn admit(&self, route: &str, now: Instant) -> Option<u64> {
        let mut w = self
            .window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if now.duration_since(w.started) >= WINDOW {
            w.started = now;
            w.emitted = 0;
            w.per_route.clear();
        }
        let route_count = w.per_route.get(route).copied().unwrap_or(0);
        if w.emitted >= PER_WINDOW || route_count >= PER_ROUTE {
            w.suppressed += 1;
            self.suppressed_total.fetch_add(1, Relaxed);
            return None;
        }
        w.emitted += 1;
        // Bounded by PER_WINDOW: an entry is only created for an admitted line.
        w.per_route.insert(route.to_owned(), route_count + 1);
        Some(std::mem::take(&mut w.suppressed))
    }
    /// Lines suppressed since process start.
    pub fn suppressed(&self) -> u64 {
        self.suppressed_total.load(Relaxed)
    }
}

static LIMITER: LazyLock<Limiter> = LazyLock::new(Limiter::default);

pub fn limiter() -> &'static Limiter {
    &LIMITER
}

/// Scrubs values from a message: quoted segments, e-mail addresses, digit runs and long tokens
/// are replaced; control characters cannot forge log lines; the result is length-bounded.
pub fn redact(text: &str) -> String {
    let unquoted = strip_quotes(text);
    let mut out = String::with_capacity(unquoted.len().min(MAX_DETAIL + 8));
    for (index, token) in unquoted.split_whitespace().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let digits = token.bytes().filter(u8::is_ascii_digit).count();
        if token.contains('@') || token.chars().count() > 48 {
            out.push_str("<redacted>");
        } else if digits >= 4 {
            out.push_str("<number>");
        } else {
            out.push_str(token);
        }
    }
    if out.chars().count() > MAX_DETAIL {
        out = out.chars().take(MAX_DETAIL).collect::<String>() + "…";
    }
    out
}

/// Replaces the content of "double", `backtick` and 'single' quoted segments with `…`.
/// An apostrophe inside a word ("doesn't") does not open a quote.
fn strip_quotes(text: &str) -> String {
    let chars: Vec<char> = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let opens = match c {
            '"' | '`' | '“' | '«' => true,
            '\'' => i == 0 || !chars[i - 1].is_alphanumeric(),
            _ => false,
        };
        if !opens {
            out.push(c);
            i += 1;
            continue;
        }
        let close = match c {
            '“' => '”',
            '«' => '»',
            other => other,
        };
        // A decoder prints the value it refuses with its quotes escaped; those do not end the segment.
        let escaped = |j: usize| {
            chars[i + 1..j]
                .iter()
                .rev()
                .take_while(|c| **c == '\\')
                .count()
                % 2
                == 1
        };
        let end = (i + 1..chars.len()).find(|&j| {
            chars[j] == close
                && !escaped(j)
                && (close != '\'' || chars.get(j + 1).is_none_or(|n| !n.is_alphanumeric()))
        });
        out.push(c);
        out.push('…');
        out.push(close);
        // An unterminated quote hides the rest of the message.
        i = end.map_or(chars.len(), |j| j + 1);
    }
    out
}

/// The log line for one rejected request; every interpolated value is either a closed
/// identifier (method, status, kind, route template, tenant) or passed through `redact`.
pub fn line(
    tenant: Option<&str>,
    method: &Method,
    route: &str,
    status: u16,
    rejection: &Rejection,
    suppressed: u64,
) -> String {
    let trace = veyndo_runtime::trace::current();
    let pointer = rejection.pointer.as_deref().map_or("-".into(), redact);
    format!(
        "http_rejection trace={} tenant={} method={} route={} status={status} kind={} pointer={} detail=\"{}\" suppressed={suppressed}",
        if trace.is_empty() { "-" } else { &trace },
        tenant.unwrap_or("-"),
        method,
        route,
        rejection.kind,
        pointer,
        redact(&rejection.detail).replace('"', "'"),
    )
}

/// Logs a client error once the limiter admits it. Domain failures carry a `Rejection`;
/// small plain-text framework rejections are read, redacted and re-attached unchanged.
pub async fn inspect(
    response: Response,
    tenant: Option<&str>,
    method: &Method,
    route: &str,
) -> Response {
    let status = response.status();
    if !status.is_client_error() {
        return response;
    }
    let Some(suppressed) = limiter().admit(route, Instant::now()) else {
        return response;
    };
    if let Some(rejection) = response.extensions().get::<Rejection>() {
        eprintln!(
            "{}",
            line(
                tenant,
                method,
                route,
                status.as_u16(),
                rejection,
                suppressed
            )
        );
        return response;
    }
    let plain = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/plain"));
    let small = response
        .body()
        .size_hint()
        .exact()
        .is_some_and(|n| n <= MAX_FRAMEWORK_BODY);
    let (parts, body) = response.into_parts();
    let (detail, body) = if plain && small {
        match axum::body::to_bytes(body, MAX_FRAMEWORK_BODY as usize).await {
            Ok(bytes) => (
                String::from_utf8_lossy(&bytes).into_owned(),
                Body::from(bytes),
            ),
            Err(_) => (String::new(), Body::empty()),
        }
    } else {
        (String::new(), body)
    };
    let rejection = Rejection {
        kind: "request_rejected",
        pointer: None,
        detail,
    };
    eprintln!(
        "{}",
        line(
            tenant,
            method,
            route,
            status.as_u16(),
            &rejection,
            suppressed
        )
    );
    Response::from_parts(parts, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    const EMAIL: &str = "max.mustermann@example.com";

    #[test]
    fn values_and_personal_data_never_appear_in_the_log_line() {
        let cases = [
            format!("Customer {EMAIL} already exists"),
            format!(
                "invalid type: string \"{EMAIL}\", expected a country code at line 1 column 52"
            ),
            format!("Unknown city '{EMAIL}' for country"),
            format!(
                "invalid type: string {:?}, expected a boolean",
                "for \"max.mustermann\" only"
            ),
            format!("Phone +49 170 1234567 and IBAN DE89370400440532013000 rejected for <{EMAIL}>"),
            format!("multi\nline {EMAIL}\rforged http_rejection"),
        ];
        for detail in cases {
            let rejection = Rejection {
                kind: "validation_error",
                pointer: Some(format!("/contacts/{EMAIL}/email")),
                detail,
            };
            let line = line(
                Some("acme"),
                &Method::POST,
                "/api/customers",
                400,
                &rejection,
                0,
            );
            assert!(!line.contains(EMAIL), "{line}");
            assert!(!line.contains("mustermann"), "{line}");
            assert!(
                !line.contains("1234567") && !line.contains("0532013000"),
                "{line}"
            );
            assert!(!line.contains('\n') && !line.contains('\r'), "{line}");
            assert!(line.starts_with("http_rejection trace="), "{line}");
            assert!(line.contains(
                " tenant=acme method=POST route=/api/customers status=400 kind=validation_error "
            ));
        }
    }

    #[test]
    fn static_messages_and_pointers_stay_readable() {
        let rejection = Rejection {
            kind: "validation_error",
            pointer: Some("/address/city".into()),
            detail: "Structured address requires city and country".into(),
        };
        let line = line(None, &Method::PUT, "/api/company", 400, &rejection, 3);
        assert!(line.contains("tenant=- "));
        assert!(line.contains("pointer=/address/city "));
        assert!(line.contains("detail=\"Structured address requires city and country\""));
        assert!(line.ends_with("suppressed=3"));
        assert_eq!(
            redact("Role doesn't permit this action"),
            "Role doesn't permit this action"
        );
        assert_eq!(redact("Name 'Hans Müller' is taken"), "Name '…' is taken");
        assert_eq!(redact("Unterminated \"Hans Müller"), "Unterminated \"…\"");
        assert!(redact(&"x".repeat(1000)).chars().count() <= MAX_DETAIL + 1);
    }

    #[test]
    fn limiter_bounds_each_route_and_the_window_and_reports_suppressed_lines() {
        let limiter = Limiter::default();
        let t0 = Instant::now();
        for _ in 0..PER_ROUTE {
            assert_eq!(limiter.admit("/noisy", t0), Some(0));
        }
        assert_eq!(limiter.admit("/noisy", t0), None);
        assert_eq!(limiter.admit("/noisy", t0), None);
        // Another route is still visible and learns about the suppressed lines.
        assert_eq!(limiter.admit("/quiet", t0), Some(2));
        let mut admitted = PER_ROUTE + 1;
        for i in 0..1000 {
            if limiter.admit(&format!("/r{}", i % 50), t0).is_some() {
                admitted += 1;
            }
        }
        assert_eq!(admitted, PER_WINDOW);
        assert!(limiter.window.lock().unwrap().per_route.len() <= PER_WINDOW as usize);
        assert!(limiter.admit("/noisy", t0 + WINDOW).is_some());
        assert!(limiter.suppressed() > 0);
    }

    #[tokio::test]
    async fn framework_rejection_bodies_are_returned_unchanged() {
        let original =
            format!("Failed to deserialize the JSON body: invalid type: string \"{EMAIL}\"");
        let response = (StatusCode::UNPROCESSABLE_ENTITY, original.clone()).into_response();
        let inspected = inspect(response, Some("acme"), &Method::POST, "/api/test-framework").await;
        assert_eq!(inspected.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = axum::body::to_bytes(inspected.into_body(), 8192)
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&body), original);
        let ok = inspect(StatusCode::OK.into_response(), None, &Method::GET, "/ok").await;
        assert_eq!(ok.status(), StatusCode::OK);
    }
}
