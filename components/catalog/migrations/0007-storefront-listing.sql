-- veyndo:no-transaction
-- Storefront listing projection (expand, R2): one row per root product and content-language
-- chain that the storefront list, category and search reads select, filter, sort and count
-- facets from, instead of joining products, translations, visibility and categories live.
--
-- * `storefront_listing` holds the effective-language texts (the same per-field fallback the
--   live query computes), a `tsvector` with the language's text search configuration, the
--   direct category assignments, the channels that hide the product, the price range per
--   enabled currency, availability, facet keys and the sort keys (name, price, newest,
--   bestseller). Only the projection worker writes it.
-- * `storefront_listing_dirty` is the queue of root products to recompute. Statement-level
--   triggers with transition tables mark the root of every changed product, translation,
--   category assignment and channel visibility, once per statement, so a bulk import adds one
--   INSERT … SELECT per statement and a stock change that keeps a product in stock adds
--   nothing. Every writer is covered: this release, the previous release during a rolling
--   deploy (which never reads the projection) and direct SQL.
-- * `storefront_listing_sales` holds the units sold per root product for the bestseller key;
--   the worker folds the orders component's append-only `order_product_sales` log into it
--   (orders/0007), so concurrent checkouts of one product never wait on a counter row.
-- * `storefront_listing_state` says per shop whether the projection is `ready` for the
--   shop's current language/currency configuration (`digest`) and which language chains are
--   completely projected (`served_chains`). A rebuild walks the shop's root products by cursor in
--   bounded batches; meanwhile reads keep using the completely projected chains (prices in
--   converted currencies may lag a rate change until the rebuild ends) and use the live queries
--   for a chain that was never completely projected.
-- * The tables are new and empty, so their indexes are built in this migration without
--   locking existing data. Contract: none needed; the projection stays.
CREATE TABLE IF NOT EXISTS public.storefront_listing (
    tenant text NOT NULL,
    chain_key text NOT NULL,
    product_id text NOT NULL,
    hidden_channels text[] DEFAULT '{}'::text[] NOT NULL,
    category text NOT NULL,
    category_ids text[] DEFAULT '{}'::text[] NOT NULL,
    name_sort text NOT NULL,
    search_text text NOT NULL,
    option_text text DEFAULT ''::text NOT NULL,
    document tsvector NOT NULL,
    prices jsonb DEFAULT '{}'::jsonb NOT NULL,
    price_min numeric,
    price_max numeric,
    available boolean NOT NULL,
    facets text[] DEFAULT '{}'::text[] NOT NULL,
    created_at timestamp with time zone NOT NULL,
    sales bigint DEFAULT 0 NOT NULL,
    source_revision bigint NOT NULL,
    projected_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT storefront_listing_pkey PRIMARY KEY (tenant, chain_key, product_id)
);

CREATE TABLE IF NOT EXISTS public.storefront_listing_dirty (
    tenant text NOT NULL,
    product_id text NOT NULL,
    queued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT storefront_listing_dirty_pkey PRIMARY KEY (tenant, product_id)
);

CREATE TABLE IF NOT EXISTS public.storefront_listing_state (
    tenant text NOT NULL,
    digest text NOT NULL,
    status text NOT NULL,
    chains jsonb DEFAULT '[]'::jsonb NOT NULL,
    served_chains jsonb DEFAULT '[]'::jsonb NOT NULL,
    cursor text DEFAULT ''::text NOT NULL,
    started_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    ready_at timestamp with time zone,
    CONSTRAINT storefront_listing_state_pkey PRIMARY KEY (tenant),
    CONSTRAINT storefront_listing_state_status_check CHECK ((status = ANY (ARRAY['building'::text, 'sweeping'::text, 'ready'::text])))
);

-- The name of an option-value facet key in one language chain (`o␟group␟value` → "Rot"), so a facet
-- response names its values by primary key instead of reading products that carry them.
CREATE TABLE IF NOT EXISTS public.storefront_listing_names (
    tenant text NOT NULL,
    chain_key text NOT NULL,
    facet_key text NOT NULL,
    name text NOT NULL,
    CONSTRAINT storefront_listing_names_pkey PRIMARY KEY (tenant, chain_key, facet_key)
);

