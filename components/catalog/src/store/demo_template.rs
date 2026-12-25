//! Demo template rows: the products and translations of a bundled catalogue template, and the template's category translations.
use crate::store::exact::Exact;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::{Result, bad};
use veyndo_pricing::decimal::Decimal;
use veyndo_pricing::domain::context::SYSTEM_LANGUAGE;

/// A bundled catalogue template: products, translations and category translations.
#[derive(Deserialize)]
pub struct Template {
    products: Vec<TemplateProduct>,
    translations: Vec<TemplateTranslation>,
    #[serde(default)]
    categories: Vec<TemplateCategory>,
}

/// One product row of a template, in the stored column names.
#[derive(Deserialize)]
struct TemplateProduct {
    id: Option<String>,
    name: Option<String>,
    category: Option<String>,
    description: Option<String>,
    price: Option<Decimal>,
    tax_rate: Option<Decimal>,
    stock: i32,
    list_price: Option<Decimal>,
    regulation_price: Option<Decimal>,
    #[serde(default)]
    reference_price: Value,
    #[serde(default)]
    advanced_prices: Value,
    min_purchase: i32,
    purchase_steps: i32,
    max_purchase: Option<i32>,
    parent_id: Option<String>,
    #[serde(default)]
    options: Value,
    #[serde(default)]
    media: Value,
    #[serde(default)]
    properties: Value,
    delivery_days: i32,
    extra: Option<Value>,
}

/// One product translation of a template.
#[derive(Deserialize)]
struct TemplateTranslation {
    product_id: Option<String>,
    language_id: Option<String>,
    name: Option<String>,
    description: Option<String>,
}

/// The translations of one template category.
#[derive(Deserialize)]
struct TemplateCategory {
    id: Option<String>,
    #[serde(default)]
    translations: Value,
}

impl Template {
    /// Puts the texts of the shop's main language into the product rows, which hold them in every shop, and keeps the
    /// English ones the template was written with as a translation. A variant without texts of its own is called what its
    /// family is called.
    fn speak(&mut self, main: &str) {
        if main == SYSTEM_LANGUAGE {
            return;
        }
        let text = |id: &Option<String>, language: &str| {
            (self.translations.iter())
                .find(|t| t.product_id == *id && t.language_id.as_deref() == Some(language))
        };
        let names: HashMap<_, _> = (self.products.iter())
            .map(|p| (p.id.clone(), (p.name.clone(), p.description.clone())))
            .collect();
        let mut english = Vec::new();
        for p in &mut self.products {
            let written = (p.name.clone(), p.description.clone());
            let family = || {
                let same = names.get(&p.parent_id) == Some(&written);
                same.then(|| text(&p.parent_id, main)).flatten()
            };
            let Some(own) = text(&p.id, main).or_else(family) else {
                continue;
            };
            if text(&p.id, SYSTEM_LANGUAGE).is_none() {
                english.push(TemplateTranslation {
                    product_id: p.id.clone(),
                    language_id: Some(SYSTEM_LANGUAGE.into()),
                    name: written.0,
                    description: written.1,
                });
            }
            p.name.clone_from(&own.name);
            p.description.clone_from(&own.description);
        }
        self.translations.extend(english);
    }
}

/// Reads a bundled template; a malformed template is an error, never a partial shop.
pub fn parse(template: Value) -> Result<Template> {
    serde_json::from_value(template).map_err(|_| bad("Invalid bundled catalogue template"))
}

