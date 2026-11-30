-- veyndo:no-transaction
-- Category tree projection and catalog read indexes (expand, R1 hot paths).
--
-- * `category_tree` is a projection of `categories`: the path from the shop's top node down
--   to each category (`path`, `depth`) and its direct child counts. Navigation, Studio and the
--   category listing read one level, one breadcrumb or one search page from it instead of the
--   whole tree, so a shop with 50,000 categories is served without reading 50,000 rows.
-- * Row triggers on `categories` keep it current for every writer: this release, the previous
--   release (which never reads the table) and direct SQL such as demo fixtures. A move re-paths
--   the moved subtree; category writes of the app are already serialized per shop
--   (`lock_tree`). Counts are recounted per parent from `category_children`, never kept as
--   increments, so a replayed or reordered trigger cannot drift them.
-- * Indexes are built CONCURRENTLY, each in its own step, so production keeps serving reads
--   and writes on `products`, `product_categories` and `categories` while they build. A step
--   first drops an INVALID leftover of an interrupted build of the same index.
-- * Contract: none needed; the projection stays.
CREATE TABLE IF NOT EXISTS public.category_tree (
    tenant text NOT NULL,
    id text NOT NULL,
    parent_id text,
    path text[] NOT NULL,
    depth integer NOT NULL,
    child_count integer DEFAULT 0 NOT NULL,
    active_child_count integer DEFAULT 0 NOT NULL,
    CONSTRAINT category_tree_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT category_tree_depth_check CHECK ((depth = (cardinality(path) - 1)))
);

ALTER TABLE ONLY public.category_tree FORCE ROW LEVEL SECURITY;

ALTER TABLE public.category_tree ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.category_tree;

CREATE POLICY authenticated_scope ON public.category_tree AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.category_tree;

CREATE POLICY core_tenant_scope ON public.category_tree USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- Re-places one category and its whole subtree below the parent's current path. Cycles and
-- runaway depth stop at 64 levels; an orphan (missing parent) starts its own path.
CREATE OR REPLACE FUNCTION public.category_tree_place(p_tenant text, p_id text) RETURNS void
    LANGUAGE sql
    AS $$
WITH RECURSIVE sub AS (
 SELECT c.id, c.parent_id,
  coalesce((SELECT t.path FROM public.category_tree t WHERE t.tenant = p_tenant AND t.id = c.parent_id AND NOT c.id = ANY(t.path)), '{}'::text[]) || c.id AS path
 FROM public.categories c WHERE c.tenant = p_tenant AND c.id = p_id
 UNION ALL
 SELECT c.id, c.parent_id, s.path || c.id FROM public.categories c JOIN sub s ON c.parent_id = s.id
 WHERE c.tenant = p_tenant AND cardinality(s.path) < 64 AND NOT c.id = ANY(s.path)
)
INSERT INTO public.category_tree(tenant, id, parent_id, path, depth, child_count, active_child_count)
SELECT p_tenant, s.id, s.parent_id, s.path, cardinality(s.path) - 1,
 (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = s.id),
 (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = s.id
   AND k.data->>'active' = 'true' AND coalesce(k.data->>'visible', 'true') <> 'false')
FROM sub s
ON CONFLICT (tenant, id) DO UPDATE SET parent_id = EXCLUDED.parent_id, path = EXCLUDED.path,
 depth = EXCLUDED.depth, child_count = EXCLUDED.child_count, active_child_count = EXCLUDED.active_child_count;
$$;

-- Recounts the direct children of one category.
CREATE OR REPLACE FUNCTION public.category_tree_count(p_tenant text, p_id text) RETURNS void
    LANGUAGE sql
    AS $$
UPDATE public.category_tree t SET
 child_count = (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = p_id),
 active_child_count = (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = p_id
   AND k.data->>'active' = 'true' AND coalesce(k.data->>'visible', 'true') <> 'false')
WHERE t.tenant = p_tenant AND t.id = p_id;
$$;

