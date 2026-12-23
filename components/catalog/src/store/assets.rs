//! Reads of stored product assets.
use crate::types::asset::Upload;
use crate::types::asset::{Asset, Attachment, FileObject, StoredFile};
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_core::{Result, State};

/// The first bytes (header and metadata) of a published GLB that belongs to the product or its parent.
pub async fn published_model_prefix(
    tx: &mut PgConnection,
    tenant: &str,
    asset: &str,
    product: &str,
) -> Result<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar!(r#"SELECT substring(content for 1048596) AS "prefix!" FROM product_assets WHERE tenant=$1 AND id=$2 AND public AND kind='attachment' AND mime='model/gltf-binary' AND (product_id=$3 OR product_id=(SELECT parent_id FROM products WHERE tenant=$1 AND id=$3)) FOR SHARE"#, tenant, asset, product)
        .fetch_optional(tx)
        .await?)
}

/// The newest 50 files of a product, without their content.
pub async fn of_product(a: &State, tenant: &str, product: &str) -> Result<Vec<Asset>> {
    Ok(sqlx::query_as!(Asset, r#"SELECT id,title,filename,mime,kind,public,digest,octet_length(content) AS "bytes!" FROM product_assets WHERE tenant=$1 AND product_id=$2 ORDER BY created_at DESC LIMIT 50"#, tenant, product)
        .fetch_all(&a.db)
        .await?)
}

/// Locks the product so its file count cannot change concurrently; `false` when it does not exist.
pub async fn lock_product(tx: &mut PgConnection, tenant: &str, product: &str) -> Result<bool> {
    Ok(sqlx::query!(
        r#"SELECT id FROM products WHERE tenant=$1 AND id=$2 FOR UPDATE"#,
        tenant,
        product
    )
    .fetch_optional(tx)
    .await?
    .is_some())
}

pub async fn count(tx: &mut PgConnection, tenant: &str, product: &str) -> Result<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM product_assets WHERE tenant=$1 AND product_id=$2"#,
        tenant,
        product
    )
    .fetch_one(tx)
    .await?)
}

