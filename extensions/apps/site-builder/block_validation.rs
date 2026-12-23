//! App-owned block admission with bounded field paths; never echo untrusted content in errors.
use super::{Block, safe_image};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use veyndo_app_model::declarations::identifier;
use veyndo_core::Result;
use veyndo_core::bad;

pub(super) fn validate(blocks: &[Block]) -> Result<()> {
    let mut ids = std::collections::HashSet::new();
    validate_list(blocks, &mut ids, false, "content.blocks")
}

/// Where a failed check points: one section of one list; errors name the field, never the input.
struct At<'p> {
    path: &'p str,
    index: usize,
}
impl At<'_> {
    fn bad(&self, field: &str, rule: &str) -> veyndo_core::Error {
        bad(format!("{}[{}].{field}: {rule}", self.path, self.index))
    }
}

/// One list of sections (the page or a column); ids are unique across the whole page.
fn validate_list<'a>(
    blocks: &'a [Block],
    ids: &mut std::collections::HashSet<&'a String>,
    nested: bool,
    path: &str,
) -> Result<()> {
    for (index, b) in blocks.iter().enumerate() {
        let at = At { path, index };
        identity(b, &at, ids, nested)?;
        cells(b, &at, ids)?;
        references(b, &at)?;
        texts(b, &at)?;
        catalogue(b, &at)?;
        appearance(b, &at)?;
        form_fields(b, &at)?;
    }
    Ok(())
}

/// Id, kind, kit part and where the kind may sit.
fn identity<'a>(
    b: &'a Block,
    at: &At<'_>,
    ids: &mut std::collections::HashSet<&'a String>,
    nested: bool,
) -> Result<()> {
    if !identifier(&b.id) {
        return Err(at.bad(
            "id",
            "use 1–32 lowercase ASCII letters, digits or underscores; start with a letter",
        ));
    }
    if !ids.insert(&b.id) {
        return Err(at.bad("id", "must be unique within this page"));
    }
    if ![
        "hero", "text", "products", "image", "form", "articles", "app", "native", "part", "global",
        "columns",
    ]
    .contains(&b.kind.as_str())
    {
        return Err(at.bad(
            "kind",
            "use hero, text, products, image, form, articles, app, native, part, global or columns",
        ));
    }
    if (b.kind == "part") != b.part.is_some() {
        return Err(at.bad(
            "part",
            "required only for kind=part; omit it for other kinds",
        ));
    }
    if let Some(part) = &b.part {
        super::part_schemas::validate(&part.id, part.version, &part.config)
            .map_err(|(path, rule)| at.bad(&path, &rule))?;
    }
    if nested && ["native", "columns", "form"].contains(&b.kind.as_str()) {
        return Err(at.bad("kind", "columns hold ordinary sections only"));
    }
    Ok(())
}

/// A columns section: one to six uniquely named cells with bounded spans; their sections are checked like the page's.
fn cells<'a>(
    b: &'a Block,
    at: &At<'_>,
    ids: &mut std::collections::HashSet<&'a String>,
) -> Result<()> {
    if (b.kind == "columns") != b.cells.is_some() {
        return Err(at.bad("cells", "required only for kind=columns"));
    }
    let Some(cells) = &b.cells else {
        return Ok(());
    };
    if !(1..=6).contains(&cells.len()) {
        return Err(at.bad("cells", "use one to six columns"));
    }
    let mut seen = std::collections::HashSet::new();
    for (c, cell) in cells.iter().enumerate() {
        let span_ok = cell.span.as_ref().is_none_or(|s| {
            s.as_object().is_some_and(|m| {
                m.iter().all(|(k, v)| {
                    ["base", "tablet", "mobile"].contains(&k.as_str())
                        && v.is_i64()
                        && v.as_i64().is_some_and(|n| (1..=6).contains(&n))
                })
            })
        });
        if !identifier(&cell.id) || !seen.insert(&cell.id) || !span_ok {
            return Err(at.bad(
                &format!("cells[{c}]"),
                "use a unique column id and spans of 1–6 per viewport",
            ));
        }
        validate_list(
            &cell.blocks,
            ids,
            true,
            &format!("{}[{}].cells[{c}].blocks", at.path, at.index),
        )?;
    }
    Ok(())
}