CREATE OR REPLACE FUNCTION public.category_tree_sync() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'DELETE' OR (TG_OP = 'UPDATE' AND (NEW.tenant, NEW.id) IS DISTINCT FROM (OLD.tenant, OLD.id)) THEN
  DELETE FROM public.category_tree WHERE tenant = OLD.tenant AND id = OLD.id;
  IF OLD.parent_id IS NOT NULL THEN PERFORM public.category_tree_count(OLD.tenant, OLD.parent_id); END IF;
  IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
 END IF;
 IF TG_OP = 'INSERT' OR (NEW.tenant, NEW.id) IS DISTINCT FROM (OLD.tenant, OLD.id)
    OR NEW.parent_id IS DISTINCT FROM OLD.parent_id THEN
  PERFORM public.category_tree_place(NEW.tenant, NEW.id);
  IF TG_OP = 'UPDATE' AND OLD.parent_id IS NOT NULL AND OLD.parent_id IS DISTINCT FROM NEW.parent_id THEN
   PERFORM public.category_tree_count(OLD.tenant, OLD.parent_id);
  END IF;
 END IF;
 IF NEW.parent_id IS NOT NULL AND (TG_OP = 'INSERT' OR NEW.parent_id IS DISTINCT FROM OLD.parent_id
    OR NEW.data->'active' IS DISTINCT FROM OLD.data->'active' OR NEW.data->'visible' IS DISTINCT FROM OLD.data->'visible') THEN
  PERFORM public.category_tree_count(NEW.tenant, NEW.parent_id);
 END IF;
 RETURN NEW;
END $$;

DROP TRIGGER IF EXISTS category_tree_sync ON public.categories;

CREATE TRIGGER category_tree_sync AFTER INSERT OR DELETE OR UPDATE ON public.categories FOR EACH ROW EXECUTE FUNCTION public.category_tree_sync();
-- veyndo:step
-- Backfill: every top node (no parent, or a parent that does not exist) places its subtree;
-- categories only reachable through a cycle are placed on their own.
DO $$
DECLARE r record;
BEGIN
 FOR r IN SELECT c.tenant, c.id FROM public.categories c
  WHERE c.parent_id IS NULL OR NOT EXISTS (SELECT 1 FROM public.categories p WHERE p.tenant = c.tenant AND p.id = c.parent_id)
 LOOP
  PERFORM public.category_tree_place(r.tenant, r.id);
 END LOOP;
 INSERT INTO public.category_tree(tenant, id, parent_id, path, depth)
 SELECT c.tenant, c.id, c.parent_id, ARRAY[c.id], 0 FROM public.categories c
 WHERE NOT EXISTS (SELECT 1 FROM public.category_tree t WHERE t.tenant = c.tenant AND t.id = c.id)
 ON CONFLICT DO NOTHING;
END $$;
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'product_category_scope' AND NOT i.indisvalid) THEN DROP INDEX public.product_category_scope; END IF; END $$;
-- veyndo:step
-- The categories of one product (Studio grid, product detail, assignment replace).
CREATE INDEX CONCURRENTLY IF NOT EXISTS product_category_scope ON public.product_categories USING btree (tenant, product_id, category_id);
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'category_name_search' AND NOT i.indisvalid) THEN DROP INDEX public.category_name_search; END IF; END $$;
-- veyndo:step
-- Category search by name in any content language (Studio search, pickers).
CREATE INDEX CONCURRENTLY IF NOT EXISTS category_name_search ON public.categories USING gin (lower((jsonb_path_query_array(data, '$."translations".*."name"'::jsonpath))::text) public.gin_trgm_ops);
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'product_option_value_roots' AND NOT i.indisvalid) THEN DROP INDEX public.product_option_value_roots; END IF; END $$;
-- veyndo:step
-- The storefront search's option-value branch reads only family roots that name option values,
-- instead of filtering every root product of the shop.
CREATE INDEX CONCURRENTLY IF NOT EXISTS product_option_value_roots ON public.products USING btree (tenant, id) WHERE ((parent_id IS NULL) AND (extra ? 'optionValues'::text));
