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
        /// A column `{section, cell}`; missing or null is the page's top level.
        #[serde(default)]
        parent: Option<Value>,
    },
    MoveSection {
        target: String,
        to: i64,
        #[serde(default)]
        parent: Option<Value>,
    },
    NestSections {
        block: Value,
        cells: Vec<Value>,
    },
    UnnestSection {
        target: String,
    },
    SetCellSpan {
        target: String,
        cell: String,
        breakpoint: String,
        span: Option<i64>,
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
    /// People only: `protection.rs` refuses it from models and external agents.
    SetProtected {
        target: String,
        protected: bool,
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
                "nestSections",
                "unnestSection",
                "setCellSpan",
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
                "setProtected",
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
            InsertSection { block, .. } | NestSections { block, .. } => {
                block["id"].as_str().unwrap_or_default().into()
            }
            DuplicateSection { id, .. } => id.clone(),
            SetChrome { part, .. } => format!("chrome.{part}"),
            SetNavigation { .. } => "chrome.navigation".into(),
            SetTheme { token, .. } => format!("theme.{token}"),
            SetPageText { field, .. } | SetPageMeta { field, .. } => format!("page.{field}"),
            MoveSection { target, .. }
            | UnnestSection { target }
            | SetCellSpan { target, .. }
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
            | SetFields { target, .. }
            | SetProtected { target, .. } => target.clone(),
        }
    }
    /// Whether the command adds, removes or reorders sections.
    pub fn structural(&self) -> bool {
        matches!(
            self,
            Command::InsertSection { .. }
                | Command::MoveSection { .. }
                | Command::NestSections { .. }
                | Command::UnnestSection { .. }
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
/// Bounds of the animatable scene properties (the browser's `sceneBounds`).
const SCENE: [(&str, i64, i64); 6] = [
    ("opacity", 0, 100),
    ("x", -400, 400),
    ("y", -400, 400),
    ("scale", 50, 150),
    ("rotate", -30, 30),
    ("blur", 0, 24),
];
/// A scroll scene: start < end within 0–100 and bounded from/to frames, nothing else.
pub(crate) fn scene(v: &Value) -> bool {
    let Some(map) = v.as_object() else {
        return false;
    };
    let pct = |k: &str| {
        map.get(k)
            .filter(|n| n.is_i64())
            .and_then(Value::as_i64)
            .filter(|n| (0..=100).contains(n))
    };
    let frame = |k: &str| {
        map.get(k).and_then(Value::as_object).is_some_and(|f| {
            f.iter().all(|(name, n)| {
                SCENE.iter().any(|(p, lo, hi)| {
                    p == name && n.is_i64() && n.as_i64().is_some_and(|n| (*lo..=*hi).contains(&n))
                })
            })
        })
    };
    map.keys()
        .all(|k| ["start", "end", "from", "to"].contains(&k.as_str()))
        && matches!((pct("start"), pct("end")), (Some(a), Some(b)) if a < b)
        && frame("from")
        && frame("to")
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
            "motion" => one(&["none", "fade", "rise", "zoom", "blur", "slide"]),
            "tone" => one(&["default", "muted", "accent", "inverted"]),
            "hidden" => x.is_boolean(),
            "scroll" => x.is_null() || scene(x),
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

/// What every command reads about the page before it changes it: all sections with their list pointers.
struct Snapshot<'e> {
    slug: String,
    located: Vec<Located>,
    blocks: Vec<Value>,
    top_len: usize,
    enabled: Option<&'e [String]>,
}
impl Snapshot<'_> {
    fn find(&self, id: &str) -> Outcome<usize> {
        self.blocks
            .iter()
            .position(|b| b["id"] == id)
            .map_or_else(|| fail("unknownTarget", "target"), Ok)
    }
    fn editable(&self, index: usize) -> Outcome<()> {
        if self.blocks[index]["kind"] == "native" {
            return fail("nativeSection", "target");
        }
        Ok(())
    }
    fn at_of(&self, index: usize) -> String {
        format!("{}/{}", self.located[index].list, self.located[index].index)
    }
    fn home(&self) -> Outcome<()> {
        if self.slug != "home" {
            return fail("homeOnly", "page");
        }
        Ok(())
    }
    /// Every block edit replaces one block object; the inverse is computed from the old one.
    fn edit_block(
        &self,
        page: &mut Value,
        index: usize,
        change: &mut dyn FnMut(&mut Map<String, Value>),
    ) {
        if let Some(object) = page
            .pointer_mut(&self.at_of(index))
            .and_then(Value::as_object_mut)
        {
            change(object);
        }
    }
}

/// Applies one command to page fields and returns its inverse; on a refusal the page is unchanged.
pub fn apply(page: &mut Value, c: &Command, enabled: Option<&[String]>) -> Outcome<Value> {
    use Command::*;
    if !page["content"]["blocks"].is_array() {
        return fail("invalidValue", "content.blocks");
    }
    // Every section, including those inside columns, with the JSON pointer of its list.
    let located = flatten(page);
    let snap = Snapshot {
        slug: page["slug"].as_str().unwrap_or_default().to_string(),
        blocks: located.iter().map(|l| l.block.clone()).collect(),
        top_len: page["content"]["blocks"].as_array().map_or(0, Vec::len),
        located,
        enabled,
    };
    match c {
        InsertSection { at, block, parent } => insert_section(page, &snap, at, block, parent),
        MoveSection { target, to, parent } => move_section(page, &snap, target, to, parent),
        RemoveSection { target } => remove_section(page, &snap, target),
        DuplicateSection { target, id } => duplicate_section(page, &snap, target, id),
        NestSections { block, cells } => nest_sections(page, &snap, block, cells),
        UnnestSection { target } => unnest_section(page, target),
        SetCellSpan {
            target,
            cell,
            breakpoint,
            span,
        } => set_cell_span(page, &snap, target, cell, breakpoint, span),
        SetText {
            target,
            language: l,
            value,
        } => set_text(page, &snap, target, l, value),
        SetRichText {
            target,
            language: l,
            value,
        } => set_rich_text(page, &snap, target, l, value),
        SetImage { target, image } => set_image(page, &snap, target, image),
        SetAlt {
            target,
            language: l,
            value,
        }
        | SetCaption {
            target,
            language: l,
            value,
        } => set_alt_or_caption(page, &snap, c, target, l, value),
        SetStyle {
            target,
            breakpoint,
            style: s,
        } => set_style(page, &snap, target, breakpoint, s),
        SetProducts {
            target,
            mode,
            products,
        } => set_products(page, &snap, target, mode, products),
        SetLink { target, link: l } => set_link(page, &snap, target, l),
        SetPart { target, config } => set_part(page, &snap, target, config),
        SetFields { target, fields } => set_fields(page, &snap, target, fields),
        SetProtected { target, protected } => set_protected(page, &snap, target, *protected),
        SetChrome {
            part,
            language: l,
            value,
        } => set_chrome(page, &snap, part, l, value),
        SetNavigation { items } => set_navigation(page, &snap, items),
        SetTheme { token, value } => set_theme_token(page, &snap, token, value),
        SetPageText {
            field,
            language: l,
            value,
        } => set_page_text(page, &snap, field, l, value),
        SetPageMeta { field, value } => set_page_meta(page, field, value),
    }
}
/// Inserts a section into the page or a column (`parent`); the inverse removes it.
fn insert_section(
    page: &mut Value,
    snap: &Snapshot<'_>,
    at: &i64,
    block: &Value,
    parent: &Option<Value>,
) -> Outcome<Value> {
    Ok({
        let list = list_pointer(page, parent.as_ref())?;
        let len = list_len(page, &list);
        if *at < 0 || *at as usize > len {
            return fail("outOfRange", "at");
        }
        if is_top(parent.as_ref()) && snap.top_len >= MAX_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        admit(block, "block", !is_top(parent.as_ref()), &snap.blocks)?;
        let inner = block["cells"].as_array().map_or(0, |c| {
            c.iter()
                .map(|x| x["blocks"].as_array().map_or(0, Vec::len))
                .sum()
        });
        if snap.blocks.len() + 1 + inner > MAX_TOTAL_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        let id = block["id"].as_str().unwrap_or_default().to_string();
        let block = shape(block).map_or_else(|| fail("invalidValue", "block"), Ok)?;
        list_mut(page, &list).insert(*at as usize, block);
        json!({"op":"removeSection","target":id})
    })
}
/// Moves a section within its list or into another one; the inverse moves it back.
fn move_section(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    to: &i64,
    parent: &Option<Value>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        let from = snap.located[index].list.clone();
        let dest = list_pointer(page, parent.as_ref())?;
        let same = from == dest;
        let moved = snap.blocks[index].clone();
        let kind = moved["kind"].as_str().unwrap_or_default();
        if !is_top(parent.as_ref()) && NOT_NESTED.contains(&kind) {
            return fail("wrongKind", "target");
        }
        if is_top(parent.as_ref()) && !same && snap.top_len >= MAX_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        let limit = if same {
            list_len(page, &from) - 1
        } else {
            list_len(page, &dest)
        };
        if *to < 0 || *to as usize > limit {
            return fail("outOfRange", "to");
        }
        let old = snap.located[index].index;
        let old_parent = snap.located[index].parent.clone();
        let taken = list_mut(page, &from).remove(old);
        // Removing a top-level section can shift the columns section that holds the destination.
        let dest = list_pointer(page, parent.as_ref())?;
        list_mut(page, &dest).insert(*to as usize, taken);
        let mut inverse = json!({"op":"moveSection","target":target,"to":old});
        if old_parent.is_some() || !is_top(parent.as_ref()) {
            inverse["parent"] = old_parent.unwrap_or(Value::Null);
        }
        inverse
    })
}
/// Removes a section; the inverse inserts the same block at the same place.
fn remove_section(page: &mut Value, snap: &Snapshot<'_>, target: &str) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        let list = snap.located[index].list.clone();
        let removed = list_mut(page, &list).remove(snap.located[index].index);
        let mut inverse =
            json!({"op":"insertSection","at":snap.located[index].index,"block":removed});
        if let Some(parent) = &snap.located[index].parent {
            inverse["parent"] = parent.clone();
        }
        inverse
    })
}
/// Copies a section right after itself under a new id; protection stays with the original.
fn duplicate_section(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    id: &str,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if snap.blocks[index]["kind"] == "columns" {
            return fail("wrongKind", "target");
        }
        if snap.located[index].parent.is_none() && snap.top_len >= MAX_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        if snap.blocks.len() + 1 > MAX_TOTAL_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        if !identifier(id) {
            return fail("invalidId", "id");
        }
        if snap.blocks.iter().any(|b| b["id"] == id) {
            return fail("duplicateId", "id");
        }
        let mut copy = snap.blocks[index].clone();
        copy["id"] = json!(id);
        super::protection::unmark(&mut copy);
        let list = snap.located[index].list.clone();
        list_mut(page, &list).insert(snap.located[index].index + 1, copy);
        json!({"op":"removeSection","target":id})
    })
}
/// Puts one contiguous run of top-level sections into a new columns section.
fn nest_sections(
    page: &mut Value,
    snap: &Snapshot<'_>,
    block: &Value,
    cells: &[Value],
) -> Outcome<Value> {
    Ok({
        if block["kind"] != "columns" {
            return fail("wrongKind", "block.kind");
        }
        if !(1..=6).contains(&cells.len()) {
            return fail("invalidValue", "cells");
        }
        let top = page["content"]["blocks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut members = vec![];
        for cell in cells {
            let list = cell["members"]
                .as_array()
                .map_or_else(|| fail("invalidValue", "cells"), Ok)?;
            members.extend(
                list.iter()
                    .map(|m| m.as_str().unwrap_or_default().to_string()),
            );
        }
        let positions: Vec<Option<usize>> = members
            .iter()
            .map(|m| top.iter().position(|b| b["id"] == m.as_str()))
            .collect();
        // Members are one contiguous run of top-level sections, in column order.
        if members.is_empty()
            || positions
                .iter()
                .enumerate()
                .any(|(i, p)| p.is_none() || (i > 0 && *p != positions[i - 1].map(|x| x + 1)))
        {
            return fail("invalidValue", "cells.members");
        }
        let first = positions[0].unwrap_or_default();
        if top[first..first + members.len()]
            .iter()
            .any(|b| NOT_NESTED.contains(&b["kind"].as_str().unwrap_or_default()))
        {
            return fail("wrongKind", "cells.members");
        }
        let mut shell = block.clone();
        shell["cells"] = Value::Array(
            cells
                .iter()
                .map(|c| {
                    let mut cell = json!({"id":c["id"],"blocks":[]});
                    if let Some(span) = c.get("span").filter(|s| !s.is_null()) {
                        cell["span"] = span.clone();
                    }
                    cell
                })
                .collect(),
        );
        admit(&shell, "block", false, &snap.blocks)?;
        let taken: Vec<Value> = page["content"]["blocks"]
            .as_array_mut()
            .unwrap()
            .drain(first..first + members.len())
            .collect();
        for (i, c) in cells.iter().enumerate() {
            shell["cells"][i]["blocks"] = Value::Array(
                c["members"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|m| taken.iter().find(|b| b["id"] == *m).cloned())
                    .collect(),
            );
        }
        let id = shell["id"].clone();
        let shell = shape(&shell).map_or_else(|| fail("invalidValue", "block"), Ok)?;
        page["content"]["blocks"]
            .as_array_mut()
            .unwrap()
            .insert(first, shell);
        json!({"op":"unnestSection","target":id})
    })
}
/// Takes a columns section apart; its sections return to the top level in column order.
fn unnest_section(page: &mut Value, target: &str) -> Outcome<Value> {
    Ok({
        let top = page["content"]["blocks"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let at = top
            .iter()
            .position(|b| b["id"] == target)
            .map_or_else(|| fail("unknownTarget", "target"), Ok)?;
        if top[at]["kind"] != "columns" {
            return fail("wrongKind", "target");
        }
        let cells = top[at]["cells"].as_array().cloned().unwrap_or_default();
        let inner: Vec<Value> = cells
            .iter()
            .flat_map(|c| c["blocks"].as_array().cloned().unwrap_or_default())
            .collect();
        if top.len() - 1 + inner.len() > MAX_BLOCKS {
            return fail("pageFull", "content.blocks");
        }
        let mut shell = top[at].clone();
        if let Some(o) = shell.as_object_mut() {
            o.remove("cells");
        }
        let list = page["content"]["blocks"].as_array_mut().unwrap();
        list.splice(at..at + 1, inner);
        json!({"op":"nestSections","block":shell,"cells":cells.iter().map(|c| {
            let mut cell = json!({"id":c["id"],"members":c["blocks"].as_array().into_iter().flatten().map(|b| b["id"].clone()).collect::<Vec<_>>()});
            if let Some(span) = c.get("span").filter(|s| !s.is_null()) {
                cell["span"] = span.clone();
            }
            cell
        }).collect::<Vec<_>>()})
    })
}
/// Sets or clears one column width for one viewport.
fn set_cell_span(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    cell: &str,
    breakpoint: &str,
    span: &Option<i64>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        if snap.blocks[index]["kind"] != "columns" {
            return fail("wrongKind", "target");
        }
        let position = snap.blocks[index]["cells"]
            .as_array()
            .and_then(|c| c.iter().position(|x| x["id"] == cell))
            .map_or_else(|| fail("unknownTarget", "cell"), Ok)?;
        if !["base", "tablet", "mobile"].contains(&breakpoint) {
            return fail("invalidValue", "breakpoint");
        }
        if span.is_some_and(|s| !(1..=6).contains(&s)) {
            return fail("invalidValue", "span");
        }
        let old = snap.blocks[index]["cells"][position]["span"][breakpoint].clone();
        snap.edit_block(page, index, &mut |b| {
            if let Some(target) = b
                .get_mut("cells")
                .and_then(|c| c.get_mut(position))
                .and_then(Value::as_object_mut)
            {
                set_key(target, "span", breakpoint, span.map(|s| json!(s)));
            }
        });
        json!({"op":"setCellSpan","target":target,"cell":cell,"breakpoint":breakpoint,"span":old})
    })
}
/// Sets or inherits (`None`) a section heading in one content language.
fn set_text(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    l: &str,
    value: &Option<String>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        language(l, snap.enabled)?;
        text(value, 2000)?;
        let old = snap.blocks[index]["text"][l].clone();
        snap.edit_block(page, index, &mut |b| {
            let mut map = b
                .get("text")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            match value {
                Some(v) => {
                    map.insert(l.to_string(), json!(v));
                }
                None => {
                    map.remove(l);
                }
            }
            b.insert("text".into(), Value::Object(map));
        });
        json!({"op":"setText","target":target,"language":l,"value":old})
    })
}
/// Sets or clears the rich text of a section in one content language.
fn set_rich_text(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    l: &str,
    value: &Option<Value>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        language(l, snap.enabled)?;
        if value
            .as_ref()
            .is_some_and(|v| v.as_array().is_none_or(|a| a.len() > 40))
        {
            return fail("invalidValue", "value");
        }
        let old = snap.blocks[index]["rich"][l].clone();
        snap.edit_block(page, index, &mut |b| {
            set_key(b, "rich", l, value.clone());
            if !b.contains_key("rich") {
                b.insert("rich".into(), Value::Null);
            }
        });
        json!({"op":"setRichText","target":target,"language":l,"value":old})
    })
}
/// Sets a section image (owned media or HTTPS) or removes it.
fn set_image(page: &mut Value, snap: &Snapshot<'_>, target: &str, image: &str) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if !image.is_empty() && !super::safe_image(image) {
            return fail("invalidValue", "image");
        }
        let old = snap.blocks[index]["image"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        snap.edit_block(page, index, &mut |b| {
            b.insert("image".into(), json!(image));
        });
        json!({"op":"setImage","target":target,"image":old})
    })
}
/// Sets an image description or caption in one content language.
fn set_alt_or_caption(
    page: &mut Value,
    snap: &Snapshot<'_>,
    c: &Command,
    target: &str,
    l: &str,
    value: &Option<String>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        language(l, snap.enabled)?;
        let (key, op, limit) = if matches!(c, Command::SetAlt { .. }) {
            ("imageAlt", "setAlt", 400)
        } else {
            ("caption", "setCaption", 600)
        };
        text(value, limit)?;
        let old = snap.blocks[index][key][l].clone();
        snap.edit_block(page, index, &mut |b| set_key(b, key, l, opt(value.clone())));
        json!({"op":op,"target":target,"language":l,"value":old})
    })
}
/// Replaces the style tokens of one viewport (including the scroll scene).
fn set_style(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    breakpoint: &str,
    s: &Option<Value>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if !["base", "tablet", "mobile"].contains(&breakpoint) {
            return fail("invalidValue", "breakpoint");
        }
        if let Some(s) = s {
            style(s, "style")?;
        }
        let value = s
            .clone()
            .filter(|s| s.as_object().is_some_and(|m| !m.is_empty()));
        let old = snap.blocks[index]["style"][breakpoint].clone();
        snap.edit_block(page, index, &mut |b| {
            set_key(b, "style", breakpoint, value.clone())
        });
        json!({"op":"setStyle","target":target,"breakpoint":breakpoint,"style":old})
    })
}
/// Sets the product source of a section.
fn set_products(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    mode: &Option<String>,
    products: &[Value],
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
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
        let old = json!({"op":"setProducts","target":target,"mode":snap.blocks[index].get("productMode").cloned().unwrap_or(Value::Null),"products":snap.blocks[index].get("products").cloned().unwrap_or(json!([]))});
        snap.edit_block(page, index, &mut |b| {
            match mode {
                Some(m) => b.insert("productMode".into(), json!(m)),
                None => b.remove("productMode"),
            };
            b.insert("products".into(), json!(products));
        });
        old
    })
}
/// Sets or removes the button target of a section.
fn set_link(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    l: &Option<Value>,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if let Some(l) = l {
            link(l, "link")?;
        }
        let old = snap.blocks[index]
            .get("link")
            .cloned()
            .unwrap_or(Value::Null);
        snap.edit_block(page, index, &mut |b| {
            match l {
                Some(l) => b.insert("link".into(), l.clone()),
                None => b.remove("link"),
            };
        });
        json!({"op":"setLink","target":target,"link":old})
    })
}
/// Replaces the configuration of a placed part; cinematic elements are checked against their schema here.
fn set_part(page: &mut Value, snap: &Snapshot<'_>, target: &str, config: &Value) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if snap.blocks[index]["kind"] != "part" || !snap.blocks[index]["part"].is_object() {
            return fail("wrongKind", "target");
        }
        if !config.is_object() || !cinematic_ok(&snap.blocks[index]["part"]["id"], config) {
            return fail("invalidValue", "config");
        }
        let old = snap.blocks[index]["part"]["config"].clone();
        if let Some(b) = page.pointer_mut(&snap.at_of(index)) {
            b["part"]["config"] = config.clone();
        }
        json!({"op":"setPart","target":target,"config":old})
    })
}
/// Replaces the fields of a form section.
fn set_fields(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    fields: &Value,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        snap.editable(index)?;
        if snap.blocks[index]["kind"] != "form" {
            return fail("wrongKind", "target");
        }
        if fields.as_array().is_none_or(|f| f.len() > 12) {
            return fail("invalidValue", "fields");
        }
        let old = snap.blocks[index]
            .get("fields")
            .cloned()
            .unwrap_or(json!([]));
        if let Some(b) = page.pointer_mut(&snap.at_of(index)) {
            b["fields"] = fields.clone();
        }
        json!({"op":"setFields","target":target,"fields":old})
    })
}
/// Protects a section from machine-written changes, or lifts that protection.
fn set_protected(
    page: &mut Value,
    snap: &Snapshot<'_>,
    target: &str,
    protected: bool,
) -> Outcome<Value> {
    Ok({
        let index = snap.find(target)?;
        let old = snap.blocks[index]["protected"] == true;
        snap.edit_block(page, index, &mut |b| {
            if protected {
                b.insert("protected".into(), json!(true));
            } else {
                b.remove("protected");
            }
        });
        json!({"op":"setProtected","target":target,"protected":old})
    })
}
/// Sets the home page announcement or footer text in one content language.
fn set_chrome(
    page: &mut Value,
    snap: &Snapshot<'_>,
    part: &str,
    l: &str,
    value: &Option<String>,
) -> Outcome<Value> {
    Ok({
        snap.home()?;
        if !["announcement", "footer"].contains(&part) {
            return fail("invalidValue", "part");
        }
        language(l, snap.enabled)?;
        text(value, 300)?;
        let old = page["theme"]["chrome"][part][l].clone();
        let mut chrome = page["theme"]["chrome"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        set_key(&mut chrome, part, l, opt(value.clone()));
        set_theme(page, "chrome", Some(Value::Object(chrome)));
        json!({"op":"setChrome","part":part,"language":l,"value":old})
    })
}
/// Replaces the header navigation of the home page.
fn set_navigation(page: &mut Value, snap: &Snapshot<'_>, items: &[Value]) -> Outcome<Value> {
    Ok({
        snap.home()?;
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
    })
}
/// Sets or clears one theme token.
fn set_theme_token(
    page: &mut Value,
    snap: &Snapshot<'_>,
    token: &str,
    value: &Value,
) -> Outcome<Value> {
    Ok({
        if !THEME_TOKENS.contains(&token) {
            return fail("invalidValue", "token");
        }
        theme_value(token, value)?;
        if token == "brand" && !value.is_null() {
            snap.home()?;
        }
        let old = page["theme"].get(token).cloned().unwrap_or(Value::Null);
        set_theme(page, token, Some(value.clone()).filter(|v| !v.is_null()));
        json!({"op":"setTheme","token":token,"value":old})
    })
}
/// Sets the page title or search description in one content language.
fn set_page_text(
    page: &mut Value,
    snap: &Snapshot<'_>,
    field: &str,
    l: &str,
    value: &Option<String>,
) -> Outcome<Value> {
    Ok({
        language(l, snap.enabled)?;
        match field {
            "title" => {
                text(value, 200)?;
                let old = page["title"][l].clone();
                let mut map = page["title"].as_object().cloned().unwrap_or_default();
                match value {
                    Some(v) => map.insert(l.to_string(), json!(v)),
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
    })
}
/// Sets one page field (slug, kind, status, schedule, author, category).
fn set_page_meta(page: &mut Value, field: &str, value: &Option<String>) -> Outcome<Value> {
    Ok({
        let v = value.as_deref();
        let ok = match field {
            "slug" => v.is_some_and(slug),
            "kind" => {
                v.is_some_and(|k| ["page", "landing", "blog", "article", "form"].contains(&k))
            }
            "status" => v.is_some_and(|s| ["draft", "published", "archived"].contains(&s)),
            "starts_at" => {
                v.is_none_or(|s| s.len() <= 40 && chrono::DateTime::parse_from_rfc3339(s).is_ok())
            }
            "author" | "category" => v.is_none_or(|s| s.len() <= 100),
            _ => return fail("invalidValue", "field"),
        };
        if !ok {
            return fail("invalidValue", "value");
        }
        let old = page.get(field).cloned().unwrap_or(Value::Null);
        page[field] = json!(value);
        json!({"op":"setPageMeta","field":field,"value":old})
    })
}
/// Kinds that cannot sit inside a column.
const NOT_NESTED: [&str; 3] = ["native", "columns", "form"];
/// Sections on a page including those inside columns.
const MAX_TOTAL_BLOCKS: usize = 48;
/// One section with the JSON pointer of the list it sits in and its column, if any.
struct Located {
    block: Value,
    list: String,
    index: usize,
    parent: Option<Value>,
}
/// Every section of a page: top level first, then each column in order.
fn flatten(page: &Value) -> Vec<Located> {
    let mut out = vec![];
    for (i, block) in page["content"]["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        out.push(Located {
            block: block.clone(),
            list: "/content/blocks".into(),
            index: i,
            parent: None,
        });
        for (c, cell) in block["cells"].as_array().into_iter().flatten().enumerate() {
            for (k, inner) in cell["blocks"].as_array().into_iter().flatten().enumerate() {
                out.push(Located {
                    block: inner.clone(),
                    list: format!("/content/blocks/{i}/cells/{c}/blocks"),
                    index: k,
                    parent: Some(json!({"section":block["id"],"cell":cell["id"]})),
                });
            }
        }
    }
    out
}
fn is_top(parent: Option<&Value>) -> bool {
    parent.is_none_or(Value::is_null)
}
/// The JSON pointer of the list a parent names: the top level or one column of a top-level columns section.
fn list_pointer(page: &Value, parent: Option<&Value>) -> Outcome<String> {
    let Some(parent) = parent.filter(|p| !p.is_null()) else {
        return Ok("/content/blocks".into());
    };
    let section = parent["section"].as_str().unwrap_or_default();
    let cell = parent["cell"].as_str().unwrap_or_default();
    let blocks = page["content"]["blocks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let i = blocks
        .iter()
        .position(|b| b["id"] == section && b["kind"] == "columns")
        .map_or_else(|| fail("unknownTarget", "parent"), Ok)?;
    let c = blocks[i]["cells"]
        .as_array()
        .and_then(|cells| cells.iter().position(|x| x["id"] == cell))
        .map_or_else(|| fail("unknownTarget", "parent"), Ok)?;
    Ok(format!("/content/blocks/{i}/cells/{c}/blocks"))
}
fn list_len(page: &Value, pointer: &str) -> usize {
    page.pointer(pointer)
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}
fn list_mut<'a>(page: &'a mut Value, pointer: &str) -> &'a mut Vec<Value> {
    if !page.pointer(pointer).is_some_and(Value::is_array)
        && let Some(slot) = page.pointer_mut(pointer)
    {
        *slot = json!([]);
    }
    page.pointer_mut(pointer)
        .and_then(Value::as_array_mut)
        .expect("list pointer resolved before")
}
/// The complete section shape, as the page contract normalizes it for every writer.
pub(crate) fn shape(block: &Value) -> Option<Value> {
    serde_json::from_value::<super::Block>(block.clone())
        .ok()
        .and_then(|b| serde_json::to_value(b).ok())
}
fn span_ok(span: &Value) -> bool {
    span.is_null()
        || span.as_object().is_some_and(|m| {
            m.iter().all(|(k, v)| {
                ["base", "tablet", "mobile"].contains(&k.as_str())
                    && v.as_i64().is_some_and(|n| (1..=6).contains(&n))
                    && v.is_i64()
            })
        })
}
/// Checks a new section (and its columns) against the page: ids, kinds, references and nesting.
fn admit(block: &Value, field: &str, nested: bool, existing: &[Value]) -> Outcome<()> {
    if !block.is_object() {
        return fail("invalidValue", field);
    }
    let id = block["id"].as_str().unwrap_or_default();
    if !identifier(id) {
        return fail("invalidId", format!("{field}.id"));
    }
    if existing.iter().any(|b| b["id"] == id) {
        return fail("duplicateId", format!("{field}.id"));
    }
    let kind = block["kind"].as_str().unwrap_or_default();
    if kind == "native" {
        return fail("nativeSection", format!("{field}.kind"));
    }
    // A cinematic element is checked when it is placed, so one bad element never sinks a whole plan.
    if kind == "part" && !cinematic_ok(&block["part"]["id"], &block["part"]["config"]) {
        return fail("invalidValue", format!("{field}.part"));
    }
    if nested && NOT_NESTED.contains(&kind) {
        return fail("wrongKind", format!("{field}.kind"));
    }
    let global = block.get("global").and_then(Value::as_str);
    if (kind == "global") != global.is_some()
        || global
            .is_some_and(|g| !g.starts_with("global-") || !(8..=100).contains(&g.len()) || !slug(g))
    {
        return fail("invalidValue", format!("{field}.global"));
    }
    let cells = block.get("cells").filter(|c| !c.is_null());
    if (kind == "columns") != cells.is_some_and(Value::is_array) {
        return fail("invalidValue", format!("{field}.cells"));
    }
    if let Some(cells) = cells.and_then(Value::as_array) {
        if !(1..=6).contains(&cells.len()) {
            return fail("invalidValue", format!("{field}.cells"));
        }
        let mut seen = std::collections::HashSet::new();
        let mut inner = std::collections::HashSet::new();
        for cell in cells {
            let cid = cell["id"].as_str().unwrap_or_default();
            if !identifier(cid) || !seen.insert(cid.to_string()) {
                return fail("invalidId", format!("{field}.cells"));
            }
            if !span_ok(cell.get("span").unwrap_or(&Value::Null)) {
                return fail("invalidValue", format!("{field}.cells.span"));
            }
            for b in cell["blocks"].as_array().into_iter().flatten() {
                let bid = b["id"].as_str().unwrap_or_default();
                if !identifier(bid)
                    || !inner.insert(bid.to_string())
                    || bid == id
                    || existing.iter().any(|e| e["id"] == bid)
                {
                    return fail("duplicateId", format!("{field}.cells.blocks"));
                }
                if NOT_NESTED.contains(&b["kind"].as_str().unwrap_or_default()) {
                    return fail("wrongKind", format!("{field}.cells"));
                }
            }
        }
    }
    Ok(())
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
/// Applies untrusted commands in order; the first refusal stops and names its index. `guard` sees the page
/// before and after each command and may refuse it for the writer at hand.
pub fn apply_all(
    page: &mut Value,
    list: &[Value],
    enabled: Option<&[String]>,
    guard: fn(&Value, &Command, &Value) -> Outcome<()>,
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
        let before = next.clone();
        let inverse = apply(&mut next, &command, enabled).map_err(|r| (index, r))?;
        guard(&before, &command, &next).map_err(|r| (index, r))?;
        applied.push(Applied { command, inverse });
    }
    *page = next;
    Ok(applied)
}

/// The fields each operation defines; everything else a model adds is dropped before parsing.
fn fields_of(op: &str) -> &'static [&'static str] {
    match op {
        "insertSection" => &["at", "block", "parent"],
        "moveSection" => &["target", "to", "parent"],
        "nestSections" => &["block", "cells"],
        "unnestSection" => &["target"],
        "setCellSpan" => &["target", "cell", "breakpoint", "span"],
        "removeSection" => &["target"],
        "duplicateSection" => &["target", "id"],
        "setText" | "setRichText" | "setAlt" | "setCaption" => &["target", "language", "value"],
        "setImage" => &["target", "image"],
        "setStyle" => &["target", "breakpoint", "style"],
        "setProducts" => &["target", "mode", "products"],
        "setLink" => &["target", "link"],
        "setPart" => &["target", "config"],
        "setFields" => &["target", "fields"],
        "setProtected" => &["target", "protected"],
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
/// Cinematic elements (`cinema-…`) must match their schema; other parts are checked with the page.
fn cinematic_ok(id: &Value, config: &Value) -> bool {
    let Some(id) = id.as_str().filter(|id| id.starts_with("cinema-")) else {
        return true;
    };
    crate::part_schemas::catalogue()
        .get(id)
        .and_then(|e| e["version"].as_u64())
        .is_some_and(|version| crate::part_schemas::validate(id, version, config).is_ok())
}
/// A generated part schema as constrained decoding can use it: the keywords local grammars do not
/// support are dropped; the server still validates the full schema.
fn decodable(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| {
                    !["$schema", "propertyNames", "format", "default"].contains(&k.as_str())
                })
                .map(|(k, v)| (k.clone(), decodable(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(decodable).collect()),
        other => other.clone(),
    }
}
/// The commands a model may answer with: everything except protecting sections, which only people do.
pub fn model_commands() -> Value {
    let mut schema = schema();
    if let Some(list) = schema["oneOf"].as_array_mut() {
        list.retain(|v| v["properties"]["op"]["const"] != "setProtected");
    }
    schema
}
/// Every placeable part's configuration (kit parts and cinematic elements), for `setPart`.
fn part_configs() -> Vec<Value> {
    crate::part_schemas::catalogue()
        .values()
        .map(|entry| decodable(&entry["config"]))
        .collect()
}
/// Every placeable part as a new section's `part` (`{id, version, config}`), for `insertSection`.
fn part_blocks() -> Vec<Value> {
    crate::part_schemas::catalogue()
        .iter()
        .map(|(id, entry)| {
            let mut config = decodable(&entry["config"]);
            // The agent has no video sources; videos are added by merchants with a poster.
            if let Some(p) = config["properties"].as_object_mut() {
                p.remove("video");
                p.remove("poster");
            }
            json!({"type":"object","additionalProperties":false,"required":["id","version","config"],"properties":{
                "id":{"const":id},"version":{"const":entry["version"]},"config":config}})
        })
        .collect()
}
/// The typed scroll scene as the command schemas describe it.
fn scene_schema() -> Value {
    let frame = Value::Object(
        SCENE
            .iter()
            .map(|(k, lo, hi)| {
                (
                    k.to_string(),
                    json!({"type":"integer","minimum":lo,"maximum":hi}),
                )
            })
            .collect(),
    );
    let frame = json!({"type":"object","additionalProperties":false,"properties":frame});
    json!({"type":["object","null"],"additionalProperties":false,"required":["start","end","from","to"],"properties":{
        "start":{"type":"integer","minimum":0,"maximum":100},"end":{"type":"integer","minimum":0,"maximum":100},"from":frame,"to":frame}})
}
/// `setProtected` is missing on purpose: only people protect sections.
pub fn model_schema() -> Value {
    let ops = [
        "insertSection",
        "moveSection",
        "nestSections",
        "unnestSection",
        "setCellSpan",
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
        "align":{"enum":["start","center","end"]},"width":{"enum":["full","half","third","two-thirds"]},"ratio":{"enum":["auto","square","portrait","landscape","wide"]},"focalX":{"type":"integer","minimum":0,"maximum":100},"focalY":{"type":"integer","minimum":0,"maximum":100},"motion":{"enum":["none","fade","rise","zoom","blur","slide"]},"scroll":scene_schema(),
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
            "id":{"type":"string","maxLength":32},"kind":{"enum":["hero","text","products","image","part"]},
            "part":{"anyOf":part_blocks()},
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
        "config":{"anyOf":part_configs()},
        "parent":{"type":["object","null"],"additionalProperties":false,"required":["section","cell"],"properties":{
            "section":{"type":"string","maxLength":32},"cell":{"type":"string","maxLength":32}}},
        "cells":{"type":"array","minItems":1,"maxItems":6,"items":{"type":"object","additionalProperties":false,"required":["id","members"],"properties":{
            "id":{"type":"string","maxLength":32},
            "span":{"type":"object","additionalProperties":false,"properties":{"base":{"type":"integer","minimum":1,"maximum":6},"tablet":{"type":"integer","minimum":1,"maximum":6},"mobile":{"type":"integer","minimum":1,"maximum":6}}},
            "members":{"type":"array","maxItems":24,"items":{"type":"string","maxLength":32}}}}},
        "cell":{"type":"string","maxLength":32},
        "span":{"type":["integer","null"],"minimum":1,"maximum":6},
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
    let parent = json!({"type":["object","null"],"properties":{"section":{"type":"string"},"cell":{"type":"string"}}});
    let variant = |op: &str, props: Value, required: &[&str]| {
        let mut p = props.as_object().cloned().unwrap_or_default();
        p.insert("op".into(), json!({"const":op}));
        let mut r = vec!["op".to_string()];
        r.extend(required.iter().map(|s| s.to_string()));
        json!({"type":"object","additionalProperties":false,"properties":p,"required":r})
    };
    json!({"oneOf":[
        variant("insertSection", json!({"at":s("integer"),"block":s("object"),"parent":parent}), &["at","block"]),
        variant("moveSection", json!({"target":target,"to":s("integer"),"parent":parent}), &["target","to"]),
        variant("nestSections", json!({"block":s("object"),"cells":{"type":"array","minItems":1,"maxItems":6,"items":s("object")}}), &["block","cells"]),
        variant("unnestSection", json!({"target":target}), &["target"]),
        variant("setCellSpan", json!({"target":target,"cell":target,"breakpoint":{"enum":["base","tablet","mobile"]},"span":{"type":["integer","null"],"minimum":1,"maximum":6}}), &["target","cell","breakpoint","span"]),
        variant("removeSection", json!({"target":target}), &["target"]),
        variant("duplicateSection", json!({"target":target,"id":target}), &["target","id"]),
        variant("setText", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setRichText", json!({"target":target,"language":language,"value":{"type":["array","null"]}}), &["target","language","value"]),
        variant("setImage", json!({"target":target,"image":s("string")}), &["target","image"]),
        variant("setAlt", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setCaption", json!({"target":target,"language":language,"value":nullable}), &["target","language","value"]),
        variant("setStyle", json!({"target":target,"breakpoint":{"enum":["base","tablet","mobile"]},"style":{"type":["object","null"],"additionalProperties":false,"properties":{"padding":{"type":"integer","minimum":0,"maximum":160},"columns":{"type":"integer","minimum":1,"maximum":4},"align":{"enum":["start","center","end"]},"width":{"enum":["full","half","third","two-thirds"]},"ratio":{"enum":["auto","square","portrait","landscape","wide"]},"focalX":{"type":"integer","minimum":0,"maximum":100},"focalY":{"type":"integer","minimum":0,"maximum":100},"motion":{"enum":["none","fade","rise","zoom","blur","slide"]},"scroll":scene_schema(),"tone":{"enum":["default","muted","accent","inverted"]},"hidden":s("boolean")}}}), &["target","breakpoint","style"]),
        variant("setProducts", json!({"target":target,"mode":{"enum":["all","selected",null]},"products":{"type":"array","maxItems":24,"items":s("string")}}), &["target","mode","products"]),
        variant("setLink", json!({"target":target,"link":{"type":["object","null"],"additionalProperties":false,"properties":{"kind":{"enum":["product","page","category","url"]},"target":s("string"),"label":s("object")}}}), &["target","link"]),
        variant("setPart", json!({"target":target,"config":s("object")}), &["target","config"]),
        variant("setFields", json!({"target":target,"fields":{"type":"array","maxItems":12}}), &["target","fields"]),
        variant("setProtected", json!({"target":target,"protected":s("boolean")}), &["target","protected"]),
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
    fn scroll_scenes_are_bounded_tokens() {
        assert!(scene(
            &json!({"start":0,"end":40,"from":{"opacity":0,"y":80},"to":{}})
        ));
        assert!(!scene(&json!({"start":40,"end":40,"from":{},"to":{}})));
        assert!(!scene(
            &json!({"start":0,"end":40,"from":{"rotate":31},"to":{}})
        ));
        assert!(!scene(
            &json!({"start":0,"end":40,"from":{"transform":"skew(1deg)"},"to":{}})
        ));
        assert!(!scene(
            &json!({"start":0,"end":40,"from":{},"to":{},"css":"x"})
        ));
        assert!(!scene(&json!({"start":0.5,"end":40,"from":{},"to":{}})));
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
        let (index, refusal) = apply_all(&mut page, &list, None, |_, _, _| Ok(()))
            .err()
            .unwrap();
        assert_eq!((index, refusal.code), (1, "unknownTarget"));
        assert_eq!(page, before);
        let too_many = vec![list[0].clone(); MAX_COMMANDS + 1];
        assert!(apply_all(&mut page, &too_many, None, |_, _, _| Ok(())).is_err());
        let applied = apply_all(&mut page, &list[..1], None, |_, _, _| Ok(())).unwrap();
        assert_eq!(applied[0].command.target(), "hero");
        assert!(!applied[0].command.structural());
        assert_eq!(
            parse(&json!({"op":"setText","target":1})).unwrap_err().code,
            "invalidValue"
        );
        assert_eq!(schema()["oneOf"].as_array().unwrap().len(), 23);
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
                == 22
        );
    }
}
