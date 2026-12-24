-- Where an App Studio version came from (expand). A new AI proposal is merged with the work a person
-- did since the last one; for that a build has to say what it descends from and which parts a model wrote.
-- * `developer_builds.origin`: `person` (saved from the visual editor), `model` (the configured
--   provider) or `agent` (imported from a coding agent). NULL on rows written before this release
--   and by the previous release while both serve; the readers then fall back to `provider`.
-- * `developer_builds.parent_digest`: digest of the version the editor started from, within the same shop and app.
-- * `developer_builds.lineage`: `{base}` for a person's version, `{base,input,output}` for a proposal:
--   the machine-written base, what the model read and what it answered. A stale proposal is merged again from it.
-- * `developer_drafts.lineage`: `{parent,start}` of the private autosave, so a reload keeps the origin.
-- * Nullable columns only; the previous release neither reads nor writes them. Contract: a CHECK on
--   `origin` once no binary writes rows without it.
ALTER TABLE ONLY public.developer_builds ADD COLUMN IF NOT EXISTS origin text;
ALTER TABLE ONLY public.developer_builds ADD COLUMN IF NOT EXISTS parent_digest text;
ALTER TABLE ONLY public.developer_builds ADD COLUMN IF NOT EXISTS lineage jsonb;
ALTER TABLE ONLY public.developer_drafts ADD COLUMN IF NOT EXISTS lineage jsonb;
