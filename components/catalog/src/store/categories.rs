//! Category rows, product assignments and bounded tree reads (one level, a path, a search page) over the `category_tree` projection.
use crate::types::category::{Category, Edit, TreeNode};
use serde_json::json;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

pub async fn exists(tx: &mut PgConnection, tenant: &str, category: &str) -> Result<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM categories WHERE tenant=$1 AND id=$2) AS "exists!""#,
        tenant,
        category
    )
    .fetch_one(tx)
    .await?)
}

/// Replaces the assignments of one product.
pub async fn replace(
    tx: &mut PgConnection,
    tenant: &str,
    product: &str,
    categories: &[String],
) -> Result<()> {
    sqlx::query!(
        r#"DELETE FROM product_categories WHERE tenant=$1 AND product_id=$2"#,
        tenant,
        product
    )
    .execute(&mut *tx)
    .await?;
    for category in categories {
        sqlx::query!(
            r#"INSERT INTO product_categories VALUES($1,$2,$3) ON CONFLICT DO NOTHING"#,
            tenant,
            product,
            category
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

pub async fn of_product(a: &State, tenant: &str, product: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(r#"SELECT category_id FROM product_categories WHERE tenant=$1 AND product_id=$2 ORDER BY category_id"#, tenant, product)
        .fetch_all(&a.db)
        .await?)
}

/// The whole tree of a shop in display order; at most 2001 rows so the caller can refuse larger trees.
/// Unordered in SQL so a large tree stops after 2001 index entries instead of sorting every row.
pub async fn tree(a: &State, tenant: &str) -> Result<Vec<Category>> {
    let mut tree = sqlx::query_as!(
        Category,
        r#"SELECT id,parent_id,position,revision,data FROM categories WHERE tenant=$1 LIMIT 2001"#,
        tenant
    )
    .fetch_all(&a.db)
    .await?;
    tree.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id)));
    Ok(tree)
}

