-- How many steps of a catalogue import failed in a row (expand): a worker that counts them can end an import that never
-- gets further, with its reason. Compatibility: the previous release never reads the column and leaves it at its default.
-- Contract: none.
ALTER TABLE public.catalog_imports ADD COLUMN IF NOT EXISTS attempts integer DEFAULT 0 NOT NULL;
