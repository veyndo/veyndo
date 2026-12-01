//! `veyndo-dataset`: development/operator tool that creates one disposable R1 benchmark shop (M, L, XL) through Core's operator API and loads a deterministic dataset through the real schema; never part of a production image.
mod load;
mod model;
mod purge;
mod report;
mod rng;
mod shop;
mod spec;

use load::{Context, Failure};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Instant;

/// End of the generated order history (2026-11-30T00:00:00Z) unless `--anchor` names another Unix time.
const DEFAULT_ANCHOR: i64 = 1_795_996_800;
const DEFAULT_SEED: u64 = 20_261_130;

const USAGE: &str = "veyndo-dataset generate --size M|L|XL [--seed N] [--shop r1-…] [--out DIR] [--workers N] [--recreate] [--merchant-key-file PATH] [--anchor UNIX]
veyndo-dataset verify --size M|L|XL [--seed N] [--shop r1-…]   (checks, samples and sizes of an existing dataset shop)
veyndo-dataset purge --shop r1-…
veyndo-dataset plan --size M|L|XL [--seed N]
veyndo-dataset manifest --size M|L|XL [--seed N] [--shop r1-…]   (load-harness manifest, no database)

Environment: DATASET_ENVIRONMENT=local|staging (required), DATABASE_URL (migration owner of the commerce database),
CORE_URL (Core base URL), DATASET_OPERATOR_EMAIL / DATASET_OPERATOR_PASSWORD (personal platform operator; owns the shop),
DATASET_CUSTOMER_PASSWORD (login password of every generated customer).";

struct Args {
    command: String,
    size: Option<String>,
    seed: u64,
    shop: Option<String>,
    out: String,
    workers: usize,
    recreate: bool,
    anchor: i64,
    merchant_key_file: Option<String>,
}

fn args() -> Result<Args, Failure> {
    let mut it = std::env::args().skip(1);
    let command = it.next().ok_or(USAGE)?;
    let mut a = Args {
        command,
        size: None,
        seed: DEFAULT_SEED,
        shop: None,
        out: "target/datasets".into(),
        workers: 8,
        recreate: false,
        anchor: DEFAULT_ANCHOR,
        merchant_key_file: None,
    };
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--size" => a.size = Some(value()?),
            "--seed" => a.seed = value()?.parse()?,
            "--shop" => a.shop = Some(value()?),
            "--out" => a.out = value()?,
            "--workers" => a.workers = value()?.parse::<usize>()?.clamp(1, 64),
            "--anchor" => a.anchor = value()?.parse()?,
            "--recreate" => a.recreate = true,
            "--merchant-key-file" => a.merchant_key_file = Some(value()?),
            _ => return Err(format!("Unknown argument {flag}\n{USAGE}").into()),
        }
    }
    Ok(a)
}

fn env(key: &str) -> Result<String, Failure> {
    std::env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("{key} is required\n{USAGE}").into())
}

/// The tool runs only where an operator explicitly declared a disposable environment.
fn environment() -> Result<String, Failure> {
    let e = env("DATASET_ENVIRONMENT")?;
    if !["local", "staging"].contains(&e.as_str()) {
        return Err(format!("DATASET_ENVIRONMENT must be local or staging, not {e:?}; datasets never go into production").into());
    }
    Ok(e)
}

fn shop_id(a: &Args, size: &spec::Size) -> Result<String, Failure> {
    let shop = a
        .shop
        .clone()
        .unwrap_or_else(|| format!("r1-{}", size.name.to_lowercase()));
    if !shop.starts_with("r1-")
        || shop.len() > 48
        || !shop
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(
            "Dataset shop ids start with r1- and use lowercase letters, digits and hyphens".into(),
        );
    }
    Ok(shop)
}

/// One salted Argon2id hash shared by all generated customers, in the format Core verifies.
fn customer_hash(password: &str, seed: u64) -> Result<String, Failure> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let salt = SaltString::encode_b64(&seed.to_le_bytes().repeat(2)).map_err(|e| e.to_string())?;
    Ok(argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string())
}

