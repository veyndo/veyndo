//! Bulk load through the real tables: COPY into per-connection temporary stages, then INSERT…SELECT inside a tenant-scoped transaction so RLS, constraints, foreign keys and every trigger (history, lexemes, embedding queue, exact prices) apply.
use crate::model::Plan;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

pub type Failure = Box<dyn std::error::Error + Send + Sync>;
/// Stage table name and its COPY text.
pub type Staged = Vec<(&'static str, String)>;
/// Renders the rows of one chunk.
pub type Render = fn(&Plan, std::ops::Range<u64>) -> Staged;

/// Stage tables: unconstrained copies of the target columns, emptied at every commit.
const STAGES: &str = "
CREATE TEMP TABLE s_categories ON COMMIT DELETE ROWS AS SELECT tenant,id,parent_id,position,data FROM categories WITH NO DATA;
CREATE TEMP TABLE s_products ON COMMIT DELETE ROWS AS SELECT tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,list_price_decimal,stock,advanced_prices,options,media,properties,delivery_days,extra,active,product_number,created_at FROM products WITH NO DATA;
CREATE TEMP TABLE s_translations ON COMMIT DELETE ROWS AS SELECT tenant,product_id,language_id,name,description FROM product_translations WITH NO DATA;
CREATE TEMP TABLE s_product_categories ON COMMIT DELETE ROWS AS SELECT tenant,product_id,category_id FROM product_categories WITH NO DATA;
CREATE TEMP TABLE s_customers ON COMMIT DELETE ROWS AS SELECT tenant,id,email,password_hash,company,group_name,profile,customer_number,language_id,created_at,default_billing_address_id FROM customers WITH NO DATA;
CREATE TEMP TABLE s_addresses ON COMMIT DELETE ROWS AS SELECT tenant,email,id,data,created_at FROM customer_addresses WITH NO DATA;
CREATE TEMP TABLE s_carts ON COMMIT DELETE ROWS AS SELECT id,tenant,token,data,status,created_at FROM carts WITH NO DATA;
CREATE TEMP TABLE s_orders ON COMMIT DELETE ROWS AS SELECT id,tenant,cart_id,idempotency_key,fingerprint,data,created_at FROM orders WITH NO DATA;
";

/// The role writes run as (`DATASET_DB_ROLE`), if configured.
fn runtime_role() -> Result<Option<String>, Failure> {
    match std::env::var("DATASET_DB_ROLE") {
        Ok(role) if !role.is_empty() => {
            if !role
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                return Err("DATASET_DB_ROLE must be a plain role name".into());
            }
            Ok(Some(role))
        }
        _ => Ok(None),
    }
}

/// Opens a connection with the stage tables. Statement timeouts stay off: one batch may hold many triggers.
pub async fn connect(url: &str) -> Result<PgConnection, Failure> {
    let mut c = PgConnection::connect(url).await?;
    c.execute("SET statement_timeout = 0; SET synchronous_commit = off")
        .await?;
    c.execute(STAGES).await?;
    if let Some(role) = runtime_role()? {
        c.execute(AssertSqlSafe(format!("GRANT SELECT, INSERT, DELETE, TRUNCATE ON s_categories, s_products, s_translations, s_product_categories, s_customers, s_addresses, s_carts, s_orders TO {role}"))).await?;
    }
    Ok(c)
}

/// Starts a tenant-scoped transaction exactly as the runtime does (`rac.tenant`, system off) and records history provenance.
pub async fn begin<'c>(
    c: &'c mut PgConnection,
    shop: &str,
    actor: &str,
    reason: &str,
) -> Result<sqlx::Transaction<'c, sqlx::Postgres>, Failure> {
    scoped(c, shop, actor, reason, true).await
}

/// The same tenant scope on the login role itself: maintenance (purge) also reaches service-owned tables the runtime role cannot write.
pub async fn begin_owner<'c>(
    c: &'c mut PgConnection,
    shop: &str,
    reason: &str,
) -> Result<sqlx::Transaction<'c, sqlx::Postgres>, Failure> {
    scoped(c, shop, "", reason, false).await
}

async fn scoped<'c>(
    c: &'c mut PgConnection,
    shop: &str,
    actor: &str,
    reason: &str,
    runtime: bool,
) -> Result<sqlx::Transaction<'c, sqlx::Postgres>, Failure> {
    let mut tx = c.begin().await?;
    // Optionally act as the runtime role, so RLS and grants apply even when the login is a superuser (local databases).
    if let (true, Some(role)) = (runtime, runtime_role()?) {
        tx.execute(AssertSqlSafe(format!("SET LOCAL ROLE {role}")))
            .await?;
    }
    sqlx::query("SELECT set_config('rac.tenant',$1,true), set_config('rac.system','off',true), set_config('rac.actor','',true), set_config('veyndo.source','import',true), set_config('veyndo.reason',$2,true), set_config('veyndo.actor',$3,true)")
        .bind(shop)
        .bind(reason)
        .bind(actor)
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

