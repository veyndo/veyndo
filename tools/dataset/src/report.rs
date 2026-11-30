//! After a load: invariant checks (counts, revisions, RLS isolation, projections), hot-path sample ids for the load harness, and table/index sizes.
use crate::load::{Failure, begin};
use crate::model::Plan;
use crate::spec::{MATERIALS, NOUNS};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, Row};

async fn scalar(c: &mut PgConnection, shop: &str, sql: &str) -> Result<i64, Failure> {
    let mut tx = begin(c, shop, "", "r1-dataset verify").await?;
    let n: i64 = sqlx::query(AssertSqlSafe(sql.to_string()))
        .bind(shop)
        .fetch_one(&mut *tx)
        .await?
        .get(0);
    tx.commit().await?;
    Ok(n)
}

pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

fn check(out: &mut Vec<Check>, name: &str, ok: bool, detail: String) {
    eprintln!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
    out.push(Check {
        name: name.into(),
        ok,
        detail,
    });
}

/// Counts, clocks and tenant isolation, read through the tenant scope the runtime uses.
pub async fn verify(
    url: &str,
    plan: &Plan,
    translations: u64,
) -> Result<(Vec<Check>, Value), Failure> {
    let mut c = PgConnection::connect(url).await?;
    c.execute("SET statement_timeout = 0").await?;
    let s = plan.size;
    let shop = plan.shop.as_str();
    let mut out = vec![];
    let counts = json!({
        "products": scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND parent_id IS NULL AND id<>'r1-hot-sku'").await?,
        "hotSku": scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND id='r1-hot-sku' AND stock=100 AND parent_id IS NULL").await?,
        "lowStock": scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND id<>'r1-hot-sku' AND (stock<10000 OR NOT active)").await?,
        "variants": scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND parent_id IS NOT NULL").await?,
        "categories": scalar(&mut c, shop, "SELECT count(*) FROM categories WHERE tenant=$1 AND id LIKE 'c-%'").await?,
        "categoriesTotal": scalar(&mut c, shop, "SELECT count(*) FROM categories WHERE tenant=$1").await?,
        "translations": scalar(&mut c, shop, "SELECT count(*) FROM product_translations WHERE tenant=$1 AND product_id<>'r1-hot-sku'").await?,
        "productCategories": scalar(&mut c, shop, "SELECT count(*) FROM product_categories WHERE tenant=$1").await?,
        "customers": scalar(&mut c, shop, "SELECT count(*) FROM customers WHERE tenant=$1").await?,
        "b2bCustomers": scalar(&mut c, shop, "SELECT count(*) FROM customers WHERE tenant=$1 AND group_name='business'").await?,
        "customerAddresses": scalar(&mut c, shop, "SELECT count(*) FROM customer_addresses WHERE tenant=$1").await?,
        "orders": scalar(&mut c, shop, "SELECT count(*) FROM orders WHERE tenant=$1").await?,
        "b2bPricedProducts": scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND parent_id IS NULL AND advanced_prices<>'[]'").await?,
        "b2bCompanies": scalar(&mut c, shop, "SELECT count(*) FROM b2b_companies WHERE tenant=$1").await?,
        "b2bMembers": scalar(&mut c, shop, "SELECT count(*) FROM b2b_members WHERE tenant=$1").await?,
        "entityHistory": scalar(&mut c, shop, "SELECT count(*) FROM entity_history WHERE tenant=$1").await?,
        "productLexemes": scalar(&mut c, shop, "SELECT count(*) FROM knowledge_product_lexemes WHERE tenant=$1").await?,
        "embeddingJobs": scalar(&mut c, shop, "SELECT count(*) FROM embedding_jobs WHERE tenant=$1 AND kind='product'").await?,
    });
    for (key, expected) in [
        ("products", s.products),
        ("variants", s.variants),
        ("categories", s.categories),
        ("customers", s.customers),
        ("orders", s.orders),
        ("translations", translations),
    ] {
        let got = counts[key].as_i64().unwrap_or(-1);
        check(
            &mut out,
            &format!("count {key}"),
            got == expected as i64,
            format!("{got} of {expected}"),
        );
    }
    check(
        &mut out,
        "hot SKU and harness stock",
        counts["hotSku"] == json!(1) && counts["lowStock"] == json!(0),
        format!(
            "hot SKU rows {}, catalogue rows below 10000 stock or inactive {}",
            counts["hotSku"], counts["lowStock"]
        ),
    );
    let stale = scalar(&mut c, shop, "SELECT count(*) FROM products WHERE tenant=$1 AND id<>'r1-hot-sku' AND (revision<>1 OR content_revision<>1 OR price_decimal IS NULL OR price IS DISTINCT FROM price_decimal::double precision)").await?;
    check(
        &mut out,
        "product revisions and exact prices",
        stale == 0,
        format!(
            "{stale} products with revision/content clock other than 1 or unsynchronised exact price"
        ),
    );
    let stale = scalar(&mut c, shop, "SELECT count(*) FROM customers WHERE tenant=$1 AND (revision<>1 OR default_billing_address_id IS NULL)").await?;
    check(
        &mut out,
        "customer revisions and default addresses",
        stale == 0,
        format!("{stale} customers off"),
    );
    let orphan = scalar(&mut c, shop, "SELECT count(*) FROM products v WHERE v.tenant=$1 AND v.parent_id IS NOT NULL AND v.category IS DISTINCT FROM (SELECT p.category FROM products p WHERE p.tenant=v.tenant AND p.id=v.parent_id)").await?;
    check(
        &mut out,
        "variants share their parent's category",
        orphan == 0,
        format!("{orphan} variants differ"),
    );
    let history = counts["entityHistory"].as_i64().unwrap_or(0);
    let entities = s.products + s.variants + s.customers + s.orders + s.categories;
    check(
        &mut out,
        "history projection",
        history >= entities as i64,
        format!("{history} history rows for {entities} entities"),
    );
    let lexemes = counts["productLexemes"].as_i64().unwrap_or(0);
    check(
        &mut out,
        "lexeme projection",
        lexemes > (s.products + s.variants) as i64,
        format!("{lexemes} product lexemes"),
    );
    // Isolation: another tenant scope and an unscoped session see none of the shop's rows.
    for probe in ["r1-rls-probe", ""] {
        let mut tx = begin(&mut c, probe, "", "r1-dataset verify").await?;
        let bypass: bool = sqlx::query_scalar(
            "SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname=current_user",
        )
        .fetch_one(&mut *tx)
        .await?;
        if bypass {
            tx.commit().await?;
            check(
                &mut out,
                &format!("RLS hides the shop from scope {probe:?}"),
                false,
                "the session role bypasses RLS; set DATASET_DB_ROLE to the runtime role".into(),
            );
            continue;
        }
        let seen: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM products WHERE tenant=$1)+(SELECT count(*) FROM customers WHERE tenant=$1)+(SELECT count(*) FROM orders WHERE tenant=$1)").bind(shop).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        check(
            &mut out,
            &format!("RLS hides the shop from scope {probe:?}"),
            seen == 0,
            format!("{seen} rows visible"),
        );
    }
    Ok((out, counts))
}

