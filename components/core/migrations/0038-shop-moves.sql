-- veyndo:no-transaction
-- A running shop leaves this installation with everything it owes, or arrives from another one. The status of the shop is
-- the one switch: `leaving` starts nothing new and finishes what has begun, `moving` is frozen for writes, `moved` is
-- closed for good, `arriving` is here and not open yet. Every table whose rows leave with a shop asks it before a row
-- changes (`veyndo_shop_fence`), and every worker before it picks work (`veyndo_shop_open`). Which tables leave is said
-- in `move-tables.json`; the setup installs the fence. `outbox` and `tenants` are changed
-- in a step each: a purchase holds one of them while it waits for the other.
-- The number an event had at the installation where it happened. The counter of events is shared by all shops, so an event
-- that moves gets a new number; receivers outside know it by this one and recognise a repeated delivery.
ALTER TABLE public.outbox ADD COLUMN IF NOT EXISTS first_id bigint;
-- veyndo:step
ALTER TABLE public.tenants DROP CONSTRAINT IF EXISTS tenants_status_check;

ALTER TABLE public.tenants ADD CONSTRAINT tenants_status_check CHECK ((status = ANY (ARRAY['active'::text, 'paused'::text, 'archived'::text, 'leaving'::text, 'moving'::text, 'moved'::text, 'arriving'::text])));

-- The functions below run as the owner of the tables and have to find a shop also for a login that sees no shop itself,
-- such as the connector service.
DROP POLICY IF EXISTS shop_registry_owner ON public.tenants;

CREATE POLICY shop_registry_owner ON public.tenants FOR SELECT USING ((CURRENT_USER = ( SELECT pg_get_userbyid(c.relowner) AS pg_get_userbyid
   FROM pg_catalog.pg_class c
  WHERE (c.oid = 'public.tenants'::regclass))));

-- One move of a shop, on the side it leaves (`out`) and on the side it reaches (`in`). It outlives the rows of the shop,
-- so it has no reference to it. `report` names tables, counts, digests, open steps and the proof of the deletion.
CREATE TABLE IF NOT EXISTS public.shop_moves (
    tenant text NOT NULL,
    id text NOT NULL,
    direction text NOT NULL,
    state text NOT NULL,
    target_key text DEFAULT ''::text NOT NULL,
    digest text,
    size bigint DEFAULT 0 NOT NULL,
    fence bigint,
    status_before text DEFAULT 'active'::text NOT NULL,
    owner_account text,
    retention_days integer DEFAULT 30 NOT NULL,
    report jsonb DEFAULT '{}'::jsonb NOT NULL,
    pages jsonb,
    error text,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    confirmed_at timestamp with time zone,
    opened_at timestamp with time zone,
    delete_after timestamp with time zone,
    deleted_at timestamp with time zone,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease uuid,
    lease_until timestamp with time zone,
    CONSTRAINT shop_moves_direction_check CHECK ((((direction = 'out'::text) AND (state = ANY (ARRAY['freezing'::text, 'packing'::text, 'ready'::text, 'confirmed'::text, 'deleting'::text, 'deleted'::text, 'cancelled'::text, 'failed'::text]))) OR ((direction = 'in'::text) AND (state = ANY (ARRAY['receiving'::text, 'checking'::text, 'arrived'::text, 'open'::text, 'refused'::text]))))),
    CONSTRAINT shop_moves_id_check CHECK ((id ~ '^[a-f0-9]{32}$'::text)),
    CONSTRAINT shop_moves_retention_check CHECK (((retention_days >= 1) AND (retention_days <= 365))),
    CONSTRAINT shop_moves_size_check CHECK ((size >= 0)),
    CONSTRAINT shop_moves_pkey PRIMARY KEY (tenant, id, direction)
);

CREATE UNIQUE INDEX IF NOT EXISTS shop_moves_leaving ON public.shop_moves USING btree (tenant) WHERE ((direction = 'out'::text) AND (state <> ALL (ARRAY['cancelled'::text, 'deleted'::text])));

CREATE INDEX IF NOT EXISTS shop_moves_due ON public.shop_moves USING btree (available_at) WHERE (state = ANY (ARRAY['freezing'::text, 'packing'::text, 'checking'::text, 'confirmed'::text, 'deleting'::text]));

ALTER TABLE ONLY public.shop_moves FORCE ROW LEVEL SECURITY;

ALTER TABLE public.shop_moves ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.shop_moves;

CREATE POLICY authenticated_scope ON public.shop_moves AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.shop_moves;

