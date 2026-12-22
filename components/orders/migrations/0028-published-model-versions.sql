-- A published version of a business model keeps its content, whichever release writes (expand, V5 INV3).
--
-- * An update that brings other content changes no row; the same content again leaves the stored row as it is.
-- * The rule is in the database because two releases serve together during a deployment, and only the newer one
--   refuses other content itself.
-- * Compatibility: the previous release counts the changed rows and answers 409 when there are none.
CREATE OR REPLACE FUNCTION public.keep_published_model_version()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
    IF NEW.definition = OLD.definition THEN
        RETURN OLD;
    END IF;
    RETURN NULL;
END;
$$;

DROP TRIGGER IF EXISTS trg_published_model_version_kept ON public.business_model_definitions;
CREATE TRIGGER trg_published_model_version_kept
    BEFORE UPDATE ON public.business_model_definitions
    FOR EACH ROW EXECUTE FUNCTION public.keep_published_model_version();
