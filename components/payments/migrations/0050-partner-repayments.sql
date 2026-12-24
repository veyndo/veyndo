-- veyndo:no-transaction
-- What partners paid back to the shop, and what was set off against a later payout (expand).
--
-- * `order_settlement_repayments` holds one row for each amount that came back from a partner of a split, with the person who
--   recorded it. `set_off_against` names the split whose payout it was deducted from; without it the partner paid the money
--   back. `owed_back` of the split stays the one place that says what is still owed: both are written in one transaction.
-- * A partner who paid everything back stays in `owed_back` with 0. That tells a split whose refund in full was settled from
--   one whose refund the release before 0049 recorded without the amount.
-- * An amount below 0 in `owed_back` is money the shop owes a partner it paid already: the buyer's money came again after the
--   partner had paid it back.
-- * `settlement_split_state` says so. `open`: a share still waits to be paid out, or a partner gets money again.
--   `to_recover`: a partner still owes. `refunded`: refunds took back everything, and nobody holds any of it.
-- * `order_settlement_splits_owed` finds what a partner owes in other orders when a payout is released.
-- * Compatibility: the previous release neither reads nor writes the table. It reads a 0 in `owed_back` as nothing owed and
--   shows a split that was refunded in full as `to_recover` without an amount, as it does today. Contract: none.
CREATE TABLE IF NOT EXISTS public.order_settlement_repayments (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    party_id text NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    amount_minor bigint NOT NULL,
    reference text,
    set_off_against text,
    recorded_by text NOT NULL,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT order_settlement_repayments_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT order_settlement_repayments_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT order_settlement_repayments_split_fkey FOREIGN KEY (tenant, order_id) REFERENCES public.order_settlement_splits(tenant, order_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS order_settlement_repayments_split ON public.order_settlement_repayments USING btree (tenant, order_id, party_id, recorded_at DESC);

CREATE INDEX IF NOT EXISTS order_settlement_repayments_against ON public.order_settlement_repayments USING btree (tenant, set_off_against, party_id) WHERE set_off_against IS NOT NULL;

ALTER TABLE ONLY public.order_settlement_repayments FORCE ROW LEVEL SECURITY;

ALTER TABLE public.order_settlement_repayments ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.order_settlement_repayments;
CREATE POLICY authenticated_scope ON public.order_settlement_repayments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.order_settlement_repayments;
CREATE POLICY core_tenant_scope ON public.order_settlement_repayments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
-- veyndo:step
CREATE OR REPLACE FUNCTION public.settlement_split_state(gross_minor bigint, refunded_minor bigint, shares jsonb,
    released_parties jsonb, owed_back jsonb) RETURNS text
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT CASE
        WHEN refunded_minor < gross_minor AND (NOT released_parties @> public.settlement_paid_parties(shares)
            OR jsonb_path_exists(owed_back, '$.* ? (@ < 0)')) THEN 'open'
        WHEN jsonb_path_exists(owed_back, '$.* ? (@ > 0)') THEN 'to_recover'
        WHEN refunded_minor >= gross_minor AND jsonb_path_exists(released_parties, '$[*] ? (@ == $paid[*] && !(@ == $known[*]))',
            jsonb_build_object('paid', public.settlement_paid_parties(shares),
                'known', jsonb_path_query_array(owed_back, '$.keyvalue().key'))) THEN 'to_recover'
        WHEN refunded_minor >= gross_minor AND jsonb_path_exists(released_parties, '$[*] ? (@ == $paid[*])',
            jsonb_build_object('paid', public.settlement_paid_parties(shares))) THEN 'refunded'
        WHEN NOT released_parties @> public.settlement_paid_parties(shares) THEN 'refunded'
        ELSE 'released' END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_settlement_splits_owed ON public.order_settlement_splits USING btree (tenant, created_at, order_id) WHERE jsonb_path_exists(owed_back, '$.* ? (@ > 0)');