CREATE POLICY core_tenant_scope ON public.shop_moves USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- The sealed archive in pieces. The pieces go when the move is cancelled, confirmed or refused, and when it has arrived.
CREATE TABLE IF NOT EXISTS public.shop_move_parts (
    tenant text NOT NULL,
    move_id text NOT NULL,
    direction text NOT NULL,
    seq integer NOT NULL,
    content bytea NOT NULL,
    CONSTRAINT shop_move_parts_content_check CHECK (((octet_length(content) >= 1) AND (octet_length(content) <= 4194304))),
    CONSTRAINT shop_move_parts_seq_check CHECK ((seq >= 0)),
    CONSTRAINT shop_move_parts_pkey PRIMARY KEY (tenant, move_id, direction, seq),
    CONSTRAINT shop_move_parts_move_fkey FOREIGN KEY (tenant, move_id, direction) REFERENCES public.shop_moves(tenant, id, direction) ON DELETE CASCADE
);

ALTER TABLE ONLY public.shop_move_parts FORCE ROW LEVEL SECURITY;

ALTER TABLE public.shop_move_parts ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.shop_move_parts;

CREATE POLICY authenticated_scope ON public.shop_move_parts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.shop_move_parts;

CREATE POLICY core_tenant_scope ON public.shop_move_parts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- The shop itself: while it moves only its status changes, and a shop that has left does not come back to life here.
CREATE OR REPLACE FUNCTION public.veyndo_shop_row_fence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE switch text[]:=ARRAY['status','status_revision','status_updated_at'];
BEGIN
 IF OLD.status='moved' AND NEW.status<>'moved' OR OLD.status IN ('moving','moved','arriving') AND to_jsonb(NEW)-switch IS DISTINCT FROM to_jsonb(OLD)-switch THEN
  RAISE EXCEPTION 'Shop % is % and takes no writes',OLD.id,OLD.status USING ERRCODE='VM001';
 END IF;
 RETURN NEW;
END $$;

CREATE OR REPLACE TRIGGER a_shop_fence BEFORE UPDATE ON public.tenants FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_row_fence();

-- Whether work of a shop may be started. Workers ask it for each shop whose work they could pick.
CREATE OR REPLACE FUNCTION public.veyndo_shop_open(p_shop text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT NOT EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop AND t.status IN ('leaving','moving','moved','arriving'))
$$;

-- Whether a copy of a shop here is being deleted: the last one, its test environments included, because the shop has
-- arrived elsewhere, or one that arrived here and never opened. Only the signed system scope deletes one.
CREATE OR REPLACE FUNCTION public.veyndo_shop_leaving(p_shop text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT coalesce(current_setting('rac.system',true)='on' AND (public.veyndo_scope_guard()->>'system')::boolean
  AND CASE (SELECT t.status FROM public.tenants t WHERE t.id=p_shop)
  WHEN 'moved' THEN EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.direction='out' AND m.state='deleting'
   AND (m.tenant=p_shop OR m.report->'access' @> jsonb_build_array(jsonb_build_object('kind','sandbox','ref',p_shop))))
  WHEN 'arriving' THEN EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.tenant=p_shop AND m.direction='in' AND m.state='arrived')
  ELSE false END,false)
$$;