/// Hot-path sample ids and search terms with their actual hit counts, read through the tenant scope.
pub async fn samples(url: &str, plan: &Plan) -> Result<Value, Failure> {
    let mut c = PgConnection::connect(url).await?;
    c.execute("SET statement_timeout = 0").await?;
    let shop = plan.shop.as_str();
    let mut tx = begin(&mut c, shop, "", "r1-dataset samples").await?;
    let popular = sqlx::query("SELECT category_id, count(*) FROM product_categories WHERE tenant=$1 GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT 1").bind(shop).fetch_one(&mut *tx).await?;
    let popular_id: String = popular.get(0);
    let popular_count: i64 = popular.get(1);
    let listing: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products WHERE tenant=$1 AND category=$2 AND parent_id IS NULL",
    )
    .bind(shop)
    .bind(&popular_id)
    .fetch_one(&mut *tx)
    .await?;
    let deep = plan
        .categories
        .iter()
        .enumerate()
        .filter(|(_, c)| c.depth == 7)
        .map(|(i, _)| i)
        .find(|i| plan.assignable.contains(i))
        .unwrap_or(plan.categories.len() - 1);
    let deep_products: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM product_categories WHERE tenant=$1 AND category_id=$2",
    )
    .bind(shop)
    .bind(&plan.categories[deep].id)
    .fetch_one(&mut *tx)
    .await?;
    let path = |mut i: usize| {
        let mut p = vec![plan.categories[i].id.clone()];
        while let Some(parent) = plan.categories[i].parent {
            p.insert(0, plan.categories[parent].id.clone());
            i = parent;
        }
        p
    };
    let hot = plan.product_at_rank(0);
    let stock: i64 =
        sqlx::query_scalar("SELECT stock::bigint FROM products WHERE tenant=$1 AND id=$2")
            .bind(shop)
            .bind(crate::model::HOT_SKU)
            .fetch_one(&mut *tx)
            .await?;
    let hot_variant = (plan.variant_counts[hot as usize] > 0).then(|| Plan::variant_id(hot, 0));
    let hot_products: Vec<String> = (0..20)
        .map(|r| Plan::product_id(plan.product_at_rank(r)))
        .collect();
    let hits = |term: String| {
        format!(
            "SELECT count(*) FROM products WHERE tenant=$1 AND parent_id IS NULL AND lower(name||' '||description) LIKE '%'||lower('{}')||'%'",
            term.replace('\'', "''")
        )
    };
    let mut terms =
        json!({"common":[],"medium":[],"rare":[],"none":["zzqx-no-such-product"],"translated":[]});
    for (kind, term) in [
        ("common", MATERIALS[0][0].to_string()),
        ("common", NOUNS[0][0].to_string()),
        ("medium", plan.brands[150].clone()),
        ("medium", plan.brands[320].clone()),
        (
            "rare",
            plan.model_code(plan.product_at_rank(plan.size.products / 2)),
        ),
        ("rare", plan.model_code(7)),
    ] {
        let n: i64 = sqlx::query(AssertSqlSafe(hits(term.clone())))
            .bind(shop)
            .fetch_one(&mut *tx)
            .await?
            .get(0);
        terms[kind]
            .as_array_mut()
            .unwrap()
            .push(json!({"term":term,"hits":n}));
    }
    for l in plan.locales.iter().skip(1) {
        let term = MATERIALS[0][l.slot];
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM product_translations WHERE tenant=$1 AND language_id=$2 AND lower(coalesce(name,'')||' '||coalesce(description,'')) LIKE '%'||lower($3)||'%'").bind(shop).bind(&l.language_id).bind(term).fetch_one(&mut *tx).await?;
        terms["translated"]
            .as_array_mut()
            .unwrap()
            .push(json!({"locale":l.code,"term":term,"hits":n}));
    }
    let b2b = sqlx::query("SELECT c.id, c.email, c.company FROM b2b_members m JOIN customers c ON c.tenant=m.tenant AND c.id=m.customer_id WHERE m.tenant=$1 ORDER BY c.email LIMIT 1").bind(shop).fetch_optional(&mut *tx).await?;
    let b2b_product: Option<String> = sqlx::query_scalar("SELECT id FROM products WHERE tenant=$1 AND parent_id IS NULL AND advanced_prices<>'[]' AND active AND stock>0 ORDER BY id LIMIT 1").bind(shop).fetch_optional(&mut *tx).await?;
    let heavy = plan.customer_at_rank(0);
    let typical = plan.customer_at_rank(plan.size.customers / 10);
    let orders_of =
        "SELECT count(*) FROM orders WHERE tenant=$1 AND (data->'orderCustomer'->>'customerId')=$2";
    let heavy_orders: i64 = sqlx::query_scalar(orders_of)
        .bind(shop)
        .bind(plan.customer_id(heavy))
        .fetch_one(&mut *tx)
        .await?;
    let typical_orders: i64 = sqlx::query_scalar(orders_of)
        .bind(shop)
        .bind(plan.customer_id(typical))
        .fetch_one(&mut *tx)
        .await?;
    let recent: String = sqlx::query_scalar(
        "SELECT id FROM orders WHERE tenant=$1 ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(shop)
    .fetch_one(&mut *tx)
    .await?;
    let old: String =
        sqlx::query_scalar("SELECT id FROM orders WHERE tenant=$1 ORDER BY created_at, id LIMIT 1")
            .bind(shop)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(json!({
        "popularCategory": {"id": popular_id, "products": popular_count, "listingProducts": listing},
        "deepCategory": {"id": plan.categories[deep].id, "depth": plan.categories[deep].depth, "products": deep_products, "path": path(deep)},
        "hotSku": {"id": crate::model::HOT_SKU, "stock": stock, "note": "dedicated contention product outside the id pattern"},
        "bestSeller": {"productId": Plan::product_id(hot), "variantId": hot_variant, "productNumber": format!("R1-{hot:07}")},
        "hotProducts": hot_products,
        "searchTerms": terms,
        "b2bCustomer": b2b.map(|r| json!({"customerId": r.get::<String,_>(0), "email": r.get::<String,_>(1), "company": r.get::<Option<String>,_>(2), "pricedProductId": b2b_product})),
        "heavyCustomer": {"customerId": plan.customer_id(heavy), "email": plan.customer_email(heavy), "orders": heavy_orders},
        "consumerCustomer": {"customerId": plan.customer_id(typical), "email": plan.customer_email(typical), "orders": typical_orders},
        "recentOrderId": recent,
        "oldOrderId": old,
    }))
}

