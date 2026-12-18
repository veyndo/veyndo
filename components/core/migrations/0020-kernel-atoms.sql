-- Expand migration 0020 (core): Add the 18 authoritative 7-atom microkernel tables,
-- deferred ledger conservation trigger, append-only ledger guards, and forced tenant RLS.
-- Compatibility: new additive tables only; existing commerce paths keep serving cleanly.

-- Atom 1: Principal & Mandate
CREATE TABLE IF NOT EXISTS public.kernel_principals (
    tenant text NOT NULL,
    id text NOT NULL,
    party_ref text NOT NULL,
    display_kind text DEFAULT 'external' NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_principals_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_principals_party_ref_uniq UNIQUE (tenant, party_ref)
);

CREATE TABLE IF NOT EXISTS public.kernel_mandates (
    tenant text NOT NULL,
    id text NOT NULL,
    principal_id text NOT NULL,
    role text NOT NULL,
    scope jsonb DEFAULT '{}'::jsonb NOT NULL,
    delegated_from text,
    approval_threshold_minor bigint,
    budget_ceiling_minor bigint,
    budget_unit text,
    spent_minor bigint DEFAULT 0 NOT NULL,
    expires_at timestamp with time zone,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_mandates_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_mandates_principal_fk FOREIGN KEY (tenant, principal_id)
        REFERENCES public.kernel_principals(tenant, id) ON DELETE CASCADE,
    CONSTRAINT kernel_mandates_nonneg_spent CHECK (spent_minor >= 0)
);

-- Atom 2: Scarcity & Allocation
CREATE TABLE IF NOT EXISTS public.kernel_resource_pools (
    tenant text NOT NULL,
    id text NOT NULL,
    owner text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    capacity bigint NOT NULL,
    unit text DEFAULT 'unit' NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_resource_pools_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_resource_pools_ref_uniq UNIQUE (tenant, owner, kind, resource_id),
    CONSTRAINT kernel_resource_pools_nonneg_cap CHECK (capacity >= 0)
);

