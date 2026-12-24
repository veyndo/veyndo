-- Expand migration 0034 (apps): what a shop offers to the other shops of this installation. Additive only; releases
-- before this one ignore the new tables.
-- * `shared_capabilities`: one offered version of an app, a flow or a business model. The document stays where it
--   lives; a row holds only fields the owner released: the card, the named inputs and the texts the search reads.
--   `languages` are those every text has, NULL for a document without translated texts.
--   `id` is the only name other shops see. `decisions` names places and reasons, never the values found there.
--   `index_*` is the work list of the vector index: `index_model` is set before a point is written, so that a point
--   that may exist is always removed after a withdrawal.
CREATE TABLE IF NOT EXISTS public.shared_capabilities (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    source_version text NOT NULL,
    source_digest text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    publisher text NOT NULL,
    license text NOT NULL,
    title jsonb NOT NULL,
    description jsonb NOT NULL,
    inputs jsonb NOT NULL,
    decisions jsonb NOT NULL,
    sentences text[] NOT NULL,
    languages text[],
    state text DEFAULT 'shared'::text NOT NULL,
    offered_by text NOT NULL,
    offered_at timestamp with time zone DEFAULT now() NOT NULL,
    withdrawn_by text,
    withdrawn_at timestamp with time zone,
    index_model text,
    index_state text DEFAULT 'waiting'::text NOT NULL,
    index_attempts integer DEFAULT 0 NOT NULL,
    index_after timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT shared_capabilities_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT shared_capabilities_id_key UNIQUE (id),
    CONSTRAINT shared_capabilities_kind_check CHECK ((kind = ANY (ARRAY['app'::text, 'flow'::text, 'model'::text]))),
    CONSTRAINT shared_capabilities_state_check CHECK ((state = ANY (ARRAY['shared'::text, 'withdrawn'::text]))),
    CONSTRAINT shared_capabilities_index_state_check CHECK ((index_state = ANY (ARRAY['waiting'::text, 'published'::text, 'removed'::text]))),
    CONSTRAINT shared_capabilities_withdrawn_check CHECK (((state = 'withdrawn'::text) = (withdrawn_at IS NOT NULL))),
    CONSTRAINT shared_capabilities_digest_check CHECK (((digest ~ '^[0-9a-f]{64}$'::text) AND (source_digest ~ '^[0-9a-f]{64}$'::text)))
);
CREATE UNIQUE INDEX IF NOT EXISTS shared_capabilities_offer_key ON public.shared_capabilities USING btree (tenant, kind, digest) WHERE (state = 'shared'::text);
CREATE INDEX IF NOT EXISTS shared_capabilities_state_idx ON public.shared_capabilities USING btree (state, offered_at DESC, id);

-- * `shared_capability_reviews`: the five reviews of a flow or a business model. The reviews of an app are those of its
--   build (`developer_reviews`). Every run adds a row; the latest of a role for exactly this digest counts.
CREATE TABLE IF NOT EXISTS public.shared_capability_reviews (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    source_version text NOT NULL,
    digest text NOT NULL,
    role text NOT NULL,
    outcome text NOT NULL,
    judged_by text NOT NULL,
    reviewer text NOT NULL,
    author text NOT NULL,
    instruction text NOT NULL,
    instruction_sha256 text NOT NULL,
    findings jsonb NOT NULL,
    evidence jsonb NOT NULL,
    requested_by text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT shared_capability_reviews_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT shared_capability_reviews_kind_check CHECK ((kind = ANY (ARRAY['flow'::text, 'model'::text]))),
    CONSTRAINT shared_capability_reviews_role_check CHECK ((role = ANY (ARRAY['architecture'::text, 'security'::text, 'behaviour'::text, 'interface'::text, 'economics'::text]))),
    CONSTRAINT shared_capability_reviews_outcome_check CHECK ((outcome = ANY (ARRAY['passed'::text, 'failed'::text, 'not_applicable'::text]))),
    CONSTRAINT shared_capability_reviews_reviewer_check CHECK ((reviewer <> author))
);
CREATE INDEX IF NOT EXISTS shared_capability_reviews_latest_idx ON public.shared_capability_reviews USING btree (tenant, kind, digest, role, created_at DESC, id DESC);

-- * `shared_capability_uses`: the origin record of a shop that took a version over. It keeps what was shown when it was
--   taken, so that it stays readable after a withdrawal; `capability` names the offer without a foreign key, because
--   the offer belongs to another shop.
CREATE TABLE IF NOT EXISTS public.shared_capability_uses (
    tenant text NOT NULL,
    id text NOT NULL,
    capability text NOT NULL,
    kind text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    publisher text NOT NULL,
    license text NOT NULL,
    title jsonb NOT NULL,
    environment text NOT NULL,
    target_id text NOT NULL,
    target_digest text NOT NULL,
    open_inputs jsonb NOT NULL,
    taken_by text NOT NULL,
    taken_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT shared_capability_uses_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT shared_capability_uses_taken_key UNIQUE (tenant, capability, environment),
    CONSTRAINT shared_capability_uses_kind_check CHECK ((kind = ANY (ARRAY['app'::text, 'flow'::text, 'model'::text]))),
    CONSTRAINT shared_capability_uses_digest_check CHECK (((digest ~ '^[0-9a-f]{64}$'::text) AND (target_digest ~ '^[0-9a-f]{64}$'::text)))
);

ALTER TABLE ONLY public.shared_capabilities FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.shared_capabilities ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.shared_capabilities AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.shared_capabilities USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.shared_capability_reviews FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.shared_capability_reviews ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.shared_capability_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.shared_capability_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.shared_capability_uses FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.shared_capability_uses ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.shared_capability_uses AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.shared_capability_uses USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
