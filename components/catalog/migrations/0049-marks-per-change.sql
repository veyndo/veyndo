-- veyndo:no-transaction
-- Every transaction that changes a product leaves a mark of its own for the storefront listing and the product feeds (expand).
--
-- * A mark carries the transaction that wrote it. A worker takes the marks it sees and reads the product after that, so it has
--   what those transactions wrote; the mark of a change that is still open stays and brings the worker back once it is committed.
-- * `ON CONFLICT DO NOTHING` in the triggers meets marks of the same transaction only: a transaction marks a product once
--   however many statements it has, and no writer waits for the mark of another one.
-- * Each queue is changed in a step of its own, so nobody waits for both. The tables hold what the workers have not taken
--   yet; the marks in them count as written by the step.
-- * Compatibility: the previous release writes its marks through the same triggers, and its workers remove every mark they
--   see of the products they take. Contract: none.
ALTER TABLE public.storefront_listing_dirty
    ADD COLUMN IF NOT EXISTS writer xid8 DEFAULT pg_current_xact_id() NOT NULL,
    DROP CONSTRAINT IF EXISTS storefront_listing_dirty_pkey,
    ADD CONSTRAINT storefront_listing_dirty_pkey PRIMARY KEY (tenant, product_id, writer);
-- veyndo:step
ALTER TABLE public.product_feed_dirty
    ADD COLUMN IF NOT EXISTS writer xid8 DEFAULT pg_current_xact_id() NOT NULL,
    DROP CONSTRAINT IF EXISTS product_feed_dirty_pkey,
    ADD CONSTRAINT product_feed_dirty_pkey PRIMARY KEY (tenant, product_id, writer);
