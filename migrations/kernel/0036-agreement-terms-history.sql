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
    ALTER TABLE public.kernel_state_events VALIDATE CONSTRAINT kernel_state_events_kind_chk;
END
$$;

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
