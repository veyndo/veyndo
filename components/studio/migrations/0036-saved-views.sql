-- Saved Studio views (expand): a list a person described once, kept as typed data and opened without a model call.
--
-- * `definition` names the source, the filter, the columns, the order and the steps. It holds no records and no rights:
--   every read resolves it with the rights of the person who reads.
-- * A view is private until it is shared with a role. `private_to` names the only person who sees it; a shared view has
--   none, so it stays with the role when its author leaves the shop, and `owner_id` is cleared then.
-- * `shared_role` has no foreign key: a role can be removed, and the view tells its owner so.
-- * The previous release does not know the table. Contract: none needed.
CREATE TABLE IF NOT EXISTS public.studio_views (
    tenant text NOT NULL,
    id text NOT NULL,
    owner_id text,
    private_to text,
    shared_role text,
    titles jsonb NOT NULL,
    definition jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT studio_views_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT studio_views_tenant_fk FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT studio_views_owner_fk FOREIGN KEY (owner_id, tenant) REFERENCES public.memberships(user_id, tenant) ON DELETE SET NULL (owner_id),
    CONSTRAINT studio_views_private_fk FOREIGN KEY (private_to, tenant) REFERENCES public.memberships(user_id, tenant) ON DELETE CASCADE,
    CONSTRAINT studio_views_audience_check CHECK (((shared_role IS NULL) = (private_to IS NOT NULL))),
    CONSTRAINT studio_views_revision_check CHECK ((revision > 0)),
    CONSTRAINT studio_views_size_check CHECK (((pg_column_size(definition) <= 16384) AND (pg_column_size(titles) <= 8192)))
);

CREATE INDEX IF NOT EXISTS studio_views_private ON public.studio_views USING btree (tenant, private_to) WHERE (private_to IS NOT NULL);
CREATE INDEX IF NOT EXISTS studio_views_shared ON public.studio_views USING btree (tenant, shared_role) WHERE (shared_role IS NOT NULL);
CREATE INDEX IF NOT EXISTS studio_views_owner ON public.studio_views USING btree (tenant, owner_id) WHERE (owner_id IS NOT NULL);

ALTER TABLE ONLY public.studio_views FORCE ROW LEVEL SECURITY;
ALTER TABLE public.studio_views ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.studio_views AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND ((private_to IS NULL) OR (private_to = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text))))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND ((private_to IS NULL) OR (private_to = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text)))))));
CREATE POLICY core_tenant_scope ON public.studio_views USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
