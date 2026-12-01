-- One language chain of the storefront listing for the given active root products: the same
-- effective-language texts (each field along the chain, then the product's own) and option value
-- names as the live search reads, plus the rows the worker computed ($6).
INSERT INTO storefront_listing AS s(tenant,chain_key,product_id,hidden_channels,category,category_ids,name_sort,search_text,option_text,document,prices,price_min,price_max,available,facets,created_at,sales,source_revision,projected_at)
SELECT p.tenant,$2,p.id,
 coalesce((SELECT array_agg(v.channel_id ORDER BY v.channel_id) FROM product_channel_visibility v WHERE v.tenant=p.tenant AND v.product_id=p.id AND NOT v.visible),'{}'::text[]),
 p.category,
 coalesce((SELECT array_agg(pc.category_id ORDER BY pc.category_id) FROM product_categories pc WHERE pc.tenant=p.tenant AND pc.product_id=p.id),'{}'::text[]),
 lower(t.name),lower(t.name||' '||t.description),
 coalesce((SELECT string_agg(lower(l.label),chr(31) ORDER BY g.name,o.name,l.lang)
   FROM jsonb_each(CASE WHEN jsonb_typeof(p.extra->'optionValues')='object' THEN p.extra->'optionValues' ELSE '{}'::jsonb END) g(name,vals)
   CROSS JOIN LATERAL jsonb_each(CASE WHEN jsonb_typeof(g.vals)='object' THEN g.vals ELSE '{}'::jsonb END) o(name,texts)
   CROSS JOIN LATERAL jsonb_each_text(CASE WHEN jsonb_typeof(o.texts)='object' THEN o.texts ELSE '{}'::jsonb END) l(lang,label)
   WHERE l.lang=ANY($4)),''),
 to_tsvector($5::text::regconfig,t.name||' '||t.description),
 r.prices,r.price_min,r.price_max,r.available,
 ARRAY(SELECT jsonb_array_elements_text(r.facets)),
 p.created_at,
 coalesce((SELECT x.units FROM storefront_listing_sales x WHERE x.tenant=p.tenant AND x.product_id=p.id),0),
 p.revision,clock_timestamp()
FROM jsonb_to_recordset($6::jsonb) AS r(id text,prices jsonb,price_min numeric,price_max numeric,available boolean,facets jsonb)
JOIN products p ON p.tenant=$1 AND p.id=r.id AND p.parent_id IS NULL AND p.active
CROSS JOIN LATERAL (SELECT
  coalesce((SELECT tr.name FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($3) AND tr.name IS NOT NULL ORDER BY array_position($3,tr.language_id) LIMIT 1),p.name) AS name,
  coalesce((SELECT tr.description FROM product_translations tr WHERE tr.tenant=p.tenant AND tr.product_id=p.id AND tr.language_id=ANY($3) AND tr.description IS NOT NULL ORDER BY array_position($3,tr.language_id) LIMIT 1),p.description) AS description
) t
ON CONFLICT (tenant,chain_key,product_id) DO UPDATE SET hidden_channels=EXCLUDED.hidden_channels,category=EXCLUDED.category,category_ids=EXCLUDED.category_ids,name_sort=EXCLUDED.name_sort,search_text=EXCLUDED.search_text,option_text=EXCLUDED.option_text,document=EXCLUDED.document,prices=EXCLUDED.prices,price_min=EXCLUDED.price_min,price_max=EXCLUDED.price_max,available=EXCLUDED.available,facets=EXCLUDED.facets,created_at=EXCLUDED.created_at,sales=EXCLUDED.sales,source_revision=EXCLUDED.source_revision,projected_at=EXCLUDED.projected_at;
