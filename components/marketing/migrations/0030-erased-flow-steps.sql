-- Expand migration 0030 (marketing): the steps of a flow job forget a person together with their job.
--
-- * `flow_steps` belongs to a job and names no shop, so the login that serves a shop has no right to write it. Erasing a
--   customer runs with that login. The job row carries the shop and its row policies; this trigger follows it.
-- * Only an erasure replaces the `definition` of a stored job, and it does so even where nothing in it changes.
-- * Compatibility: the previous release never writes `definition` after a job was stored, so nothing changes for it.
CREATE OR REPLACE FUNCTION public.forget_flow_steps() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 UPDATE public.flow_steps SET result=NULL,error=NULL WHERE job=NEW.id;
 RETURN NULL;
END;
$$;

DROP TRIGGER IF EXISTS forget_steps ON public.flow_jobs;
CREATE TRIGGER forget_steps AFTER UPDATE OF definition ON public.flow_jobs
    FOR EACH ROW EXECUTE FUNCTION public.forget_flow_steps();