/// Up to `limit` direct children of `parent` (top categories for `None`) in display order, after
/// the category `after`; each with its projected path and child counts.
pub async fn children(
    a: &State,
    tenant: &str,
    parent: Option<&str>,
    after: Option<&str>,
    limit: i64,
) -> Result<Vec<TreeNode>> {
    Ok(match parent {
        Some(parent) => sqlx::query_as!(TreeNode, r#"SELECT c.id AS "id!",c.parent_id,c.position AS "position!",c.revision AS "revision!",c.data AS "data!",coalesce(t.path,ARRAY[c.id]) AS "path!",coalesce(t.child_count,0) AS "child_count!",coalesce(t.active_child_count,0) AS "active_child_count!" FROM categories c LEFT JOIN category_tree t ON t.tenant=c.tenant AND t.id=c.id WHERE c.tenant=$1 AND c.parent_id=$2 AND ($3::text IS NULL OR (c.position,c.id)>(SELECT position,id FROM categories WHERE tenant=$1 AND id=$3)) ORDER BY c.position,c.id LIMIT $4"#, tenant, parent, after, limit)
            .fetch_all(&a.db)
            .await?,
        None => sqlx::query_as!(TreeNode, r#"SELECT c.id AS "id!",c.parent_id,c.position AS "position!",c.revision AS "revision!",c.data AS "data!",coalesce(t.path,ARRAY[c.id]) AS "path!",coalesce(t.child_count,0) AS "child_count!",coalesce(t.active_child_count,0) AS "active_child_count!" FROM categories c LEFT JOIN category_tree t ON t.tenant=c.tenant AND t.id=c.id WHERE c.tenant=$1 AND c.parent_id IS NULL AND ($2::text IS NULL OR (c.position,c.id)>(SELECT position,id FROM categories WHERE tenant=$1 AND id=$2)) ORDER BY c.position,c.id LIMIT $3"#, tenant, after, limit)
            .fetch_all(&a.db)
            .await?,
    })
}

/// The chosen categories (at most the caller's bound), each with its path and child counts.
pub async fn by_ids(a: &State, tenant: &str, ids: &[String]) -> Result<Vec<TreeNode>> {
    Ok(sqlx::query_as!(TreeNode, r#"SELECT c.id AS "id!",c.parent_id,c.position AS "position!",c.revision AS "revision!",c.data AS "data!",coalesce(t.path,ARRAY[c.id]) AS "path!",coalesce(t.child_count,0) AS "child_count!",coalesce(t.active_child_count,0) AS "active_child_count!" FROM categories c LEFT JOIN category_tree t ON t.tenant=c.tenant AND t.id=c.id WHERE c.tenant=$1 AND c.id=ANY($2) ORDER BY c.position,c.id"#, tenant, ids)
        .fetch_all(&a.db)
        .await?)
}

/// Up to `limit` categories whose name in any content language contains `pattern` (a `LIKE`
/// pattern of lower-case text), shallowest first; served by the `category_name_search` index. The
/// projection is looked up per match (`OFFSET 0` keeps the lateral), never scanned for the shop.
pub async fn search(a: &State, tenant: &str, pattern: &str, limit: i64) -> Result<Vec<TreeNode>> {
    Ok(sqlx::query_as!(TreeNode, r#"SELECT c.id AS "id!",c.parent_id,c.position AS "position!",c.revision AS "revision!",c.data AS "data!",coalesce(t.path,ARRAY[c.id]) AS "path!",coalesce(t.child_count,0) AS "child_count!",coalesce(t.active_child_count,0) AS "active_child_count!" FROM categories c LEFT JOIN LATERAL (SELECT t.path,t.depth,t.child_count,t.active_child_count FROM category_tree t WHERE t.tenant=c.tenant AND t.id=c.id OFFSET 0) t ON true WHERE c.tenant=$1 AND lower((jsonb_path_query_array(c.data,'$."translations".*."name"'))::text) LIKE $2 ORDER BY coalesce(t.depth,0),c.position,c.id LIMIT $3"#, tenant, pattern, limit)
        .fetch_all(&a.db)
        .await?)
}

/// The categories on the projected path from the top down to `id` (inclusive), in path order;
/// empty when `id` does not exist. An ancestor that no longer exists is missing from the result.
pub async fn chain(a: &State, tenant: &str, id: &str) -> Result<Vec<Category>> {
    Ok(sqlx::query_as!(Category, r#"SELECT c.id AS "id!",c.parent_id,c.position AS "position!",c.revision AS "revision!",c.data AS "data!" FROM category_tree t CROSS JOIN LATERAL unnest(t.path) WITH ORDINALITY AS a(id,n) JOIN categories c ON c.tenant=t.tenant AND c.id=a.id WHERE t.tenant=$1 AND t.id=$2 ORDER BY a.n"#, tenant, id)
        .fetch_all(&a.db)
        .await?)
}

/// Serializes tree changes of one shop, so two moves cannot build a cycle together.
pub async fn lock_tree(tx: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        r#"SELECT pg_advisory_xact_lock(hashtextextended($1,726))"#,
        tenant
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Whether `parent` exists and is neither the category itself nor one of its descendants.
pub async fn parent_admissible(
    tx: &mut PgConnection,
    tenant: &str,
    parent: &str,
    id: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar!(r#"WITH RECURSIVE ancestors AS (SELECT id,parent_id FROM categories WHERE tenant=$1 AND id=$2 UNION ALL SELECT c.id,c.parent_id FROM categories c JOIN ancestors x ON c.id=x.parent_id WHERE c.tenant=$1) SELECT EXISTS(SELECT 1 FROM ancestors) AND NOT EXISTS(SELECT 1 FROM ancestors WHERE id=$3) AS "admissible!""#, tenant, parent, id)
        .fetch_one(tx)
        .await?)
}

pub async fn insert(tx: &mut PgConnection, tenant: &str, id: &str, edit: &Edit) -> Result<()> {
    sqlx::query!(
        r#"INSERT INTO categories(tenant,id,parent_id,position,data) VALUES($1,$2,$3,$4,$5)"#,
        tenant,
        id,
        edit.parent_id.as_deref(),
        edit.position,
        &edit.data
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Stores the edit at `revision`; `false` when the category changed or does not exist.
pub async fn update(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    edit: &Edit,
    revision: i64,
) -> Result<bool> {
    Ok(sqlx::query!(r#"UPDATE categories SET parent_id=$1,position=$2,data=$3,revision=revision+1 WHERE tenant=$4 AND id=$5 AND revision=$6"#, edit.parent_id.as_deref(), edit.position, &edit.data, tenant, id, revision)
        .execute(tx)
        .await?
        .rows_affected()
        == 1)
}

/// Gives a new shop its own root category and one category per legacy product group, with the products assigned.
pub async fn seed(tx: &mut PgConnection, tenant: &str) -> Result<()> {
    sqlx::query!(
        r#"UPDATE products SET product_number=id WHERE tenant=$1 AND product_number IS NULL"#,
        tenant
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(r#"INSERT INTO categories(tenant,id,data) VALUES($1,'catalog-root',$2) ON CONFLICT DO NOTHING"#, tenant, json!({"active":true,"visible":true,"type":"page","translations":{"en":{"name":"Catalog"},"de":{"name":"Katalog"},"fr":{"name":"Catalogue"},"es":{"name":"Catálogo"}}}))
        .execute(&mut *tx)
        .await?;
    sqlx::query!(r#"INSERT INTO categories(tenant,id,parent_id,data) SELECT DISTINCT tenant,'legacy-'||md5(category),'catalog-root',jsonb_build_object('active',true,'visible',true,'type','page','translations',jsonb_build_object('en',jsonb_build_object('name',initcap(category)),'de',jsonb_build_object('name',CASE category WHEN 'furniture' THEN 'Möbel' WHEN 'lighting' THEN 'Leuchten' WHEN 'objects' THEN 'Accessoires' ELSE initcap(category) END),'fr',jsonb_build_object('name',CASE category WHEN 'furniture' THEN 'Meubles' WHEN 'lighting' THEN 'Éclairage' WHEN 'objects' THEN 'Accessoires' ELSE initcap(category) END),'es',jsonb_build_object('name',CASE category WHEN 'furniture' THEN 'Muebles' WHEN 'lighting' THEN 'Iluminación' WHEN 'objects' THEN 'Accesorios' ELSE initcap(category) END))) FROM products WHERE tenant=$1 ON CONFLICT DO NOTHING"#, tenant)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(r#"INSERT INTO product_categories SELECT tenant,id,'legacy-'||md5(category) FROM products WHERE tenant=$1 ON CONFLICT DO NOTHING"#, tenant)
        .execute(tx)
        .await?;
    Ok(())
}

/// The active categories below and including `root`, level by level, at most `depth` levels
/// below it and at most 2001 rows, each with its level. The recursion is breadth first and
/// unordered in SQL, so it stops after 2001 rows: every level above the last returned one is
/// complete. The caller sorts.
pub async fn active_levels(
    a: &State,
    tenant: &str,
    root: &str,
    depth: i32,
) -> Result<Vec<(Category, i32)>> {
    Ok(sqlx::query!(r#"WITH RECURSIVE tree AS (SELECT c.*,0 AS level FROM categories c WHERE c.tenant=$1 AND c.id=$2 AND c.data->>'active'='true' UNION ALL SELECT c.*,p.level+1 FROM categories c JOIN tree p ON c.parent_id=p.id WHERE c.tenant=$1 AND c.data->>'active'='true' AND p.level<$3) SELECT id AS "id!",parent_id,position AS "position!",revision AS "revision!",data AS "data!",level AS "level!" FROM tree LIMIT 2001"#, tenant, root, depth)
        .fetch_all(&a.db)
        .await?
        .into_iter()
        .map(|r| (Category { id: r.id, parent_id: r.parent_id, position: r.position, revision: r.revision, data: r.data }, r.level))
        .collect())
}

/// The distinct categories of a set of products, inside the caller's transaction (checkout's blocked-category policy).
pub async fn of_products(
    tx: &mut sqlx::PgConnection,
    tenant: &str,
    products: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(r#"SELECT DISTINCT category_id AS "category_id!" FROM product_categories WHERE tenant=$1 AND product_id=ANY($2) ORDER BY 1"#, tenant, products)
        .fetch_all(tx)
        .await?)
}
