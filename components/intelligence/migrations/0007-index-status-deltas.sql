-- Knowledge index progress without a per-shop hot row (expand, R3 bulk writes).
--
-- * Before: every inserted or deleted `embedding_jobs`/`semantic_products` row ran the row
--   trigger `cognitive_status_delta`, which updated the shop's single `knowledge_index_status`
--   row and held its lock until commit. Parallel catalogue writers of one shop serialized on
--   that row, and every product insert or content change paid one extra upsert per row.
-- * Now: statement triggers with transition tables append one row per statement and shop to
--   `knowledge_index_deltas` (no conflicts, no shared row lock). `cognitive_products_changed()`
--   queues product embedding jobs with one statement per product statement instead of one per
--   row; catalog/0008 attaches it to `products` (the catalog owns that table's triggers).
--   Readers add the shop's unfolded deltas to the base row; the indexing worker folds them
--   into `knowledge_index_status` (`DELETE … RETURNING`, so a delta is counted exactly once).
-- * The base row is recounted from `embedding_jobs` and `semantic_products` here, under a lock
--   that keeps writers out for that moment, which repairs the pending counter that drifted
--   below the real job count. The counters only change with the rows they count, so they
--   cannot drift again.
-- * Embedding claims take turns between shops (`embedding_turns`, written only by the claiming
--   worker): the shop whose last claim is oldest goes next, so a bulk import of one shop is
--   indexed at a fair share while other shops' changes keep flowing. Before, the oldest ready
--   job won, so a million imported products queued every other shop behind them.
-- * Compatibility: the previous release only reads the base row; it lags by at most one fold
--   interval while both releases serve. Contract (a later release): drop
--   `cognitive_status_delta()`, which no trigger uses any more.
LOCK TABLE public.embedding_jobs, public.semantic_products IN SHARE ROW EXCLUSIVE MODE;

CREATE TABLE IF NOT EXISTS public.knowledge_index_deltas (
    id bigint GENERATED ALWAYS AS IDENTITY,
    tenant text NOT NULL,
    indexed_products bigint DEFAULT 0 NOT NULL,
    pending_jobs bigint DEFAULT 0 NOT NULL,
    CONSTRAINT knowledge_index_deltas_pkey PRIMARY KEY (id),
    CONSTRAINT knowledge_index_deltas_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS knowledge_index_deltas_tenant ON public.knowledge_index_deltas USING btree (tenant, id);

ALTER TABLE ONLY public.knowledge_index_deltas FORCE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_index_deltas ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.knowledge_index_deltas;

CREATE POLICY authenticated_scope ON public.knowledge_index_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.knowledge_index_deltas;

CREATE POLICY core_tenant_scope ON public.knowledge_index_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE IF NOT EXISTS public.embedding_turns (
    tenant text NOT NULL,
    claimed_at timestamp with time zone NOT NULL,
    CONSTRAINT embedding_turns_pkey PRIMARY KEY (tenant),
    CONSTRAINT embedding_turns_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);

ALTER TABLE ONLY public.embedding_turns FORCE ROW LEVEL SECURITY;

ALTER TABLE public.embedding_turns ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.embedding_turns;

CREATE POLICY authenticated_scope ON public.embedding_turns AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.embedding_turns;

CREATE POLICY core_tenant_scope ON public.embedding_turns USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- A shop's ready jobs, for the per-shop turn of the claim (embedding_job_claim.sql).
CREATE INDEX IF NOT EXISTS embedding_jobs_tenant_ready ON public.embedding_jobs USING btree (tenant, available_at) WHERE (attempts < 8);

-- One delta row per shop and statement; `changed` is the statement's inserted or deleted rows.
CREATE OR REPLACE FUNCTION public.cognitive_status_batch() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE sign integer := CASE WHEN TG_OP='DELETE' THEN -1 ELSE 1 END;
BEGIN
 INSERT INTO knowledge_index_deltas(tenant,indexed_products,pending_jobs)
 SELECT tenant,
  CASE WHEN TG_TABLE_NAME='semantic_products' THEN sign*count(*) ELSE 0 END,
  CASE WHEN TG_TABLE_NAME='embedding_jobs' THEN sign*count(*) ELSE 0 END
 FROM changed GROUP BY tenant;
 RETURN NULL;
END $$;

-- Queues the embedding of the products a statement inserted, or whose name, description or
-- category it changed, in one statement (the row trigger did one upsert per product).
CREATE OR REPLACE FUNCTION public.cognitive_products_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='INSERT' THEN
  INSERT INTO embedding_jobs(tenant,kind,object_id)
  SELECT DISTINCT n.tenant,'product',n.id FROM changed_new n ORDER BY 1,3
  ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,available_at=now(),lease=NULL,lease_until=NULL,error_code=NULL;
 ELSE
  INSERT INTO embedding_jobs(tenant,kind,object_id)
  SELECT DISTINCT n.tenant,'product',n.id FROM changed_new n JOIN changed_old o ON o.tenant=n.tenant AND o.id=n.id
  WHERE n.name IS DISTINCT FROM o.name OR n.description IS DISTINCT FROM o.description OR n.category IS DISTINCT FROM o.category
  ORDER BY 1,3
  ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,available_at=now(),lease=NULL,lease_until=NULL,error_code=NULL;
 END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS cognitive_status_pending ON public.embedding_jobs;
DROP TRIGGER IF EXISTS cognitive_status_index ON public.semantic_products;
DROP TRIGGER IF EXISTS cognitive_status_pending_insert ON public.embedding_jobs;
DROP TRIGGER IF EXISTS cognitive_status_pending_delete ON public.embedding_jobs;
DROP TRIGGER IF EXISTS cognitive_status_index_insert ON public.semantic_products;
DROP TRIGGER IF EXISTS cognitive_status_index_delete ON public.semantic_products;

CREATE TRIGGER cognitive_status_pending_insert AFTER INSERT ON public.embedding_jobs REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_pending_delete AFTER DELETE ON public.embedding_jobs REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_index_insert AFTER INSERT ON public.semantic_products REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_index_delete AFTER DELETE ON public.semantic_products REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

-- Recount the base rows (repairs the drifted pending counter); deltas start from here.
DELETE FROM public.knowledge_index_deltas;

INSERT INTO public.knowledge_index_status(tenant)
SELECT DISTINCT tenant FROM public.embedding_jobs
UNION SELECT DISTINCT tenant FROM public.semantic_products
ON CONFLICT DO NOTHING;

UPDATE public.knowledge_index_status s SET
 pending_jobs=(SELECT count(*) FROM public.embedding_jobs j WHERE j.tenant=s.tenant),
 indexed_products=(SELECT count(*) FROM public.semantic_products p WHERE p.tenant=s.tenant);
