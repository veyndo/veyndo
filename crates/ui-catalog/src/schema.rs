//! The JSON Schema subset the catalog's prop schemas use, with the catalog's named formats (plain text, safe URLs).
//!
//! Lengths count UTF-16 code units, as the frontend's Zod schemas do. Patterns use the Rust regex engine; the
//! catalog keeps them free of lookaround so both engines agree (a crate test compiles every catalog pattern).
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Why a value does not fit its schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Issue {
    /// Markup in plain text, or a key such as `onClick` the catalog never admits.
    Markup(String),
    /// Any other mismatch, with the JSON path and what was expected.
    Invalid(String),
}
impl Issue {
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Markup(message) | Self::Invalid(message) => message,
        }
    }
}

/// Keys that would reach the DOM as markup, handlers or styling if a renderer passed props through.
pub(crate) fn unsafe_key(key: &str) -> bool {
    let handler = key.len() > 2
        && key.starts_with("on")
        && key[2..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase());
    handler
        || matches!(
            key,
            "dangerouslySetInnerHTML"
                | "innerHTML"
                | "html"
                | "style"
                | "className"
                | "class"
                | "ref"
                | "key"
        )
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn compiled(pattern: &str) -> Option<Regex> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Regex>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache
        .entry(pattern.to_string())
        .or_insert_with(|| Regex::new(pattern).ok())
        .clone()
}

/// Whether `pattern` compiles in the server's regex engine.
#[cfg(test)]
pub(crate) fn pattern_compiles(pattern: &str) -> bool {
    compiled(pattern).is_some()
}

fn markup(text: &str) -> bool {
    static MARKUP: OnceLock<Regex> = OnceLock::new();
    MARKUP
        .get_or_init(|| Regex::new(r"(?i)</?[a-z!][^>]*>").expect("markup pattern"))
        .is_match(text)
}

fn control(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}'))
}

/// The named formats of the catalog: refinements its JSON Schema cannot state.
fn format(name: &str, text: &str, at: &str) -> Result<(), Issue> {
    match name {
        "plain-text" | "plain-text-name" => {
            if markup(text) {
                return Err(Issue::Markup(format!(
                    "{at}: markup is not admitted; send plain text"
                )));
            }
            if control(text) {
                return Err(Issue::Invalid(format!(
                    "{at}: control characters are not admitted"
                )));
            }
            if name == "plain-text-name"
                && text
                    .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                    .is_empty()
            {
                return Err(Issue::Invalid(format!("{at}: must not be empty")));
            }
            Ok(())
        }
        "safe-url" => {
            let host = text
                .strip_prefix("https://")
                .map(|rest| rest.split('/').next().unwrap_or(""));
            if host.is_some_and(|host| host.contains('@')) {
                return Err(Issue::Invalid(format!(
                    "{at}: credentials in URLs are not admitted"
                )));
            }
            Ok(())
        }
        // An unknown format is a catalog the server does not understand yet: refuse rather than pass.
        other => Err(Issue::Invalid(format!("{at}: unknown format {other}"))),
    }
}

