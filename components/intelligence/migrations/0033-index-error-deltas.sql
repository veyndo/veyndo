-- Index errors without a per-shop hot row (expand).
--
-- * Before: every embedding job that failed or lost its error updated the shop's single `knowledge_index_status` row and
--   held its lock until commit. A long transaction that changes many products, such as a release, and the indexing worker
--   could wait for each other: one held the row and wanted the next job, the other held that job and wanted the row.
-- * Now: the row trigger appends to `knowledge_index_error_deltas`, as pending jobs and indexed products already do since
--   intelligence/0007. Readers add the deltas to the base row; the indexing worker folds them into it.
-- * Compatibility: the previous release reads the base row, which lags by at most one fold while both releases serve. Its
--   worker does not touch the new table, so no count is lost.
CREATE TABLE public.knowledge_index_error_deltas (
    id bigint GENERATED ALWAYS AS IDENTITY,
    tenant text NOT NULL,
    code text NOT NULL,
    jobs bigint NOT NULL,
    CONSTRAINT knowledge_index_error_deltas_pkey PRIMARY KEY (id),
    CONSTRAINT knowledge_index_error_deltas_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);

CREATE INDEX knowledge_index_error_deltas_tenant ON public.knowledge_index_error_deltas USING btree (tenant, id);

ALTER TABLE ONLY public.knowledge_index_error_deltas FORCE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_index_error_deltas ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.knowledge_index_error_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.knowledge_index_error_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE OR REPLACE FUNCTION public.cognitive_error_delta() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE old_code text; new_code text; old_shop text; new_shop text;
BEGIN
 IF TG_OP<>'INSERT' THEN old_code=OLD.error_code; old_shop=OLD.tenant; END IF;
 IF TG_OP<>'DELETE' THEN new_code=NEW.error_code; new_shop=NEW.tenant; END IF;
 IF old_code IS NOT DISTINCT FROM new_code AND old_shop IS NOT DISTINCT FROM new_shop THEN RETURN NULL; END IF;
 INSERT INTO knowledge_index_error_deltas(tenant,code,jobs)
 SELECT d.shop,d.code,d.jobs FROM (VALUES(old_shop,old_code,-1),(new_shop,new_code,1)) d(shop,code,jobs)
 WHERE d.code IS NOT NULL AND EXISTS(SELECT 1 FROM tenants WHERE id=d.shop);
 RETURN NULL;
END $$;