/// Stores the file unpublished.
pub async fn insert(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
    product: &str,
    upload: Upload,
    digest: &str,
) -> Result<()> {
    sqlx::query!(r#"INSERT INTO product_assets(tenant,id,product_id,title,filename,mime,kind,content,digest) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)"#, tenant, id, product, upload.title, upload.filename, upload.mime, upload.kind, upload.bytes, digest)
        .execute(tx)
        .await?;
    Ok(())
}

/// Publishes or withdraws exactly the content the caller saw; `false` when the digest no longer matches.
pub async fn set_public(
    a: &State,
    tenant: &str,
    id: &str,
    digest: &str,
    public: bool,
) -> Result<bool> {
    Ok(sqlx::query!(
        r#"UPDATE product_assets SET public=$1 WHERE tenant=$2 AND id=$3 AND digest=$4"#,
        public,
        tenant,
        id,
        digest
    )
    .execute(&a.db)
    .await?
    .rows_affected()
        == 1)
}

/// The published attachments of a product and of its parent, oldest first.
pub async fn public_attachments(a: &State, tenant: &str, product: &str) -> Result<Vec<Attachment>> {
    Ok(sqlx::query_as!(Attachment, r#"SELECT id,title,filename,mime,octet_length(content) AS "bytes!" FROM product_assets WHERE tenant=$1 AND public AND kind='attachment' AND (product_id=$2 OR product_id=(SELECT parent_id FROM products WHERE tenant=$1 AND id=$2)) ORDER BY created_at LIMIT 50"#, tenant, product)
        .fetch_all(&a.db)
        .await?)
}

pub async fn public_attachment(a: &State, tenant: &str, id: &str) -> Result<Option<StoredFile>> {
    Ok(sqlx::query_as!(StoredFile, r#"SELECT product_id,mime,filename,content FROM product_assets WHERE tenant=$1 AND id=$2 AND kind='attachment' AND public"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}

/// The published attachment without its bytes, for object delivery.
pub async fn public_attachment_object(
    a: &State,
    tenant: &str,
    id: &str,
) -> Result<Option<FileObject>> {
    Ok(sqlx::query_as!(FileObject, r#"SELECT product_id,mime,filename,digest,object_key FROM product_assets WHERE tenant=$1 AND id=$2 AND kind='attachment' AND public"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}

/// A 3D model for the merchant preview without its bytes, for object delivery.
pub async fn model_object(a: &State, tenant: &str, id: &str) -> Result<Option<FileObject>> {
    Ok(sqlx::query_as!(FileObject, r#"SELECT '' AS "product_id!",mime,filename,digest,object_key FROM product_assets WHERE tenant=$1 AND id=$2 AND kind='attachment' AND mime='model/gltf-binary'"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}

/// The bytes of a file whose content still has `digest`, to copy them to object storage.
pub async fn content(a: &State, tenant: &str, id: &str, digest: &str) -> Result<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar!(
        "SELECT content FROM product_assets WHERE tenant=$1 AND id=$2 AND digest=$3",
        tenant,
        id,
        digest
    )
    .fetch_optional(&a.db)
    .await?)
}

/// The object copies of a shop's files.
pub async fn object_keys(a: &State, tenant: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT object_key AS "key!" FROM product_assets WHERE tenant=$1 AND object_key IS NOT NULL ORDER BY 1"#,
        tenant
    )
    .fetch_all(&a.db)
    .await?)
}

/// Records the object copy of a file whose content still has `digest`.
pub async fn set_object_key(
    a: &State,
    tenant: &str,
    id: &str,
    digest: &str,
    key: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE product_assets SET object_key=$4 WHERE tenant=$1 AND id=$2 AND digest=$3",
        tenant,
        id,
        digest,
        key
    )
    .execute(&a.db)
    .await?;
    Ok(())
}

/// A 3D model for the merchant preview, published or not.
pub async fn model(a: &State, tenant: &str, id: &str) -> Result<Option<StoredFile>> {
    Ok(sqlx::query_as!(StoredFile, r#"SELECT '' AS "product_id!",mime,filename,content FROM product_assets WHERE tenant=$1 AND id=$2 AND kind='attachment' AND mime='model/gltf-binary'"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}

/// The stored identity of an imported image: its product, bytes digest, format, file name, title and publication.
pub struct ImportedIdentity {
    pub product_id: String,
    pub digest: String,
    pub mime: String,
    pub filename: String,
    pub title: Value,
    pub public: bool,
}

pub async fn imported_identity(
    tx: &mut PgConnection,
    tenant: &str,
    id: &str,
) -> Result<Option<ImportedIdentity>> {
    Ok(sqlx::query_as!(ImportedIdentity, r#"SELECT product_id,digest,mime,filename,title,public FROM product_assets WHERE tenant=$1 AND id=$2"#, tenant, id)
        .fetch_optional(tx)
        .await?)
}

/// An imported product image, stored published as an attachment.
pub struct NewImport<'a> {
    pub id: &'a str,
    pub product: &'a str,
    pub title: &'a Value,
    pub filename: &'a str,
    pub mime: &'a str,
    pub bytes: Vec<u8>,
    pub digest: String,
}

pub async fn insert_imported(
    tx: &mut PgConnection,
    tenant: &str,
    image: NewImport<'_>,
) -> Result<()> {
    sqlx::query!(r#"INSERT INTO product_assets(tenant,id,product_id,title,filename,mime,kind,public,content,digest) VALUES($1,$2,$3,$4,$5,$6,'attachment',true,$7,$8)"#, tenant, image.id, image.product, image.title, image.filename, image.mime, image.bytes, image.digest)
        .execute(tx)
        .await?;
    Ok(())
}

/// Up to 51 file descriptions after the ID cursor, optionally of one product, for apps.
pub async fn app_page(
    a: &State,
    tenant: &str,
    product: Option<&str>,
    after: &str,
) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar!(r#"SELECT jsonb_build_object('id',id,'productId',product_id,'title',title,'filename',filename,'mime',mime,'kind',kind,'public',public,'digest',digest,'bytes',octet_length(content)) AS "file!" FROM product_assets WHERE tenant=$1 AND ($2::text IS NULL OR product_id=$2) AND id>$3 ORDER BY id LIMIT 51"#, tenant, product, after)
        .fetch_all(&a.db)
        .await?)
}

/// One file with its content, for apps.
pub struct AppFile {
    pub content: Vec<u8>,
    pub mime: String,
    pub digest: String,
    pub filename: String,
    pub product_id: String,
}

pub async fn app_file(a: &State, tenant: &str, id: &str) -> Result<Option<AppFile>> {
    Ok(sqlx::query_as!(AppFile, r#"SELECT content,mime,digest,filename,product_id FROM product_assets WHERE tenant=$1 AND id=$2"#, tenant, id)
        .fetch_optional(&a.db)
        .await?)
}