-- The row trigger of every table that leaves with a shop. The transaction takes its number before it reads the status:
-- whoever freezes the shop waits until every transaction with an earlier number has ended, so nothing that read the
-- older status is still writing. A shop is asked once per transaction.
CREATE OR REPLACE FUNCTION public.veyndo_shop_fence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE shop text; admitted text;
BEGIN
 IF TG_NARGS=0 THEN
  shop:=CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 ELSE
  shop:=public.veyndo_shop_of(TG_ARGV[1],TG_ARGV[2],CASE WHEN TG_OP='DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END->>TG_ARGV[0]);
 END IF;
 admitted:=current_setting('veyndo.open_shops',true);
 IF shop IS NOT NULL AND (admitted IS NULL OR pg_catalog.strpos(admitted,' '||shop||' ')=0) THEN
  PERFORM public.veyndo_admit_write(shop,admitted);
 END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

-- The shop of a row that names it through another table.
CREATE OR REPLACE FUNCTION public.veyndo_shop_of(p_table text, p_key text, p_value text) RETURNS text
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE shop text;
BEGIN
 EXECUTE format('SELECT t.tenant FROM public.%I t WHERE t.%I::text=$1',p_table,p_key) INTO shop USING p_value;
 RETURN shop;
END $$;

CREATE OR REPLACE FUNCTION public.veyndo_admit_write(p_shop text, p_admitted text) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE state text;
BEGIN
 PERFORM pg_current_xact_id();
 SELECT t.status INTO state FROM public.tenants t WHERE t.id=p_shop;
 IF state IN ('moving','moved','arriving') THEN
  RAISE EXCEPTION 'Shop % is % and takes no writes',p_shop,state USING ERRCODE='VM001';
 END IF;
 PERFORM set_config('veyndo.open_shops',right(coalesce(p_admitted,''),2000)||' '||p_shop||' ',true);
END $$;

-- Setup of one table that leaves with a shop: its fence, and references that close a circle may wait for the end of the
-- arrival. Nothing changes on a table that has both.
CREATE OR REPLACE FUNCTION public.veyndo_prepare_shop_move(p_table text, p_column text, p_through text, p_key text) RETURNS boolean
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE target oid:=to_regclass(format('public.%I',p_table)); link record; changed boolean:=false;
BEGIN
 IF target IS NULL THEN RETURN false; END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=target AND tgname='a_shop_fence' AND NOT tgisinternal) THEN
  EXECUTE format('CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.%I FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence(%s)',
   p_table,CASE WHEN p_through IS NULL THEN '' ELSE format('%L,%L,%L',p_column,p_through,p_key) END);
  changed:=true;
 END IF;
 FOR link IN WITH RECURSIVE reach(oid) AS (
   SELECT c.confrelid FROM pg_constraint c WHERE c.contype='f' AND c.conrelid=target
   UNION SELECT c.confrelid FROM reach r JOIN pg_constraint c ON c.contype='f' AND c.conrelid=r.oid)
  SELECT DISTINCT c.conname FROM pg_constraint c WHERE c.contype='f' AND c.conrelid=target AND NOT c.condeferrable
   AND target IN (SELECT r.oid FROM reach r)
   AND (c.confrelid=target OR EXISTS(WITH RECURSIVE back(oid) AS (
     SELECT b.confrelid FROM pg_constraint b WHERE b.contype='f' AND b.conrelid=c.confrelid
     UNION SELECT b.confrelid FROM back k JOIN pg_constraint b ON b.contype='f' AND b.conrelid=k.oid) SELECT 1 FROM back WHERE back.oid=target))
  ORDER BY 1 LOOP
  EXECUTE format('ALTER TABLE public.%I ALTER CONSTRAINT %I DEFERRABLE INITIALLY IMMEDIATE',p_table,link.conname);
  changed:=true;
 END LOOP;
 RETURN changed;
END $$;

-- The functions a move works with. They reach the tables of every service, so only the system scope may call them, and
-- only for a shop that is in one of the named states.
CREATE OR REPLACE FUNCTION public.veyndo_move_scope(p_shop text, p_states text[]) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 IF NOT EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop AND t.status=ANY(p_states)) THEN
  RAISE EXCEPTION 'Shop % is in none of the states %',p_shop,p_states USING ERRCODE='42501';
 END IF;
 PERFORM set_config('rac.tenant',p_shop,true);
END $$;

-- The condition that picks the rows of shop `$1` in a table.
CREATE OR REPLACE FUNCTION public.veyndo_move_filter(p_table text, p_column text, p_through text, p_key text) RETURNS text
    LANGUAGE sql IMMUTABLE
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT CASE WHEN p_table='tenants' THEN 't.id=$1' WHEN p_table='shop_releases' THEN 't.live_tenant=$1' WHEN p_through IS NULL THEN 't.tenant=$1'
  ELSE format('t.%I IN (SELECT k.%I FROM public.%I k WHERE k.tenant=$1)',p_column,p_key,p_through) END
$$;

