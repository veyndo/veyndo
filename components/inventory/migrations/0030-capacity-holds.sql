-- veyndo:no-transaction
-- A window held for a visitor belongs to a cart and ends after a day (expand).
-- `cart_id` names the cart, `visitor` is a digest that counts the holds of one visitor and is cleared when the hold ends.
-- `expires_at` counts as long as no order has the window. The previous release writes none of the three columns: the
-- default ends what it books without an order after a day, and it ignores the end itself, which only makes it more careful.
ALTER TABLE public.capacity_allocations
    ADD COLUMN IF NOT EXISTS cart_id text,
    ADD COLUMN IF NOT EXISTS visitor text,
    ADD COLUMN IF NOT EXISTS expires_at timestamp with time zone DEFAULT (now() + '24:00:00'::interval);

-- Windows without an order from before: an ID the shop chose names a time the shop blocked itself, which has no end of
-- its own; every other one was held for a visitor and gets the day counted from when it was made.
UPDATE public.capacity_allocations
SET expires_at = CASE WHEN id ~ '^[0-9a-f]{32}$' THEN created_at + '24:00:00'::interval END
WHERE order_id IS NULL AND state <> 'released';
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_cart ON public.capacity_allocations USING btree (tenant, cart_id) WHERE cart_id IS NOT NULL AND state <> 'released';
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_visitor ON public.capacity_allocations USING btree (tenant, visitor) WHERE visitor IS NOT NULL;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_expiry ON public.capacity_allocations USING btree (expires_at) WHERE order_id IS NULL AND state <> 'released';