/// Reusable-section slugs and installed app elements.
fn references(b: &Block, at: &At<'_>) -> Result<()> {
    if (b.kind == "global") != b.global.is_some()
        || b.global.as_deref().is_some_and(|g| {
            !g.starts_with("global-")
                || !(8..=100).contains(&g.len())
                || !g
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
    {
        return Err(at.bad(
            "global",
            "only kind=global names a reusable section page slug starting with global-",
        ));
    }
    if (b.kind == "app") != b.extension.is_some() {
        return Err(at.bad(
            "extension",
            "required only for kind=app; omit it for other kinds",
        ));
    }
    if b.extension
        .as_ref()
        .is_some_and(|e| !identifier(&e.app) || !identifier(&e.surface) || e.app == "site_builder")
    {
        return Err(at.bad(
            "extension",
            "use valid app and surface identifiers from an installed app other than site_builder",
        ));
    }
    Ok(())
}

/// Headings, captions and image descriptions per content language, each bounded.
fn texts(b: &Block, at: &At<'_>) -> Result<()> {
    if b.text.len() > 100
        || b.text.iter().any(|(k, v)| {
            !veyndo_core::localized::valid_locale_key(k)
                || v.as_ref().is_some_and(|s| s.len() > 2000)
        })
    {
        return Err(at.bad(
            "text",
            "use a locale-to-string/null map, at most 100 locales and 2000 UTF-8 bytes per value",
        ));
    }
    for (field, map, limit) in [
        ("caption", &b.caption, 600),
        ("imageAlt", &b.image_alt, 400),
    ] {
        if map.len() > 100
            || map.iter().any(|(l, v)| {
                !veyndo_core::localized::valid_locale_key(l)
                    || v.as_ref().is_some_and(|s| s.len() > limit)
            })
        {
            return Err(at.bad(field, "use bounded locale-to-string/null translations"));
        }
    }
    Ok(())
}

/// Product sources, form size and rich text.
fn catalogue(b: &Block, at: &At<'_>) -> Result<()> {
    if b.product_mode
        .as_deref()
        .is_some_and(|m| !["all", "selected"].contains(&m))
    {
        return Err(at.bad("productMode", "use all or selected, or omit it"));
    }
    if b.products.len() > 24 || b.products.iter().any(|s| s.len() > 100) {
        return Err(at.bad(
            "products",
            "use at most 24 owned product IDs, each at most 100 bytes",
        ));
    }
    if b.fields.len() > 12 {
        return Err(at.bad("fields", "use at most 12 form fields"));
    }
    if !b.rich.is_null() {
        veyndo_catalog::domain::rich::validate_rich(&b.rich).map_err(|e| at.bad("rich", &e.1))?;
    }
    Ok(())
}

/// Style tokens per viewport, the button target and the section image.
fn appearance(b: &Block, at: &At<'_>) -> Result<()> {
    if let Some(style) = &b.style {
        let map = style
            .as_object()
            .ok_or_else(|| at.bad("style", "use base, tablet or mobile styles"))?;
        for (breakpoint, value) in map {
            if !["base", "tablet", "mobile"].contains(&breakpoint.as_str()) {
                return Err(at.bad("style", "use base, tablet or mobile styles"));
            }
            super::commands::style(value, "style").map_err(|r| {
                at.bad(
                    &format!("style.{breakpoint}"),
                    &format!("{} {}", r.code, r.field),
                )
            })?;
        }
    }
    if let Some(link) = &b.link {
        if b.kind == "native" {
            return Err(at.bad("link", "native sections keep their own controls"));
        }
        super::commands::link(link, "link")
            .map_err(|r| at.bad("link", &format!("{} {}", r.code, r.field)))?;
    }
    if !b.image.is_empty() && !safe_image(&b.image) {
        return Err(at.bad("image", "use a public product-media path or HTTPS URL"));
    }
    Ok(())
}

/// Form fields: unique ids, known kinds and bounded labels per language.
fn form_fields(b: &Block, at: &At<'_>) -> Result<()> {
    let mut fields = std::collections::HashSet::new();
    for (j, f) in b.fields.iter().enumerate() {
        if !identifier(&f.id) || !fields.insert(&f.id) {
            return Err(at.bad(
                &format!("fields[{j}].id"),
                "use a unique identifier: lowercase letter followed by lowercase letters, digits or underscores; at most 32 bytes",
            ));
        }
        if !["text", "email", "textarea", "checkbox", "number"].contains(&f.kind.as_str()) {
            return Err(at.bad(
                &format!("fields[{j}].kind"),
                "use text, email, textarea, checkbox or number",
            ));
        }
        if f.label.is_empty()
            || f.label.len() > 100
            || f.label
                .iter()
                .any(|(l, s)| !veyndo_core::localized::valid_locale_key(l) || s.len() > 100)
        {
            return Err(at.bad(
                &format!("fields[{j}].label"),
                "use 1–100 locale-to-string entries, each at most 100 UTF-8 bytes",
            ));
        }
    }
    Ok(())
}

/// The built-in controls of each commerce page: product, category, account, portals, offer pages, counter and staff.
pub(super) static LAYOUTS: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("commerce-layouts.json")).expect("commerce layouts")
});

/// Built-in commerce controls may move but cannot be removed, duplicated or injected into ordinary pages.
pub(super) fn validate_layout(slug: &str, blocks: &[Block]) -> Result<()> {
    let sections: Vec<_> = blocks
        .iter()
        .filter(|b| b.kind == "native")
        .map(|b| b.id.as_str())
        .collect();
    if sections.is_empty() {
        return Ok(());
    }
    let expected = (slug.strip_prefix("layout-"))
        .and_then(|kind| LAYOUTS.get(kind))
        .ok_or(bad("Native sections require the layout of a commerce page"))?;
    if sections.len() != expected.len()
        || expected.iter().any(|id| !sections.contains(&id.as_str()))
    {
        return Err(bad("Include each native commerce section exactly once"));
    }
    Ok(())
}
