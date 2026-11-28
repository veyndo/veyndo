//! The typed page edit commands every writer uses: Studio gestures, the designer agent and external agents. Commands are untrusted input; each is checked against the page before it applies and returns its exact inverse. `commands.ts` is the same model in the browser; `tests/command-fixtures.json` keeps both identical.
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo_app_model::declarations::identifier;

/// At most this many commands are applied in one request.
pub const MAX_COMMANDS: usize = 40;
const MAX_BLOCKS: usize = 24;
const THEME_TOKENS: [&str; 9] = [
    "accent",
    "background",
    "foreground",
    "font",
    "radius",
    "spacing",
    "columns",
    "motion",
    "brand",
];

/// One page edit. Field names match `commands.ts`.
#[derive(Deserialize, Clone, Debug)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Command {
    InsertSection {
        at: i64,
        block: Value,
    },
    MoveSection {
        target: String,
        to: i64,
    },
    RemoveSection {
        target: String,
    },
    DuplicateSection {
        target: String,
        id: String,
    },
    SetText {
        target: String,
        language: String,
        value: Option<String>,
    },
    SetRichText {
        target: String,
        language: String,
        value: Option<Value>,
    },
    SetImage {
        target: String,
        image: String,
    },
    SetAlt {
        target: String,
        language: String,
        value: Option<String>,
    },
    SetCaption {
        target: String,
        language: String,
        value: Option<String>,
    },
    SetStyle {
        target: String,
        breakpoint: String,
        style: Option<Value>,
    },
    SetProducts {
        target: String,
        mode: Option<String>,
        products: Vec<Value>,
    },
    SetLink {
        target: String,
        link: Option<Value>,
    },
    SetPart {
        target: String,
        config: Value,
    },
    SetFields {
        target: String,
        fields: Value,
    },
    SetChrome {
        part: String,
        language: String,
        value: Option<String>,
    },
    SetNavigation {
        items: Vec<Value>,
    },
    SetTheme {
        token: String,
        value: Value,
    },
    SetPageText {
        field: String,
        language: String,
        value: Option<String>,
    },
    SetPageMeta {
        field: String,
        value: Option<String>,
    },
}

/// A refused command: a stable code and the bounded field it concerns; never the untrusted value.
#[derive(Debug, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub field: String,
}
type Outcome<T> = std::result::Result<T, Refusal>;
fn fail<T>(code: &'static str, field: impl Into<String>) -> Outcome<T> {
    Err(Refusal {
        code,
        field: field.into(),
    })
}

/// Parses one untrusted command; an unknown operation and a malformed one are told apart.
pub fn parse(v: &Value) -> Outcome<Command> {
    serde_json::from_value(v.clone()).map_err(|_| {
        let known = v["op"].as_str().is_some_and(|op| {
            [
                "insertSection",
                "moveSection",
                "removeSection",
                "duplicateSection",
                "setText",
                "setRichText",
                "setImage",
                "setAlt",
                "setCaption",
                "setStyle",
                "setProducts",
                "setLink",
                "setPart",
                "setFields",
                "setChrome",
                "setNavigation",
                "setTheme",
                "setPageText",
                "setPageMeta",
            ]
            .contains(&op)
        });
        Refusal {
            code: if known {
                "invalidValue"
            } else {
                "unknownCommand"
            },
            field: if known { "command" } else { "op" }.into(),
        }
    })
}

impl Command {
    /// The stable id of what the command changes: a section id, `chrome.*`, `theme.*` or `page.*`.
    pub fn target(&self) -> String {
        use Command::*;
        match self {
            InsertSection { block, .. } => block["id"].as_str().unwrap_or_default().into(),
            DuplicateSection { id, .. } => id.clone(),
            SetChrome { part, .. } => format!("chrome.{part}"),
            SetNavigation { .. } => "chrome.navigation".into(),
            SetTheme { token, .. } => format!("theme.{token}"),
            SetPageText { field, .. } | SetPageMeta { field, .. } => format!("page.{field}"),
            MoveSection { target, .. }
            | RemoveSection { target }
            | SetText { target, .. }
            | SetRichText { target, .. }
            | SetImage { target, .. }
            | SetAlt { target, .. }
            | SetCaption { target, .. }
            | SetStyle { target, .. }
            | SetProducts { target, .. }
            | SetLink { target, .. }
            | SetPart { target, .. }
            | SetFields { target, .. } => target.clone(),
        }
    }
    /// Whether the command adds, removes or reorders sections.
    pub fn structural(&self) -> bool {
        matches!(
            self,
            Command::InsertSection { .. }
                | Command::MoveSection { .. }
                | Command::RemoveSection { .. }
                | Command::DuplicateSection { .. }
        )
    }
}

