-- veyndo:no-transaction
-- Completed carts without a second copy of their order (expand, R3 storage).
--
-- At checkout the cart document receives the whole order (`data.order`, which itself contains the
-- priced cart), and every order change rewrote that copy. On dataset L a completed cart was
-- ≈9.5 KB, ≈8.8 KB of it the order copy, the same document `orders.data` holds.
-- * The checkout worker compacts completed carts older than a day in bounded batches: the order
--   copy becomes `{"id":…,"compact":true}`. Everything else in the cart (items, contact, channel,
--   session, checkout state) stays, so renewals, reports and payments read it as before. A cart is
--   compacted only while its order row exists; the batch condition makes it resumable.
-- * `cart_document()` restores the order from `orders.data` whenever a cart is read, so every
--   consumer of the completed cart (projection, POS, UCP/ACP, handoffs) sees the same document.
-- * Order changes no longer rewrite the copy of a compacted cart (`orders` store).
-- Compatibility: the previous release reads `data.order` directly; carts younger than a day are
-- never compacted, so order confirmations it serves during a rolling deploy are unaffected.
-- Contract: none.
CREATE OR REPLACE FUNCTION public.cart_document(p_tenant text, p_status text, p_data jsonb) RETURNS jsonb
    LANGUAGE sql STABLE
    AS $$
SELECT CASE WHEN p_status='completed' AND p_data->'order'->>'compact'='true'
 THEN jsonb_set(p_data,'{order}',coalesce((SELECT o.data FROM public.orders o WHERE o.tenant=p_tenant AND o.id=p_data->'order'->>'id'),p_data->'order'))
 ELSE p_data END
$$;
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'carts_completed_with_order' AND NOT i.indisvalid) THEN DROP INDEX public.carts_completed_with_order; END IF; END $$;
-- veyndo:step
-- Completed carts that still hold a full order copy, oldest first: the compaction batch.
CREATE INDEX CONCURRENTLY IF NOT EXISTS carts_completed_with_order ON public.carts USING btree (created_at) WHERE ((status = 'completed'::text) AND ((data -> 'order'::text) ? 'cart'::text));
