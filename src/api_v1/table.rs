//! The v1 route table embedded from `routes.json`: each /v1 route, the existing route it delegates to, and its query, header and concurrency rules.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The route table and header names; parsed once, a malformed table stops the process at startup.
pub(crate) static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let table: Table =
        serde_json::from_str(include_str!("routes.json")).expect("src/api_v1/routes.json");
    table.check();
    table
});

#[derive(Deserialize)]
pub(crate) struct Table {
    pub(crate) version: String,
    pub(crate) headers: BTreeMap<String, Header>,
    pub(crate) routes: Vec<Route>,
}

/// One v1 header and the existing transport header it stands for.
#[derive(Deserialize)]
pub(crate) struct Header {
    pub(crate) name: String,
    pub(crate) alias: String,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    Read,
    List,
    Create,
    Update,
    Delete,
    Action,
}

/// How the v1 request reaches the existing route.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Input {
    /// No query and no body (a plain read).
    #[default]
    None,
    /// v1 query parameters become the existing route's query string.
    Query,
    /// v1 query parameters become the JSON body of an existing POST read.
    QueryToBody,
    /// The JSON body passes through.
    Body,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Route {
    pub(crate) id: String,
    pub(crate) method: String,
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) summary: String,
    pub(crate) target: Target,
    pub(crate) kind: Kind,
    #[serde(default)]
    pub(crate) input: Input,
    #[serde(default)]
    pub(crate) list: Option<Paging>,
    /// The existing parameter `q` is sent as.
    #[serde(default)]
    pub(crate) search: Option<String>,
    #[serde(default)]
    pub(crate) search_required: bool,
    #[serde(default)]
    pub(crate) filters: BTreeMap<String, Filter>,
    #[serde(default)]
    pub(crate) sort: Option<Sort>,
    #[serde(default)]
    pub(crate) expand: BTreeMap<String, Map<String, Value>>,
    /// Other named query parameters, passed with the same name.
    #[serde(default)]
    pub(crate) query: BTreeMap<String, Value>,
    /// Parameters the existing route needs when the v1 request names none.
    #[serde(default)]
    pub(crate) defaults: Map<String, Value>,
    /// Existing parameters that select instead of the defaults: when the v1 request sets any, no default is added.
    #[serde(default)]
    pub(crate) exclusive: Vec<String>,
    /// Transport headers (`context`, `customer`) without which the route answers 401.
    #[serde(default)]
    pub(crate) requires: Vec<String>,
    #[serde(default)]
    pub(crate) idempotency: Option<Idempotency>,
    /// Top-level response field whose value is the strong ETag.
    #[serde(default)]
    pub(crate) etag: Option<String>,
    #[serde(default)]
    pub(crate) if_match: Option<IfMatch>,
    /// Why a write without If-Match is still safe; documentation only.
    #[serde(default)]
    pub(crate) concurrency: Option<String>,
    /// Body members the v1 route refuses although the existing route accepts them.
    #[serde(default)]
    pub(crate) refuse: Vec<Refusal>,
    /// A named projection over the existing route (see `compose.rs`).
    #[serde(default)]
    pub(crate) compose: Option<String>,
    #[serde(default)]
    pub(crate) request: Option<String>,
    pub(crate) response: String,
    /// Success status of the v1 route when it differs from 200 (201 for creations).
    #[serde(default)]
    pub(crate) status: Option<u16>,
    #[serde(default)]
    pub(crate) deprecated: Option<Deprecated>,
}

