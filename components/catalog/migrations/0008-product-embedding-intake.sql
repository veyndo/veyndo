-- Product embedding intake per statement (expand, R3 bulk writes).
--
-- The row trigger `cognitive_product_intake` queued one embedding job per inserted or changed
-- product row with its own upsert. `cognitive_products_changed()` (intelligence/0007) queues the
-- jobs of a whole statement at once from its transition tables, with the same rule: every
-- inserted product, and an updated product only when its name, description or category changed.
-- A bulk catalogue write of 500 products now costs one queue statement instead of 500.
-- Compatibility: both releases write products the same way; only the trigger changes.
DROP TRIGGER IF EXISTS cognitive_product_intake ON public.products;

DROP TRIGGER IF EXISTS cognitive_product_insert ON public.products;

DROP TRIGGER IF EXISTS cognitive_product_update ON public.products;

CREATE TRIGGER cognitive_product_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS changed_new FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_products_changed();

CREATE TRIGGER cognitive_product_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS changed_old NEW TABLE AS changed_new FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_products_changed();
