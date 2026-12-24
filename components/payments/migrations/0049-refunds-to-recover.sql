-- veyndo:no-transaction
-- What partners owe back after their payout, and one rule for the shares that are paid out (expand).
--
-- * `owed_back` holds, by partner, what refunds took from a share after it was paid out. The kernel's account of the partner
--   states the same amount for an order with an agreement.
-- * `settlement_share_is_paid_out` decides for every query which shares are money for somebody else. `BeneficiaryShare::is_paid_out`
--   is the same rule for the server.
-- * `settlement_split_states` gives each split its state. `open`: a share still waits to be paid out. `to_recover`: a partner
--   was paid and refunds took from the share afterwards. `refunded`: refunds took back all that waited. `released`: everybody has
--   what they get.
-- * Compatibility: the previous release leaves `owed_back` empty. A split it refunds in full after a payout is `to_recover` all
--   the same, without the amount, because nobody is paid from a split that is refunded in full. Contract: none.
ALTER TABLE public.order_settlement_splits ADD COLUMN IF NOT EXISTS owed_back jsonb DEFAULT '{}'::jsonb NOT NULL;
-- veyndo:step
CREATE OR REPLACE FUNCTION public.settlement_share_is_paid_out(share jsonb) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT (share->>'shareMinor')::bigint > 0 AND share->>'role' IS DISTINCT FROM 'platform' $$;

CREATE OR REPLACE VIEW public.settlement_split_states WITH (security_invoker='true') AS
 SELECT s.tenant, s.order_id, s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor, s.owed_back,
    s.revision, s.created_at,
        CASE
            WHEN s.refunded_minor < s.gross_minor AND EXISTS (SELECT 1 FROM jsonb_array_elements(s.shares) h
              WHERE public.settlement_share_is_paid_out(h.value) AND NOT s.released_parties ? (h.value->>'partyId')) THEN 'open'
            WHEN EXISTS (SELECT 1 FROM jsonb_each_text(s.owed_back) o WHERE o.value::bigint > 0) THEN 'to_recover'
            WHEN s.refunded_minor >= s.gross_minor AND EXISTS (SELECT 1 FROM jsonb_array_elements(s.shares) h
              WHERE public.settlement_share_is_paid_out(h.value) AND s.released_parties ? (h.value->>'partyId')) THEN 'to_recover'
            WHEN EXISTS (SELECT 1 FROM jsonb_array_elements(s.shares) h
              WHERE public.settlement_share_is_paid_out(h.value) AND NOT s.released_parties ? (h.value->>'partyId')) THEN 'refunded'
            ELSE 'released'
        END AS state
   FROM public.order_settlement_splits s;
