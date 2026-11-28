-- Named record versions (expand). A merchant can name a stored version of an app record (for example
-- a shop page) to find, restore or compare it later. A nullable column the previous release never
-- reads; length and count limits are enforced by the writer, constraints follow in a later release.
ALTER TABLE public.app_record_versions ADD COLUMN label text;