pub async fn copy(tx: &mut PgConnection, stage: &str, data: &str) -> Result<u64, Failure> {
    if data.is_empty() {
        return Ok(0);
    }
    let mut copy = tx.copy_in_raw(&format!("COPY {stage} FROM STDIN")).await?;
    copy.send(data.as_bytes()).await?;
    Ok(copy.finish().await?)
}

/// One phase's work: render a chunk into stage texts, then move it into the real tables.
pub struct Phase {
    pub name: &'static str,
    pub items: u64,
    pub chunk: u64,
    pub render: Render,
    pub moves: &'static [&'static str],
    /// Phases that must run on one connection. Catalogue phases no longer need it: the index
    /// status counts statements in an append-only delta table instead of one per-shop row.
    pub serial: bool,
}

pub struct Context {
    pub url: String,
    pub plan: Arc<Plan>,
    pub actor: String,
    pub reason: String,
    pub workers: usize,
}

/// Runs a phase over `workers` connections; chunks are claimed from a shared counter so order of completion does not matter.
pub async fn run(ctx: &Arc<Context>, phase: &'static Phase) -> Result<(f64, u64), Failure> {
    let started = Instant::now();
    let next = Arc::new(AtomicU64::new(0));
    let rows = Arc::new(AtomicU64::new(0));
    let chunks = phase.items.div_ceil(phase.chunk.max(1));
    let workers = if phase.serial {
        1
    } else {
        (ctx.workers as u64).min(chunks.max(1)) as usize
    };
    let mut handles = vec![];
    for _ in 0..workers {
        let (ctx, next, rows) = (ctx.clone(), next.clone(), rows.clone());
        handles.push(tokio::spawn(async move {
            let mut c = connect(&ctx.url).await?;
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= chunks {
                    break;
                }
                let range = k * phase.chunk..((k + 1) * phase.chunk).min(phase.items);
                let parts = (phase.render)(&ctx.plan, range);
                let mut tx = begin(&mut c, &ctx.plan.shop, &ctx.actor, &ctx.reason).await?;
                let mut n = 0;
                for (stage, data) in &parts {
                    n += copy(&mut tx, stage, data).await?;
                }
                for m in phase.moves {
                    tx.execute(AssertSqlSafe(*m)).await?;
                }
                tx.commit().await?;
                let total = rows.fetch_add(n, Ordering::SeqCst) + n;
                if k % (chunks / 20).max(1) == 0 {
                    eprintln!(
                        "  {} {}/{} chunks, {} staged rows, {:.0} rows/s",
                        phase.name,
                        k + 1,
                        chunks,
                        total,
                        total as f64 / started.elapsed().as_secs_f64()
                    );
                }
            }
            Ok::<(), Failure>(())
        }));
    }
    for h in handles {
        h.await??;
    }
    let seconds = started.elapsed().as_secs_f64();
    let n = rows.load(Ordering::SeqCst);
    eprintln!(
        "{}: {} rows in {:.1} s ({:.0} rows/s)",
        phase.name,
        n,
        seconds,
        n as f64 / seconds.max(0.001)
    );
    Ok((seconds, n))
}

fn parents(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let mut s = String::with_capacity(1 << 20);
    p.render_parents(r, &mut s);
    vec![("s_products", s)]
}
fn variants(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let mut s = String::with_capacity(1 << 21);
    p.render_variants(r, &mut s);
    vec![("s_products", s)]
}
fn translations(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let mut s = String::with_capacity(1 << 21);
    p.render_translations(r, &mut s);
    vec![("s_translations", s)]
}
fn product_categories(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let mut s = String::with_capacity(1 << 19);
    p.render_product_categories(r, &mut s);
    vec![("s_product_categories", s)]
}
fn customers(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let (mut c, mut a) = (
        String::with_capacity(1 << 20),
        String::with_capacity(1 << 20),
    );
    p.render_customers(r, &mut c, &mut a);
    vec![("s_customers", c), ("s_addresses", a)]
}
fn orders(p: &Plan, r: std::ops::Range<u64>) -> Staged {
    let (mut c, mut s) = (
        String::with_capacity(1 << 23),
        String::with_capacity(1 << 23),
    );
    p.render_orders(r, &mut c, &mut s);
    vec![("s_carts", c), ("s_orders", s)]
}