fn type_matches(kind: &str, value: &Value) -> bool {
    match kind {
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => {
            value.as_i64().is_some()
                || value.as_u64().is_some()
                || value
                    .as_f64()
                    .is_some_and(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
        }
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => false,
    }
}

fn number(schema: &Value, key: &str) -> Option<f64> {
    schema.get(key).and_then(Value::as_f64)
}
fn count(schema: &Value, key: &str) -> Option<usize> {
    schema.get(key).and_then(Value::as_u64).map(|n| n as usize)
}

/// Checks `value` against `schema`; `at` is the JSON path for messages.
pub(crate) fn check(schema: &Value, value: &Value, at: &str) -> Result<(), Issue> {
    let invalid = |what: String| Err(Issue::Invalid(format!("{at}: {what}")));
    if let Some(options) = schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(Value::as_array)
    {
        let mut first = None;
        for option in options {
            match check(option, value, at) {
                Ok(()) => return check_rest(schema, value, at),
                Err(issue) => {
                    first.get_or_insert(issue);
                }
            }
        }
        return Err(first.unwrap_or_else(|| Issue::Invalid(format!("{at}: no alternative fits"))));
    }
    check_rest(schema, value, at).and_then(|()| {
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
            && !allowed.contains(value)
        {
            return invalid(format!("expected one of {}", Value::from(allowed.clone())));
        }
        if let Some(expected) = schema.get("const")
            && expected != value
        {
            return invalid(format!("expected {expected}"));
        }
        Ok(())
    })
}

fn check_rest(schema: &Value, value: &Value, at: &str) -> Result<(), Issue> {
    let invalid = |what: String| Err(Issue::Invalid(format!("{at}: {what}")));
    match schema.get("type") {
        Some(Value::String(kind)) if !type_matches(kind, value) => {
            return invalid(format!("expected {kind}"));
        }
        Some(Value::Array(kinds))
            if !kinds
                .iter()
                .filter_map(Value::as_str)
                .any(|kind| type_matches(kind, value)) =>
        {
            return invalid("unexpected type".into());
        }
        _ => {}
    }
    match value {
        Value::String(text) => {
            let length = utf16_len(text);
            if count(schema, "minLength").is_some_and(|min| length < min) {
                return invalid("too short".into());
            }
            if count(schema, "maxLength").is_some_and(|max| length > max) {
                return invalid("too long".into());
            }
            if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
                match compiled(pattern) {
                    Some(regex) if regex.is_match(text) => {}
                    Some(_) => return invalid(format!("does not match {pattern}")),
                    None => return invalid(format!("pattern {pattern} is not supported")),
                }
            }
            if let Some(name) = schema.get("format").and_then(Value::as_str) {
                format(name, text, at)?;
            }
        }
        Value::Number(_) => {
            let n = value.as_f64().unwrap_or(f64::NAN);
            if number(schema, "minimum").is_some_and(|min| n < min)
                || number(schema, "exclusiveMinimum").is_some_and(|min| n <= min)
            {
                return invalid("too small".into());
            }
            if number(schema, "maximum").is_some_and(|max| n > max)
                || number(schema, "exclusiveMaximum").is_some_and(|max| n >= max)
            {
                return invalid("too large".into());
            }
        }
        Value::Array(items) => {
            if count(schema, "minItems").is_some_and(|min| items.len() < min) {
                return invalid("too few items".into());
            }
            if count(schema, "maxItems").is_some_and(|max| items.len() > max) {
                return invalid("too many items".into());
            }
            if let Some(item) = schema.get("items").filter(|item| item.is_object()) {
                for (index, value) in items.iter().enumerate() {
                    check(item, value, &format!("{at}.{index}"))?;
                }
            }
        }
        Value::Object(object) => {
            let properties = schema.get("properties").and_then(Value::as_object);
            for required in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(key) = required.as_str()
                    && !object.contains_key(key)
                {
                    return invalid(format!("{key} is required"));
                }
            }
            for (key, value) in object {
                let path = format!("{at}.{key}");
                if let Some(property) = properties.and_then(|p| p.get(key)) {
                    check(property, value, &path)?;
                    continue;
                }
                if let Some(names) = schema.get("propertyNames") {
                    check(names, &Value::from(key.as_str()), &path)?;
                }
                match schema.get("additionalProperties") {
                    Some(Value::Bool(false)) if unsafe_key(key) => {
                        return Err(Issue::Markup(format!("{path}: {key} is not admitted")));
                    }
                    Some(Value::Bool(false)) => return invalid(format!("unknown key {key}")),
                    Some(extra @ Value::Object(_)) => check(extra, value, &path)?,
                    // Zod strips unknown keys of non-strict objects; they never reach a renderer.
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Checks a props object against an entry's props schema, leaving out props bound to data whose value is unknown yet.
pub(crate) fn check_props(
    schema: &Value,
    props: &serde_json::Map<String, Value>,
    unknown: &[&str],
    name: &str,
) -> Result<(), Issue> {
    let mut known = props.clone();
    let mut relaxed = schema.clone();
    for key in unknown {
        known.remove(*key);
        if let Some(required) = relaxed.get_mut("required").and_then(Value::as_array_mut) {
            required.retain(|k| k != *key);
        }
    }
    check(&relaxed, &Value::Object(known), name)
}
