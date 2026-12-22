//! Standard-shop page contract. App-owned content and theme validation; no HTML, CSS or script evaluation.
use axum::Router;
use axum::extract::FromRef;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::conflict;
use veyndo_core::document::{lenient, view};
mod block_validation;
mod brand_theme;
pub mod commands;
mod context;
pub mod design_agent;
mod elements;
mod part_schemas;
mod planning;
pub mod ports;
mod protection;
pub use ports::SiteHost;
/// What the site builder routes extract from the server state: the host port of this process.
#[derive(Clone)]
pub struct SiteState(pub Arc<dyn SiteHost>);

/// The page context and design routes; the server provides `SiteState` from its own state.
pub fn router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
    SiteState: FromRef<S>,
{
    Router::new()
        .merge(context::router())
        .merge(design_agent::router())
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Content {
    pub blocks: Vec<Block>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Block {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub text: HashMap<String, Option<String>>,
    #[serde(default)]
    pub rich: Value,
    #[serde(default)]
    pub image: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub caption: HashMap<String, Option<String>>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub image_alt: HashMap<String, Option<String>>,
    #[serde(default)]
    pub products: Vec<String>,
    #[serde(default)]
    pub product_mode: Option<String>,
    #[serde(default)]
    pub fields: Vec<FormField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<ElementRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<PartRef>,
    /// Per-breakpoint appearance tokens (`base`, `tablet`, `mobile`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Value>,
    /// The section's call-to-action target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Value>,
    /// For `kind: "global"`: the slug of the reusable section page it shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global: Option<String>,
    /// For `kind: "columns"`: one to six columns holding sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<Cell>>,
    /// Set by a person only: a model or an external agent may not change, move or remove this section.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub protected: bool,
}
/// One column of a `columns` section: its span of the six-column grid per viewport and its sections.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cell {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Value>,
    #[serde(default)]
    pub blocks: Vec<Block>,
}
/// A storefront-kit part placed on a page; its configuration follows `part-schemas.json`.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PartRef {
    pub id: String,
    pub version: u64,
    pub config: Value,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ElementRef {
    pub app: String,
    pub surface: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FormField {
    pub id: String,
    pub kind: String,
    pub required: bool,
    pub label: HashMap<String, String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Theme {
    accent: Option<String>,
    background: Option<String>,
    foreground: Option<String>,
    font: Option<String>,
    radius: Option<u8>,
    spacing: Option<u8>,
    columns: Option<u8>,
    motion: Option<String>,
    brand: Option<brand_theme::BrandTheme>,
    chrome: Option<Chrome>,
}
/// Header announcement, navigation and footer text; home pages only.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Chrome {
    #[serde(default)]
    announcement: Value,
    #[serde(default)]
    navigation: Vec<Value>,
    #[serde(default)]
    footer: Value,
}
pub fn normalize(v: &Value) -> Result<Value> {
    let mut next = v.clone();
    let content: Content =
        serde_json::from_value(next["content"].clone()).map_err(|_| bad("Invalid page blocks"))?;
    next["content"] = serde_json::to_value(content).map_err(|_| bad("Invalid page blocks"))?;
    Ok(next)
}
/// The JSON fields `validate` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ValidateInput {
    content: Value,
    theme: Value,
    #[serde(deserialize_with = "lenient")]
    slug: Option<String>,
}

pub fn validate(entity: &str, v: &Value) -> Result<()> {
    let input: ValidateInput = view(v);
    if entity != "pages" {
        return Err(bad("Unknown site model"));
    }
    let content: Content =
        serde_json::from_value(input.content.clone()).map_err(|_| bad("Invalid page blocks"))?;
    let theme: Theme =
        serde_json::from_value(input.theme.clone()).map_err(|_| bad("Invalid shop theme"))?;
    let slug = input.slug.as_deref().unwrap_or("");
    if slug.is_empty()
        || slug.len() > 100
        || !slug
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        || content.blocks.len() > 24
        || content
            .blocks
            .iter()
            .map(|b| {
                1 + b
                    .cells
                    .iter()
                    .flatten()
                    .map(|c| c.blocks.len())
                    .sum::<usize>()
            })
            .sum::<usize>()
            > 48
    {
        return Err(bad("Use a lowercase page slug and at most 24 blocks"));
    }
    block_validation::validate(&content.blocks)?;
    block_validation::validate_layout(slug, &content.blocks)?;
    for c in [theme.accent, theme.background, theme.foreground]
        .into_iter()
        .flatten()
    {
        if c.len() != 7
            || !c.starts_with('#')
            || !c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err(bad("Theme colors require #RRGGBB"));
        }
    }
    if theme
        .font
        .as_ref()
        .is_some_and(|f| !["sans", "serif", "mono"].contains(&f.as_str()))
        || theme.radius.is_some_and(|n| n > 32)
        || theme.spacing.is_some_and(|n| !(12..=96).contains(&n))
        || theme.columns.is_some_and(|n| !(1..=4).contains(&n))
    {
        return Err(bad("Theme values exceed design bounds"));
    }
    if theme
        .motion
        .as_ref()
        .is_some_and(|m| !brand_theme::MOTION.contains(&m.as_str()))
    {
        return Err(bad("Motion must be off, subtle or expressive"));
    }
    if let Some(brand) = &theme.brand {
        // A brand themes the whole shop, so only home pages (global or channel) carry one.
        if slug != "home" {
            return Err(bad("Only the home page carries a brand theme"));
        }
        brand_theme::validate(brand)?;
    }
    if let Some(chrome) = &theme.chrome {
        if slug != "home" {
            return Err(bad("Only the home page carries the header and footer"));
        }
        let mut page = serde_json::json!({"slug":"home","content":{"blocks":[]},"theme":{}});
        // The same rules as the commands that write these fields.
        for (part, value) in [
            ("announcement", &chrome.announcement),
            ("footer", &chrome.footer),
        ] {
            for (language, text) in value.as_object().into_iter().flatten() {
                let command = serde_json::json!({"op":"setChrome","part":part,"language":language,"value":text});
                commands::parse(&command)
                    .and_then(|c| commands::apply(&mut page, &c, None))
                    .map_err(|r| bad(format!("theme.chrome.{part}: {}", r.code)))?;
            }
        }
        let command = serde_json::json!({"op":"setNavigation","items":chrome.navigation});
        commands::parse(&command)
            .and_then(|c| commands::apply(&mut page, &c, None))
            .map_err(|r| bad(format!("theme.chrome.navigation: {} {}", r.code, r.field)))?;
    }
    Ok(())
}
fn safe_image(s: &str) -> bool {
    (s.starts_with("/store-api/") && !s.contains(['\\', '\r', '\n']))
        // Bundled public demo media served by the shop itself.
        || (s.starts_with("/media/demo/")
            && !s.contains("..")
            && !s.chars().any(|c| c == '\\' || c.is_whitespace() || c.is_control()))
        || reqwest::Url::parse(s).is_ok_and(|u| {
            u.scheme() == "https" && u.username().is_empty() && u.password().is_none()
        })
}
/// The JSON fields `validate_owned` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ValidateOwnedInput {
    #[serde(deserialize_with = "lenient")]
    channel: Option<String>,
    #[serde(deserialize_with = "lenient")]
    slug: Option<String>,
    content: Value,
}