-- The rows of one shop in one table in the order of the primary key: the content as text, and the numbers beside it that
-- another installation gives anew. A JSON column that holds `null` is named, because the row alone cannot tell it from
-- an empty column. `p_origin` names the column that keeps the number a row had first; it is filled in on the way out.
CREATE OR REPLACE FUNCTION public.veyndo_move_rows(p_shop text, p_table text, p_column text, p_through text, p_key text, p_without text[], p_numbers text[], p_origin text) RETURNS TABLE(content text, numbers text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    SET timezone TO 'UTC'
    SET datestyle TO 'ISO, YMD'
    SET extra_float_digits TO '1'
    AS $$
DECLARE target regclass:=format('public.%I',p_table)::regclass; empties text; keys text; generated text[];
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved','arriving']);
 SELECT coalesce(array_agg(a.attname::text),'{}') INTO generated FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND a.attgenerated<>'';
 SELECT string_agg(format('CASE WHEN t.%1$I=''null''::jsonb THEN %1$L END',a.attname),',' ORDER BY a.attname) INTO empties
  FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND NOT a.attisdropped AND a.atttypid='jsonb'::regtype AND a.attname<>ALL(p_without);
 SELECT string_agg(format('t.%I%s',a.attname,CASE WHEN a.attcollation<>0 THEN ' COLLATE "C"' ELSE '' END),',' ORDER BY k.place) INTO STRICT keys
  FROM pg_index i CROSS JOIN LATERAL unnest(i.indkey::int2[]) WITH ORDINALITY k(attnum,place)
  JOIN pg_attribute a ON a.attrelid=target AND a.attnum=k.attnum WHERE i.indrelid=target AND i.indisprimary;
 RETURN QUERY EXECUTE format('SELECT (jsonb_build_object(''row'',to_jsonb(t)-$2%5$s)||CASE WHEN cardinality(e.names)=0 THEN ''{}''::jsonb ELSE jsonb_build_object(''null'',to_jsonb(e.names)) END)::text,'
  ||'(SELECT coalesce(jsonb_object_agg(n.name,to_jsonb(t)->n.name),''{}'')::text FROM unnest($3) n(name))'
  ||' FROM public.%1$I t CROSS JOIN LATERAL (SELECT array_remove(ARRAY[%2$s]::text[],NULL) AS names) e WHERE %3$s ORDER BY %4$s',
  p_table,coalesce(empties,''),public.veyndo_move_filter(p_table,p_column,p_through,p_key),keys,
  CASE WHEN p_origin IS NULL THEN '' ELSE format('||jsonb_build_object(%1$L,coalesce(t.%1$I,t.%2$I))',p_origin,p_numbers[1]) END)
  USING p_shop,p_without||p_numbers||generated,p_numbers;
END $$;

-- Writes rows in the form `veyndo_move_rows` gives them, with the numbers put back into the row. Columns in `p_omit` keep
-- what this installation gives them.
-- The triggers of a table run with the search path of the one who writes, and some of them name tables without a schema.
CREATE OR REPLACE FUNCTION public.veyndo_move_write(p_shop text, p_table text, p_through text, p_column text, p_key text, p_omit text[], p_rows text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    SET timezone TO 'UTC'
    SET datestyle TO 'ISO, YMD'
    SET extra_float_digits TO '1'
    AS $$
DECLARE target regclass:=format('public.%I',p_table)::regclass; names text; picked text; written bigint; stranger boolean;
BEGIN
 IF p_table='tenants' THEN
  -- The shop itself: it must not be known here, and it stays closed until the source has let go of it.
  IF EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop) THEN
   RAISE EXCEPTION 'The shop % already exists here',p_shop USING ERRCODE='23505',TABLE='tenants',CONSTRAINT='tenants_pkey',DETAIL=format('Key (id)=(%s) already exists.',p_shop);
  END IF;
  IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
   RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
  END IF;
  SELECT EXISTS(SELECT 1 FROM jsonb_array_elements(p_rows::jsonb) e WHERE e->'row'->>'id' IS DISTINCT FROM p_shop OR e->'row'->>'status' IS DISTINCT FROM 'arriving') INTO stranger;
  PERFORM set_config('rac.tenant',p_shop,true);
 ELSE
  PERFORM public.veyndo_move_scope(p_shop,ARRAY['arriving']);
  IF p_through IS NULL THEN
   SELECT EXISTS(SELECT 1 FROM jsonb_array_elements(p_rows::jsonb) e WHERE e->'row'->>'tenant' IS DISTINCT FROM p_shop) INTO stranger;
  ELSE
   EXECUTE format('SELECT EXISTS(SELECT 1 FROM jsonb_array_elements($1) e WHERE NOT EXISTS(SELECT 1 FROM public.%I k WHERE k.tenant=$2 AND k.%I::text=e->''row''->>%L))',p_through,p_key,p_column)
    INTO stranger USING p_rows::jsonb,p_shop;
  END IF;
 END IF;
 IF stranger THEN RAISE EXCEPTION 'A row of % belongs to another shop',p_table USING ERRCODE='42501'; END IF;
 PERFORM set_config('veyndo.open_shops',' '||p_shop||' ',true);
 SELECT string_agg(format('%I',a.attname),',' ORDER BY a.attnum),
  string_agg(CASE WHEN a.atttypid='jsonb'::regtype THEN format('CASE WHEN coalesce(e.value->''null'' ? %1$L,false) THEN ''null''::jsonb ELSE r.%1$I END',a.attname)
   ELSE format('r.%I',a.attname) END,',' ORDER BY a.attnum) INTO names,picked
  FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND NOT a.attisdropped AND a.attgenerated='' AND a.attname<>ALL(p_omit);
 EXECUTE format('INSERT INTO public.%I(%s) OVERRIDING SYSTEM VALUE SELECT %s FROM jsonb_array_elements($1) WITH ORDINALITY e(value,place) CROSS JOIN LATERAL jsonb_populate_record(NULL::public.%I,e.value->''row'') r ORDER BY e.place',p_table,names,picked,p_table)
  USING p_rows::jsonb;
 GET DIAGNOSTICS written=ROW_COUNT;
 RETURN written;
END $$;

-- Removes the rows of a shop from one table: what triggers made while it arrives, or its last copy after it has left.
CREATE OR REPLACE FUNCTION public.veyndo_move_clear(p_shop text, p_table text, p_column text, p_through text, p_key text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE removed bigint;
BEGIN
 IF NOT public.veyndo_shop_leaving(p_shop) THEN PERFORM public.veyndo_move_scope(p_shop,ARRAY['arriving']); END IF;
 PERFORM set_config('rac.tenant',p_shop,true),set_config('veyndo.open_shops',' '||p_shop||' ',true);
 EXECUTE format('DELETE FROM public.%I t WHERE %s',p_table,public.veyndo_move_filter(p_table,p_column,p_through,p_key)) USING p_shop;
 GET DIAGNOSTICS removed=ROW_COUNT;
 RETURN removed;
END $$;

-- Names the first of the rows that is already known here under a key all shops share.
CREATE OR REPLACE FUNCTION public.veyndo_move_known(p_table text, p_rows text) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE key record; found text;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 FOR key IN SELECT string_agg(format('t.%1$I=r.%1$I',a.attname),' AND ') AS same,string_agg(a.attname::text,', ' ORDER BY k.place) AS names,
   string_agg(format('r.%I::text',a.attname),',' ORDER BY k.place) AS picked
  FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid CROSS JOIN LATERAL unnest(i.indkey::int2[]) WITH ORDINALITY k(attnum,place)
  JOIN pg_attribute a ON a.attrelid=i.indrelid AND a.attnum=k.attnum
  WHERE i.indrelid=format('public.%I',p_table)::regclass AND i.indisunique AND i.indexprs IS NULL AND k.place<=i.indnkeyatts
  GROUP BY i.indexrelid,i.indisprimary,c.relname ORDER BY i.indisprimary DESC,c.relname LOOP
  EXECUTE format('SELECT concat_ws('', '',%s) FROM jsonb_array_elements($1) e CROSS JOIN LATERAL jsonb_populate_record(NULL::public.%I,e.value->''row'') r JOIN public.%I t ON %s LIMIT 1',key.picked,p_table,p_table,key.same)
   INTO found USING p_rows::jsonb;
  IF found IS NOT NULL THEN RETURN format('%s (%s)=(%s)',p_table,key.names,found); END IF;
 END LOOP;
 RETURN NULL;
END $$;

-- Work of a shop that somebody holds right now, by table. A lease that ran out is held by nobody.
CREATE OR REPLACE FUNCTION public.veyndo_move_leases(p_shop text, p_tables text[]) RETURNS TABLE(held text, amount bigint)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE t text;
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['leaving','moving']);
 FOR t IN SELECT c.relname::text FROM pg_class c JOIN pg_attribute a ON a.attrelid=c.oid AND a.attname='lease_until' AND a.atttypid='timestamptz'::regtype
  WHERE c.relnamespace='public'::regnamespace AND c.relname=ANY(p_tables) ORDER BY 1 LOOP
  RETURN QUERY EXECUTE format('SELECT %L::text,count(*) FROM public.%I WHERE tenant=$1 AND lease_until>clock_timestamp() HAVING count(*)>0',t,t) USING p_shop;
 END LOOP;
 -- Two kinds of work say in their own words that a worker holds them: a run of an agent, and a picture in the making,
 -- which counts as interrupted after five minutes (`media_jobs::fail_interrupted`).
 IF 'tasks'=ANY(p_tables) AND to_regclass('public.tasks') IS NOT NULL THEN
  RETURN QUERY EXECUTE 'SELECT ''tasks''::text,count(*) FROM public.tasks WHERE tenant=$1 AND run_state=''running'' AND run_until>clock_timestamp() HAVING count(*)>0' USING p_shop;
 END IF;
 IF 'media_jobs'=ANY(p_tables) AND to_regclass('public.media_jobs') IS NOT NULL THEN
  RETURN QUERY EXECUTE 'SELECT ''media_jobs''::text,count(*) FROM public.media_jobs WHERE tenant=$1 AND state=''processing'' AND started_at>clock_timestamp()-interval ''5 minutes'' HAVING count(*)>0' USING p_shop;
 END IF;
END $$;

CREATE OR REPLACE FUNCTION public.veyndo_move_count(p_shop text, p_table text, p_column text, p_through text, p_key text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE found bigint;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 PERFORM set_config('rac.tenant',p_shop,true);
 EXECUTE format('SELECT count(*) FROM public.%I t WHERE %s',p_table,public.veyndo_move_filter(p_table,p_column,p_through,p_key)) INTO found USING p_shop;
 RETURN found;
END $$;

-- Numbers of a counter all shops share, in rising order and above `p_after`, so that a receiver outside never sees a
-- number twice. The distance leaves room for shops that draw numbers at the same moment.
CREATE OR REPLACE FUNCTION public.veyndo_move_numbers(p_table text, p_column text, p_count integer, p_after bigint) RETURNS bigint[]
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE counter text; top bigint;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 counter:=pg_get_serial_sequence(format('public.%I',p_table),p_column);
 IF counter IS NULL THEN RAISE EXCEPTION '%.% has no counter',p_table,p_column; END IF;
 EXECUTE format('SELECT last_value FROM %s',counter) INTO top;
 IF top<=p_after THEN PERFORM setval(counter,p_after+100000); END IF;
 RETURN ARRAY(SELECT nextval(counter) FROM generate_series(1,p_count));
END $$;

-- What a shop owes and holds, item by item and written apart from the services that keep it: balances from the entries,
-- open obligations, holds, bookings, payouts, payments without a result and usage that is not billed yet.
CREATE OR REPLACE FUNCTION public.veyndo_shop_statement(p_shop text) RETURNS TABLE(section text, item text, value text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    SET timezone TO 'UTC'
    SET datestyle TO 'ISO, YMD'
    AS $$
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved','arriving']);
 RETURN QUERY SELECT s.section,s.item,s.value FROM (
  SELECT 'balance'::text AS section, a.id||' '||a.unit AS item,
   (SELECT coalesce(sum(n.debit_minor-n.credit_minor),0)::text FROM kernel_ledger_entries n WHERE n.tenant=a.tenant AND n.account_id=a.id) AS value
   FROM kernel_ledger_accounts a WHERE a.tenant=p_shop
  UNION ALL SELECT 'obligation',o.id,jsonb_build_object('agreement',o.agreement_id,'step',o.node_key,'state',o.state,'due',o.due_at,'debtor',o.debtor_party,'creditor',o.creditor_party)::text
   FROM kernel_obligations o WHERE o.tenant=p_shop AND o.state IN ('pending','ready')
  UNION ALL SELECT 'hold','capacity '||k.id,jsonb_build_object('pool',k.pool_id,'state',k.state,'quantity',k.quantity,'from',k.slot_start,'until',k.slot_end,'expires',k.expires_at)::text
   FROM kernel_allocations k WHERE k.tenant=p_shop AND k.state IN ('held','committed')
  UNION ALL SELECT 'hold','place '||c.id,jsonb_build_object('resource',c.resource_key,'state',c.state,'quantity',c.quantity,'from',c.starts_at,'until',c.ends_at,'expires',c.expires_at)::text
   FROM capacity_allocations c WHERE c.tenant=p_shop AND c.state IN ('tentative','committed')
  UNION ALL SELECT 'hold','stock '||i.attempt_id||' '||i.product_id,i.quantity::text FROM inventory_reservations i WHERE i.tenant=p_shop AND NOT i.released
  UNION ALL SELECT 'hold','stock '||i.order_id||' '||i.product_id,i.quantity::text FROM order_inventory_reservations i WHERE i.tenant=p_shop AND i.released_at IS NULL
  UNION ALL SELECT 'booking',r.id,jsonb_build_object('order',r.order_id,'resource',r.resource_key,'state',r.state,'deposit',r.deposit_minor,'captured',r.deposit_captured_minor,'from',r.starts_at,'until',r.ends_at)::text
   FROM order_rentals r WHERE r.tenant=p_shop AND r.state<>'closed'
  UNION ALL SELECT 'payout',p.order_id||' '||p.currency,jsonb_build_object('gross',p.gross_minor,'shares',p.shares,'released',p.released_parties,'refunded',p.refunded_minor)::text
   FROM order_settlement_splits p WHERE p.tenant=p_shop
  UNION ALL SELECT 'payment',j.id,jsonb_build_object('attempt',j.attempt_id,'operation',j.operation,'state',j.state,'request',j.fingerprint)::text
   FROM payment_jobs j WHERE j.tenant=p_shop AND j.state IN ('queued','running','uncertain')
  UNION ALL SELECT 'usage',b.agreement_id||' '||b.period_key,jsonb_build_object('closes',b.close_at,'units',
    (SELECT coalesce(sum(m.quantity),0) FROM kernel_meter_readings m WHERE m.tenant=b.tenant AND m.agreement_id=b.agreement_id AND m.period_key=b.period_key AND NOT m.period_closed))::text
   FROM kernel_billing_schedule b WHERE b.tenant=p_shop
 ) s ORDER BY s.section COLLATE "C",s.item COLLATE "C";
END $$;

-- What a shop uses that stays with its installation or with a provider: accounts, secrets, keys and people. The target
-- gets the list and shows what is still to be connected again.
CREATE OR REPLACE FUNCTION public.veyndo_shop_access(p_shop text) RETURNS TABLE(kind text, ref text, label text, mark text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved']);
 RETURN QUERY SELECT s.kind,s.ref,s.label,s.mark FROM (
  SELECT 'payment'::text AS kind,a.app||' '||a.channel AS ref,a.account_ref AS label,a.environment AS mark FROM payment_provider_accounts a WHERE a.tenant=p_shop
  UNION ALL SELECT 'secret',c.app||' '||c.kind,c.app,'' FROM app_service_secrets c WHERE c.tenant=p_shop
  UNION ALL SELECT 'connector',c.app,c.app,'' FROM connector_config c WHERE c.tenant=p_shop AND c.app<>'webhooks'
  UNION ALL SELECT 'webhook',w.id,w.name,w.secret_fingerprint FROM webhook_subscriptions w WHERE w.tenant=p_shop AND w.active
  UNION ALL SELECT 'key',k.name,k.name,'' FROM integration_keys k WHERE k.tenant=p_shop AND (k.expires_at IS NULL OR k.expires_at>now())
  UNION ALL SELECT 'client',o.name,o.name,'' FROM oauth_clients o WHERE o.tenant=p_shop AND o.revoked_at IS NULL
  UNION ALL SELECT 'person',u.email,u.name,m.role FROM memberships m JOIN merchant_users u ON u.id=m.user_id WHERE m.tenant=p_shop AND m.active
  UNION ALL SELECT 'mandate',n.id,holder.name||' ('||n.role||')',n.principal_id FROM kernel_mandates n
   JOIN (SELECT u.id,u.email AS name FROM merchant_users u JOIN memberships m ON m.user_id=u.id AND m.tenant=p_shop
    UNION SELECT k.id,k.name FROM integration_keys k WHERE k.tenant=p_shop UNION SELECT o.id,o.name FROM oauth_clients o WHERE o.tenant=p_shop) holder ON holder.id=n.principal_id
   WHERE n.tenant=p_shop AND n.active AND (n.expires_at IS NULL OR n.expires_at>now())
  UNION ALL SELECT 'page',g.surface,g.surface,g.active_digest FROM glass_deployments g WHERE g.tenant=p_shop
  UNION ALL SELECT 'address',h.alias,h.alias,coalesce(h.origin,'') FROM hosted_frontends h WHERE h.tenant=p_shop
  UNION ALL SELECT 'sandbox',e.tenant,coalesce(e.name,e.tenant),'' FROM shop_environments e WHERE e.live_tenant=p_shop
 ) s ORDER BY s.kind COLLATE "C",s.ref COLLATE "C";
END $$;

-- The same list on the side that received the shop, each entry with whether it is done. Nobody can tell from here
-- whether an address points to this installation.
CREATE OR REPLACE FUNCTION public.veyndo_shop_reconnected(p_shop text) RETURNS TABLE(kind text, ref text, label text, done boolean)
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
 SELECT s.kind,s.ref,s.label,CASE s.kind
  WHEN 'payment' THEN EXISTS(SELECT 1 FROM payment_provider_accounts a WHERE a.tenant=p_shop AND a.app||' '||a.channel=s.ref AND NOT a.data ? 'awaitingReconnect')
  WHEN 'secret' THEN EXISTS(SELECT 1 FROM app_service_secrets c WHERE c.tenant=p_shop AND c.app||' '||c.kind=s.ref)
  WHEN 'connector' THEN EXISTS(SELECT 1 FROM connector_config c WHERE c.tenant=p_shop AND c.app=s.ref)
  WHEN 'webhook' THEN NOT EXISTS(SELECT 1 FROM webhook_subscriptions w WHERE w.tenant=p_shop AND w.id=s.ref AND w.secret_fingerprint=s.mark)
  WHEN 'key' THEN EXISTS(SELECT 1 FROM integration_keys k WHERE k.tenant=p_shop AND k.name=s.ref)
  WHEN 'client' THEN EXISTS(SELECT 1 FROM oauth_clients o WHERE o.tenant=p_shop AND o.name=s.ref)
  WHEN 'person' THEN EXISTS(SELECT 1 FROM memberships m JOIN merchant_users u ON u.id=m.user_id WHERE m.tenant=p_shop AND lower(u.email)=lower(s.ref))
  WHEN 'mandate' THEN NOT EXISTS(SELECT 1 FROM kernel_mandates n WHERE n.tenant=p_shop AND n.id=s.ref AND n.active AND n.principal_id=s.mark)
  WHEN 'page' THEN EXISTS(SELECT 1 FROM glass_deployments g WHERE g.tenant=p_shop AND g.surface=s.ref) END
 FROM (SELECT m.report->'access' AS steps FROM shop_moves m WHERE m.tenant=p_shop AND m.direction='in' AND m.state IN ('arrived','open') ORDER BY m.created_at DESC LIMIT 1) arrival
 CROSS JOIN LATERAL jsonb_to_recordset(arrival.steps) AS s(kind text,ref text,label text,mark text)
$$;

-- Whether an app or a webhook of an arrived shop still waits for its secret. Its messages wait with it, so none is lost
-- and none goes out unsigned.
CREATE OR REPLACE FUNCTION public.veyndo_awaits_secret(p_shop text, p_kinds text[], p_ref text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.tenant=p_shop AND m.direction='in')
  AND EXISTS(SELECT 1 FROM public.veyndo_shop_reconnected(p_shop) r WHERE r.kind=ANY(p_kinds) AND split_part(r.ref,' ',1)=p_ref AND NOT r.done)
$$;

-- The history of the kernel only grows. Its one end is the deletion of a shop that has arrived elsewhere.
CREATE OR REPLACE FUNCTION public.kernel_reject_mutation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

-- Terms of an amendment that arrive with a shop bring their entry of the history along.
CREATE OR REPLACE FUNCTION public.kernel_record_amended_terms() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF NOT EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = NEW.tenant AND t.status = 'arriving') THEN
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, agreement_id, event_type, payload)
  VALUES (NEW.tenant, 'agreement_terms', NEW.amendment_id, NEW.agreement_id, 'terms.amended', to_jsonb(NEW));
 END IF;
 RETURN NULL;
END $$;

CREATE OR REPLACE FUNCTION public.kernel_guard_state_event() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    party jsonb := NULLIF(current_setting('rac.kernel_party', true), '')::jsonb;
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF party->>'named' !~ '^(company|cart|order):' THEN
        IF TG_OP = 'UPDATE' AND OLD.entity_kind IN ('quote', 'agreement', 'ledger_account')
           AND to_jsonb(NEW) - 'payload' = to_jsonb(OLD) - 'payload'
           AND NEW.payload = public.kernel_referred(OLD.payload, party) THEN
            RETURN NEW;
        END IF;
        IF TG_OP = 'DELETE' AND OLD.entity_kind = 'principal' AND OLD.entity_id = party->>'namedPrincipal'
           AND NOT EXISTS (SELECT 1 FROM public.kernel_principals p WHERE p.tenant = OLD.tenant AND p.id = OLD.entity_id) THEN
            RETURN OLD;
        END IF;
    END IF;
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE OR REPLACE FUNCTION public.kernel_guard_mandate_approval() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    granted text[] := ARRAY['approver_principal_id', 'approver_mandate_id', 'approved_at', 'approved_reference', 'expires_at'];
    consumed text[] := ARRAY['consumed_at', 'consumed_reference'];
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF to_jsonb(NEW) = to_jsonb(OLD) THEN
            RETURN NEW;
        END IF;
        -- Another person may take over an unused approval, which then rests on them alone.
        IF OLD.consumed_at IS NULL AND NEW.approved_at IS NOT NULL
           AND NEW.approver_principal_id IS DISTINCT FROM OLD.approver_principal_id
           AND to_jsonb(NEW) - granted = to_jsonb(OLD) - granted THEN
            RETURN NEW;
        END IF;
        IF OLD.approved_at IS NOT NULL AND OLD.consumed_at IS NULL AND NEW.consumed_at IS NOT NULL
           AND to_jsonb(NEW) - consumed = to_jsonb(OLD) - consumed THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a kernel approval is granted by one person at a time and consumed once; it never changes otherwise'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE OR REPLACE FUNCTION public.kernel_guard_meter_reading() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' AND NEW.period_closed AND NOT OLD.period_closed
       AND to_jsonb(NEW) - 'period_closed' = to_jsonb(OLD) - 'period_closed' THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND to_jsonb(NEW) = to_jsonb(OLD) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'kernel meter readings are immutable; only an open period may close'
        USING ERRCODE = 'check_violation';
END;
$$;
