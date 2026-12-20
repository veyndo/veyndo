-- Preserve the signed authority and column grants when installing a subset of providers.
CREATE OR REPLACE FUNCTION public.veyndo_configure_scope(system_login name, tenant_login name) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration; r record;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration FOR UPDATE;
 IF session_user IS DISTINCT FROM c.migration_role THEN
  RAISE EXCEPTION 'Scope configuration requires the migration connection' USING ERRCODE='42501';
 END IF;
 IF system_login=tenant_login OR system_login=session_user OR tenant_login=session_user
  OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=system_login AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole)
  OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=tenant_login AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication)
  OR EXISTS(SELECT 1 FROM pg_roles WHERE rolname<>tenant_login AND pg_has_role(tenant_login,oid,'MEMBER'))
  OR EXISTS(SELECT 1 FROM pg_class WHERE relowner=(SELECT oid FROM pg_roles WHERE rolname=tenant_login)) THEN
  RAISE EXCEPTION 'Authority roles must be distinct restricted logins; tenant login cannot inherit roles or own relations' USING ERRCODE='42501';
 END IF;
 IF c.enforced AND c.tenant_login IS DISTINCT FROM tenant_login THEN
  RAISE EXCEPTION 'Use a coordinated credential cutover before replacing an active tenant login';
 END IF;
 EXECUTE format('GRANT %I TO %I',system_login,session_user);
 EXECUTE format('REVOKE ALL ON SCHEMA public FROM %I',tenant_login);
 EXECUTE format('GRANT USAGE ON SCHEMA public TO %I',tenant_login);
 EXECUTE format('GRANT CONNECT ON DATABASE %I TO %I',current_database(),tenant_login);
 -- PUBLIC's default TEMP grant would let one tenant session shadow native table
 -- names on a reused backend. Revoking a login's own grant cannot remove PUBLIC.
 EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC',current_database());
 EXECUTE format('GRANT TEMPORARY ON DATABASE %I TO %I,%I',current_database(),system_login,session_user);
 EXECUTE format('REVOKE CREATE,TEMPORARY ON DATABASE %I FROM %I',current_database(),tenant_login);
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind IN ('r','v','m','S') LOOP
  EXECUTE format('REVOKE ALL ON public.%I FROM %I',r.relname,tenant_login);
 END LOOP;
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind='r' AND t.relrowsecurity AND t.relforcerowsecurity
   AND t.relname NOT LIKE 'connector_%'
   AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=t.oid AND a.attname='tenant' AND NOT a.attisdropped) LOOP
  EXECUTE format('GRANT SELECT,INSERT,UPDATE,DELETE,REFERENCES ON public.%I TO %I',r.relname,tenant_login);
 END LOOP;
 EXECUTE format('GRANT SELECT,UPDATE ON public.tenants TO %I',tenant_login);
 -- Identity and shop contribute independent, narrowly scoped grants. An expansion
 -- refreshes these grants using this same function on the trusted setup connection.
 IF to_regclass('public.merchant_users') IS NOT NULL THEN
  EXECUTE format('GRANT SELECT(id,name,email) ON public.merchant_users TO %I',tenant_login);
  EXECUTE format('GRANT SELECT ON public.membership_grants TO %I',tenant_login);
 END IF;
 IF to_regclass('public.languages') IS NOT NULL THEN
  EXECUTE format('GRANT SELECT ON public.languages TO %I',tenant_login);
 END IF;
 EXECUTE format('GRANT SELECT ON public.read_context_versions,public.commerce_migrations TO %I',tenant_login);
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind='S' AND t.relname NOT LIKE 'connector_%' LOOP
  EXECUTE format('GRANT USAGE,SELECT ON public.%I TO %I',r.relname,tenant_login);
 END LOOP;
 UPDATE veyndo_authority.configuration SET system_role=system_login,tenant_login=veyndo_configure_scope.tenant_login;
END;
$$;

-- Core-only tenants have no identity tables. Installing identity later seeds these
-- tenants under a write lock, then this trigger covers all subsequent insertions.
CREATE OR REPLACE FUNCTION public.initialize_workspace_roles() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public'
    AS $$
BEGIN
 IF to_regprocedure('public.seed_workspace_roles(text)') IS NOT NULL THEN
  PERFORM public.seed_workspace_roles(NEW.id);
 END IF;
 RETURN NEW;
END $$;
