-- Takes the marks of up to $2 root products of a shop from the queue of the storefront listing. The first mark of a product decides
-- which worker takes it, so two workers never share a product; `ORDER BY ... LIMIT 1` finds it in the primary key.
WITH next AS MATERIALIZED (
  SELECT d.tenant, d.product_id FROM storefront_listing_dirty d
  WHERE d.tenant=$1 AND d.writer=(SELECT e.writer FROM storefront_listing_dirty e
    WHERE e.tenant=d.tenant AND e.product_id=d.product_id ORDER BY e.writer LIMIT 1)
  LIMIT $2 FOR UPDATE OF d SKIP LOCKED
), taken AS (
  DELETE FROM storefront_listing_dirty d USING next n WHERE d.tenant=n.tenant AND d.product_id=n.product_id RETURNING d.product_id
)
SELECT DISTINCT product_id AS "product_id!" FROM taken
