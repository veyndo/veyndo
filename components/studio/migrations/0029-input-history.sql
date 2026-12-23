-- Expand migration 0029 (studio): versions of the named inputs of flows and rules.
--
-- * `entity_history_snapshot` reads an input like the other automation records, so every change of a value keeps who made
--   it, and an earlier value can be restored.
-- * Compatibility: the function answers every kind the previous release asks for as before.
CREATE OR REPLACE FUNCTION public.entity_history_snapshot(kind text, t text, k text) RETURNS jsonb
    LANGUAGE plpgsql
    AS $$
DECLARE s jsonb;
BEGIN
 IF kind='role' THEN SELECT to_jsonb(r)-'tenant' INTO s FROM workspace_roles r WHERE tenant=t AND id=k; RETURN s; END IF;
 IF kind='input' THEN SELECT to_jsonb(r)-'tenant' INTO s FROM automation_inputs r WHERE tenant=t AND id=k; RETURN s; END IF;
 RETURN entity_history_snapshot_before_roles(kind,t,k);
END $$;