/// Files holding credentials are readable by their owner only.
trait Private {
    fn mode_private(&mut self) -> &mut Self;
}
impl Private for std::fs::OpenOptions {
    fn mode_private(&mut self) -> &mut Self {
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(self, 0o600);
        self
    }
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Failure> {
    let a = args()?;
    match a.command.as_str() {
        "plan" => {
            let size =
                spec::size(a.size.as_deref().ok_or("--size required")?).ok_or("Unknown size")?;
            let langs: Vec<(String, String)> = spec::LOCALES
                .iter()
                .map(|(c, _)| (c.to_string(), String::new()))
                .collect();
            let plan = model::Plan::new(
                a.seed,
                size,
                &shop_id(&a, &size)?,
                "catalog-root",
                &langs,
                a.anchor,
                String::new(),
            )?;
            let depths: Vec<usize> = (1..=7)
                .map(|d| plan.categories.iter().filter(|c| c.depth == d).count())
                .collect();
            println!(
                "{}",
                json!({"size":size.name,"products":size.products,"variants":plan.variant_offsets.last(),"categoriesByDepth":depths,"customers":size.customers,"orders":size.orders,"languages":size.languages})
            );
            Ok(())
        }
        "manifest" => {
            let size =
                spec::size(a.size.as_deref().ok_or("--size required")?).ok_or("Unknown size")?;
            let langs: Vec<(String, String)> = spec::LOCALES
                .iter()
                .map(|(c, _)| (c.to_string(), String::new()))
                .collect();
            let plan = model::Plan::new(
                a.seed,
                size,
                &shop_id(&a, &size)?,
                "catalog-root",
                &langs,
                a.anchor,
                String::new(),
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&plan.harness_manifest())?
            );
            Ok(())
        }
        "purge" => {
            environment()?;
            let shop = a.shop.clone().ok_or("--shop required")?;
            let url = env("DATABASE_URL")?;
            let started = Instant::now();
            let report = purge::purge(&url, &shop).await?;
            let left = purge::remaining(&url, &shop).await?;
            eprintln!(
                "purged {shop} in {:.0} s; {left} rows left",
                started.elapsed().as_secs_f64()
            );
            println!(
                "{}",
                json!({"shop":shop,"deleted":report.iter().map(|(t,n)|json!({"table":t,"rows":n})).collect::<Vec<_>>(),"remaining":left})
            );
            if left > 0 {
                return Err("Rows remained after the purge".into());
            }
            Ok(())
        }
        "generate" | "verify" => generate(a).await,
        _ => Err(USAGE.into()),
    }
}

/// Creates the native B2B organisations: business customers in index order, one to five members each.
async fn b2b_companies(
    api: &Arc<shop::Api>,
    plan: &model::Plan,
    shop: &str,
    size: &spec::Size,
    seed: u64,
) -> Result<(), Failure> {
    let mut business = vec![];
    let mut j = 0;
    while business.len() < (size.b2b_companies * 3) as usize && j < size.customers {
        if plan.customer(j).business {
            business.push(plan.customer_id(j));
        }
        j += 1;
    }
    let mut companies = 0;
    let mut at = 0;
    let mut set = tokio::task::JoinSet::new();
    while companies < size.b2b_companies && at < business.len() {
        let members = 1 + (rng::Rng::of(seed, 99, companies).below(5) as usize);
        let group: Vec<String> = business[at..(at + members).min(business.len())].to_vec();
        at += members;
        let (api, shop, id) = (api.clone(), shop.to_string(), format!("r1co{companies:05}"));
        let name = plan.company_name(companies);
        set.spawn(async move { api.b2b_company(&shop, &id, &name, &group).await });
        companies += 1;
        if set.len() >= 8 {
            set.join_next().await.ok_or("join")???;
        }
    }
    while let Some(r) = set.join_next().await {
        r??;
    }
    Ok(())
}

/// Writes a short-lived, scoped integration key for the load harness, created through the shop's own key API.
async fn write_merchant_key(api: &shop::Api, shop: &str, path: &str) -> Result<(), Failure> {
    // A short-lived, scoped integration key for the load harness, created through the shop's own key API.
    let key = api.ok(reqwest::Method::POST, "/api/workspace/integrations", Some(shop), Some(&json!({"name":"R1 load harness","permissions":["catalog.read","catalog.write","orders.read","customers.pii","apps.manage"],"expiresInDays":7}))).await?;
    let secret = key["key"]
        .as_str()
        .ok_or("Integration key response without key")?;
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode_private()
        .open(path)?;
    f.write_all(secret.as_bytes())?;
    eprintln!("integration key for the load harness written to {path} (7 days)");
    Ok(())
}

