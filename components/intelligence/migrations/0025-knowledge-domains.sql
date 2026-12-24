-- veyndo:no-transaction
-- Knowledge domains and system-owned projections (expand, V5 INT1).
--
-- * `domain` names one of the four knowledge domains a source belongs to. Merchant sources are
--   `enterprise`, which is the default, so the previous release keeps writing valid rows.
-- * `origin_kind`/`origin_id`/`origin_digest` identify the record a system-owned projection
--   describes (a business model, an app package, an experiment, an agent run). A merchant source
--   has no origin. One origin has at most one projection per shop, and a projection is always
--   private: the check keeps it out of every public answer even if a caller tries to publish it.
-- * `updated_at` is the time of the last write. It stays NULL for rows written before this
--   migration, whose readers use `created_at` instead, so no freshness is invented.
-- * A projection follows its origin and is rebuilt from it, so it has no merchant history: the
--   history triggers skip rows with an origin. A trigger condition cannot read NEW on DELETE,
--   hence one trigger per case.
-- * `knowledge_projections` records when a shop was last asked to build its projections, when it
--   last did and in which format. The indexing worker requests shops one at a time through the
--   outbox, so shops whose models and apps are older than this release are projected too.
-- Compatibility: the previous release neither reads nor writes the new columns; while both serve
-- it lists projections among the merchant's private sources. Contract: none.
ALTER TABLE public.knowledge_documents ADD COLUMN IF NOT EXISTS domain text DEFAULT 'enterprise'::text NOT NULL;

ALTER TABLE public.knowledge_documents ADD COLUMN IF NOT EXISTS origin_kind text;

ALTER TABLE public.knowledge_documents ADD COLUMN IF NOT EXISTS origin_id text;

ALTER TABLE public.knowledge_documents ADD COLUMN IF NOT EXISTS origin_digest text;

ALTER TABLE public.knowledge_documents ADD COLUMN IF NOT EXISTS updated_at timestamp with time zone;

ALTER TABLE public.knowledge_documents ALTER COLUMN updated_at SET DEFAULT now();

ALTER TABLE public.knowledge_documents DROP CONSTRAINT IF EXISTS knowledge_documents_domain_check;

ALTER TABLE public.knowledge_documents
    ADD CONSTRAINT knowledge_documents_domain_check CHECK ((domain = ANY (ARRAY['enterprise'::text, 'business_model'::text, 'software_architecture'::text, 'experience'::text]))) NOT VALID;

ALTER TABLE public.knowledge_documents DROP CONSTRAINT IF EXISTS knowledge_documents_origin_check;

ALTER TABLE public.knowledge_documents
    ADD CONSTRAINT knowledge_documents_origin_check CHECK ((((origin_kind IS NULL) AND (origin_id IS NULL) AND (origin_digest IS NULL)) OR ((origin_kind IS NOT NULL) AND (origin_id IS NOT NULL) AND (origin_digest IS NOT NULL) AND (visibility = 'private'::text) AND (product_id IS NULL)))) NOT VALID;

DROP TRIGGER IF EXISTS history_before ON public.knowledge_documents;
DROP TRIGGER IF EXISTS history_after ON public.knowledge_documents;
DROP TRIGGER IF EXISTS history_before_delete ON public.knowledge_documents;
DROP TRIGGER IF EXISTS history_after_delete ON public.knowledge_documents;

CREATE TRIGGER history_before BEFORE INSERT OR UPDATE ON public.knowledge_documents FOR EACH ROW WHEN ((new.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE TRIGGER history_before_delete BEFORE DELETE ON public.knowledge_documents FOR EACH ROW WHEN ((old.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR UPDATE ON public.knowledge_documents DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((new.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE CONSTRAINT TRIGGER history_after_delete AFTER DELETE ON public.knowledge_documents DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((old.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');
-- veyndo:step
ALTER TABLE public.knowledge_documents VALIDATE CONSTRAINT knowledge_documents_domain_check, VALIDATE CONSTRAINT knowledge_documents_origin_check;
-- veyndo:step
CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS knowledge_documents_origin ON public.knowledge_documents USING btree (tenant, origin_kind, origin_id) WHERE (origin_kind IS NOT NULL);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS knowledge_documents_domain ON public.knowledge_documents USING btree (tenant, domain, archived);
-- veyndo:step
CREATE TABLE IF NOT EXISTS public.knowledge_projections (
    tenant text NOT NULL,
    version integer NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    completed_at timestamp with time zone,
    CONSTRAINT knowledge_projections_pkey PRIMARY KEY (tenant),
    CONSTRAINT knowledge_projections_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);

ALTER TABLE ONLY public.knowledge_projections FORCE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_projections ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.knowledge_projections;

CREATE POLICY authenticated_scope ON public.knowledge_projections AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.knowledge_projections;

CREATE POLICY core_tenant_scope ON public.knowledge_projections USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