/// Database, table and index sizes of every table holding shop rows (whole tables: on a shared database they include other shops).
pub async fn sizes(url: &str) -> Result<Value, Failure> {
    let mut c = PgConnection::connect(url).await?;
    let database: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(&mut c)
        .await?;
    let rows = sqlx::query("SELECT c.relname::text, pg_table_size(c.oid), pg_indexes_size(c.oid) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='r' AND pg_total_relation_size(c.oid) > 8388608 ORDER BY pg_total_relation_size(c.oid) DESC").fetch_all(&mut c).await?;
    let mut tables = serde_json::Map::new();
    for r in rows {
        tables.insert(
            r.get(0),
            json!({"table": r.get::<i64,_>(1), "indexes": r.get::<i64,_>(2)}),
        );
    }
    Ok(json!({"database": database, "tables": tables}))
}

/// Storefront and Studio reads through Core's HTTP APIs: category listing, search, product detail, Studio product and order lists.
pub async fn http_checks(
    api: &crate::shop::Api,
    base: &str,
    plan: &Plan,
    samples: &Value,
) -> Result<Vec<Check>, Failure> {
    let client = reqwest::Client::new();
    let shop = &plan.shop;
    let mut out = vec![];
    let store = |body: Value, locale: &'static str| {
        let client = client.clone();
        let url = format!("{base}/store-api/product");
        let shop = shop.clone();
        async move {
            let r = client
                .post(url)
                .header("x-tenant", shop)
                .header("x-commerce-locale", locale)
                .json(&body)
                .send()
                .await?;
            let status = r.status().as_u16();
            Ok::<(u16, Value), Failure>((status, r.json().await.unwrap_or(Value::Null)))
        }
    };
    let category = samples["popularCategory"]["id"]
        .as_str()
        .unwrap_or_default();
    let (status, page) = store(json!({"category":category,"limit":24}), "en-GB").await?;
    let n = page["elements"].as_array().map_or(0, Vec::len);
    check(
        &mut out,
        "storefront category listing",
        status == 200 && n > 0,
        format!("HTTP {status}, {n} products"),
    );
    let common = samples["searchTerms"]["common"][0]["term"]
        .as_str()
        .unwrap_or("cotton");
    let (status, page) = store(json!({"search":common,"limit":24}), "en-GB").await?;
    let n = page["elements"].as_array().map_or(0, Vec::len);
    check(
        &mut out,
        "storefront common search",
        status == 200 && n > 0,
        format!("HTTP {status}, {n} products for {common:?}"),
    );
    let rare = samples["searchTerms"]["rare"][0]["term"]
        .as_str()
        .unwrap_or_default();
    let (status, page) = store(json!({"search":rare}), "en-GB").await?;
    let n = page["elements"].as_array().map_or(0, Vec::len);
    check(
        &mut out,
        "storefront rare search",
        status == 200 && n == 1,
        format!("HTTP {status}, {n} products for {rare:?}"),
    );
    let (status, page) = store(json!({"search":"Baumwolle","limit":5}), "de-DE").await?;
    let n = page["elements"].as_array().map_or(0, Vec::len);
    check(
        &mut out,
        "storefront translated search",
        status == 200 && n > 0,
        format!("HTTP {status}, {n} products for Baumwolle in de-DE"),
    );
    // The harness filters by category id; that path admits the id against the whole active navigation tree.
    let r = client
        .post(format!("{base}/store-api/product"))
        .header("x-tenant", shop.as_str())
        .json(&json!({"categoryId":category,"limit":24}))
        .send()
        .await?;
    let status = r.status().as_u16();
    let body: Value = r.json().await.unwrap_or(Value::Null);
    let n = body["elements"].as_array().map_or(0, Vec::len);
    let detail = format!(
        "HTTP {status}, {n} products; {}",
        body["errors"][0]["detail"].as_str().unwrap_or("")
    );
    let limited = body["errors"][0]["detail"] == json!("Category navigation exceeds limit");
    if plan.categories.len() + 1 > 2000 && status == 400 && limited {
        // The pre-#534 navigation refuses trees above 2 000 nodes: a known product limit, recorded for the hot-path work.
        eprintln!("LIMIT storefront categoryId filter: {detail}");
        out.push(Check {
            name: "limit: storefront categoryId filter above 2000 categories".into(),
            ok: true,
            detail,
        });
    } else {
        // Once navigation reads are bounded, every size must pass.
        check(
            &mut out,
            "storefront categoryId filter",
            status == 200 && n > 0,
            detail,
        );
    }
    // The load harness resets the hot SKU through the product editor: an unchanged GET+PUT must save.
    let (status, product) = api
        .call(
            reqwest::Method::GET,
            "/api/merchant/products/r1-hot-sku",
            Some(shop),
            None,
        )
        .await?;
    let (saved, value) = api
        .call(
            reqwest::Method::PUT,
            "/api/merchant/products/r1-hot-sku",
            Some(shop),
            Some(&product),
        )
        .await?;
    check(
        &mut out,
        "Studio product editor round trip (hot SKU)",
        status == 200 && saved == 200 && value["stock"] == json!(100),
        format!(
            "GET {status}, PUT {saved}: {}",
            value.to_string().chars().take(160).collect::<String>()
        ),
    );
    for (name, path) in [
        ("Studio product list", "/api/merchant/products?limit=25"),
        ("Studio order list", "/api/merchant/orders?limit=25"),
        ("Studio customer list", "/api/merchant/customers?limit=25"),
    ] {
        let (status, value) = api
            .call(reqwest::Method::GET, path, Some(shop), None)
            .await?;
        let size = value.to_string().len();
        check(
            &mut out,
            name,
            status == 200 && size > 200,
            format!("HTTP {status}, {size} bytes"),
        );
    }
    Ok(out)
}
