-- Object storage copies of media (expand, R2 read-side scaling).
--
-- * With `MEDIA_STORAGE=object`, Core copies the bytes of product files and page images to an
--   S3-compatible bucket under a content-addressed key and redirects deliveries there: public page
--   images to the CDN URL, checked files (attachments, model previews, paid downloads) to a
--   short-lived signed URL after Core's access checks. `object_key` records the copy.
-- * The bytes stay in PostgreSQL as the authoritative copy, so the previous release, a disabled
--   switch or an unavailable bucket keep serving from the database. Nullable columns without a
--   default are a catalog-only change; the previous release never reads them.
-- * Contract (later, separate release): once every file has an object copy and backups cover the
--   bucket, `content` may become optional; not part of this change.
ALTER TABLE public.product_assets ADD COLUMN IF NOT EXISTS object_key text;
ALTER TABLE public.page_media ADD COLUMN IF NOT EXISTS object_key text;
