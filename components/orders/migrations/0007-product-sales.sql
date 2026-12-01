-- Product sales log (expand, R2): the units of every new order's line items, appended per order
-- by a statement-level trigger. Readers fold and delete the rows they consumed (the storefront
-- listing's bestseller key, catalog/0007), so concurrent checkouts of the same product never wait
-- on a shared counter row. `product_id` is the family root (`parentId`, else the line's `id`).
--
-- One transaction: creating the trigger locks `orders` against concurrent inserts until the
-- backfill of the existing orders commits, so every order is counted exactly once. Production
-- order tables are small at this release. Contract: none needed.
CREATE TABLE IF NOT EXISTS public.order_product_sales (
    id bigserial NOT NULL,
    tenant text NOT NULL,
    product_id text NOT NULL,
    units bigint NOT NULL,
    CONSTRAINT order_product_sales_pkey PRIMARY KEY (id)
);

ALTER TABLE ONLY public.order_product_sales FORCE ROW LEVEL SECURITY;

ALTER TABLE public.order_product_sales ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.order_product_sales;

CREATE POLICY authenticated_scope ON public.order_product_sales AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.order_product_sales;

CREATE POLICY core_tenant_scope ON public.order_product_sales USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- The product units of the given order documents, one row per order and root product.
CREATE OR REPLACE FUNCTION public.order_product_sales_log() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.order_product_sales(tenant, product_id, units)
 SELECT n.tenant, coalesce(li->>'parentId', li->>'id'), sum((li->>'quantity')::bigint)
 FROM new_rows n
 CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN jsonb_typeof(n.data->'lineItems') = 'array' THEN n.data->'lineItems' ELSE '[]'::jsonb END) li
 WHERE jsonb_typeof(li) = 'object' AND li->>'id' IS NOT NULL AND (li->>'quantity') ~ '^[0-9]{1,9}$'
 GROUP BY n.id, n.tenant, 2;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS order_product_sales ON public.orders;

CREATE TRIGGER order_product_sales AFTER INSERT ON public.orders REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.order_product_sales_log();

-- The orders placed before this release, one row per shop and root product.
INSERT INTO public.order_product_sales(tenant, product_id, units)
SELECT o.tenant, coalesce(li->>'parentId', li->>'id'), sum((li->>'quantity')::bigint)
FROM public.orders o
CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN jsonb_typeof(o.data->'lineItems') = 'array' THEN o.data->'lineItems' ELSE '[]'::jsonb END) li
WHERE jsonb_typeof(li) = 'object' AND li->>'id' IS NOT NULL AND (li->>'quantity') ~ '^[0-9]{1,9}$'
GROUP BY 1, 2;