#[derive(Deserialize)]
pub(crate) struct Target {
    pub(crate) method: String,
    pub(crate) path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Paging {
    pub(crate) items: String,
    #[serde(default)]
    pub(crate) cursor: Option<String>,
    #[serde(default)]
    pub(crate) limit: Option<String>,
    #[serde(default)]
    pub(crate) max_limit: Option<i64>,
    /// Top-level members of the existing page kept next to `data` (facets, totals).
    #[serde(default)]
    pub(crate) extras: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FilterType {
    #[default]
    String,
    Boolean,
    Number,
    Integer,
    /// Comma-separated values sent as a JSON array (body) or kept as text (query).
    List,
    /// Comma-separated values kept as one text parameter.
    Csv,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filter {
    pub(crate) to: String,
    #[serde(default, rename = "type")]
    pub(crate) kind: FilterType,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SortStyle {
    /// One existing sort token per v1 sort key (`-price` → `price-desc`).
    Token,
    /// A field and a direction parameter (`-price` → `sort=price&direction=desc`).
    Field,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sort {
    pub(crate) style: SortStyle,
    pub(crate) to: String,
    #[serde(default)]
    pub(crate) direction: Option<String>,
    pub(crate) values: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum IdempotencyMode {
    /// The adapter stores the first answer to a key and replays it (`replay.rs`).
    Replay,
    /// The existing route reads `Idempotency-Key` itself (order placement).
    Header,
    /// The key becomes the existing route's own request-key field.
    Field,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Idempotency {
    pub(crate) mode: IdempotencyMode,
    #[serde(default)]
    pub(crate) field: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IfMatch {
    /// The body member of the existing route that carries the expected revision.
    pub(crate) field: String,
    #[serde(default)]
    pub(crate) optional: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Refusal {
    pub(crate) pointer: String,
    pub(crate) detail: String,
}

/// A route kept for compatibility: answered with `Deprecation`, `Sunset` and a successor link.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Deprecated {
    /// RFC 3339 date the deprecation was announced.
    pub(crate) since: String,
    /// RFC 3339 date after which the route may be removed; at least twelve months after `since`.
    pub(crate) sunset: String,
    #[serde(default)]
    pub(crate) successor: Option<String>,
}

/// A matched route with its path parameters, in template order.
pub(crate) struct Matched<'t> {
    pub(crate) route: &'t Route,
    pub(crate) params: Vec<(String, String)>,
}

/// The outcome of looking up a /v1 path.
pub(crate) enum Lookup<'t> {
    Found(Matched<'t>),
    /// The path exists with other methods (for `Allow`).
    Method(Vec<&'t str>),
    Missing,
}

impl Table {
    /// The route of a method and path; path parameters are percent-decoded.
    pub(crate) fn find(&self, method: &str, path: &str) -> Lookup<'_> {
        let mut allowed = vec![];
        for route in &self.routes {
            if let Some(params) = matches(&route.path, path) {
                if route.method == method || (method == "HEAD" && route.method == "GET") {
                    return Lookup::Found(Matched { route, params });
                }
                allowed.push(route.method.as_str());
            }
        }
        if allowed.is_empty() {
            Lookup::Missing
        } else {
            Lookup::Method(allowed)
        }
    }
    /// The transport header a v1 header name stands for.
    pub(crate) fn header(&self, role: &str) -> &Header {
        &self.headers[role]
    }
    /// Startup checks of the rules the server relies on; the full style lint is `scripts/api_style.py`.
    fn check(&self) {
        for role in ["shop", "channel", "context", "customer"] {
            assert!(self.headers.contains_key(role), "v1 header {role} missing");
        }
        let mut seen = std::collections::BTreeSet::new();
        for route in &self.routes {
            assert!(
                seen.insert((route.method.clone(), route.path.clone())),
                "duplicate v1 route {} {}",
                route.method,
                route.path
            );
            assert!(
                route.path.starts_with("/v1/"),
                "{} is not under /v1",
                route.id
            );
            assert!(
                route.method != "POST" || route.idempotency.is_some(),
                "{} is a POST without Idempotency-Key handling",
                route.id
            );
            assert!(
                route.kind != Kind::List || route.list.is_some(),
                "{} lists without a page shape",
                route.id
            );
            for role in &route.requires {
                assert!(
                    self.headers.contains_key(role),
                    "{} requires {role}",
                    route.id
                );
            }
        }
    }
}

/// Path parameters of `path` under `template`, or `None` when it does not match.
fn matches(template: &str, path: &str) -> Option<Vec<(String, String)>> {
    let mut wanted = template.split('/');
    let mut given = path.split('/');
    let mut params = vec![];
    loop {
        match (wanted.next(), given.next()) {
            (None, None) => return Some(params),
            (Some(w), Some(g)) => {
                if let Some(name) = w.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
                    let value = decode(g)?;
                    if value.is_empty() {
                        return None;
                    }
                    params.push((name.to_owned(), value));
                } else if w != g {
                    return None;
                }
            }
            _ => return None,
        }
    }
}

/// Percent-decodes one path segment; a malformed escape or non-UTF-8 result does not match.
fn decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = segment.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().filter(|s| !s.contains('/'))
}

/// Percent-encodes one path parameter for the existing route.
pub(crate) fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'@') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_table_parses_and_every_post_handles_idempotency() {
        assert!(!TABLE.routes.is_empty());
        assert!(TABLE.version.starts_with("1."));
    }

    #[test]
    fn templates_match_decoded_parameters_and_report_other_methods() {
        let Lookup::Found(found) = TABLE.find("GET", "/v1/merchant/customers/a%40b.test") else {
            panic!("customer route");
        };
        assert_eq!(
            found.params,
            vec![("email".to_owned(), "a@b.test".to_owned())]
        );
        assert!(matches!(
            TABLE.find("PATCH", "/v1/merchant/products"),
            Lookup::Method(_)
        ));
        assert!(matches!(
            TABLE.find("GET", "/v1/merchant/nothing"),
            Lookup::Missing
        ));
        assert!(matches("/v1/a/{id}", "/v1/a/x%2Fy").is_none());
        assert!(matches("/v1/a/{id}", "/v1/a/").is_none());
        assert_eq!(encode("a b/é"), "a%20b%2F%C3%A9");
    }
}