CREATE TABLE IF NOT EXISTS public.storefront_listing_sales (
    tenant text NOT NULL,
    product_id text NOT NULL,
    units bigint DEFAULT 0 NOT NULL,
    CONSTRAINT storefront_listing_sales_pkey PRIMARY KEY (tenant, product_id)
);

ALTER TABLE ONLY public.storefront_listing FORCE ROW LEVEL SECURITY;
ALTER TABLE public.storefront_listing ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.storefront_listing_dirty FORCE ROW LEVEL SECURITY;
ALTER TABLE public.storefront_listing_dirty ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.storefront_listing_state FORCE ROW LEVEL SECURITY;
ALTER TABLE public.storefront_listing_state ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.storefront_listing_names FORCE ROW LEVEL SECURITY;
ALTER TABLE public.storefront_listing_names ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.storefront_listing_sales FORCE ROW LEVEL SECURITY;
ALTER TABLE public.storefront_listing_sales ENABLE ROW LEVEL SECURITY;

DO $$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['storefront_listing','storefront_listing_dirty','storefront_listing_state','storefront_listing_names','storefront_listing_sales'] LOOP
  EXECUTE format('DROP POLICY IF EXISTS authenticated_scope ON public.%I', t);
  EXECUTE format($p$CREATE POLICY authenticated_scope ON public.%I AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))$p$, t);
  EXECUTE format('DROP POLICY IF EXISTS core_tenant_scope ON public.%I', t);
  EXECUTE format($p$CREATE POLICY core_tenant_scope ON public.%I USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))$p$, t);
 END LOOP;
END $$;

-- A substring search estimates its matches from the column statistics; a fine histogram keeps
-- common and rare terms apart so a common term stops after one page in ID order.
ALTER TABLE public.storefront_listing ALTER COLUMN search_text SET STATISTICS 1000;

-- Reads: id order (the default listing), the other sort keys, and the filters.
CREATE INDEX IF NOT EXISTS storefront_listing_newest ON public.storefront_listing USING btree (tenant, chain_key, created_at DESC, product_id);
CREATE INDEX IF NOT EXISTS storefront_listing_bestseller ON public.storefront_listing USING btree (tenant, chain_key, sales DESC, product_id);
CREATE INDEX IF NOT EXISTS storefront_listing_price ON public.storefront_listing USING btree (tenant, chain_key, price_min, product_id);
CREATE INDEX IF NOT EXISTS storefront_listing_name ON public.storefront_listing USING btree (tenant, chain_key, name_sort, product_id);
CREATE INDEX IF NOT EXISTS storefront_listing_text ON public.storefront_listing USING gin (search_text public.gin_trgm_ops);
-- Typo tolerance compares the search with product names only (word similarity on short texts).
CREATE INDEX IF NOT EXISTS storefront_listing_name_text ON public.storefront_listing USING gin (name_sort public.gin_trgm_ops);
CREATE INDEX IF NOT EXISTS storefront_listing_options ON public.storefront_listing USING gin (option_text public.gin_trgm_ops) WHERE (option_text <> ''::text);
CREATE INDEX IF NOT EXISTS storefront_listing_document ON public.storefront_listing USING gin (document);
CREATE INDEX IF NOT EXISTS storefront_listing_facets ON public.storefront_listing USING gin (facets);
CREATE INDEX IF NOT EXISTS storefront_listing_categories ON public.storefront_listing USING gin (category_ids);
CREATE INDEX IF NOT EXISTS storefront_listing_dirty_queue ON public.storefront_listing_dirty USING btree (queued_at);
CREATE INDEX IF NOT EXISTS storefront_listing_state_building ON public.storefront_listing_state USING btree (started_at) WHERE (status <> 'ready'::text);

