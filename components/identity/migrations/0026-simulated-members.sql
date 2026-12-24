-- Identities of a simulated business (expand). A simulation gives each role an identity of its own for
-- the time of one run. The identity belongs to one private sandbox and is nobody's account: it has no
-- email address, no password and no row in `merchant_users` or `memberships`.
-- * `permissions` lists the rights of a staff role. NULL marks a storefront visitor: the credential then
--   opens the private storefront and carries no merchant identity at all.
-- * Only the SHA-256 digest of the credential is stored. `expires_at` bounds it; the run removes the
--   row when it ends, and the next run of the sandbox removes expired ones.
-- * The credential snapshot (identity.sql) resolves it, and admission refuses it in every other shop.
-- * New table only; the previous release never reads it. Contract: none.
CREATE TABLE IF NOT EXISTS public.simulated_members (
    tenant text NOT NULL,
    id text NOT NULL,
    run_id text NOT NULL,
    role text NOT NULL,
    digest text NOT NULL,
    permissions jsonb,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT simulated_members_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT simulated_members_digest_key UNIQUE (digest),
    CONSTRAINT simulated_members_role_key UNIQUE (tenant, run_id, role),
    CONSTRAINT simulated_members_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT simulated_members_role_check CHECK ((role ~ '^[a-z][a-z_]{0,31}$'::text)),
    CONSTRAINT simulated_members_digest_check CHECK ((digest ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT simulated_members_permissions_check CHECK (((permissions IS NULL) OR (jsonb_typeof(permissions) = 'array'::text)))
);

ALTER TABLE ONLY public.simulated_members FORCE ROW LEVEL SECURITY;

ALTER TABLE public.simulated_members ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.simulated_members AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.simulated_members USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
