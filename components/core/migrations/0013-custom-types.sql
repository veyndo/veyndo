-- Custom types (expand, R5 extensibility). A custom type is a merchant-defined set of typed
-- fields for one or more resources (product, variant, category, customer, cart, line item,
-- order). The definition is validated by `veyndo_core::custom_fields` before it is stored here;
-- each resource owner stores its values in its own `custom` column (catalog, customers, orders,
-- checkout 0013), so a type is shop configuration, not a second store of commerce data.
-- * `definition` holds the label (a localized field), the resources and the field list.
-- * `revision` serializes edits (optimistic concurrency); `source` records whether the API or
--   Studio wrote it. App manifests keep declaring their fields with the existing `extends`
--   models; those are listed beside these rows, never copied into this table.
-- * The outbox lanes and export workers run in system scope, so the policy admits `rac.system`
--   next to the tenant; the restrictive signed-scope guard still binds every tenant session.
-- * A new table only: the previous release never reads it. Contract: none.
CREATE TABLE IF NOT EXISTS public.custom_types (
    tenant text NOT NULL,
    id text NOT NULL,
    resources text[] NOT NULL,
    definition jsonb NOT NULL,
    source text DEFAULT 'api'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT custom_types_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT custom_types_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT custom_types_id_check CHECK ((id ~ '^[a-z][a-z0-9-]{0,62}$'::text)),
    CONSTRAINT custom_types_resources_check CHECK (((cardinality(resources) >= 1) AND (resources <@ ARRAY['product'::text, 'variant'::text, 'category'::text, 'customer'::text, 'cart'::text, 'line-item'::text, 'order'::text]))),
    CONSTRAINT custom_types_definition_check CHECK ((jsonb_typeof(definition) = 'object'::text)),
    CONSTRAINT custom_types_source_check CHECK ((source = ANY (ARRAY['api'::text, 'studio'::text, 'mcp'::text]))),
    CONSTRAINT custom_types_revision_check CHECK ((revision >= 1))
);

CREATE INDEX IF NOT EXISTS custom_types_resource ON public.custom_types USING gin (resources);

ALTER TABLE ONLY public.custom_types FORCE ROW LEVEL SECURITY;

ALTER TABLE public.custom_types ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.custom_types;

CREATE POLICY authenticated_scope ON public.custom_types AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.custom_types;

CREATE POLICY core_tenant_scope ON public.custom_types USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
