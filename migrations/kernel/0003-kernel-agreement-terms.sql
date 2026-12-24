-- Standalone kernel migration 0003: agreed terms stay fixed, amended terms are appended.
-- Same objects as components/core/migrations/0026-kernel-agreement-terms.sql, with the standalone tenant policy.
-- An agreement carries its terms (`kernel_agreements.terms`) and its obligations their due date from the
-- commit on. An empty object marks an agreement from before that rule.
CREATE OR REPLACE FUNCTION public.kernel_guard_agreed_terms()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'agreed terms and due dates are fixed when the agreement is committed'
        USING ERRCODE = 'check_violation';
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_agreements_terms_fixed ON public.kernel_agreements;
CREATE TRIGGER trg_kernel_agreements_terms_fixed
    BEFORE UPDATE ON public.kernel_agreements
    FOR EACH ROW WHEN (OLD.terms IS DISTINCT FROM NEW.terms)
    EXECUTE FUNCTION public.kernel_guard_agreed_terms();

DROP TRIGGER IF EXISTS trg_kernel_obligations_due_fixed ON public.kernel_obligations;
CREATE TRIGGER trg_kernel_obligations_due_fixed
    BEFORE UPDATE ON public.kernel_obligations
    FOR EACH ROW WHEN (OLD.due_at IS DISTINCT FROM NEW.due_at)
    EXECUTE FUNCTION public.kernel_guard_agreed_terms();

-- Terms an accepted amendment put in force. They count for periods that begin at `effective_from` or later.
CREATE TABLE IF NOT EXISTS public.kernel_agreement_terms (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    terms_seq integer NOT NULL,
    amendment_id text NOT NULL,
    terms jsonb NOT NULL,
    effective_from timestamp with time zone DEFAULT now() NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_agreement_terms_pkey PRIMARY KEY (tenant, agreement_id, terms_seq),
    CONSTRAINT kernel_agreement_terms_amendment_uniq UNIQUE (tenant, amendment_id),
    CONSTRAINT kernel_agreement_terms_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id),
    CONSTRAINT kernel_agreement_terms_amendment_fk FOREIGN KEY (tenant, amendment_id)
        REFERENCES public.kernel_amendments(tenant, id),
    CONSTRAINT kernel_agreement_terms_seq_chk CHECK (terms_seq > 0),
    CONSTRAINT kernel_agreement_terms_terms_chk CHECK (jsonb_typeof(terms) = 'object' AND terms ? 'positions')
);

DROP TRIGGER IF EXISTS trg_kernel_agreement_terms_immutable ON public.kernel_agreement_terms;
CREATE TRIGGER trg_kernel_agreement_terms_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_agreement_terms
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

ALTER TABLE ONLY public.kernel_agreement_terms FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_agreement_terms ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS kernel_tenant_scope ON public.kernel_agreement_terms;
CREATE POLICY kernel_tenant_scope ON public.kernel_agreement_terms
    USING ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')))
    WITH CHECK ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')));
