//! The dataset plan: category tree, skewed catalogue, partial translations, customers and two years of order history, each row a pure function of (seed, index).
use crate::rng::{Rng, hex_id, scatter};
use crate::spec::*;
use serde_json::{Value, json};

// Stream kinds keep entity families independent: changing orders never shifts products.
const K_CATEGORY: u64 = 1;
const K_PRODUCT: u64 = 2;
const K_VARIANT: u64 = 3;
const K_COUNT: u64 = 4;
const K_CUSTOMER: u64 = 5;
const K_ORDER: u64 = 6;
const K_TRANSLATION: u64 = 7;
const K_SCATTER_PRODUCT: u64 = 8;
const K_SCATTER_CUSTOMER: u64 = 9;
const K_SCATTER_CATEGORY: u64 = 10;
const K_BRAND: u64 = 11;

/// Probability that a non-main locale has a translation row at all, and that a present row leaves a field to inherit.
pub const TRANSLATION_ROW: f64 = 0.88;
/// Bumped whenever generated content changes for the same seed.
pub const DATASET_VERSION: u32 = 1;
pub const TRANSLATION_NAME_GAP: f64 = 0.05;
pub const TRANSLATION_DESCRIPTION_GAP: f64 = 0.15;
pub const B2B_PRICED_SHARE: f64 = 0.12;
pub const BUSINESS_CUSTOMER_SHARE: f64 = 0.06;
pub const GUEST_ORDER_SHARE: f64 = 0.12;
/// Minimum stock of every catalogue row (load harness requirement); the dedicated hot SKU starts at `HOT_SKU_STOCK`.
pub const HARNESS_STOCK: i64 = 10_000;
pub const HOT_SKU: &str = "r1-hot-sku";
pub const HOT_SKU_STOCK: i64 = 100;
/// Order history spans two years before the anchor date.
pub const HISTORY_DAYS: i64 = 730;

/// One content locale of the shop with its database language id.
#[derive(Clone, Debug)]
pub struct Locale {
    pub code: &'static str,
    pub short: &'static str,
    pub slot: usize,
    pub language_id: String,
}

#[derive(Clone, Debug)]
pub struct Category {
    pub id: String,
    pub parent: Option<usize>,
    pub depth: u8,
    pub position: u32,
    pub department: usize,
    pub noun: usize,
    pub adjective: usize,
}

pub struct Plan {
    pub seed: u64,
    pub size: Size,
    pub shop: String,
    /// Existing root category the generated tree hangs under.
    pub root: String,
    pub locales: Vec<Locale>,
    pub categories: Vec<Category>,
    /// Categories products are assigned to (depth >= 3), in popularity order.
    pub assignable: Vec<usize>,
    pub variant_counts: Vec<u8>,
    /// First variant row index of each parent; the last entry is the total.
    pub variant_offsets: Vec<u64>,
    /// Unix seconds of the end of the order history (exclusive).
    pub anchor: i64,
    pub customer_password_hash: String,
    pub brands: Vec<String>,
}

pub fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
}

/// One COPY text row from optional fields; `None` is SQL NULL.
pub fn row(out: &mut String, fields: &[Option<&str>]) {
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push('\t');
        }
        match f {
            Some(v) => escape(v, out),
            None => out.push_str("\\N"),
        }
    }
    out.push('\n');
}

