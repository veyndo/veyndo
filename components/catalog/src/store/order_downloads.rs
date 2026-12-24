//! Order downloads: a purchased digital product (or its parent) grants its published download assets to the order.
use serde_json::{Value, json};
use sqlx::PgConnection;
use veyndo_core::{Result, State, bad};

/// Grants each digital line's published downloads; a digital product without one refuses the order.
pub async fn grant(
    tx: &mut PgConnection,
    tenant: &str,
    products: &[String],
    order: &str,
) -> Result<()> {
    for product in products {
        let r = sqlx::query!(
            r#"SELECT id,parent_id,extra FROM products WHERE tenant=$1 AND id=$2"#,
            tenant,
            product
        )
        .fetch_one(&mut *tx)
        .await?;
        let extra = r.extra;
        let parent = r.parent_id;
        let parent_extra: Value = if let Some(parent) = &parent {
            sqlx::query_scalar!(
                r#"SELECT extra FROM products WHERE tenant=$1 AND id=$2"#,
                tenant,
                parent
            )
            .fetch_one(&mut *tx)
            .await?
        } else {
            json!({})
        };
        // The product's own flag decides when present, even when it is not a boolean; otherwise its parent's.
        let digital = extra
            .get("digital")
            .or_else(|| parent_extra.get("digital"))
            .is_some_and(|flag| *flag == true);
        if digital {
            let n=sqlx::query!(r#"INSERT INTO order_downloads(tenant,order_id,asset_id) SELECT tenant,$1,id FROM product_assets WHERE tenant=$2 AND product_id=ANY($3) AND kind='download' AND public ON CONFLICT DO NOTHING"#, order, tenant, &[product.clone(), parent.unwrap_or_default()] as &[String]).execute(&mut *tx).await?.rows_affected();
            if n == 0 {
                return Err(bad("Digital product has no published download"));
            }
        }
    }
    Ok(())
}

/// An article that is sold and the product it is a variant of.
pub struct Article {
    pub id: String,
    pub parent_id: Option<String>,
}

impl Article {
    /// Whether the files of `product` come with this article.
    pub fn gets_files_of(&self, product: &str) -> bool {
        self.id == product || self.parent_id.as_deref() == Some(product)
    }
}

/// The articles the files of these products come with: each product itself and its variants.
pub async fn articles(a: &State, tenant: &str, products: &[String]) -> Result<Vec<Article>> {
    Ok(sqlx::query_as!(
        Article,
        "SELECT id,parent_id FROM products WHERE tenant=$1 AND (id=ANY($2) OR parent_id=ANY($2))",
        tenant,
        products
    )
    .fetch_all(&a.db)
    .await?)
}
