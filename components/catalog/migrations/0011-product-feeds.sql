-- Product feed syndication (expand): the neutral feed model a sales channel publishes to a shopping
-- surface (Google Merchant Center, Meta Commerce Manager, OpenAI Agentic Commerce). Provider
-- formats, credentials and API calls stay in the surface's app; these tables hold only the neutral
-- items, their change sequence and what the merchant decided per product.
--
-- * `product_feeds` is one feed: sales channel, surface, one target country/currency/language,
--   rules, field mapping and cadence (`config`), the delivery cursors (`pushed_seq`, and
--   `full_cursor` while a full publication is in progress), the file framing the surface app
--   reported (`file_frame`: content type, header, footer) and the secret that signs the public
--   file URL. `digest` is the configuration the items were built for; a change starts
--   a rebuild that walks the shop's root products by `rebuild_cursor`.
-- * `product_feed_products` holds the merchant's per-product decisions: include/exclude, search
--   and checkout enablement, and approved attribute overrides (reviewed enrichment).
-- * `product_feed_items` is the last built neutral item per feed and item ID with its content
--   hash, validation errors, the surface's mapped file row (current while `mapped_hash` equals
--   `hash`) and diagnostics. Every change takes a
--   new `seq` from one sequence, so a delta export is "seq above the cursor" and a deletion is a
--   tombstone row (`deleted`) until the next full export.
-- * `product_feed_dirty` is the queue of root products to rebuild. Statement-level triggers with
--   transition tables mark roots of changed products, translations, category assignments and
--   channel visibility, but only for shops that have a feed, so shops without feeds pay one
--   EXISTS probe per statement.
-- * `product_feed_runs` records each export, push and diagnostics round (bounded per feed).
-- * `product_feed_suggestions` holds enrichment proposals that wait for a merchant decision; an
--   approved value becomes an override in `product_feed_products.attributes`, never product data.
--
-- The tables are new and empty; the previous release never reads them. Contract: none needed.
CREATE TABLE IF NOT EXISTS public.product_feeds (
    tenant text NOT NULL,
    id text NOT NULL,
    channel_id text NOT NULL,
    surface text NOT NULL,
    name text NOT NULL,
    enabled boolean DEFAULT false NOT NULL,
    config jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    digest text DEFAULT ''::text NOT NULL,
    status text DEFAULT 'building'::text NOT NULL,
    rebuild_cursor text DEFAULT ''::text NOT NULL,
    url_secret text DEFAULT encode(public.gen_random_bytes(32), 'hex'::text) NOT NULL,
    mapped_seq bigint DEFAULT 0 NOT NULL,
    pushed_seq bigint DEFAULT 0 NOT NULL,
    full_cursor bigint,
    file_frame jsonb DEFAULT '{}'::jsonb NOT NULL,
    last_full_at timestamp with time zone,
    last_delta_at timestamp with time zone,
    last_diagnostics_at timestamp with time zone,
    last_error text,
    retry_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feeds_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT product_feeds_surface_check CHECK ((surface = ANY (ARRAY['google_merchant'::text, 'meta_catalog'::text, 'openai_feed'::text]))),
    CONSTRAINT product_feeds_status_check CHECK ((status = ANY (ARRAY['building'::text, 'ready'::text]))),
    CONSTRAINT product_feeds_config_budget CHECK (((jsonb_typeof(config) = 'object'::text) AND (octet_length((config)::text) <= 32768)))
);

CREATE TABLE IF NOT EXISTS public.product_feed_products (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    product_id text NOT NULL,
    included boolean,
    enable_search boolean,
    enable_checkout boolean,
    attributes jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feed_products_pkey PRIMARY KEY (tenant, feed_id, product_id),
    CONSTRAINT product_feed_products_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE,
    CONSTRAINT product_feed_products_attributes_budget CHECK (((jsonb_typeof(attributes) = 'object'::text) AND (octet_length((attributes)::text) <= 8192)))
);

CREATE SEQUENCE IF NOT EXISTS public.product_feed_item_seq;