fn rfc3339(secs: i64) -> String {
    // Civil-from-days (Howard Hinnant), avoiding a date dependency.
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn month_of(secs: i64) -> u32 {
    rfc3339(secs)[5..7].parse().unwrap_or(1)
}

fn money(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// A retail price ending: .99, .90 or .00.
fn shelf_price(raw: f64) -> f64 {
    let base = raw.clamp(1.0, 4999.0).floor();
    match (raw * 7.0) as u64 % 3 {
        0 => base + 0.99,
        1 => base + 0.90,
        _ => base.max(1.0),
    }
}

impl Plan {
    pub fn new(
        seed: u64,
        size: Size,
        shop: &str,
        root: &str,
        languages: &[(String, String)],
        anchor: i64,
        customer_password_hash: String,
    ) -> Result<Self, String> {
        let mut locales = vec![];
        for (slot, (code, short)) in LOCALES.iter().take(size.languages).enumerate() {
            let language_id = languages
                .iter()
                .find(|(c, _)| c == code)
                .map(|(_, id)| id.clone())
                .ok_or(format!("Language {code} is not installed"))?;
            locales.push(Locale {
                code,
                short,
                slot,
                language_id,
            });
        }
        let categories = category_tree(seed, size.categories as usize);
        let mut assignable: Vec<usize> = (0..categories.len())
            .filter(|i| categories[*i].depth >= 3)
            .collect();
        // Popularity order is a seeded permutation, so the most popular category is not simply the first one.
        let n = assignable.len() as u64;
        let mut ordered = vec![0; assignable.len()];
        for (rank, slot) in ordered.iter_mut().enumerate() {
            *slot = assignable[scatter(rank as u64, n, seed ^ K_SCATTER_CATEGORY) as usize];
        }
        assignable = ordered;
        let (variant_counts, variant_offsets) = variant_layout(seed, size.products, size.variants);
        let brands = (0..400u64)
            .map(|b| {
                let mut r = Rng::of(seed, K_BRAND, b);
                capitalize(
                    &(0..2 + r.below(2))
                        .map(|_| *r.pick(&SYLLABLES))
                        .collect::<String>(),
                )
            })
            .collect();
        Ok(Plan {
            seed,
            size,
            shop: shop.into(),
            root: root.into(),
            locales,
            categories,
            assignable,
            variant_counts,
            variant_offsets,
            anchor,
            customer_password_hash,
            brands,
        })
    }

    pub fn main(&self) -> &Locale {
        &self.locales[0]
    }

    // ---- catalogue ----

    pub fn product_id(i: u64) -> String {
        format!("p{i:07}")
    }
    pub fn variant_id(i: u64, k: u64) -> String {
        format!("p{i:07}-{k:02}")
    }
    /// The unique model code in each product's description: the "rare" search term.
    pub fn model_code(&self, i: u64) -> String {
        let mut x = scatter(i, self.size.products, self.seed ^ 0x55) + 0x1_0000_0000;
        let alphabet = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut s = String::new();
        for _ in 0..7 {
            s.push(alphabet[(x % 32) as usize] as char);
            x /= 32;
        }
        format!("MX{s}")
    }
    /// Parent index of the product with popularity rank `rank` (0 = hottest).
    pub fn product_at_rank(&self, rank: u64) -> u64 {
        scatter(rank, self.size.products, self.seed ^ K_SCATTER_PRODUCT)
    }
    pub fn customer_at_rank(&self, rank: u64) -> u64 {
        scatter(rank, self.size.customers, self.seed ^ K_SCATTER_CUSTOMER)
    }

    pub fn product(&self, i: u64) -> Product {
        let mut r = Rng::of(self.seed, K_PRODUCT, i);
        let category = self.assignable[r.zipf(self.assignable.len() as u64, 0.85) as usize];
        let c = &self.categories[category];
        let secondary = r
            .chance(0.25)
            .then(|| self.assignable[r.below(self.assignable.len() as u64) as usize])
            .filter(|s| *s != category);
        let noun = if r.chance(0.7) {
            c.noun
        } else {
            r.below(NOUNS.len() as u64) as usize
        };
        let adjective = r.below(ADJECTIVES.len() as u64) as usize;
        let material = r.weighted(&MATERIAL_WEIGHTS);
        let brand = r.zipf(self.brands.len() as u64, 1.1) as usize;
        let price = shelf_price(r.lognormal(39.0, 1.0));
        let tax = if r.chance(0.85) { 19 } else { 7 };
        let list_price = r
            .chance(0.15)
            .then(|| shelf_price(price * (1.1 + r.unit() * 0.4)));
        // Load scenarios buy random catalogue products for hours: every sellable row keeps a deep, still skewed stock.
        let stock = HARNESS_STOCK + r.zipf(5_000, 0.8) as i64;
        let delivery_days = *r.pick(&[1, 2, 2, 2, 3, 3, 5, 7, 10]);
        let active = true;
        let media = 1 + r.below(4);
        let b2b = r.chance(B2B_PRICED_SHARE);
        let created_days = r.below(1_100) as i64;
        Product {
            index: i,
            category,
            secondary,
            noun,
            adjective,
            material,
            brand,
            price,
            tax,
            list_price,
            stock,
            delivery_days,
            active,
            media,
            b2b,
            created: self.anchor - created_days * 86_400 - r.below(86_400) as i64,
        }
    }

    pub fn product_name(&self, p: &Product, slot: usize) -> String {
        let adjective = ADJECTIVES[p.adjective][slot];
        let material = MATERIALS[p.material][slot];
        let noun = NOUNS[p.noun][slot];
        match slot {
            0 => format!("{} {adjective} {material} {noun}", self.brands[p.brand]),
            1 => format!("{} {noun} {adjective}, {material}", self.brands[p.brand]),
            _ => format!("{} {noun} {adjective} {material}", self.brands[p.brand]),
        }
    }

    pub fn product_description(&self, p: &Product, slot: usize) -> String {
        let code = self.model_code(p.index);
        let material = MATERIALS[p.material][slot];
        let noun = NOUNS[p.noun][slot];
        let department = DEPARTMENTS[self.categories[p.category].department][slot];
        match slot {
            0 => format!(
                "A {material} {noun} from the {department} range. Model {code}. Built for daily use; care instructions included. Ships in {} days.",
                p.delivery_days
            ),
            1 => format!(
                "{noun} aus {material}, Sortiment {department}. Modell {code}. Für den täglichen Gebrauch; Pflegehinweise liegen bei."
            ),
            2 => format!(
                "{noun} en {material}, gamme {department}. Modèle {code}. Conçu pour un usage quotidien."
            ),
            3 => format!(
                "{noun} de {material}, gama {department}. Modelo {code}. Pensado para el uso diario."
            ),
            _ => format!(
                "{noun} in {material}, linea {department}. Modello {code}. Pensato per l'uso quotidiano."
            ),
        }
    }

    fn media(&self, id: &str, n: u64) -> Value {
        let views = ["front", "detail", "space", "back"];
        json!((0..n as usize).map(|k| json!({"id":format!("{id}-{}",views[k]),"url":format!("/media/dataset/{}/{id}-{}.webp",self.size.name.to_lowercase(),views[k]),"view":views[k],"source":"synthetic-reference"})).collect::<Vec<_>>())
    }

    fn advanced_prices(p: &Product) -> Value {
        if !p.b2b {
            return json!([]);
        }
        json!([
            {"rule_id":"business","quantity_start":1,"quantity_end":9,"discount":0.05},
            {"rule_id":"business","quantity_start":10,"quantity_end":49,"discount":0.1},
            {"rule_id":"business","quantity_start":50,"quantity_end":null,"discount":0.15}
        ])
    }

    /// Provenance in the typed `extra.demo` slot, the one the product editor accepts for synthetic catalogues.
    fn dataset_marker(&self) -> Value {
        json!({"demo":{"synthetic":true,"source":"veyndo-dataset","catalogVersion":format!("r1-{}-seed{}",self.size.name,self.seed)}})
    }

    /// COPY rows for parents `range` into the products stage.
    pub fn render_parents(&self, range: std::ops::Range<u64>, out: &mut String) {
        for i in range {
            let p = self.product(i);
            let id = Self::product_id(i);
            let options = json!({}).to_string();
            let properties =
                json!({"brand":self.brands[p.brand],"material":MATERIALS[p.material][0]})
                    .to_string();
            self.product_row(
                out,
                &p,
                &id,
                None,
                &self.product_name(&p, 0),
                p.price,
                p.stock,
                &options,
                &properties,
                &format!("R1-{i:07}"),
            );
        }
    }

    /// The dedicated contention product: top level, no variants, outside the id pattern and never ordered by the history.
    pub fn render_hot_sku(&self, out: &mut String) {
        let mut p = self.product(0);
        p.price = 49.9;
        p.list_price = None;
        p.b2b = false;
        let properties =
            json!({"brand":self.brands[p.brand],"material":MATERIALS[p.material][0]}).to_string();
        self.product_row(
            out,
            &p,
            HOT_SKU,
            None,
            "R1 hot SKU (contention test)",
            p.price,
            HOT_SKU_STOCK,
            "{}",
            &properties,
            "R1-HOT-SKU",
        );
    }

    /// How many parents each assignable category holds as primary category (exact, from the plan).
    pub fn category_popularity(&self) -> Vec<(usize, u64)> {
        let mut counts = vec![0u64; self.categories.len()];
        for i in 0..self.size.products {
            counts[self.product(i).category] += 1;
        }
        let mut ranked: Vec<(usize, u64)> = counts
            .into_iter()
            .enumerate()
            .filter(|(_, n)| *n > 0)
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked
    }

    /// The load harness manifest (`veyndo-load-dataset/1`), computed from the plan alone so it is identical for every database seeded with the same size and seed.
    pub fn harness_manifest(&self) -> Value {
        let ranked = self.category_popularity();
        let deep = self
            .categories
            .iter()
            .enumerate()
            .filter(|(i, c)| c.depth == 7 && ranked.iter().any(|(r, _)| r == i))
            .map(|(i, _)| i)
            .next();
        let mut categories: Vec<String> = ranked
            .iter()
            .take(49)
            .map(|(i, _)| self.categories[*i].id.clone())
            .collect();
        if let Some(d) = deep {
            categories.push(self.categories[d].id.clone());
        }
        json!({
            "schema": "veyndo-load-dataset/1",
            "id": format!("{}-v{}-seed{}", self.size.name, DATASET_VERSION, self.seed),
            "size": self.size.name,
            "tenant": self.shop,
            "locale": self.main().code,
            "products": {"pattern": {"prefix": "p", "width": 7, "start": 0, "count": self.size.products}},
            "categories": categories,
            "searchTerms": [MATERIALS[0][0], NOUNS[0][0], MATERIALS[1][0], ADJECTIVES[0][0]],
            "hotSku": {"id": HOT_SKU, "stock": HOT_SKU_STOCK},
            "merchant": {"tokenEnv": "VEYNDO_LOAD_MERCHANT_TOKEN"}
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn product_row(
        &self,
        out: &mut String,
        p: &Product,
        id: &str,
        parent: Option<&str>,
        name: &str,
        price: f64,
        stock: i64,
        options: &str,
        properties: &str,
        number: &str,
    ) {
        let category = &self.categories[p.category].id;
        row(
            out,
            &[
                Some(&self.shop),
                Some(id),
                parent,
                Some(name),
                Some(category),
                Some(&self.product_description(p, 0)),
                Some(&format!("{price:.2}")),
                Some(&p.tax.to_string()),
                p.list_price
                    .map(|l| format!("{:.2}", l.max(price)))
                    .as_deref(),
                Some(&stock.to_string()),
                Some(&Self::advanced_prices(p).to_string()),
                Some(options),
                Some(&self.media(id, p.media).to_string()),
                Some(properties),
                Some(&p.delivery_days.to_string()),
                Some(&self.dataset_marker().to_string()),
                Some(if p.active { "t" } else { "f" }),
                Some(number),
                Some(&rfc3339(p.created)),
            ],
        );
    }

    pub fn variant(&self, i: u64, k: u64) -> (String, Value, f64, i64) {
        let p = self.product(i);
        let mut r = Rng::of(self.seed, K_VARIANT, self.variant_offsets[i as usize] + k);
        let count = self.variant_counts[i as usize] as u64;
        let sizes = SIZES_APPAREL.len() as u64;
        let (color, size) = if count <= sizes {
            (
                COLORS[(i % COLORS.len() as u64) as usize],
                Some(SIZES_APPAREL[k as usize]),
            )
        } else {
            (
                COLORS[(k / sizes) as usize % COLORS.len()],
                Some(SIZES_APPAREL[(k % sizes) as usize]),
            )
        };
        let options = match size {
            Some(s) => json!({"color":color,"size":s}),
            None => json!({"color":color}),
        };
        let label = format!(
            "{} · {color} / {}",
            self.product_name(&p, 0),
            size.unwrap_or("")
        );
        let delta = [0.0, 0.0, 0.0, 5.0, 10.0][r.below(5) as usize];
        let stock = HARNESS_STOCK + r.zipf(2_000, 0.9) as i64;
        (label, options, money(p.price + delta), stock)
    }

    pub fn render_variants(&self, parents: std::ops::Range<u64>, out: &mut String) {
        for i in parents {
            let count = self.variant_counts[i as usize] as u64;
            if count == 0 {
                continue;
            }
            let p = self.product(i);
            let parent = Self::product_id(i);
            for k in 0..count {
                let (label, options, price, stock) = self.variant(i, k);
                let properties = json!({"brand":self.brands[p.brand],"material":MATERIALS[p.material][0],"color":options["color"]}).to_string();
                self.product_row(
                    out,
                    &p,
                    &Self::variant_id(i, k),
                    Some(&parent),
                    &label,
                    price,
                    stock,
                    &options.to_string(),
                    &properties,
                    &format!("R1-{i:07}-{k:02}"),
                );
            }
        }
    }

    /// Non-main translation rows for parents; a missing row or NULL field inherits the main language.
    pub fn render_translations(&self, range: std::ops::Range<u64>, out: &mut String) -> u64 {
        let mut n = 0;
        for i in range {
            let p = self.product(i);
            let id = Self::product_id(i);
            for l in self.locales.iter().skip(1) {
                let mut r = Rng::of(self.seed, K_TRANSLATION, i * 8 + l.slot as u64);
                if !r.chance(TRANSLATION_ROW) {
                    continue;
                }
                let name = (!r.chance(TRANSLATION_NAME_GAP)).then(|| self.product_name(&p, l.slot));
                let description = (!r.chance(TRANSLATION_DESCRIPTION_GAP))
                    .then(|| self.product_description(&p, l.slot));
                if name.is_none() && description.is_none() {
                    continue;
                }
                row(
                    out,
                    &[
                        Some(&self.shop),
                        Some(&id),
                        Some(&l.language_id),
                        name.as_deref(),
                        description.as_deref(),
                    ],
                );
                n += 1;
            }
        }
        n
    }

    pub fn render_product_categories(&self, range: std::ops::Range<u64>, out: &mut String) {
        for i in range {
            let p = self.product(i);
            let id = Self::product_id(i);
            row(
                out,
                &[
                    Some(&self.shop),
                    Some(&id),
                    Some(&self.categories[p.category].id),
                ],
            );
            if let Some(s) = p.secondary {
                row(
                    out,
                    &[Some(&self.shop), Some(&id), Some(&self.categories[s].id)],
                );
            }
        }
    }

    pub fn category_names(&self, c: &Category) -> Value {
        let mut names = serde_json::Map::new();
        let mut r = Rng::of(
            self.seed,
            K_CATEGORY ^ 0xF00,
            c.position as u64 ^ (c.depth as u64) << 32 ^ hash_str(&c.id),
        );
        for l in &self.locales {
            // The main language always has a name; others have gaps that inherit it.
            if l.slot > 0 && r.chance(0.08) {
                continue;
            }
            let name = if c.depth == 1 {
                DEPARTMENTS[c.department][l.slot].to_string()
            } else {
                let noun = NOUNS[c.noun][l.slot];
                let adjective = ADJECTIVES[c.adjective][l.slot];
                let s = capitalize(&match l.slot {
                    0 => format!("{adjective} {noun}s"),
                    _ => format!("{noun} {adjective}"),
                });
                // Siblings stay distinguishable at every depth.
                format!("{s} {}", c.position + 1)
            };
            names.insert(l.short.into(), json!({ "name": name }));
        }
        json!({"type":"page","active":true,"visible":true,"translations":names})
    }

    pub fn render_categories(&self, out: &mut String) {
        for c in &self.categories {
            let parent = c
                .parent
                .map(|p| self.categories[p].id.clone())
                .unwrap_or_else(|| self.root.clone());
            row(
                out,
                &[
                    Some(&self.shop),
                    Some(&c.id),
                    Some(&parent),
                    Some(&c.position.to_string()),
                    Some(&self.category_names(c).to_string()),
                ],
            );
        }
    }

    // ---- customers ----

    pub fn customer_email(&self, j: u64) -> String {
        format!("c{j:08}@{}.dataset.test", self.shop)
    }
    pub fn customer_id(&self, j: u64) -> String {
        hex_id(self.seed, K_CUSTOMER, j)
    }
    pub fn customer(&self, j: u64) -> Customer {
        let mut r = Rng::of(self.seed, K_CUSTOMER, j);
        let first = *r.pick(&FIRST_NAMES);
        let last = *r.pick(&LAST_NAMES);
        let business = r.chance(BUSINESS_CUSTOMER_SHARE);
        let locale = self.locales[r.weighted(&[50, 25, 10, 10, 5][..self.locales.len()])].code;
        let city = r.below(CITIES.len() as u64) as usize;
        let street = r.below(STREETS.len() as u64) as usize;
        let house = 1 + r.below(180);
        let created = self.anchor
            - (r.below(HISTORY_DAYS as u64 + 365) as i64) * 86_400
            - r.below(86_400) as i64;
        let second_address = r.chance(0.25);
        Customer {
            index: j,
            first,
            last,
            business,
            locale,
            city,
            street,
            house,
            created,
            second_address,
        }
    }
    pub fn company_name(&self, j: u64) -> String {
        let mut r = Rng::of(self.seed, K_CUSTOMER ^ 0xC0, j);
        format!(
            "{} {} GmbH",
            self.brands[r.below(self.brands.len() as u64) as usize],
            *r.pick(&["Handel", "Studio", "Werk", "Bau", "Design", "Logistik"])
        )
    }
    pub fn address(&self, c: &Customer, n: u64) -> Value {
        let (city, zip, country) = CITIES[(c.city + n as usize) % CITIES.len()];
        let company = if c.business {
            self.company_name(c.index)
        } else {
            String::new()
        };
        json!({"city":city,"name":format!("{} {}",c.first,c.last),"title":"","vatId":"","street":format!("{} {}",STREETS[c.street],c.house + n),"company":company,"country":country,"lastName":c.last,"firstName":c.first,"department":"","postalCode":zip,"phoneNumber":"","salutationId":"","countryStateId":"","additionalAddressLine1":"","additionalAddressLine2":""})
    }
    pub fn address_id(&self, j: u64, n: u64) -> String {
        hex_id(self.seed, K_CUSTOMER ^ 0xADD, j * 4 + n)
    }

    pub fn render_customers(
        &self,
        range: std::ops::Range<u64>,
        customers: &mut String,
        addresses: &mut String,
    ) {
        for j in range {
            let c = self.customer(j);
            let email = self.customer_email(j);
            let company = c.business.then(|| self.company_name(j));
            let profile = json!({"name":format!("{} {}",c.first,c.last),"firstName":c.first,"lastName":c.last,"title":"","company":company.clone().unwrap_or_default(),"salutationId":"","phoneNumber":"","birthday":null,"vatIds":[],"defaultPaymentMethodId":null});
            let created = rfc3339(c.created);
            row(
                customers,
                &[
                    Some(&self.shop),
                    Some(&self.customer_id(j)),
                    Some(&email),
                    Some(&self.customer_password_hash),
                    company.as_deref(),
                    Some(if c.business { "business" } else { "consumer" }),
                    Some(&profile.to_string()),
                    Some(&format!("R1C-{j:08}")),
                    Some(c.locale),
                    Some(&created),
                    Some(&self.address_id(j, 0)),
                ],
            );
            for n in 0..(1 + c.second_address as u64) {
                row(
                    addresses,
                    &[
                        Some(&self.shop),
                        Some(&email),
                        Some(&self.address_id(j, n)),
                        Some(&self.address(&c, n).to_string()),
                        Some(&created),
                    ],
                );
            }
        }
    }

    // ---- orders ----

    pub fn order_id(&self, o: u64) -> String {
        hex_id(self.seed ^ hash_str(&self.shop), K_ORDER, o)
    }

    /// Order placement time: two years, growing volume, a November/December peak.
    fn order_time(&self, r: &mut Rng) -> i64 {
        loop {
            let t = r.unit().powf(0.75); // more orders later in the window
            let secs = self.anchor - ((1.0 - t) * HISTORY_DAYS as f64 * 86_400.0) as i64;
            let m = month_of(secs);
            let accept = if m == 11 || m == 12 { 1.0 } else { 0.7 };
            if r.chance(accept) {
                return secs;
            }
        }
    }

    pub fn order(&self, o: u64) -> (String, Value, i64) {
        let mut r = Rng::of(self.seed, K_ORDER, o);
        let created = self.order_time(&mut r);
        let id = self.order_id(o);
        let guest = r.chance(GUEST_ORDER_SHARE);
        let customer_index = self.customer_at_rank(r.zipf(self.size.customers, 0.75));
        let c = self.customer(customer_index);
        let (customer_id, email) = if guest {
            (
                Value::Null,
                format!("guest-{o:09}@{}.dataset.test", self.shop),
            )
        } else {
            (
                json!(self.customer_id(customer_index)),
                self.customer_email(customer_index),
            )
        };
        let lines = [1, 1, 1, 2, 2, 3, 3, 4, 5, 7][r.below(10) as usize];
        let mut items = vec![];
        let (mut gross, mut tax) = (0.0, 0.0);
        let mut positions = vec![];
        for _ in 0..lines {
            let parent = self.product_at_rank(r.zipf(self.size.products, 1.0));
            let p = self.product(parent);
            let count = self.variant_counts[parent as usize] as u64;
            let (sku, label, unit) = if count > 0 {
                let k = r.below(count);
                let (label, _, price, _) = self.variant(parent, k);
                (Self::variant_id(parent, k), label, price)
            } else {
                (Self::product_id(parent), self.product_name(&p, 0), p.price)
            };
            if items.iter().any(|i: &Value| i["id"] == json!(sku)) {
                continue;
            }
            let quantity = [1, 1, 1, 1, 2, 2, 3, 5][r.below(8) as usize];
            let total = money(unit * quantity as f64);
            let line_tax = money(total * p.tax as f64 / (100.0 + p.tax as f64));
            gross += total;
            tax += line_tax;
            positions.push(json!({"id":sku,"quantity":quantity}));
            items.push(json!({"id":sku,"label":label,"quantity":quantity,"referencedId":sku,"productNumber":sku.replacen('p',"R1-",1),"parentId":(count>0).then(||Self::product_id(parent)),"stock":null,"ruleId":null,"minPurchase":1,"maxPurchase":null,"purchaseSteps":1,"discountPercent":0.0,"price":{"unitPrice":unit,"totalPrice":total,"listPrice":null,"referencePrice":null,"regulationPrice":null,"calculatedTaxes":[{"tax":line_tax,"price":total,"taxRate":p.tax as f64}]}}));
        }
        let shipping = if gross >= 150.0 { 0.0 } else { 4.9 };
        let shipping_tax = money(shipping * 19.0 / 119.0);
        let total = money(gross + shipping);
        let tax = money(tax + shipping_tax);
        let net = money(total - tax);
        let minor = (total * 100.0).round() as i64;
        let age_days = (self.anchor - created) / 86_400;
        let roll = r.unit();
        let (state, payment, delivery) = if roll < 0.04 {
            ("cancelled", "cancelled", "open")
        } else if age_days > 14 {
            (
                "placed",
                "paid",
                if roll < 0.06 { "shipped" } else { "delivered" },
            )
        } else if age_days > 3 {
            ("placed", "paid", "shipped")
        } else {
            ("placed", "authorized", "open")
        };
        let address = self.address(&c, 0);
        let address_id = if guest {
            Value::Null
        } else {
            json!(self.address_id(customer_index, 0))
        };
        let method = *r.pick(&["demo-card", "demo-card", "bank-transfer", "invoice"]);
        let shipping_method = if shipping == 0.0 && r.chance(0.2) {
            "pickup"
        } else {
            "standard"
        };
        let price = json!({"tax":tax,"currency":"EUR","netPrice":net,"taxStatus":"gross","totalMinor":minor.to_string(),"totalPrice":total,"currencyScale":2,"positionPrice":money(gross)});
        let shipping_costs = json!({"tax":shipping_tax,"netPrice":money(shipping-shipping_tax),"unitPrice":shipping,"totalPrice":shipping,"calculatedTaxes":[{"tax":shipping_tax,"price":shipping,"tax_rate":19.0}]});
        let placed = rfc3339(created);
        let date = &placed[..10];
        let customer = json!({"name":format!("{} {}",c.first,c.last),"email":email,"guest":guest,"lastName":c.last,"firstName":c.first,"customerId":customer_id,"customerNumber":(!guest).then(||format!("R1C-{customer_index:08}"))});
        let delivery = json!({"state":delivery,"positions":positions,"deliveryDate":{"basis":"calendar-days","earliest":date,"latest":date},"deliveryTime":{"minDays":2,"maxDays":4},"shippingCosts":shipping_costs,"shippingMethod":{"id":shipping_method,"name":shipping_method},"shippingLocation":{"country":address["country"],"address":null}});
        let group = if c.business && !guest {
            "business"
        } else {
            "consumer"
        };
        let cart = json!({"id":format!("cart-{id}"),"status":"completed","locale":c.locale,"price":price,"lineItems":items,"shippingCosts":shipping_costs,"deliveries":[delivery],"customerId":customer_id,"customerEmail":email,"customerGroup":group,"discounts":[],"couponCodes":[],"discountTotal":0.0,"currencyContext":{"code":"EUR","scale":2,"factor":"1.00000000","strategy":"automatic","rateSource":"manual","baseCurrency":"EUR","pricingFactor":"1.00000000","pricingCurrency":"EUR"}});
        let transaction = json!({"id":format!("{id}-payment"),"state":payment,"amount":price,"provider":"simulated","paymentMethodId":method,"realMoneyCharged":false});
        let data = json!({
            "id":id,"orderNumber":format!("R1-{o:09}"),"revision":1,"state":state,"channel":"storefront","salesChannelId":"default",
            "cart":cart,"deliveries":[delivery],"lineItems":items,"price":price,"amountTotal":total,"amountNet":net,"shippingTotal":shipping,"shippingCosts":shipping_costs,
            "money":{"minor":minor,"currency":{"code":"EUR","scale":2}},"currency":"EUR","currencyId":"EUR","currencyScale":2,"currencyFactor":1.0,"totalMinor":minor,"taxStatus":"gross",
            "currencyContext":cart["currencyContext"],"payment":{"state":payment,"method":{"id":method,"name":method,"mode":"simulated"},"provider":"simulated","realMoneyCharged":false},
            "transactions":[transaction],"orderCustomer":customer,"customerGroup":group,"billingAddress":address,"billingAddressId":address_id,"shippingAddress":null,"shippingAddressId":null,
            "addresses":[address],"orderDateTime":placed,"campaignCode":null,"affiliateCode":null,"customerComment":null,"internalComment":null,
            "syntheticDataset":{"name":format!("r1-{}",self.size.name),"seed":self.seed}
        });
        (id, data, created)
    }

    /// The completed cart each order references, shaped like checkout's: buyer context plus the placed order.
    pub fn cart(&self, data: &Value) -> Value {
        let customer = &data["orderCustomer"];
        let items: Vec<Value> = data["lineItems"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|i| json!({"id":i["id"],"quantity":i["quantity"]}))
                    .collect()
            })
            .unwrap_or_default();
        json!({"buyer":null,"email":customer["email"],"group":data["customerGroup"],"items":items,"order":data,"locale":data["cart"]["locale"],"channel":"storefront","company":data["billingAddress"]["company"],"coupons":[],"session":"","checkout":{"country":data["billingAddress"]["country"],"customerEmail":customer["email"],"billingAddress":data["billingAddress"],"billingAddressId":data["billingAddressId"],"paymentMethodId":data["payment"]["method"]["id"],"shippingMethodId":data["deliveries"][0]["shippingMethod"]["id"],"shippingAddressId":null},"currency":"EUR","customer_id":customer["customerId"],"sales_channel":"default","app_configurations":{}})
    }

    pub fn render_orders(&self, range: std::ops::Range<u64>, carts: &mut String, out: &mut String) {
        for o in range {
            let (id, data, created) = self.order(o);
            let fingerprint = hex_id(self.seed ^ hash_str(&self.shop), K_ORDER ^ 0xF1, o);
            let cart_id = format!("cart-{id}");
            let created = rfc3339(created);
            row(
                carts,
                &[
                    Some(&cart_id),
                    Some(&self.shop),
                    Some(&format!("r1-token-{id}")),
                    Some(&self.cart(&data).to_string()),
                    Some("completed"),
                    Some(&created),
                ],
            );
            row(
                out,
                &[
                    Some(&id),
                    Some(&self.shop),
                    Some(&cart_id),
                    Some(&format!("r1-{}-{o}", self.size.name.to_lowercase())),
                    Some(&fingerprint),
                    Some(&data.to_string()),
                    Some(&created),
                ],
            );
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn hash_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

pub struct Product {
    pub index: u64,
    pub category: usize,
    pub secondary: Option<usize>,
    pub noun: usize,
    pub adjective: usize,
    pub material: usize,
    pub brand: usize,
    pub price: f64,
    pub tax: u32,
    pub list_price: Option<f64>,
    pub stock: i64,
    pub delivery_days: u32,
    pub active: bool,
    pub media: u64,
    pub b2b: bool,
    pub created: i64,
}

pub struct Customer {
    pub index: u64,
    pub first: &'static str,
    pub last: &'static str,
    pub business: bool,
    pub locale: &'static str,
    pub city: usize,
    pub street: usize,
    pub house: u64,
    pub created: i64,
    pub second_address: bool,
}

/// A tree of `n` categories, depth 1..=7, level sizes growing geometrically so most branches end at depth 5–7.
pub fn category_tree(seed: u64, n: usize) -> Vec<Category> {
    let top = (n / 200).clamp(6, DEPARTMENTS.len() * 3);
    // Level sizes top * b^(d-1) for d = 1..=7 summing to n.
    let (mut lo, mut hi) = (1.0f64, 10.0f64);
    for _ in 0..60 {
        let b = (lo + hi) / 2.0;
        let sum: f64 = (0..7).map(|d| top as f64 * b.powi(d)).sum();
        if sum > n as f64 { hi = b } else { lo = b }
    }
    let mut sizes: Vec<usize> = (0..7)
        .map(|d| ((top as f64) * lo.powi(d)).round().max(1.0) as usize)
        .collect();
    let total: usize = sizes.iter().sum();
    sizes[6] = (sizes[6] + n).saturating_sub(total).max(1);
    let mut out: Vec<Category> = vec![];
    let mut level_start = 0;
    let mut r = Rng::of(seed, K_CATEGORY, 0);
    let mut children = std::collections::HashMap::<Option<usize>, u32>::new();
    for (d, count) in sizes.iter().enumerate() {
        let prev = level_start..out.len();
        level_start = out.len();
        for k in 0..*count {
            if out.len() >= n {
                break;
            }
            let parent = if d == 0 {
                None
            } else if k == 0 {
                // One guaranteed chain to the deepest level.
                Some(prev.end - prev.len())
            } else {
                Some(prev.start + r.below(prev.len() as u64) as usize)
            };
            let position = {
                let e = children.entry(parent).or_default();
                *e += 1;
                *e - 1
            };
            let department = match parent {
                None => k % DEPARTMENTS.len(),
                Some(p) => out[p].department,
            };
            let index = out.len() as u64;
            out.push(Category {
                id: format!("c-{}", &hex_id(seed, K_CATEGORY, index)[..20]),
                parent,
                depth: d as u8 + 1,
                position,
                department,
                noun: r.below(NOUNS.len() as u64) as usize,
                adjective: r.below(ADJECTIVES.len() as u64) as usize,
            });
        }
    }
    out
}

/// Skewed variant counts per parent, adjusted deterministically to the exact target total.
pub fn variant_layout(seed: u64, products: u64, variants: u64) -> (Vec<u8>, Vec<u64>) {
    let weights: Vec<u32> = VARIANT_COUNTS.iter().map(|(_, w)| *w).collect();
    let mut counts: Vec<u8> = (0..products)
        .map(|i| VARIANT_COUNTS[Rng::of(seed, K_COUNT, i).weighted(&weights)].0 as u8)
        .collect();
    let mut sum: u64 = counts.iter().map(|c| *c as u64).sum();
    let mut i = 0u64;
    let mut guard = 0u64;
    while sum != variants && guard < products * 64 {
        let at = scatter(i % products, products, seed ^ 0x77) as usize;
        if sum < variants && counts[at] >= 2 && counts[at] < 48 {
            counts[at] += 1;
            sum += 1;
        } else if sum > variants && counts[at] > 2 {
            counts[at] -= 1;
            sum -= 1;
        }
        i += 1;
        guard += 1;
    }
    let mut offsets = Vec::with_capacity(products as usize + 1);
    let mut acc = 0;
    for c in &counts {
        offsets.push(acc);
        acc += *c as u64;
    }
    offsets.push(acc);
    (counts, offsets)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan(size: &str) -> Plan {
        let langs: Vec<(String, String)> = LOCALES
            .iter()
            .enumerate()
            .map(|(i, (c, _))| (c.to_string(), format!("{i:032}")))
            .collect();
        Plan::new(
            1,
            crate::spec::size(size).unwrap(),
            "r1-test",
            "catalog-root",
            &langs,
            1_795_996_800,
            "$argon2id$x".into(),
        )
        .unwrap()
    }
    #[test]
    fn exact_counts_and_depths() {
        let p = plan("M");
        assert_eq!(p.categories.len(), 1_999);
        assert_eq!(*p.variant_offsets.last().unwrap(), 200_000);
        let max = p.categories.iter().map(|c| c.depth).max().unwrap();
        assert_eq!(max, 7);
        let deep = p.categories.iter().filter(|c| c.depth >= 5).count();
        assert!(deep * 2 > p.categories.len(), "{deep}");
        assert!(p.variant_counts.contains(&0) && p.variant_counts.iter().any(|c| *c >= 24));
    }
    #[test]
    fn rows_are_deterministic() {
        let (a, b) = (plan("S"), plan("S"));
        let (mut x, mut y, mut cx, mut cy) =
            (String::new(), String::new(), String::new(), String::new());
        a.render_orders(0..50, &mut cx, &mut x);
        b.render_orders(0..50, &mut cy, &mut y);
        assert_eq!(cx, cy);
        assert_eq!(x, y);
        assert_eq!(a.model_code(3), b.model_code(3));
        assert_ne!(a.model_code(3), a.model_code(4));
    }
    #[test]
    fn copy_text_escapes_controls() {
        let mut s = String::new();
        row(&mut s, &[Some("a\tb\\c\n"), None]);
        assert_eq!(s, "a\\tb\\\\c\\n\t\\N\n");
    }
    #[test]
    fn dates_are_civil() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_795_996_800), "2026-11-30T00:00:00Z");
    }
}
