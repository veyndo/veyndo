-- veyndo:no-transaction
-- The names an agreement is found by, with the model it follows (expand).
--
-- * A record of an order, and a metered period, carries a name and no agreement. The model a list filters by was read
--   through the idempotency key of the agreement, which spells that name in several ways. This table keeps one row per
--   name, so a list of many thousand records joins it once.
-- * `rank` says how directly the agreement carries the name: 0 the agreement an order was placed with, 1 one bound
--   under exactly that name, 2 the agreement of a subscription, 3 the id of the agreement. The most direct one keeps a
--   name that several could answer to; between equals the first id does.
-- * An agreement never changes its key or its model, so one trigger on its insert is enough. The previous release writes
--   agreements too; the trigger covers them. The backfill follows in batches of 5000 agreements;
--   both decide by the same rule who keeps a name, so their order does not matter.
-- * The previous release never reads the table. Contract: none needed.
CREATE TABLE IF NOT EXISTS public.kernel_agreement_names (
    tenant text NOT NULL,
    name text NOT NULL,
    agreement_id text NOT NULL,
    model_id text NOT NULL,
    rank smallint NOT NULL,
    CONSTRAINT kernel_agreement_names_pkey PRIMARY KEY (tenant, name),
    CONSTRAINT kernel_agreement_names_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE CASCADE,
    CONSTRAINT kernel_agreement_names_rank_check CHECK (((rank >= 0) AND (rank <= 3)))
);

CREATE INDEX IF NOT EXISTS kernel_agreement_names_agreement ON public.kernel_agreement_names USING btree (tenant, agreement_id);
-- The names of orders alone, with the model in the index, so a list reads no table page for it.
CREATE INDEX IF NOT EXISTS kernel_agreement_names_order ON public.kernel_agreement_names USING btree (tenant, name) INCLUDE (model_id) WHERE (rank <= 1);

ALTER TABLE ONLY public.kernel_agreement_names FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_agreement_names ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS authenticated_scope ON public.kernel_agreement_names;
CREATE POLICY authenticated_scope ON public.kernel_agreement_names AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.kernel_agreement_names;
CREATE POLICY core_tenant_scope ON public.kernel_agreement_names USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE OR REPLACE FUNCTION public.kernel_names_of_agreement(p_id text, p_key text) RETURNS TABLE(name text, rank smallint)
    LANGUAGE sql IMMUTABLE
    AS $$
 SELECT DISTINCT ON (n.name) n.name, n.rank FROM (
  SELECT CASE WHEN starts_with(p_key, 'checkout:order:') THEN substr(p_key, 16)
              WHEN starts_with(p_key, 'subscription:') THEN substr(p_key, 14) ELSE p_key END AS name,
         (CASE WHEN starts_with(p_key, 'checkout:order:') THEN 0 WHEN starts_with(p_key, 'subscription:') THEN 2 ELSE 1 END)::smallint AS rank
  UNION ALL SELECT p_id, 3::smallint
  UNION ALL SELECT 'agr_' || substr(p_key, 16), 3::smallint WHERE starts_with(p_key, 'checkout:order:')
 ) n WHERE n.name <> '' ORDER BY n.name, n.rank
$$;

-- It writes with the rights of its owner: the release that still serves during the migrations has none on this table yet.
CREATE OR REPLACE FUNCTION public.kernel_keep_agreement_names() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 INSERT INTO public.kernel_agreement_names AS k(tenant, name, agreement_id, model_id, rank)
 SELECT NEW.tenant, n.name, NEW.id, split_part(NEW.model_lock_id, '@', 1), n.rank
 FROM public.kernel_names_of_agreement(NEW.id, NEW.idempotency_key) n
 ON CONFLICT (tenant, name) DO UPDATE SET agreement_id = EXCLUDED.agreement_id, model_id = EXCLUDED.model_id, rank = EXCLUDED.rank
 WHERE (EXCLUDED.rank, EXCLUDED.agreement_id) < (k.rank, k.agreement_id);
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS kernel_agreements_names ON public.kernel_agreements;
CREATE TRIGGER kernel_agreements_names AFTER INSERT ON public.kernel_agreements FOR EACH ROW EXECUTE FUNCTION public.kernel_keep_agreement_names();
-- veyndo:step
DO $$
DECLARE
    shop text := '';
    agreement text := '';