const PRODUCT_MOVE: &str = "INSERT INTO products(tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,list_price_decimal,stock,advanced_prices,options,media,properties,delivery_days,extra,active,product_number,created_at) SELECT tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,list_price_decimal,stock,advanced_prices,options,media,properties,delivery_days,extra,active,product_number,created_at FROM s_products";

pub fn phases(plan: &Plan) -> Vec<&'static Phase> {
    let s = plan.size;
    // Phases are 'static so worker tasks can share them; the counts are leaked once per run.
    let leak = |p: Phase| -> &'static Phase { Box::leak(Box::new(p)) };
    vec![
        leak(Phase {
            name: "products",
            items: s.products,
            chunk: 2_000,
            render: parents,
            moves: &[PRODUCT_MOVE],
            serial: false,
        }),
        // Variant chunks are counted in parents so a family never splits across transactions.
        leak(Phase {
            name: "variants",
            items: s.products,
            chunk: 500,
            render: variants,
            moves: &[PRODUCT_MOVE],
            serial: false,
        }),
        leak(Phase {
            name: "translations",
            items: s.products,
            chunk: 1_000,
            render: translations,
            moves: &[
                "INSERT INTO product_translations(tenant,product_id,language_id,name,description) SELECT tenant,product_id,language_id,name,description FROM s_translations",
            ],
            serial: false,
        }),
        leak(Phase {
            name: "product categories",
            items: s.products,
            chunk: 2_000,
            render: product_categories,
            moves: &[
                "INSERT INTO product_categories(tenant,product_id,category_id) SELECT tenant,product_id,category_id FROM s_product_categories",
            ],
            serial: false,
        }),
        leak(Phase {
            name: "customers",
            items: s.customers,
            chunk: 2_000,
            render: customers,
            moves: &[
                "INSERT INTO customers(tenant,id,email,password_hash,company,group_name,profile,customer_number,language_id,created_at) SELECT tenant,id,email,password_hash,company,group_name,profile,customer_number,language_id,created_at FROM s_customers",
                "INSERT INTO customer_addresses(tenant,email,id,data,created_at,updated_at) SELECT tenant,email,id,data,created_at,created_at FROM s_addresses",
                // The first address becomes both defaults, as when a customer registers with an address.
                "UPDATE customers c SET default_billing_address_id=s.default_billing_address_id, default_shipping_address_id=s.default_billing_address_id FROM s_customers s WHERE c.tenant=s.tenant AND c.email=s.email",
            ],
            serial: false,
        }),
        leak(Phase {
            name: "orders",
            items: s.orders,
            chunk: 1_000,
            render: orders,
            moves: &[
                "INSERT INTO carts(id,tenant,token,data,status,created_at) SELECT id,tenant,token,data,status,created_at FROM s_carts",
                "INSERT INTO orders(id,tenant,cart_id,idempotency_key,fingerprint,data,created_at) SELECT id,tenant,cart_id,idempotency_key,fingerprint,data,created_at FROM s_orders",
            ],
            serial: false,
        }),
    ]
}

/// The dedicated hot SKU, through the same stage and insert as every product.
pub async fn hot_sku(ctx: &Context) -> Result<(), Failure> {
    let mut c = connect(&ctx.url).await?;
    let mut data = String::new();
    ctx.plan.render_hot_sku(&mut data);
    let mut tx = begin(&mut c, &ctx.plan.shop, &ctx.actor, &ctx.reason).await?;
    copy(&mut tx, "s_products", &data).await?;
    tx.execute(AssertSqlSafe(PRODUCT_MOVE)).await?;
    tx.commit().await?;
    Ok(())
}

/// Categories go in one statement so parents and children satisfy the self-reference at statement end.
pub async fn categories(ctx: &Context) -> Result<(f64, u64), Failure> {
    let started = Instant::now();
    let mut c = connect(&ctx.url).await?;
    let mut data = String::new();
    ctx.plan.render_categories(&mut data);
    let mut tx = begin(&mut c, &ctx.plan.shop, &ctx.actor, &ctx.reason).await?;
    let n = copy(&mut tx, "s_categories", &data).await?;
    tx.execute("INSERT INTO categories(tenant,id,parent_id,position,data) SELECT tenant,id,parent_id,position,data FROM s_categories").await?;
    tx.commit().await?;
    let seconds = started.elapsed().as_secs_f64();
    eprintln!("categories: {n} rows in {seconds:.1} s");
    Ok((seconds, n))
}
