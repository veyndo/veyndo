-- veyndo:no-transaction
-- Order search indexes (expand, R1 hot paths). Studio's order search matched every order of a
-- shop with `strpos` over its JSON document: 11 s on 200,000 orders. The list now narrows the
-- orders first through these indexes and keeps the exact predicate (store/order_list.rs):
-- * `order_search_text`: trigram index on the order-side search text (number, order email,
--   names, billing name), the same expression the list's candidate query uses.
-- * `order_without_email`: the orders without an order email, whose email the list takes from
--   the cart; they stay candidates because the trigram index cannot see the cart.
-- * `order_guest_contact_text`: guest-order contact text for Studio's customer directory search.
-- Built CONCURRENTLY, each in its own step, so checkout keeps writing orders while they build;
-- a step first drops an INVALID leftover of an interrupted build. Contract: none.
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'order_search_text' AND NOT i.indisvalid) THEN DROP INDEX public.order_search_text; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_search_text ON public.orders USING gin (lower(((((((((((COALESCE((data ->> 'orderNumber'::text), ''::text) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'email'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'firstName'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'lastName'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'billingAddress'::text) ->> 'name'::text), ''::text))) public.gin_trgm_ops);
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'order_without_email' AND NOT i.indisvalid) THEN DROP INDEX public.order_without_email; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_without_email ON public.orders USING btree (tenant, id) WHERE (((data -> 'orderCustomer'::text) ->> 'email'::text) IS NULL);
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'order_guest_contact_text' AND NOT i.indisvalid) THEN DROP INDEX public.order_guest_contact_text; END IF; END $$;
-- veyndo:step
-- Guest contacts of Studio's customer directory: email, name and company of guest orders, the
-- text its search compares (studio/src/store/customer_directory_default.sql).
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_guest_contact_text ON public.orders USING gin (lower(((((COALESCE(((data -> 'orderCustomer'::text) ->> 'email'::text), ''::text) || ' '::text) || COALESCE((((CASE WHEN (jsonb_typeof((data -> 'billingAddress'::text)) = 'object'::text) THEN (data -> 'billingAddress'::text) ELSE '{}'::jsonb END) || (data -> 'orderCustomer'::text)) ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'billingAddress'::text) ->> 'company'::text), ''::text))) public.gin_trgm_ops) WHERE (((data -> 'orderCustomer'::text) ->> 'guest'::text) = 'true'::text);