pub async fn validate_owned(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    v: &Value,
    record_id: &str,
) -> Result<()> {
    let input: ValidateOwnedInput = view(v);
    let channel = input
        .channel
        .as_deref()
        .ok_or(bad("Page channel required"))?;
    if channel != "*"
        && !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM sales_channels WHERE tenant=$1 AND id=$2)",
        )
        .bind(t)
        .bind(channel)
        .fetch_one(&mut **tx)
        .await?
    {
        return Err(bad("Page channel does not belong to this shop"));
    }
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,947))")
        .bind(format!("{t}:site_routes"))
        .execute(&mut **tx)
        .await?;
    sqlx::query("SELECT set_config('rac.tenant',$1,true)")
        .bind(t)
        .execute(&mut **tx)
        .await?;
    if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM app_records WHERE tenant=$1 AND app='site_builder' AND entity='pages' AND fields->>'channel'=$2 AND fields->>'slug'=$3 AND id<>$4)")
        .bind(t)
        .bind(channel)
        .bind(input.slug.as_deref())
        .bind(record_id)
        .fetch_one(&mut **tx)
        .await?
    {
        return Err(conflict("A page already uses this address in this channel"));
    }
    let settings: Value = sqlx::query_scalar("SELECT data FROM commerce_settings WHERE tenant=$1")
        .bind(t)
        .fetch_one(&mut **tx)
        .await?;
    let settings = veyndo_shop::domain::defaults::decode(settings)?;
    let content: Content =
        serde_json::from_value(input.content.clone()).map_err(|_| bad("Invalid page"))?;
    // Sections inside columns pass the same ownership checks as top-level ones.
    let all = content.blocks.into_iter().flat_map(|mut b| {
        let inner = b
            .cells
            .take()
            .unwrap_or_default()
            .into_iter()
            .flat_map(|c| c.blocks)
            .collect::<Vec<_>>();
        std::iter::once(b).chain(inner)
    });
    for b in all {
        if let Some(element) = &b.extension {
            elements::validate_owned(tx, t, element).await?;
        }
        let mut languages = b
            .text
            .keys()
            .chain(b.caption.keys())
            .chain(b.image_alt.keys())
            .cloned()
            .collect::<Vec<_>>();
        if let Some(rich) = b.rich.as_object() {
            languages.extend(rich.keys().cloned());
        }
        for f in &b.fields {
            languages.extend(f.label.keys().cloned());
        }
        if let Some(label) = b.link.as_ref().and_then(|l| l["label"].as_object()) {
            languages.extend(label.keys().cloned());
        }
        if languages.iter().any(|k| {
            !settings
                .locales
                .iter()
                .any(|l| l == k || l.split('-').next() == Some(k.as_str()))
        }) {
            return Err(bad(
                "Page translation language is not enabled for this shop",
            ));
        }

        let part_products = b
            .part
            .as_ref()
            .and_then(|p| part_schemas::validate(&p.id, p.version, &p.config).ok())
            .unwrap_or_default();
        // A button may point at a product only of this shop, like product blocks.
        let linked = b
            .link
            .as_ref()
            .filter(|l| l["kind"] == "product")
            .and_then(|l| l["target"].as_str().map(str::to_string));
        for id in b.products.into_iter().chain(part_products).chain(linked) {
            if !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM products WHERE tenant=$1 AND id=$2)",
            )
            .bind(t)
            .bind(id)
            .fetch_one(&mut **tx)
            .await?
            {
                return Err(bad("Page product does not belong to this shop"));
            }
        }
    }
    Ok(())
}
pub use planning::contract as planning_contract;
pub use protection::keep as keep_protected;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn page_rejects_scripts_unbounded_theme_and_duplicate_ids() {
        let mut v = json!({"slug":"home","content":{"blocks":[]},"theme":{}});
        assert!(validate("pages", &v).is_ok());
        v["theme"]["accent"] = json!("url(javascript:alert(1))");
        assert!(validate("pages", &v).is_err());
        v["theme"] = json!({});
        v["content"]["blocks"] = json!([{"id":"x","kind":"image","image":"javascript:alert(1)"}]);
        assert!(validate("pages", &v).is_err());
    }
    #[test]
    fn brand_themes_and_motion_are_home_scoped_and_bounded() {
        let fixture: Value =
            serde_json::from_str(include_str!("tests/brand-theme-fixture.json")).unwrap();
        let brand = fixture["vivid"].clone();
        let mut v = json!({"slug":"home","content":{"blocks":[]},"theme":{"brand":brand,"motion":"expressive"}});
        assert!(validate("pages", &v).is_ok());
        v["theme"]["motion"] = json!("wild");
        assert!(validate("pages", &v).is_err(), "unknown motion intensity");
        v["theme"]["motion"] = json!(null);
        v["slug"] = json!("about");
        assert!(validate("pages", &v).is_err(), "brand only on home pages");
        v["slug"] = json!("home");
        v["theme"]["brand"]["colors"]["muted"] = v["theme"]["brand"]["colors"]["surface"].clone();
        assert!(
            validate("pages", &v).is_err(),
            "contrast is enforced on save"
        );
    }
    #[test]
    fn placed_parts_follow_their_generated_contract() {
        let part = json!({"id":"product-card","version":1,"config":{"productId":"bag"}});
        let mut v = json!({"slug":"home","theme":{},"content":{"blocks":[
            {"id":"spotlight","kind":"part","part":part}
        ]}});
        assert!(validate("pages", &v).is_ok());
        v["content"]["blocks"][0]["kind"] = json!("text");
        assert!(validate("pages", &v).is_err(), "part only on kind=part");
        v["content"]["blocks"][0] = json!({"id":"spotlight","kind":"part"});
        assert!(validate("pages", &v).is_err(), "kind=part needs a part");
        v["content"]["blocks"][0] = json!({"id":"spotlight","kind":"part",
            "part":{"id":"product-card","version":1,"config":{}}});
        let error = validate("pages", &v).unwrap_err().1;
        assert!(
            error.contains("content.blocks[0].part.config.productId"),
            "{error}"
        );
    }
}
