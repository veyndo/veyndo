-- veyndo:no-transaction
-- What partners owe back after their payout, and one rule for the shares that are paid out (expand).
--
-- * `owed_back` holds, by partner, what refunds took from a share after it was paid out. The kernel's account of the partner
--   states the same amount for an order with an agreement.
-- * `settlement_paid_parties` decides for every query who gets money of a split: everybody with a share, but not the shop, whose
--   part (`platform`) is its own. `BeneficiaryShare::is_paid_out` is the same rule for the server.
-- * `settlement_split_state` gives a split its state. `open`: a share still waits to be paid out. `to_recover`: a partner was
--   paid and refunds took from the share afterwards. `refunded`: refunds took back all that waited. `released`: everybody has
--   what they get.
-- * The functions read only what they are given, so every login that may read a split may ask them. They contain no query of
--   their own and become part of the statement that asks.
-- * Compatibility: the previous release leaves `owed_back` empty. A split it refunds in full after a payout is `to_recover` all
--   the same, without the amount, because nobody is paid from a split that is refunded in full. Contract: none.
ALTER TABLE public.order_settlement_splits ADD COLUMN IF NOT EXISTS owed_back jsonb DEFAULT '{}'::jsonb NOT NULL;
-- veyndo:step
CREATE OR REPLACE FUNCTION public.settlement_paid_parties(shares jsonb) RETURNS jsonb
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT jsonb_path_query_array(shares, '$[*] ? (@.shareMinor > 0 && !(@.role == "platform")).partyId') $$;

CREATE OR REPLACE FUNCTION public.settlement_split_state(gross_minor bigint, refunded_minor bigint, shares jsonb,
    released_parties jsonb, owed_back jsonb) RETURNS text
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT CASE
        WHEN refunded_minor < gross_minor AND NOT released_parties @> public.settlement_paid_parties(shares) THEN 'open'
        WHEN jsonb_path_exists(owed_back, '$.* ? (@ > 0)') THEN 'to_recover'
        WHEN refunded_minor >= gross_minor AND jsonb_path_exists(released_parties, '$[*] ? (@ == $paid[*])',
            jsonb_set('{}', '{paid}', public.settlement_paid_parties(shares))) THEN 'to_recover'
        WHEN NOT released_parties @> public.settlement_paid_parties(shares) THEN 'refunded'
        ELSE 'released' END $$;