-- The root products a statement on `products` touched in a way the listing shows: identity,
-- texts, price, activity, options, properties, extra data, the in-stock flag and the creation
-- time. Stock changes that keep a product in (or out of) stock and clock-only updates mark nothing.
CREATE OR REPLACE FUNCTION public.storefront_listing_mark_products() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint;
BEGIN
 IF TG_OP = 'INSERT' THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(n.parent_id, n.id) FROM new_rows n
  ON CONFLICT DO NOTHING;
 ELSIF TG_OP = 'DELETE' THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
  ON CONFLICT DO NOTHING;
 ELSE
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT c.tenant, c.root FROM (
   SELECT n.tenant, coalesce(n.parent_id, n.id) AS root FROM new_rows n
   WHERE NOT EXISTS (SELECT 1 FROM old_rows o WHERE o.tenant = n.tenant AND o.id = n.id
    AND (o.parent_id, o.name, o.category, o.description, o.price_decimal, o.list_price_decimal, o.active,
         o.options, o.properties, o.extra, o.stock > 0, o.created_at, o.product_number)
    IS NOT DISTINCT FROM
        (n.parent_id, n.name, n.category, n.description, n.price_decimal, n.list_price_decimal, n.active,
         n.options, n.properties, n.extra, n.stock > 0, n.created_at, n.product_number))
   UNION ALL
   SELECT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
   WHERE NOT EXISTS (SELECT 1 FROM new_rows n WHERE n.tenant = o.tenant AND n.id = o.id
    AND n.parent_id IS NOT DISTINCT FROM o.parent_id)
  ) c
  ON CONFLICT DO NOTHING;
 END IF;
 GET DIAGNOSTICS marked = ROW_COUNT;
 -- Wakes idle workers on commit (one notification per transaction); polling repairs a lost one.
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

-- The roots of the products whose translations, category assignments or channel visibility a
-- statement changed. A row of a variant marks its family root.
CREATE OR REPLACE FUNCTION public.storefront_listing_mark_related() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 PERFORM pg_notify('veyndo_work_ready', '');
 IF TG_OP IN ('INSERT', 'UPDATE') THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(p.parent_id, n.product_id) FROM new_rows n
  LEFT JOIN public.products p ON p.tenant = n.tenant AND p.id = n.product_id
  ON CONFLICT DO NOTHING;
 END IF;
 IF TG_OP IN ('DELETE', 'UPDATE') THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(p.parent_id, o.product_id) FROM old_rows o
  LEFT JOIN public.products p ON p.tenant = o.tenant AND p.id = o.product_id
  ON CONFLICT DO NOTHING;
 END IF;
 RETURN NULL;
END $$;

-- Rebuilds a shop's projection from its products (after a bulk import that should not be
-- projected product by product, or by an operator). Reads keep the completely projected chains.
CREATE OR REPLACE FUNCTION public.storefront_listing_rebuild(p_tenant text) RETURNS void
    LANGUAGE sql
    AS $$
UPDATE public.storefront_listing_state SET status = 'building', cursor = '', started_at = clock_timestamp(), ready_at = NULL
WHERE tenant = p_tenant;
$$;

DROP TRIGGER IF EXISTS storefront_listing_insert ON public.products;
CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();
DROP TRIGGER IF EXISTS storefront_listing_update ON public.products;
CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();
DROP TRIGGER IF EXISTS storefront_listing_delete ON public.products;
CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.products REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();

DO $$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['product_translations','product_categories','product_channel_visibility'] LOOP
  EXECUTE format('DROP TRIGGER IF EXISTS storefront_listing_insert ON public.%I', t);
  EXECUTE format('CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.%I REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related()', t);
  EXECUTE format('DROP TRIGGER IF EXISTS storefront_listing_update ON public.%I', t);
  EXECUTE format('CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.%I REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related()', t);
  EXECUTE format('DROP TRIGGER IF EXISTS storefront_listing_delete ON public.%I', t);
  EXECUTE format('CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.%I REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related()', t);
 END LOOP;
END $$;