CREATE TABLE IF NOT EXISTS public.kernel_allocations (
    tenant text NOT NULL,
    id text NOT NULL,
    pool_id text NOT NULL,
    holder_principal_id text NOT NULL,
    agreement_id text,
    state text NOT NULL,
    quantity bigint NOT NULL,
    slot_start timestamp with time zone,
    slot_end timestamp with time zone,
    idempotency_key text NOT NULL,
    expires_at timestamp with time zone,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_allocations_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_allocations_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_allocations_pool_fk FOREIGN KEY (tenant, pool_id)
        REFERENCES public.kernel_resource_pools(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_allocations_principal_fk FOREIGN KEY (tenant, holder_principal_id)
        REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_allocations_state_chk CHECK (state IN ('held', 'committed', 'released')),
    CONSTRAINT kernel_allocations_pos_qty CHECK (quantity > 0),
    CONSTRAINT kernel_allocations_slot_chk CHECK (slot_end IS NULL OR slot_start IS NULL OR slot_end > slot_start)
);

CREATE INDEX IF NOT EXISTS kernel_allocations_active_idx
    ON public.kernel_allocations (tenant, pool_id, state, expires_at);

-- Atom 3: Valuation & Policy Evaluator Registry
CREATE TABLE IF NOT EXISTS public.kernel_evaluator_registry (
    tenant text NOT NULL,
    id text NOT NULL,
    port_id text NOT NULL,
    version text NOT NULL,
    runtime_kind text NOT NULL,
    artifact_digest text NOT NULL,
    unit_schema jsonb DEFAULT '{}'::jsonb NOT NULL,
    status text DEFAULT 'active' NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_evaluator_registry_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_evaluator_registry_port_ver_uniq UNIQUE (tenant, port_id, version),
    CONSTRAINT kernel_evaluator_runtime_chk CHECK (runtime_kind IN ('rust', 'wasm')),
    CONSTRAINT kernel_evaluator_status_chk CHECK (status IN ('active', 'retired'))
);

-- Atom 4: Binding (ModelLock -> Offer -> Quote -> Agreement -> Amendment)
CREATE TABLE IF NOT EXISTS public.kernel_model_locks (
    tenant text NOT NULL,
    id text NOT NULL,
    model_id text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    project_lock_digest text NOT NULL,
    canonical_json jsonb NOT NULL,
    status text DEFAULT 'published' NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_model_locks_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_model_locks_ver_uniq UNIQUE (tenant, model_id, version),
    CONSTRAINT kernel_model_locks_status_chk CHECK (status IN ('published', 'retired'))
);

CREATE TABLE IF NOT EXISTS public.kernel_offers (
    tenant text NOT NULL,
    id text NOT NULL,
    model_lock_id text NOT NULL,
    offer_version integer NOT NULL,
    digest text NOT NULL,
    parameters jsonb DEFAULT '{}'::jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_offers_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_offers_ver_uniq UNIQUE (tenant, id, offer_version),
    CONSTRAINT kernel_offers_model_fk FOREIGN KEY (tenant, model_lock_id)
        REFERENCES public.kernel_model_locks(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_quotes (
    tenant text NOT NULL,
    id text NOT NULL,
    offer_id text NOT NULL,
    offer_version integer NOT NULL,
    principal_id text NOT NULL,
    digest text NOT NULL,
    valuation_output jsonb NOT NULL,
    currency text NOT NULL,
    total_minor bigint NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    consumed boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_quotes_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_quotes_offer_fk FOREIGN KEY (tenant, offer_id, offer_version)
        REFERENCES public.kernel_offers(tenant, id, offer_version) ON DELETE RESTRICT,
    CONSTRAINT kernel_quotes_principal_fk FOREIGN KEY (tenant, principal_id)
        REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_agreements (
    tenant text NOT NULL,
    id text NOT NULL,
    quote_id text NOT NULL,
    offer_id text NOT NULL,
    offer_version integer NOT NULL,
    offer_digest text NOT NULL,
    model_lock_id text NOT NULL,
    model_lock_digest text NOT NULL,
    quote_digest text NOT NULL,
    pinned_provider_digests jsonb DEFAULT '{}'::jsonb NOT NULL,
    agreement_digest text NOT NULL,
    parties jsonb DEFAULT '[]'::jsonb NOT NULL,
    terms jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text DEFAULT 'active' NOT NULL,
    idempotency_key text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_agreements_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_agreements_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_agreements_quote_fk FOREIGN KEY (tenant, quote_id)
        REFERENCES public.kernel_quotes(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_agreements_model_fk FOREIGN KEY (tenant, model_lock_id)
        REFERENCES public.kernel_model_locks(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_amendments (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    amendment_seq integer NOT NULL,
    delta_dag jsonb DEFAULT '{}'::jsonb NOT NULL,
    delta_ledger jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text NOT NULL,
    proposer_principal_id text NOT NULL,
    approved_by_principal_id text,
    digest text NOT NULL,
    idempotency_key text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_amendments_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_amendments_seq_uniq UNIQUE (tenant, agreement_id, amendment_seq),
    CONSTRAINT kernel_amendments_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_amendments_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_amendments_proposer_fk FOREIGN KEY (tenant, proposer_principal_id)
        REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_amendments_state_chk CHECK (state IN ('proposed', 'accepted', 'rejected'))
);

-- Atom 5: Obligation DAG
CREATE TABLE IF NOT EXISTS public.kernel_obligations (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    node_key text NOT NULL,
    debtor_party text NOT NULL,
    creditor_party text NOT NULL,
    type_uri text NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text DEFAULT 'pending' NOT NULL,
    due_at timestamp with time zone,
    trigger_kind text DEFAULT 'manual' NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_obligations_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_obligations_node_uniq UNIQUE (tenant, agreement_id, node_key),
    CONSTRAINT kernel_obligations_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_obligations_state_chk CHECK (state IN ('pending', 'ready', 'satisfied', 'cancelled'))
);

CREATE TABLE IF NOT EXISTS public.kernel_obligation_edges (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    from_node_id text NOT NULL,
    to_node_id text NOT NULL,
    edge_kind text DEFAULT 'precondition' NOT NULL,
    CONSTRAINT kernel_obligation_edges_pkey PRIMARY KEY (tenant, agreement_id, from_node_id, to_node_id),
    CONSTRAINT kernel_obligation_edges_no_self CHECK (from_node_id <> to_node_id),
    CONSTRAINT kernel_obligation_edges_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE CASCADE,
    CONSTRAINT kernel_obligation_edges_from_fk FOREIGN KEY (tenant, from_node_id)
        REFERENCES public.kernel_obligations(tenant, id) ON DELETE CASCADE,
    CONSTRAINT kernel_obligation_edges_to_fk FOREIGN KEY (tenant, to_node_id)
        REFERENCES public.kernel_obligations(tenant, id) ON DELETE CASCADE
);

-- Atom 6: Conserved Ledger
CREATE TABLE IF NOT EXISTS public.kernel_ledger_accounts (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    holder_ref text NOT NULL,
    account_kind text NOT NULL,
    unit text NOT NULL,
    balance_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_ledger_accounts_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_ledger_accounts_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_ledger_transactions (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    idempotency_key text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    reversals_tx_id text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_ledger_transactions_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_ledger_transactions_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_ledger_transactions_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_ledger_entries (
    tenant text NOT NULL,
    id text NOT NULL,
    transaction_id text NOT NULL,
    account_id text NOT NULL,
    unit text NOT NULL,
    debit_minor bigint NOT NULL,
    credit_minor bigint NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_ledger_entries_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_ledger_entries_tx_fk FOREIGN KEY (tenant, transaction_id)
        REFERENCES public.kernel_ledger_transactions(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_ledger_entries_acct_fk FOREIGN KEY (tenant, account_id)
        REFERENCES public.kernel_ledger_accounts(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_ledger_entries_leg_chk CHECK (
        debit_minor >= 0 AND credit_minor >= 0
        AND (debit_minor > 0 OR credit_minor > 0)
        AND NOT (debit_minor > 0 AND credit_minor > 0)
    )
);

CREATE OR REPLACE FUNCTION public.kernel_check_ledger_conservation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_tx_id text;
    v_tenant text;
    v_imbalance record;
BEGIN
    v_tx_id := COALESCE(NEW.transaction_id, OLD.transaction_id);
    v_tenant := COALESCE(NEW.tenant, OLD.tenant);
    SELECT unit, COALESCE(SUM(debit_minor), 0) - COALESCE(SUM(credit_minor), 0) AS diff
      INTO v_imbalance
      FROM public.kernel_ledger_entries
     WHERE tenant = v_tenant AND transaction_id = v_tx_id
     GROUP BY unit
    HAVING COALESCE(SUM(debit_minor), 0) - COALESCE(SUM(credit_minor), 0) <> 0
     LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION 'kernel ledger conservation violation in tx % (unit %, diff %)',
            v_tx_id, v_imbalance.unit, v_imbalance.diff
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_ledger_conservation ON public.kernel_ledger_entries;
CREATE CONSTRAINT TRIGGER trg_kernel_ledger_conservation
    AFTER INSERT OR UPDATE OR DELETE ON public.kernel_ledger_entries
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION public.kernel_check_ledger_conservation();

-- Atom 7: Effect & Attestation
CREATE TABLE IF NOT EXISTS public.kernel_outbox_effects (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    obligation_id text,
    adapter_id text NOT NULL,
    action text NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    idempotency_key text NOT NULL,
    state text DEFAULT 'pending' NOT NULL,
    external_ref text,
    attempts integer DEFAULT 0 NOT NULL,
    last_error text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_outbox_effects_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_outbox_effects_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_outbox_effects_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_outbox_effects_obligation_fk FOREIGN KEY (tenant, obligation_id)
        REFERENCES public.kernel_obligations(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_outbox_effects_state_chk CHECK (
        state IN ('pending', 'dispatched', 'confirmed', 'failed', 'awaiting_reconciliation', 'unknown')
    )
);

CREATE TABLE IF NOT EXISTS public.kernel_attestations (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    obligation_id text NOT NULL,
    attester_principal_id text NOT NULL,
    attestation_type text NOT NULL,
    proof_digest text NOT NULL,
    evidence jsonb DEFAULT '{}'::jsonb NOT NULL,
    idempotency_key text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_attestations_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_attestations_idem_uniq UNIQUE (tenant, idempotency_key),
    CONSTRAINT kernel_attestations_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_attestations_obligation_fk FOREIGN KEY (tenant, obligation_id)
        REFERENCES public.kernel_obligations(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_attestations_principal_fk FOREIGN KEY (tenant, attester_principal_id)
        REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.kernel_meter_readings (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    period_key text NOT NULL,
    meter_key text NOT NULL,
    quantity bigint NOT NULL,
    unit text NOT NULL,
    idempotency_key text NOT NULL,
    recorded_at timestamp with time zone DEFAULT now() NOT NULL,
    period_closed boolean DEFAULT false NOT NULL,
    CONSTRAINT kernel_meter_readings_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_meter_readings_idem_uniq UNIQUE (tenant, agreement_id, period_key, idempotency_key),
    CONSTRAINT kernel_meter_readings_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_meter_readings_nonneg CHECK (quantity >= 0)
);

CREATE OR REPLACE FUNCTION public.kernel_reject_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_ledger_tx_immutable ON public.kernel_ledger_transactions;
CREATE TRIGGER trg_kernel_ledger_tx_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_ledger_transactions
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

DROP TRIGGER IF EXISTS trg_kernel_ledger_entries_immutable ON public.kernel_ledger_entries;
CREATE TRIGGER trg_kernel_ledger_entries_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_ledger_entries
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

DROP TRIGGER IF EXISTS trg_kernel_attestations_immutable ON public.kernel_attestations;
CREATE TRIGGER trg_kernel_attestations_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_attestations
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

-- Forced tenant RLS matching core_tenant_scope + authenticated_scope
DO $$
DECLARE
    tbl text;
BEGIN
    FOREACH tbl IN ARRAY ARRAY[
        'kernel_principals',
        'kernel_mandates',
        'kernel_resource_pools',
        'kernel_allocations',
        'kernel_evaluator_registry',
        'kernel_model_locks',
        'kernel_offers',
        'kernel_quotes',
        'kernel_agreements',
        'kernel_amendments',
        'kernel_obligations',
        'kernel_obligation_edges',
        'kernel_ledger_accounts',
        'kernel_ledger_transactions',
        'kernel_ledger_entries',
        'kernel_outbox_effects',
        'kernel_attestations',
        'kernel_meter_readings'
    ]
    LOOP
        EXECUTE format('ALTER TABLE ONLY public.%I FORCE ROW LEVEL SECURITY', tbl);
        EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format('DROP POLICY IF EXISTS authenticated_scope ON public.%I', tbl);
        EXECUTE format(
            'CREATE POLICY authenticated_scope ON public.%I AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> ''system''::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> ''tenant''::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> ''system''::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> ''tenant''::text)))))',
            tbl
        );
        EXECUTE format('DROP POLICY IF EXISTS core_tenant_scope ON public.%I', tbl);
        EXECUTE format(
            'CREATE POLICY core_tenant_scope ON public.%I USING (((current_setting(''rac.system''::text, true) = ''on''::text) OR (tenant = NULLIF(current_setting(''rac.tenant''::text, true), ''''::text)))) WITH CHECK (((current_setting(''rac.system''::text, true) = ''on''::text) OR (tenant = NULLIF(current_setting(''rac.tenant''::text, true), ''''::text))))',
            tbl
        );
    END LOOP;
END
$$;
