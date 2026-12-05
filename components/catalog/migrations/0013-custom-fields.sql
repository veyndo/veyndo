-- veyndo:no-transaction
-- Custom field values on products, variants and categories (expand, R5 extensibility).
-- `custom` holds `{"type": <custom type id>, "fields": {...}, "revision": n}`, validated against the
-- type (core/0013) by `veyndo_core::custom_fields` before every write. NULL means no custom type.
-- Writing it never changes the product's `revision`, so the content clock, stock CAS and editors
-- are unaffected; the listing and feed statement triggers still mark the product, so indexed
-- public fields reach the storefront listing facets. The GIN index (jsonb_path_ops) answers the
-- exact `custom @> {...}` filters of indexed fields. Nullable columns without defaults are
-- metadata-only; the indexes build CONCURRENTLY in their own steps. Contract: none.
ALTER TABLE public.products ADD COLUMN IF NOT EXISTS custom jsonb;
-- veyndo:step
ALTER TABLE public.categories ADD COLUMN IF NOT EXISTS custom jsonb;
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'products_custom' AND NOT i.indisvalid) THEN DROP INDEX public.products_custom; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS products_custom ON public.products USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'categories_custom' AND NOT i.indisvalid) THEN DROP INDEX public.categories_custom; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS categories_custom ON public.categories USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);