/// Inserts every product and translation of the template into a new shop whose main language is stored under `main`.
pub async fn insert_template(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    template: Value,
    main: &str,
) -> Result<()> {
    let mut template = parse(template)?;
    template.speak(main);
    for p in &template.products {
        sqlx::query!(r#"INSERT INTO products(tenant,id,name,category,description,price_decimal,tax_rate_decimal,stock,revision,list_price_decimal,regulation_price_decimal,reference_price,advanced_prices,min_purchase,purchase_steps,max_purchase,parent_id,options,media,properties,delivery_days,extra) VALUES($1,$2,$3,$4,$5,$6,$7,$8,1,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)"#, tenant, p.id.as_deref(), p.name.as_deref(), p.category.as_deref(), p.description.as_deref(), p.price.map(Exact) as Option<Exact>, p.tax_rate.map(Exact) as Option<Exact>, p.stock, p.list_price.map(Exact) as Option<Exact>, p.regulation_price.map(Exact) as Option<Exact>, p.reference_price.is_object().then(|| p.reference_price.clone()), &p.advanced_prices, p.min_purchase, p.purchase_steps, p.max_purchase, p.parent_id.as_deref(), &p.options, &p.media, &p.properties, p.delivery_days, p.extra.clone().unwrap_or(json!({}))).execute(&mut *tx).await?;
    }
    for tr in &template.translations {
        sqlx::query!(r#"INSERT INTO product_translations(tenant,product_id,language_id,name,description) VALUES($1,$2,$3,$4,$5)"#, tenant, tr.product_id.as_deref(), tr.language_id.as_deref(), tr.name.as_deref(), tr.description.as_deref()).execute(&mut *tx).await?;
    }
    Ok(())
}

/// Gives the seeded legacy categories the translations of the template.
pub async fn translate_categories(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    template: &Value,
) -> Result<()> {
    for category in parse(template.clone())?.categories {
        sqlx::query!(r#"UPDATE categories SET data=jsonb_set(data,'{translations}',$3) WHERE tenant=$1 AND id='legacy-'||md5($2)"#, tenant, category.id.as_deref(), &category.translations).execute(&mut *tx).await?;
    }
    Ok(())
}

/// Inserts one minimal product row of the legacy furniture demo; an existing row is kept.
pub async fn insert_basic(
    a: &veyndo_core::State,
    tenant: &str,
    (id, name, category, description): (&str, &str, &str, &str),
    (price, tax, stock): (Decimal, Decimal, i32),
) -> Result<()> {
    sqlx::query!(r#"INSERT INTO products(tenant,id,name,category,description,price_decimal,tax_rate_decimal,stock) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING"#, tenant, id, name, category, description, Exact(price) as Exact, Exact(tax) as Exact, stock).execute(&a.db).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SYSTEM_LANGUAGE, Template, parse};
    use serde_json::json;

    const GERMAN: &str = "11111111111111111111111111111111";

    /// The name and description of a product row, and of its translation into `language`.
    fn texts(t: &Template, id: &str, language: &str) -> [Option<(String, String)>; 2] {
        let pair = |name: &Option<String>, description: &Option<String>| {
            name.clone().zip(description.clone())
        };
        let row = (t.products.iter()).find(|p| p.id.as_deref() == Some(id));
        let translated = t.translations.iter().find(|tr| {
            tr.product_id.as_deref() == Some(id) && tr.language_id.as_deref() == Some(language)
        });
        [
            row.and_then(|p| pair(&p.name, &p.description)),
            translated.and_then(|tr| pair(&tr.name, &tr.description)),
        ]
    }

    #[test]
    fn a_template_speaks_the_main_language_and_keeps_its_english_texts() {
        let furniture = include_str!("../../../../fixtures/demo-catalog.json");
        let fashion = include_str!("../../../../fixtures/fashion-catalog.json");
        for raw in [furniture, fashion] {
            let written = parse(serde_json::from_str(raw).unwrap()).unwrap();
            let mut template = parse(serde_json::from_str(raw).unwrap()).unwrap();
            template.speak(GERMAN);
            for id in written.products.iter().filter_map(|p| p.id.as_deref()) {
                let [english, own] = texts(&written, id, GERMAN);
                let [row, kept] = texts(&template, id, SYSTEM_LANGUAGE);
                assert_eq!(kept, english, "{id} lost its English");
                // A few names read the same in both languages, no description does.
                assert_ne!(row.as_ref().unwrap().1, english.unwrap().1, "{id}");
                assert!(own.is_none() || own == row, "{id} is not called German");
            }
        }
        let mut template = parse(serde_json::from_str(furniture).unwrap()).unwrap();
        let before = template.translations.len();
        let name = |t: &Template, id: &str| texts(t, id, GERMAN)[0].clone().unwrap().0;
        for main in [SYSTEM_LANGUAGE, "a language the template lacks"] {
            template.speak(main);
            assert_eq!(template.translations.len(), before);
            assert_eq!(name(&template, "mug-sage-350"), "Everyday Cup");
        }
        // A variant without texts of its own is called what its family is called.
        template.speak(GERMAN);
        assert_eq!(name(&template, "mug-sage-350"), "Terra Becher");
    }

    #[test]
    fn bundled_templates_parse_and_malformed_ones_are_refused() {
        for raw in [
            include_str!("../../../../fixtures/fashion-catalog.json"),
            include_str!("../../../../fixtures/demo-catalog.json"),
        ] {
            let template = parse(serde_json::from_str(raw).unwrap()).unwrap();
            assert!(!template.products.is_empty());
        }
        assert!(parse(json!({"products":[{"id":"x"}],"translations":[]})).is_err());
        assert!(parse(json!({"products":"x","translations":[]})).is_err());
    }
}