/// Checks that the shop is a dataset shop and drops it for a rebuild; the purge seconds when it ran.
async fn reset_shop(
    url: &str,
    shop: &str,
    verify_only: bool,
    recreate: bool,
) -> Result<Option<f64>, Failure> {
    let mut c = <sqlx::PgConnection as sqlx::Connection>::connect(url).await?;
    let exists = purge::guard(&mut c, shop).await?;
    if verify_only && !exists {
        return Err(format!("{shop} is not a dataset shop; nothing to verify").into());
    }
    if exists && !verify_only {
        if !recreate {
            return Err(
                format!("{shop} already exists; pass --recreate to drop and rebuild it").into(),
            );
        }
        let t = Instant::now();
        purge::purge(url, shop).await?;
        return Ok(Some(t.elapsed().as_secs_f64()));
    }
    Ok(None)
}

async fn generate(a: Args) -> Result<(), Failure> {
    let environment = environment()?;
    let size = spec::size(a.size.as_deref().ok_or("--size required")?)
        .ok_or("Unknown size; use M, L or XL")?;
    let shop = shop_id(&a, &size)?;
    let url = env("DATABASE_URL")?;
    let base = env("CORE_URL")?;
    let operator = env("DATASET_OPERATOR_EMAIL")?;
    let customer_password = env("DATASET_CUSTOMER_PASSWORD")?;
    let started = Instant::now();
    let mut timing = serde_json::Map::new();
    // `verify` repeats the checks, samples and sizes of a shop this tool already loaded.
    let verify_only = a.command == "verify";

    // Repeatable: only this marked dataset shop is ever dropped.
    if let Some(seconds) = reset_shop(&url, &shop, verify_only, a.recreate).await? {
        timing.insert("purge".into(), json!(seconds));
    }
    let api = shop::Api::login(&base, &operator, &env("DATASET_OPERATOR_PASSWORD")?).await?;
    let t = Instant::now();
    if !verify_only {
        api.create_shop(
            &shop,
            &format!("R1 dataset {} (seed {})", size.name, a.seed),
        )
        .await?;
    }
    let wanted: Vec<&str> = spec::LOCALES
        .iter()
        .take(size.languages)
        .map(|(c, _)| *c)
        .collect();
    let enabled = api.enable_locales(&shop, &wanted).await?;
    timing.insert("shop".into(), json!(t.elapsed().as_secs_f64()));

    let mut c = <sqlx::PgConnection as sqlx::Connection>::connect(&url).await?;
    let languages: Vec<(String, String)> = sqlx::query_as("SELECT locale, id FROM languages")
        .fetch_all(&mut c)
        .await?;
    let root: String = {
        let mut tx = load::begin(&mut c, &shop, "", "r1-dataset").await?;
        let root = sqlx::query_scalar("SELECT id FROM categories WHERE tenant=$1 AND parent_id IS NULL ORDER BY (id='catalog-root') DESC, position, id LIMIT 1").bind(&shop).fetch_optional(&mut *tx).await?.ok_or("The new shop has no root category")?;
        tx.commit().await?;
        root
    };
    let plan = Arc::new(model::Plan::new(
        a.seed,
        size,
        &shop,
        &root,
        &languages,
        a.anchor,
        customer_hash(&customer_password, a.seed)?,
    )?);
    let ctx = Arc::new(Context {
        url: url.clone(),
        plan: plan.clone(),
        actor: api.user.clone(),
        reason: format!("r1-dataset {} seed {}", size.name, a.seed),
        workers: a.workers,
    });

    let mut translations = 0;
    let api = Arc::new(api);
    if verify_only {
        // The expected translation count is a pure function of the plan.
        let mut sink = String::new();
        translations = plan.render_translations(0..size.products, &mut sink);
    } else {
        let (seconds, _) = load::categories(&ctx).await?;
        timing.insert("categories".into(), json!(seconds));
        for phase in load::phases(&plan) {
            let (seconds, rows) = load::run(&ctx, phase).await?;
            if phase.name == "translations" {
                translations = rows;
            }
            if phase.name == "products" {
                load::hot_sku(&ctx).await?;
            }
            timing.insert(phase.name.into(), json!(seconds));
        }

        // Native B2B organisations through the validated onboarding API.
        let t = Instant::now();
        b2b_companies(&api, &plan, &shop, &size, a.seed).await?;
        timing.insert("b2b".into(), json!(t.elapsed().as_secs_f64()));
    }

    let t = Instant::now();
    sqlx::Executor::execute(&mut c, "SET statement_timeout = 0; ANALYZE products; ANALYZE product_translations; ANALYZE product_categories; ANALYZE categories; ANALYZE customers; ANALYZE customer_addresses; ANALYZE orders; ANALYZE carts; ANALYZE entity_history; ANALYZE knowledge_product_lexemes").await?;
    timing.insert("analyze".into(), json!(t.elapsed().as_secs_f64()));
    let load_seconds = started.elapsed().as_secs_f64();

    let (mut checks, counts) = report::verify(&url, &plan, translations).await?;
    let samples = report::samples(&url, &plan).await?;
    checks.extend(report::http_checks(&api, &base, &plan, &samples).await?);
    let sizes = report::sizes(&url).await?;
    let failed: Vec<&str> = checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| c.name.as_str())
        .collect();

    let dir = std::path::Path::new(&a.out).join(size.name);
    // A verify run keeps the load timings of the run that loaded the shop.
    let loaded = std::fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|m| m["seed"] == json!(a.seed) && m["shop"] == json!(shop));
    let timing = match (&loaded, verify_only) {
        (Some(m), true) => {
            json!({"loadSeconds": m["timing"]["loadSeconds"], "workers": m["timing"]["workers"], "phases": m["timing"]["phases"], "verifySeconds": load_seconds})
        }
        (None, true) => {
            json!({"verifySeconds": load_seconds, "note": "verify run without the load manifest"})
        }
        _ => {
            json!({"loadSeconds": load_seconds, "workers": a.workers, "phases": Value::Object(timing)})
        }
    };
    let manifest = json!({
        "dataset": size.name, "seed": a.seed, "shop": shop, "version": 1, "environment": environment,
        "anchor": a.anchor, "historyDays": model::HISTORY_DAYS,
        "locales": {"main": plan.main().code, "content": enabled, "dataset": plan.locales.iter().map(|l| l.code).collect::<Vec<_>>()},
        "owner": {"email": operator, "passwordEnv": "DATASET_OPERATOR_PASSWORD", "note": "the shop is owned by the operator account that created it"},
        "customerPasswordEnv": "DATASET_CUSTOMER_PASSWORD",
        "counts": counts,
        "semanticIndex": "product embeddings queued by the catalogue trigger; the worker builds them with the platform's embedding provider",
        "distributions": {"translationRow": model::TRANSLATION_ROW, "translationNameGap": model::TRANSLATION_NAME_GAP, "translationDescriptionGap": model::TRANSLATION_DESCRIPTION_GAP, "b2bPricedShare": model::B2B_PRICED_SHARE, "businessCustomerShare": model::BUSINESS_CUSTOMER_SHARE, "guestOrderShare": model::GUEST_ORDER_SHARE, "variantCounts": spec::VARIANT_COUNTS.iter().map(|(n, w)| json!({"variants": n, "weight": w})).collect::<Vec<_>>(), "variantTranslations": "variants have no translation rows and inherit the main-language row"},
        "samples": samples,
        "mode": if verify_only { "verify" } else { "generate" },
        "timing": timing,
        "sizes": sizes,
        "checks": checks.iter().map(|c| json!({"name": c.name, "ok": c.ok, "detail": c.detail})).collect::<Vec<_>>(),
    });
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    std::fs::write(
        dir.join("load-dataset.json"),
        serde_json::to_string_pretty(&plan.harness_manifest())? + "\n",
    )?;
    if let Some(path) = &a.merchant_key_file {
        write_merchant_key(&api, &shop, path).await?;
    }
    println!("{}", serde_json::to_string(&manifest)?);
    eprintln!(
        "{} {} in {load_seconds:.0} s; manifest {}",
        shop,
        if verify_only { "verified" } else { "loaded" },
        dir.join("manifest.json").display()
    );
    if !failed.is_empty() {
        return Err(format!("Checks failed: {}", failed.join(", ")).into());
    }
    Ok(())
}
