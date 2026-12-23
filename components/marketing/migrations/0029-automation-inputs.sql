-- Expand migration 0029 (marketing): named inputs of flows and rules.
--
-- * A flow or a rule writes `input:<kind>:<name>` where it means a customer group, a product, an address or another value
--   of one shop. `automation_inputs` holds the value of each name for a shop: `{"kind": …, "value": …}`. Without a value
--   the flow does not run and says so, so a definition can move to another shop without the addresses of the first.
-- * Definitions stored before stay as they are written and run as before; the next save names their values.
-- * Compatibility: the previous release does not read the table. While both serve, it takes a name in a definition the new
--   release saved for the value itself, so such a condition does not match there and an app refuses such an address.
CREATE TABLE IF NOT EXISTS public.automation_inputs (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT automation_inputs_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT automation_inputs_data_chk CHECK (jsonb_typeof(data) = 'object' AND data ? 'kind')
);

ALTER TABLE ONLY public.automation_inputs FORCE ROW LEVEL SECURITY;
ALTER TABLE public.automation_inputs ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS authenticated_scope ON public.automation_inputs;
CREATE POLICY authenticated_scope ON public.automation_inputs AS RESTRICTIVE
    USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))
    WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.automation_inputs;
CREATE POLICY core_tenant_scope ON public.automation_inputs
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

DROP TRIGGER IF EXISTS history_before ON public.automation_inputs;
CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.automation_inputs
    FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('input', 'id');
DROP TRIGGER IF EXISTS history_after ON public.automation_inputs;
CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.automation_inputs
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('input', 'id');