CREATE TABLE IF NOT EXISTS public.product_feed_items (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    item_id text NOT NULL,
    product_id text NOT NULL,
    seq bigint DEFAULT nextval('public.product_feed_item_seq'::regclass) NOT NULL,
    hash text NOT NULL,
    item jsonb NOT NULL,
    valid boolean NOT NULL,
    errors jsonb DEFAULT '[]'::jsonb NOT NULL,
    deleted boolean DEFAULT false NOT NULL,
    mapped_hash text,
    mapped_row text,
    mapped_errors jsonb DEFAULT '[]'::jsonb NOT NULL,
    issues jsonb DEFAULT '[]'::jsonb NOT NULL,
    issues_at timestamp with time zone,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feed_items_pkey PRIMARY KEY (tenant, feed_id, item_id),
    CONSTRAINT product_feed_items_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS public.product_feed_dirty (
    tenant text NOT NULL,
    product_id text NOT NULL,
    queued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feed_dirty_pkey PRIMARY KEY (tenant, product_id)
);

CREATE TABLE IF NOT EXISTS public.product_feed_runs (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    id bigint DEFAULT nextval('public.product_feed_item_seq'::regclass) NOT NULL,
    kind text NOT NULL,
    status text NOT NULL,
    from_seq bigint DEFAULT 0 NOT NULL,
    to_seq bigint DEFAULT 0 NOT NULL,
    counts jsonb DEFAULT '{}'::jsonb NOT NULL,
    message text,
    started_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    finished_at timestamp with time zone,
    CONSTRAINT product_feed_runs_pkey PRIMARY KEY (tenant, feed_id, id),
    CONSTRAINT product_feed_runs_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE,
    CONSTRAINT product_feed_runs_kind_check CHECK ((kind = ANY (ARRAY['full'::text, 'delta'::text, 'diagnostics'::text]))),
    CONSTRAINT product_feed_runs_status_check CHECK ((status = ANY (ARRAY['accepted'::text, 'completed'::text, 'failed'::text, 'skipped'::text])))
);

CREATE TABLE IF NOT EXISTS public.product_feed_suggestions (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    product_id text NOT NULL,
    field text NOT NULL,
    value text NOT NULL,
    evidence text DEFAULT ''::text NOT NULL,
    source text NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    decided_at timestamp with time zone,
    CONSTRAINT product_feed_suggestions_pkey PRIMARY KEY (tenant, feed_id, product_id, field),
    CONSTRAINT product_feed_suggestions_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE,
    CONSTRAINT product_feed_suggestions_field_check CHECK ((field = ANY (ARRAY['googleProductCategory'::text, 'brand'::text, 'color'::text, 'material'::text, 'gender'::text, 'ageGroup'::text, 'gtin'::text]))),
    CONSTRAINT product_feed_suggestions_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text]))),
    CONSTRAINT product_feed_suggestions_value_budget CHECK (((length(value) <= 500) AND (length(evidence) <= 2000)))
);

DO $$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['product_feeds','product_feed_products','product_feed_items','product_feed_dirty','product_feed_runs','product_feed_suggestions'] LOOP
  EXECUTE format('ALTER TABLE ONLY public.%I FORCE ROW LEVEL SECURITY', t);
  EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', t);
  EXECUTE format('DROP POLICY IF EXISTS authenticated_scope ON public.%I', t);
  EXECUTE format($p$CREATE POLICY authenticated_scope ON public.%I AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))$p$, t);
  EXECUTE format('DROP POLICY IF EXISTS core_tenant_scope ON public.%I', t);
  EXECUTE format($p$CREATE POLICY core_tenant_scope ON public.%I USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))$p$, t);
 END LOOP;
END $$;

-- Delta export reads, the dirty queue and the run history.
CREATE INDEX IF NOT EXISTS product_feed_items_seq ON public.product_feed_items USING btree (tenant, feed_id, seq);
CREATE INDEX IF NOT EXISTS product_feed_items_product ON public.product_feed_items USING btree (tenant, feed_id, product_id);
CREATE INDEX IF NOT EXISTS product_feed_dirty_queue ON public.product_feed_dirty USING btree (queued_at);
CREATE INDEX IF NOT EXISTS product_feed_runs_recent ON public.product_feed_runs USING btree (tenant, feed_id, started_at DESC);
CREATE INDEX IF NOT EXISTS product_feeds_channel ON public.product_feeds USING btree (tenant, channel_id);

