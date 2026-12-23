-- Standalone kernel migration 0006: the source of economic time.
-- Same functions as components/core/migrations/0039-economic-time.sql. Only a shop has private sandboxes; a kernel on its
-- own always lives on the system clock, so its functions answer without a table of clocks. A database that has the
-- functions of a shop keeps them.
DO $migration$
BEGIN
 IF to_regprocedure('public.economic_now()') IS NULL THEN
  CREATE FUNCTION public.economic_now() RETURNS timestamp with time zone
      LANGUAGE sql STABLE
      AS $$ SELECT now() $$;
 END IF;
 IF to_regprocedure('public.keeps_own_time(text)') IS NULL THEN
  CREATE FUNCTION public.keeps_own_time(shop text) RETURNS boolean
      LANGUAGE sql STABLE
      AS $$ SELECT false $$;
 END IF;
END;
$migration$;