fn locale_key(v: &str) -> bool {
    veyndo_core::localized::valid_locale_key(v)
}
fn language(v: &str, enabled: Option<&[String]>) -> Outcome<()> {
    if !locale_key(v)
        || enabled.is_some_and(|l| !l.iter().any(|l| l == v || l.split('-').next() == Some(v)))
    {
        return fail("invalidLanguage", "language");
    }
    Ok(())
}
fn text(v: &Option<String>, limit: usize) -> Outcome<()> {
    if v.as_ref().is_some_and(|s| s.len() > limit) {
        return fail("invalidValue", "value");
    }
    Ok(())
}
fn localized(v: &Value, limit: usize, field: &str) -> Outcome<()> {
    if v.is_null() {
        return Ok(());
    }
    let map = v
        .as_object()
        .map_or_else(|| fail("invalidValue", field), Ok)?;
    if map.len() > 100 {
        return fail("invalidValue", field);
    }
    for (k, value) in map {
        if !locale_key(k) {
            return fail("invalidLanguage", field);
        }
        if !value.is_null() && value.as_str().is_none_or(|s| s.len() > limit) {
            return fail("invalidValue", field);
        }
    }
    Ok(())
}
fn safe_href(s: &str) -> bool {
    if s.starts_with('/') {
        return !s.starts_with("//")
            && !s
                .chars()
                .any(|c| c == '\\' || c.is_whitespace() || c.is_control());
    }
    super::safe_image(s) && !s.starts_with('/')
}
fn slug(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
/// A button or navigation target: owned product/category IDs, a page slug or a same-origin/HTTPS URL.
pub(crate) fn link(v: &Value, field: &str) -> Outcome<()> {
    let map = v
        .as_object()
        .map_or_else(|| fail("invalidValue", field), Ok)?;
    if map
        .keys()
        .any(|k| !["kind", "target", "label"].contains(&k.as_str()))
    {
        return fail("invalidValue", field);
    }
    let kind = map.get("kind").and_then(Value::as_str).unwrap_or_default();
    if !["product", "page", "category", "url"].contains(&kind) {
        return fail("invalidValue", format!("{field}.kind"));
    }
    let target = map
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if target.is_empty()
        || target.len() > 200
        || (kind == "url" && !safe_href(target))
        || (kind == "page" && !slug(target))
    {
        return fail("invalidValue", format!("{field}.target"));
    }
    localized(
        map.get("label").unwrap_or(&Value::Null),
        100,
        &format!("{field}.label"),
    )
}
/// Bounded section appearance tokens; no CSS strings.
pub(crate) fn style(v: &Value, field: &str) -> Outcome<()> {
    let map = v
        .as_object()
        .map_or_else(|| fail("invalidValue", field), Ok)?;
    for (k, x) in map {
        let int =
            |lo: i64, hi: i64| x.as_i64().is_some_and(|n| (lo..=hi).contains(&n)) && x.is_i64();
        let one = |options: &[&str]| x.as_str().is_some_and(|s| options.contains(&s));
        let ok = match k.as_str() {
            "padding" => int(0, 160),
            "columns" => int(1, 4),
            "align" => one(&["start", "center", "end"]),
            "width" => one(&["full", "half", "third", "two-thirds"]),
            "focalX" | "focalY" => int(0, 100),
            "ratio" => one(&["auto", "square", "portrait", "landscape", "wide"]),
            "motion" => one(&["none", "fade", "rise", "zoom"]),
            "tone" => one(&["default", "muted", "accent", "inverted"]),
            "hidden" => x.is_boolean(),
            _ => false,
        };
        if !ok {
            return fail("invalidValue", format!("{field}.{k}"));
        }
    }
    Ok(())
}
fn theme_value(token: &str, v: &Value) -> Outcome<()> {
    if v.is_null() {
        return Ok(());
    }
    let int = |lo: i64, hi: i64| v.is_i64() && v.as_i64().is_some_and(|n| (lo..=hi).contains(&n));
    let ok = match token {
        "accent" | "background" | "foreground" => v.as_str().is_some_and(|c| {
            c.len() == 7
                && c.starts_with('#')
                && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }),
        "font" => v
            .as_str()
            .is_some_and(|f| ["sans", "serif", "mono"].contains(&f)),
        "radius" => int(0, 32),
        "spacing" => int(12, 96),
        "columns" => int(1, 4),
        "motion" => v
            .as_str()
            .is_some_and(|m| super::brand_theme::MOTION.contains(&m)),
        _ => v.is_object(),
    };
    if !ok {
        return fail("invalidValue", "value");
    }
    Ok(())
}

/// Sets or removes one key of an optional object field; an emptied object disappears.
fn set_key(object: &mut Map<String, Value>, field: &str, key: &str, value: Option<Value>) {
    let mut map = object
        .get(field)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    match value {
        Some(v) => {
            map.insert(key.into(), v);
        }
        None => {
            map.remove(key);
        }
    }
    if map.is_empty() {
        object.remove(field);
    } else {
        object.insert(field.into(), Value::Object(map));
    }
}
fn opt(v: Option<String>) -> Option<Value> {
    v.map(Value::String)
}

/// Applies one command to page fields and returns its inverse; on a refusal the page is unchanged.
pub fn apply(page: &mut Value, c: &Command, enabled: Option<&[String]>) -> Outcome<Value> {
    use Command::*;
    let page_slug = page["slug"].as_str().unwrap_or_default().to_string();
    if !page["content"]["blocks"].is_array() {
        return fail("invalidValue", "content.blocks");
    }
    let blocks = page["content"]["blocks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let find = |id: &str| -> Outcome<usize> {
        blocks
            .iter()
            .position(|b| b["id"] == id)
            .map_or_else(|| fail("unknownTarget", "target"), Ok)
    };
    let editable = |index: usize| -> Outcome<()> {
        if blocks[index]["kind"] == "native" {
            return fail("nativeSection", "target");
        }
        Ok(())
    };
    let home = || -> Outcome<()> {
        if page_slug != "home" {
            return fail("homeOnly", "page");
        }
        Ok(())
    };
    // Every block edit replaces one block object; the inverse is computed from the old one.
    let edit_block =
        |page: &mut Value, index: usize, change: &mut dyn FnMut(&mut Map<String, Value>)| {
            if let Some(object) = page["content"]["blocks"][index].as_object_mut() {
                change(object);
            }
        };
    let inverse = match c {
        InsertSection { at, block } => {
            if *at < 0 || *at as usize > blocks.len() {
                return fail("outOfRange", "at");
            }
            if blocks.len() >= MAX_BLOCKS {
                return fail("pageFull", "content.blocks");
            }
            if !block.is_object() {
                return fail("invalidValue", "block");
            }
            let id = block["id"].as_str().unwrap_or_default();
            if !identifier(id) {
                return fail("invalidId", "block.id");
            }
            if blocks.iter().any(|b| b["id"] == id) {
                return fail("duplicateId", "block.id");
            }
            if block["kind"] == "native" {
                return fail("nativeSection", "block.kind");
            }
            let global = block.get("global").and_then(Value::as_str);
            if (block["kind"] == "global") != global.is_some()
                || global.is_some_and(|g| {
                    !g.starts_with("global-") || !(8..=100).contains(&g.len()) || !slug(g)
                })
            {
                return fail("invalidValue", "block.global");
            }
            // The complete section shape, as the page contract normalizes it for every writer.
            let block = serde_json::from_value::<super::Block>(block.clone())
                .ok()
                .and_then(|b| serde_json::to_value(b).ok())
                .map_or_else(|| fail("invalidValue", "block"), Ok)?;
            page["content"]["blocks"]
                .as_array_mut()
                .unwrap()
                .insert(*at as usize, block);
            json!({"op":"removeSection","target":id})
        }
        MoveSection { target, to } => {
            let from = find(target)?;
            if *to < 0 || *to as usize >= blocks.len() {
                return fail("outOfRange", "to");
            }
            let list = page["content"]["blocks"].as_array_mut().unwrap();
            let moved = list.remove(from);
            list.insert(*to as usize, moved);
            json!({"op":"moveSection","target":target,"to":from})
        }
        RemoveSection { target } => {
            let index = find(target)?;
            editable(index)?;
            let removed = page["content"]["blocks"]
                .as_array_mut()
                .unwrap()
                .remove(index);
            json!({"op":"insertSection","at":index,"block":removed})
        }
        DuplicateSection { target, id } => {
            let index = find(target)?;
            editable(index)?;
            if blocks.len() >= MAX_BLOCKS {
                return fail("pageFull", "content.blocks");
            }
            if !identifier(id) {
                return fail("invalidId", "id");
            }
            if blocks.iter().any(|b| b["id"] == id.as_str()) {
                return fail("duplicateId", "id");
            }
            let mut copy = blocks[index].clone();
            copy["id"] = json!(id);
            page["content"]["blocks"]
                .as_array_mut()
                .unwrap()
                .insert(index + 1, copy);
            json!({"op":"removeSection","target":id})
        }
        SetText {
            target,
            language: l,
            value,
        } => {
            let index = find(target)?;
            language(l, enabled)?;
            text(value, 2000)?;
            let old = blocks[index]["text"][l].clone();
            edit_block(page, index, &mut |b| {
                let mut map = b
                    .get("text")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                match value {
                    Some(v) => {
                        map.insert(l.clone(), json!(v));
                    }
                    None => {
                        map.remove(l);
                    }
                }
                b.insert("text".into(), Value::Object(map));
            });
            json!({"op":"setText","target":target,"language":l,"value":old})
        }
        SetRichText {
            target,
            language: l,
            value,
        } => {
            let index = find(target)?;
            editable(index)?;
            language(l, enabled)?;
            if value
                .as_ref()
                .is_some_and(|v| v.as_array().is_none_or(|a| a.len() > 40))
            {
                return fail("invalidValue", "value");
            }
            let old = blocks[index]["rich"][l].clone();
            edit_block(page, index, &mut |b| {
                set_key(b, "rich", l, value.clone());
                if !b.contains_key("rich") {
                    b.insert("rich".into(), Value::Null);
                }
            });
            json!({"op":"setRichText","target":target,"language":l,"value":old})
        }
        SetImage { target, image } => {
            let index = find(target)?;
            editable(index)?;
            if !image.is_empty() && !super::safe_image(image) {
                return fail("invalidValue", "image");
            }
            let old = blocks[index]["image"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            edit_block(page, index, &mut |b| {
                b.insert("image".into(), json!(image));
            });
            json!({"op":"setImage","target":target,"image":old})
        }
        SetAlt {
            target,
            language: l,
            value,
        }
        | SetCaption {
            target,
            language: l,
            value,
        } => {
            let index = find(target)?;
            editable(index)?;
            language(l, enabled)?;
            let (key, op, limit) = if matches!(c, SetAlt { .. }) {
                ("imageAlt", "setAlt", 400)
            } else {
                ("caption", "setCaption", 600)
            };
            text(value, limit)?;
            let old = blocks[index][key][l].clone();
            edit_block(page, index, &mut |b| set_key(b, key, l, opt(value.clone())));
            json!({"op":op,"target":target,"language":l,"value":old})
        }
        SetStyle {
            target,
            breakpoint,
            style: s,
        } => {
            let index = find(target)?;
            editable(index)?;
            if !["base", "tablet", "mobile"].contains(&breakpoint.as_str()) {
                return fail("invalidValue", "breakpoint");
            }
            if let Some(s) = s {
                style(s, "style")?;
            }
            let value = s
                .clone()
                .filter(|s| s.as_object().is_some_and(|m| !m.is_empty()));
            let old = blocks[index]["style"][breakpoint].clone();
            edit_block(page, index, &mut |b| {
                set_key(b, "style", breakpoint, value.clone())
            });
            json!({"op":"setStyle","target":target,"breakpoint":breakpoint,"style":old})
        }
        SetProducts {
            target,
            mode,
            products,
        } => {
            let index = find(target)?;
            editable(index)?;
            if mode
                .as_deref()
                .is_some_and(|m| !["all", "selected"].contains(&m))
            {
                return fail("invalidValue", "mode");
            }
            if products.len() > 24
                || products
                    .iter()
                    .any(|p| p.as_str().is_none_or(|s| s.is_empty() || s.len() > 100))
            {
                return fail("invalidValue", "products");
            }
            let old = json!({"op":"setProducts","target":target,"mode":blocks[index].get("productMode").cloned().unwrap_or(Value::Null),"products":blocks[index].get("products").cloned().unwrap_or(json!([]))});
            edit_block(page, index, &mut |b| {
                match mode {
                    Some(m) => b.insert("productMode".into(), json!(m)),
                    None => b.remove("productMode"),
                };
                b.insert("products".into(), json!(products));
            });
            old
        }
        SetLink { target, link: l } => {
            let index = find(target)?;
            editable(index)?;
            if let Some(l) = l {
                link(l, "link")?;
            }
            let old = blocks[index].get("link").cloned().unwrap_or(Value::Null);
            edit_block(page, index, &mut |b| {
                match l {
                    Some(l) => b.insert("link".into(), l.clone()),
                    None => b.remove("link"),
                };
            });
            json!({"op":"setLink","target":target,"link":old})
        }
        SetPart { target, config } => {
            let index = find(target)?;
            editable(index)?;
            if blocks[index]["kind"] != "part" || !blocks[index]["part"].is_object() {
                return fail("wrongKind", "target");
            }
            if !config.is_object() {
                return fail("invalidValue", "config");
            }
            let old = blocks[index]["part"]["config"].clone();
            page["content"]["blocks"][index]["part"]["config"] = config.clone();
            json!({"op":"setPart","target":target,"config":old})
        }
        SetFields { target, fields } => {
            let index = find(target)?;
            editable(index)?;
            if blocks[index]["kind"] != "form" {
                return fail("wrongKind", "target");
            }
            if fields.as_array().is_none_or(|f| f.len() > 12) {
                return fail("invalidValue", "fields");
            }
            let old = blocks[index].get("fields").cloned().unwrap_or(json!([]));
            page["content"]["blocks"][index]["fields"] = fields.clone();
            json!({"op":"setFields","target":target,"fields":old})
        }
        SetChrome {
            part,
            language: l,
            value,
        } => {
            home()?;
            if !["announcement", "footer"].contains(&part.as_str()) {
                return fail("invalidValue", "part");
            }
            language(l, enabled)?;
            text(value, 300)?;
            let old = page["theme"]["chrome"][part][l].clone();
            let mut chrome = page["theme"]["chrome"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            set_key(&mut chrome, part, l, opt(value.clone()));
            set_theme(page, "chrome", Some(Value::Object(chrome)));
            json!({"op":"setChrome","part":part,"language":l,"value":old})
        }
        SetNavigation { items } => {
            home()?;
            if items.len() > 12 {
                return fail("invalidValue", "items");
            }
            let mut ids = std::collections::HashSet::new();
            for (i, item) in items.iter().enumerate() {
                let id = item["id"].as_str().unwrap_or_default();
                if !item.is_object() || !identifier(id) || !ids.insert(id) {
                    return fail("invalidId", format!("items[{i}].id"));
                }
                if item.as_object().is_some_and(|m| {
                    m.keys()
                        .any(|k| !["id", "label", "link"].contains(&k.as_str()))
                }) {
                    return fail("invalidValue", format!("items[{i}]"));
                }
                localized(&item["label"], 100, &format!("items[{i}].label"))?;
                link(&item["link"], &format!("items[{i}].link"))?;
            }
            let old = page["theme"]["chrome"]
                .get("navigation")
                .cloned()
                .unwrap_or(json!([]));
            let mut chrome = page["theme"]["chrome"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            if items.is_empty() {
                chrome.remove("navigation");
            } else {
                chrome.insert("navigation".into(), json!(items));
            }
            set_theme(page, "chrome", Some(Value::Object(chrome)));
            json!({"op":"setNavigation","items":old})
        }
        SetTheme { token, value } => {
            if !THEME_TOKENS.contains(&token.as_str()) {
                return fail("invalidValue", "token");
            }
            theme_value(token, value)?;
            if token == "brand" && !value.is_null() {
                home()?;
            }
            let old = page["theme"].get(token).cloned().unwrap_or(Value::Null);
            set_theme(page, token, Some(value.clone()).filter(|v| !v.is_null()));
            json!({"op":"setTheme","token":token,"value":old})
        }
        SetPageText {
            field,
            language: l,
            value,
        } => {
            language(l, enabled)?;
            match field.as_str() {
                "title" => {
                    text(value, 200)?;
                    let old = page["title"][l].clone();
                    let mut map = page["title"].as_object().cloned().unwrap_or_default();
                    match value {
                        Some(v) => map.insert(l.clone(), json!(v)),
                        None => map.remove(l),
                    };
                    page["title"] = Value::Object(map);
                    json!({"op":"setPageText","field":"title","language":l,"value":old})
                }
                "description" => {
                    text(value, 400)?;
                    let old = page["seo"]["description"][l].clone();
                    let mut seo = page["seo"].as_object().cloned().unwrap_or_default();
                    set_key(&mut seo, "description", l, opt(value.clone()));
                    page["seo"] = if seo.contains_key("description") {
                        json!({"description":seo["description"]})
                    } else {
                        Value::Null
                    };
                    json!({"op":"setPageText","field":"description","language":l,"value":old})
                }
                _ => return fail("invalidValue", "field"),
            }
        }
        SetPageMeta { field, value } => {
            let v = value.as_deref();
            let ok = match field.as_str() {
                "slug" => v.is_some_and(slug),
                "kind" => {
                    v.is_some_and(|k| ["page", "landing", "blog", "article", "form"].contains(&k))
                }
                "status" => v.is_some_and(|s| ["draft", "published", "archived"].contains(&s)),
                "starts_at" => v.is_none_or(|s| {
                    s.len() <= 40 && chrono::DateTime::parse_from_rfc3339(s).is_ok()
                }),
                "author" | "category" => v.is_none_or(|s| s.len() <= 100),
                _ => return fail("invalidValue", "field"),
            };
            if !ok {
                return fail("invalidValue", "value");
            }
            let old = page.get(field.as_str()).cloned().unwrap_or(Value::Null);
            page[field.as_str()] = json!(value);
            json!({"op":"setPageMeta","field":field,"value":old})
        }
    };
    Ok(inverse)
}
fn set_theme(page: &mut Value, token: &str, value: Option<Value>) {
    if !page["theme"].is_object() {
        page["theme"] = json!({});
    }
    let theme = page["theme"].as_object_mut().unwrap();
    match value.filter(|v| v.as_object().is_none_or(|m| !m.is_empty())) {
        Some(v) => theme.insert(token.into(), v),
        None => theme.remove(token),
    };
}

/// One applied command with its inverse.
pub struct Applied {
    pub command: Command,
    pub inverse: Value,
}
/// Applies untrusted commands in order; the first refusal stops and names its index.
pub fn apply_all(
    page: &mut Value,
    list: &[Value],
    enabled: Option<&[String]>,
) -> std::result::Result<Vec<Applied>, (usize, Refusal)> {
    if list.len() > MAX_COMMANDS {
        return Err((
            MAX_COMMANDS,
            Refusal {
                code: "outOfRange",
                field: "commands".into(),
            },
        ));
    }
    let mut next = page.clone();
    let mut applied = vec![];
    for (index, v) in list.iter().enumerate() {
        let command = parse(v).map_err(|r| (index, r))?;
        let inverse = apply(&mut next, &command, enabled).map_err(|r| (index, r))?;
        applied.push(Applied { command, inverse });
    }
    *page = next;
    Ok(applied)
}

/// The fields each operation defines; everything else a model adds is dropped before parsing.
fn fields_of(op: &str) -> &'static [&'static str] {
    match op {
        "insertSection" => &["at", "block"],
        "moveSection" => &["target", "to"],
        "removeSection" => &["target"],
        "duplicateSection" => &["target", "id"],
        "setText" | "setRichText" | "setAlt" | "setCaption" => &["target", "language", "value"],
        "setImage" => &["target", "image"],
        "setStyle" => &["target", "breakpoint", "style"],
        "setProducts" => &["target", "mode", "products"],
        "setLink" => &["target", "link"],
        "setPart" => &["target", "config"],
        "setFields" => &["target", "fields"],
        "setChrome" => &["part", "language", "value"],
        "setNavigation" => &["items"],
        "setTheme" => &["token", "value"],
        "setPageText" => &["field", "language", "value"],
        "setPageMeta" => &["field", "value"],
        _ => &[],
    }
}
/// A model-written command reduced to its operation's own fields (constrained decoding fills a flat object);
/// a text command without a language uses the language the merchant is editing. The result is untrusted and
/// still goes through `parse` and `apply`.
pub fn for_operation(v: &Value, editing: &str) -> Value {
    let Some(object) = v.as_object() else {
        return v.clone();
    };
    let op = object.get("op").and_then(Value::as_str).unwrap_or_default();
    // Rich text arrives as typed blocks in `rich`; the command carries them as its value.
    let object = &{
        let mut o = object.clone();
        if op == "setRichText" && o.get("rich").is_some_and(Value::is_array) {
            o.insert("value".into(), o["rich"].clone());
        }
        o
    };
    let mut kept = Map::new();
    kept.insert("op".into(), json!(op));
    for key in fields_of(op) {
        let value = match object.get(*key) {
            Some(Value::String(s)) if *key == "language" && s.is_empty() => Value::Null,
            Some(value) => value.clone(),
            None => Value::Null,
        };
        let value = if *key == "language" && value.is_null() && !editing.is_empty() {
            json!(editing)
        } else {
            value
        };
        kept.insert((*key).into(), value);
    }
    Value::Object(kept)
}
/// One flat object schema for model output: `op` plus every field an operation may use.
pub fn model_schema() -> Value {
    let ops = [
        "insertSection",
        "moveSection",
        "removeSection",
        "duplicateSection",
        "setText",
        "setRichText",
        "setImage",
        "setAlt",
        "setCaption",
        "setStyle",
        "setProducts",
        "setLink",
        "setPart",
        "setFields",
        "setChrome",
        "setNavigation",
        "setTheme",
        "setPageText",
        "setPageMeta",
    ];
    // Every value is typed: untyped JSON lets constrained decoding run on without end.
    let localized =
        json!({"type":"object","additionalProperties":{"type":"string","maxLength":2000}});
    let style = json!({"type":"object","additionalProperties":false,"properties":{
        "padding":{"type":"integer","minimum":0,"maximum":160},"columns":{"type":"integer","minimum":1,"maximum":4},
        "align":{"enum":["start","center","end"]},"width":{"enum":["full","half","third","two-thirds"]},"ratio":{"enum":["auto","square","portrait","landscape","wide"]},"focalX":{"type":"integer","minimum":0,"maximum":100},"focalY":{"type":"integer","minimum":0,"maximum":100},"motion":{"enum":["none","fade","rise","zoom"]},
        "tone":{"enum":["default","muted","accent","inverted"]},"hidden":{"type":"boolean"}}});
    let link = json!({"type":"object","additionalProperties":false,"required":["kind","target"],"properties":{
        "kind":{"enum":["product","page","category","url"]},"target":{"type":"string","maxLength":200},"label":localized}});
    let mut schema = json!({"type":"object","additionalProperties":false,"required":["op"],"properties":{
        "op":{"enum":ops},
        "target":{"type":"string","maxLength":40},"at":{"type":"integer"},"to":{"type":"integer"},"id":{"type":"string","maxLength":32},
        "language":{"type":"string","maxLength":35},"value":{"type":["string","integer","null"],"maxLength":2000},
        "breakpoint":{"enum":["base","tablet","mobile"]},"style":style,"image":{"type":"string","maxLength":500},
        "mode":{"enum":["all","selected"]},"products":{"type":"array","maxItems":24,"items":{"type":"string","maxLength":100}},
        "link":link,"part":{"enum":["announcement","footer"]},"token":{"enum":THEME_TOKENS},

        "field":{"enum":["title","description","slug","kind","status","starts_at","author","category"]},
        "block":{"type":"object","additionalProperties":false,"required":["id","kind","text"],"properties":{
            "id":{"type":"string","maxLength":32},"kind":{"enum":["hero","text","products","image"]},
            "text":localized,"image":{"type":"string","maxLength":500},
            "products":{"type":"array","maxItems":24,"items":{"type":"string","maxLength":100}},
            "productMode":{"enum":["all","selected"]},"style":{"type":"object","additionalProperties":false,"properties":{"base":style,"tablet":style,"mobile":style}},
            "link":link}}
    }});
    // Structured edits beyond plain values, kept in their own literals (macro recursion limit).
    let extra = json!({
        "rich":{"type":"array","maxItems":40,"items":{"type":"object","additionalProperties":false,"required":["type","text"],"properties":{
            "type":{"enum":["paragraph","heading","list"]},"text":{"type":"string","maxLength":4000}}}},
        "items":{"type":"array","maxItems":12,"items":{"type":"object","additionalProperties":false,"required":["id","label","link"],"properties":{
            "id":{"type":"string","maxLength":32},"label":localized,"link":link}}},
        "fields":{"type":"array","maxItems":12,"items":{"type":"object","additionalProperties":false,"required":["id","kind","required","label"],"properties":{
            "id":{"type":"string","maxLength":32},"kind":{"enum":["text","email","textarea","checkbox","number"]},
            "required":{"type":"boolean"},"label":{"type":"object","additionalProperties":{"type":"string","maxLength":100}}}}},
        "config":{"type":"object","additionalProperties":{"type":["string","number","boolean"]}},
    });
    if let (Some(p), Some(e)) = (schema["properties"].as_object_mut(), extra.as_object()) {
        p.extend(e.clone());
    }
    schema
}

/// The JSON Schema of one command for operation inputs and model output.
pub fn schema() -> Value {
    let s = |t: &str| json!({"type":t});
    let target = json!({"type":"string","maxLength":32});
    let language = json!({"type":"string","maxLength":35});
    let nullable = json!({"type":["string","null"]});
    let variant = |op: &str, props: Value, required: &[&str]| {
        let mut p = props.as_object().cloned().unwrap_or_default();
        p.insert("op".into(), json!({"const":op}));
        let mut r = vec!["op".to_string()];
        r.extend(required.iter().map(|s| s.to_string()));
        json!({"type":"object","additionalProperties":false,"properties":p,"required":r})
    };
    json!({"oneOf":[
        variant("insertSection", json!({"at":s("integer"),"block":s("object")}), &["at","block"]),
        variant("moveSection", json!({"target":target,"to":s("integer")}), &["target","to"]),
        variant("removeSection", json!({"target":target}), &["target"]),
        variant("duplicateSection", json!({"target":target,"id":target}), &["target","id"]),
        variant("setText", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setRichText", json!({"target":target,"language":language,"value":{"type":["array","null"]}}), &["target","language","value"]),
        variant("setImage", json!({"target":target,"image":s("string")}), &["target","image"]),
        variant("setAlt", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setCaption", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setStyle", json!({"target":target,"breakpoint":{"enum":["base","tablet","mobile"]},"style":{"type":["object","null"],"additionalProperties":false,"properties":{"padding":{"type":"integer","minimum":0,"maximum":160},"columns":{"type":"integer","minimum":1,"maximum":4},"align":{"enum":["start","center","end"]},"width":{"enum":["full","half","third","two-thirds"]},"ratio":{"enum":["auto","square","portrait","landscape","wide"]},"focalX":{"type":"integer","minimum":0,"maximum":100},"focalY":{"type":"integer","minimum":0,"maximum":100},"motion":{"enum":["none","fade","rise","zoom"]},"tone":{"enum":["default","muted","accent","inverted"]},"hidden":s("boolean")}}}), &["target","breakpoint","style"]),
        variant("setProducts", json!({"target":target,"mode":{"enum":["all","selected",null]},"products":{"type":"array","maxItems":24,"items":s("string")}}), &["target","mode","products"]),
        variant("setLink", json!({"target":target,"link":{"type":["object","null"],"additionalProperties":false,"properties":{"kind":{"enum":["product","page","category","url"]},"target":s("string"),"label":s("object")}}}), &["target","link"]),
        variant("setPart", json!({"target":target,"config":s("object")}), &["target","config"]),
        variant("setFields", json!({"target":target,"fields":{"type":"array","maxItems":12}}), &["target","fields"]),
        variant("setChrome", json!({"part":{"enum":["announcement","footer"]},"language":language,"value":nullable}), &["part","language","value"]),
        variant("setNavigation", json!({"items":{"type":"array","maxItems":12}}), &["items"]),
        variant("setTheme", json!({"token":{"enum":THEME_TOKENS},"value":{}}), &["token","value"]),
        variant("setPageText", json!({"field":{"enum":["title","description"]},"language":language,"value":nullable}), &["field","language","value"]),
        variant("setPageMeta", json!({"field":{"enum":["slug","kind","status","starts_at","author","category"]},"value":nullable}), &["field","value"]),
    ]})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canonical form: empty objects, nulls and missing optional fields are equal (as in `commands-diff.ts`).
    fn canonical(v: &Value) -> Value {
        match v {
            Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, x)| (k.clone(), canonical(x)))
                    .filter(|(_, x)| !x.is_null() && x.as_object().is_none_or(|m| !m.is_empty()))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    #[test]
    fn browser_and_server_apply_refuse_and_invert_identically() {
        let fixture: Value =
            serde_json::from_str(include_str!("tests/command-fixtures.json")).unwrap();
        let languages: Vec<String> =
            serde_json::from_value(fixture["limits"]["languages"].clone()).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let mut page = fixture["pages"][case["page"].as_str().unwrap()].clone();
            let before = page.clone();
            let outcome =
                parse(&case["command"]).and_then(|c| apply(&mut page, &c, Some(&languages)));
            if let Some(code) = case["error"].as_str() {
                assert_eq!(outcome.unwrap_err().code, code, "{name}");
                assert_eq!(page, before, "{name}: refused commands change nothing");
                continue;
            }
            let inverse = outcome.unwrap_or_else(|r| panic!("{name}: {r:?}"));
            assert_eq!(canonical(&page), canonical(&case["result"]), "{name}");
            assert_eq!(
                canonical(&inverse),
                canonical(&case["inverse"]),
                "{name}: inverse"
            );
            apply(&mut page, &parse(&inverse).unwrap(), Some(&languages)).unwrap();
            assert_eq!(
                canonical(&page),
                canonical(&before),
                "{name}: inverse restores"
            );
        }
    }

    #[test]
    fn lists_are_atomic_bounded_and_name_the_refused_index() {
        let fixture: Value =
            serde_json::from_str(include_str!("tests/command-fixtures.json")).unwrap();
        let mut page = fixture["pages"]["home"].clone();
        let before = page.clone();
        let list = vec![
            json!({"op":"setText","target":"hero","language":"en-GB","value":"New"}),
            json!({"op":"removeSection","target":"ghost"}),
        ];
        let (index, refusal) = apply_all(&mut page, &list, None).err().unwrap();
        assert_eq!((index, refusal.code), (1, "unknownTarget"));
        assert_eq!(page, before);
        let too_many = vec![list[0].clone(); MAX_COMMANDS + 1];
        assert!(apply_all(&mut page, &too_many, None).is_err());
        let applied = apply_all(&mut page, &list[..1], None).unwrap();
        assert_eq!(applied[0].command.target(), "hero");
        assert!(!applied[0].command.structural());
        assert_eq!(
            parse(&json!({"op":"setText","target":1})).unwrap_err().code,
            "invalidValue"
        );
        assert_eq!(schema()["oneOf"].as_array().unwrap().len(), 19);
        // A flat model object keeps only its operation's fields; the rest of the checks still apply.
        let flat = json!({"op":"setText","target":"hero","language":"en-GB","value":"Hi","breakpoint":"base","at":0});
        let kept = for_operation(&flat, "de-DE");
        assert_eq!(
            kept,
            json!({"op":"setText","target":"hero","language":"en-GB","value":"Hi"})
        );
        assert!(parse(&kept).is_ok());
        let rich = for_operation(
            &json!({"op":"setRichText","target":"intro","rich":[{"type":"heading","text":"Care"}],"value":"ignored"}),
            "en-GB",
        );
        assert_eq!(rich["value"], json!([{"type":"heading","text":"Care"}]));
        assert!(parse(&rich).is_ok());
        let missing = for_operation(
            &json!({"op":"setText","target":"hero","value":"Hallo"}),
            "de-DE",
        );
        assert_eq!(missing["language"], "de-DE");
        assert_eq!(
            parse(&for_operation(&json!({"op":"runScript"}), ""))
                .unwrap_err()
                .code,
            "unknownCommand"
        );
        assert!(
            model_schema()["properties"]["op"]["enum"]
                .as_array()
                .unwrap()
                .len()
                == 19
        );
    }
}