BEGIN
    LOOP
        WITH batch AS MATERIALIZED (
            SELECT a.tenant, a.id, a.idempotency_key, a.model_lock_id FROM public.kernel_agreements a
            WHERE (a.tenant, a.id) > (shop, agreement) ORDER BY a.tenant, a.id LIMIT 5000),
        named AS (
            INSERT INTO public.kernel_agreement_names AS k(tenant, name, agreement_id, model_id, rank)
            SELECT DISTINCT ON (b.tenant, n.name) b.tenant, n.name, b.id, split_part(b.model_lock_id, '@', 1), n.rank
            FROM batch b CROSS JOIN LATERAL public.kernel_names_of_agreement(b.id, b.idempotency_key) n
            ORDER BY b.tenant, n.name, n.rank, b.id
            ON CONFLICT (tenant, name) DO UPDATE SET agreement_id = EXCLUDED.agreement_id, model_id = EXCLUDED.model_id, rank = EXCLUDED.rank
            WHERE (EXCLUDED.rank, EXCLUDED.agreement_id) < (k.rank, k.agreement_id))
        SELECT b.tenant, b.id INTO shop, agreement FROM batch b ORDER BY b.tenant DESC, b.id DESC LIMIT 1;
        COMMIT;
        EXIT WHEN shop IS NULL;
    END LOOP;
END
$$;
-- veyndo:step
-- The history of the terms an accepted amendment puts in force (expand).
--
-- * `kernel_state_events` learns the kind `agreement_terms`; the amendment names the row. Every kind another migration
--   added stays.
-- * The rows are written once and never change, so one trigger on their insert is the whole history. The previous
--   release writes them too; the trigger covers it, and rows from before get one opening event. The previous release
--   reads the history by kind and never meets the new one. Contract: none needed.
DO $$
DECLARE
    kinds text;
BEGIN
    SELECT string_agg(quote_literal(k), ', ' ORDER BY k) INTO kinds
    FROM (
        SELECT found.kind[1]
        FROM pg_constraint c, LATERAL regexp_matches(pg_get_constraintdef(c.oid), '''([a-z_]+)''', 'g') AS found(kind)
        WHERE c.conrelid = 'public.kernel_state_events'::regclass AND c.conname = 'kernel_state_events_kind_chk'
        UNION SELECT 'agreement_terms'
    ) AS admitted(k);
    ALTER TABLE public.kernel_state_events DROP CONSTRAINT IF EXISTS kernel_state_events_kind_chk;
    EXECUTE format('ALTER TABLE public.kernel_state_events ADD CONSTRAINT kernel_state_events_kind_chk CHECK (entity_kind IN (%s)) NOT VALID', kinds);
END
$$;
-- veyndo:step
ALTER TABLE public.kernel_state_events VALIDATE CONSTRAINT kernel_state_events_kind_chk;
-- veyndo:step

CREATE OR REPLACE FUNCTION public.kernel_record_amended_terms() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, agreement_id, event_type, payload)
 VALUES (NEW.tenant, 'agreement_terms', NEW.amendment_id, NEW.agreement_id, 'terms.amended', to_jsonb(NEW));
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS kernel_agreement_terms_history ON public.kernel_agreement_terms;
CREATE TRIGGER kernel_agreement_terms_history AFTER INSERT ON public.kernel_agreement_terms FOR EACH ROW EXECUTE FUNCTION public.kernel_record_amended_terms();

INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, payload)
SELECT t.tenant, 'agreement_terms', t.amendment_id, t.agreement_id, 'baseline', to_jsonb(t)
FROM public.kernel_agreement_terms t
WHERE NOT EXISTS (
    SELECT 1 FROM public.kernel_state_events e
    WHERE e.tenant = t.tenant AND e.entity_kind = 'agreement_terms' AND e.entity_id = t.amendment_id
);
