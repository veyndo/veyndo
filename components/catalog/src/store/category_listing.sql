-- Static assignments and pre-resolved saved fact-query product IDs share category/channel pagination.
WITH RECURSIVE tree AS (
 SELECT id,data FROM categories WHERE tenant=$1 AND id=$2 AND data->>'active'='true'
 UNION ALL SELECT c.id,c.data FROM categories c JOIN tree p ON c.parent_id=p.id
 WHERE c.tenant=$1 AND c.data->>'active'='true' AND coalesce((SELECT data->>'displayNestedProducts' FROM categories WHERE tenant=$1 AND id=$2),'true')='true'
), membership AS (
 SELECT pc.product_id FROM product_categories pc JOIN tree t ON t.id=pc.category_id WHERE pc.tenant=$1
 UNION
 SELECT unnest($9::text[]) AS product_id
)
SELECT p.id,p.name,p.category,p.description,p.price_decimal AS "price!: Exact",p.tax_rate_decimal AS "tax_rate!: Exact",p.stock,p.revision,p.list_price_decimal AS "list_price: Exact",p.regulation_price_decimal AS "regulation_price: Exact",p.reference_price,p.advanced_prices,p.min_purchase,p.purchase_steps,p.max_purchase,p.parent_id,p.options,p.media,p.properties,p.delivery_days,p.extra,p.product_number FROM products p
WHERE p.tenant=$1 AND p.parent_id IS NULL AND p.active AND ($10::text[] IS NULL OR p.id=ANY($10) OR EXISTS(SELECT 1 FROM products child WHERE child.tenant=p.tenant AND child.parent_id=p.id AND child.id=ANY($10))) AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=p.tenant AND v.product_id=p.id AND v.channel_id=$8 AND NOT v.visible) AND p.id>$3
 AND ($4::text[] IS NULL OR p.id=ANY($4))
 AND p.id IN (SELECT product_id FROM membership)
 AND ($5::text IS NULL OR lower(
   coalesce((SELECT tr.name FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($6) AND tr.name IS NOT NULL ORDER BY array_position($6,tr.language_id) LIMIT 1),p.name)
   ||' '||coalesce((SELECT tr.description FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($6) AND tr.description IS NOT NULL ORDER BY array_position($6,tr.language_id) LIMIT 1),p.description)
 ) LIKE lower($5))
ORDER BY p.id LIMIT $7;