-- The roots of products a statement changed in a way a feed shows, for shops that have a feed:
-- identity, texts, prices, tax, activity, options, properties, media, extra data (identifiers,
-- SEO, currencies), delivery time and the in-stock flag.
CREATE OR REPLACE FUNCTION public.product_feed_mark_products() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint;
BEGIN
 IF TG_OP = 'INSERT' THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(n.parent_id, n.id) FROM new_rows n
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = n.tenant)
  ON CONFLICT DO NOTHING;
 ELSIF TG_OP = 'DELETE' THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = o.tenant)
  ON CONFLICT DO NOTHING;
 ELSE
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT c.tenant, c.root FROM (
   SELECT n.tenant, coalesce(n.parent_id, n.id) AS root FROM new_rows n
   WHERE NOT EXISTS (SELECT 1 FROM old_rows o WHERE o.tenant = n.tenant AND o.id = n.id
    AND (o.parent_id, o.name, o.category, o.description, o.price_decimal, o.list_price_decimal, o.tax_rate_decimal,
         o.active, o.options, o.properties, o.media, o.extra, o.stock > 0, o.delivery_days, o.product_number)
    IS NOT DISTINCT FROM
        (n.parent_id, n.name, n.category, n.description, n.price_decimal, n.list_price_decimal, n.tax_rate_decimal,
         n.active, n.options, n.properties, n.media, n.extra, n.stock > 0, n.delivery_days, n.product_number))
   UNION ALL
   SELECT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
   WHERE NOT EXISTS (SELECT 1 FROM new_rows n WHERE n.tenant = o.tenant AND n.id = o.id
    AND n.parent_id IS NOT DISTINCT FROM o.parent_id)
  ) c
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = c.tenant)
  ON CONFLICT DO NOTHING;
 END IF;
 GET DIAGNOSTICS marked = ROW_COUNT;
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

CREATE OR REPLACE FUNCTION public.product_feed_mark_related() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint := 0; step bigint;
BEGIN
 IF TG_OP IN ('INSERT', 'UPDATE') THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(p.parent_id, n.product_id) FROM new_rows n
  LEFT JOIN public.products p ON p.tenant = n.tenant AND p.id = n.product_id
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = n.tenant)
  ON CONFLICT DO NOTHING;
  GET DIAGNOSTICS step = ROW_COUNT; marked := marked + step;
 END IF;
 IF TG_OP IN ('DELETE', 'UPDATE') THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(p.parent_id, o.product_id) FROM old_rows o
  LEFT JOIN public.products p ON p.tenant = o.tenant AND p.id = o.product_id
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = o.tenant)
  ON CONFLICT DO NOTHING;
  GET DIAGNOSTICS step = ROW_COUNT; marked := marked + step;
 END IF;
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS product_feed_insert ON public.products;
CREATE TRIGGER product_feed_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();
DROP TRIGGER IF EXISTS product_feed_update ON public.products;
CREATE TRIGGER product_feed_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();
DROP TRIGGER IF EXISTS product_feed_delete ON public.products;
CREATE TRIGGER product_feed_delete AFTER DELETE ON public.products REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();

DO $$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['product_translations','product_categories','product_channel_visibility'] LOOP
  EXECUTE format('DROP TRIGGER IF EXISTS product_feed_insert ON public.%I', t);
  EXECUTE format('CREATE TRIGGER product_feed_insert AFTER INSERT ON public.%I REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related()', t);
  EXECUTE format('DROP TRIGGER IF EXISTS product_feed_update ON public.%I', t);
  EXECUTE format('CREATE TRIGGER product_feed_update AFTER UPDATE ON public.%I REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related()', t);
  EXECUTE format('DROP TRIGGER IF EXISTS product_feed_delete ON public.%I', t);
  EXECUTE format('CREATE TRIGGER product_feed_delete AFTER DELETE ON public.%I REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related()', t);
 END LOOP;
END $$;
