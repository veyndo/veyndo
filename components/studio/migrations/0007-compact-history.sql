-- Compact entity history (expand, R3 bulk writes and storage).
--
-- Before: every transaction that changed an entity stored two full snapshots, `before_state`
-- from the BEFORE trigger and `after_state` from the deferred trigger at commit. An insert paid
-- for a complete after snapshot (≈7.5 KB per product of dataset L) and for an UPDATE of the
-- history row that left a dead tuple of the same size. The after state of one version is the
-- before state of the next version of the same entity, so the pair was stored twice.
--
-- Now (rows with `compact`; existing rows stay as they are and are read as before):
-- * Creation: the BEFORE trigger finds no state and stores a finalized row without any snapshot.
-- * Update: the deferred trigger stores the before state as a reverse patch against the state at
--   commit (`before_patch`, `entity_history_diff`) unless the patch is not smaller than the
--   snapshot, the version deletes the entity, or the previous 15 versions are all patches; then the
--   full before state stays (a checkpoint). No change at all is stored as the empty patch.
-- * The after state of a version is derived: the before state of the next version of the entity,
--   or the live state (`entity_history_snapshot`) for the newest one. `entity_history_states`
--   reconstructs versions newest first in one statement (one snapshot), starting from the
--   nearest version with a full before state above the window, so it applies at most 15 patches
--   more than it returns. Readers and restore get the same before/after documents as before.
-- * `batch_id` (from `veyndo.history_batch`) ties the rows of one bulk import to its import job,
--   the one batch entry with actor, source, file and counts.
--
-- Guarantees kept: one row per entity and transaction with actor, source, reason and time;
-- before/after of every version; restore of either side. The derivation relies on every change
-- being captured, which the triggers on every history table ensure. A change made with triggers
-- disabled (maintenance) shows up in the after state of the newest version only.
-- Existing rows are not rewritten (no bounded backfill is needed for correctness, and a rewrite of
-- the whole table would be unbounded); they keep their stored states.
-- Compatibility: the previous release reads `before_state`/`after_state` directly, so while both
-- serve it shows compact rows without states. Contract: none.
ALTER TABLE public.entity_history ADD COLUMN IF NOT EXISTS compact boolean DEFAULT false NOT NULL;

ALTER TABLE public.entity_history ADD COLUMN IF NOT EXISTS before_patch jsonb;

ALTER TABLE public.entity_history ADD COLUMN IF NOT EXISTS batch_id text;

-- A patch that turns `source` into `target`: {"v":value} replaces, {"n":true} removes the whole
-- value, and for two objects {"o":{key:patch},"d":[removed keys]} changes only differing keys.
CREATE OR REPLACE FUNCTION public.entity_history_diff(source jsonb, target jsonb) RETURNS jsonb
    LANGUAGE plpgsql IMMUTABLE
    AS $$
DECLARE changed jsonb := '{}'; removed jsonb := '[]'; k text; v jsonb; result jsonb := '{}';
BEGIN
 IF target IS NULL THEN RETURN '{"n":true}'; END IF;
 IF source IS NOT DISTINCT FROM target THEN RETURN '{}'; END IF;
 IF source IS NULL OR jsonb_typeof(source)<>'object' OR jsonb_typeof(target)<>'object' THEN
  RETURN jsonb_build_object('v',target);
 END IF;
 FOR k,v IN SELECT * FROM jsonb_each(target) LOOP
  IF NOT source ? k OR source->k IS DISTINCT FROM v THEN
   changed:=changed||jsonb_build_object(k,public.entity_history_diff(source->k,v));
  END IF;
 END LOOP;
 FOR k IN SELECT * FROM jsonb_object_keys(source) LOOP
  IF NOT target ? k THEN removed:=removed||to_jsonb(k); END IF;
 END LOOP;
 IF changed<>'{}' THEN result:=result||jsonb_build_object('o',changed); END IF;
 IF removed<>'[]' THEN result:=result||jsonb_build_object('d',removed); END IF;
 RETURN result;
END $$;

-- Applies a patch of `entity_history_diff` to `base`.
CREATE OR REPLACE FUNCTION public.entity_history_apply(base jsonb, patch jsonb) RETURNS jsonb
    LANGUAGE plpgsql IMMUTABLE
    AS $$
DECLARE result jsonb; k text; v jsonb;
BEGIN
 IF patch IS NULL THEN RETURN base; END IF;
 IF patch ? 'n' THEN RETURN NULL; END IF;
 IF patch ? 'v' THEN RETURN patch->'v'; END IF;
 IF NOT (patch ? 'o' OR patch ? 'd') THEN RETURN base; END IF;
 result:=CASE WHEN jsonb_typeof(base)='object' THEN base ELSE '{}' END;
 FOR k,v IN SELECT * FROM jsonb_each(coalesce(patch->'o','{}')) LOOP
  result:=jsonb_set(result,ARRAY[k],coalesce(public.entity_history_apply(result->k,v),'null'),true);
  IF v ? 'n' THEN result:=result-k; END IF;
 END LOOP;
 FOR k IN SELECT * FROM jsonb_array_elements_text(coalesce(patch->'d','[]')) LOOP
  result:=result-k;
 END LOOP;
 RETURN result;
END $$;

CREATE OR REPLACE FUNCTION public.capture_entity_history() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE rowdata jsonb;t text;k text;s jsonb;a jsonb;p jsonb;kind text;h record;relative integer;
BEGIN
 rowdata:=CASE WHEN TG_OP='DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END;
 t:=rowdata->>'tenant';kind:=TG_ARGV[0];k:=CASE WHEN TG_ARGV[1]='tenant' THEN 'base' ELSE rowdata->>TG_ARGV[1] END;
 IF TG_WHEN='BEFORE' THEN
  IF NOT EXISTS(SELECT 1 FROM entity_history WHERE tenant=t AND entity=kind AND entity_id=k AND transaction_id=txid_current()) THEN
   s:=entity_history_snapshot(kind,t,k);
   -- A creation needs nothing at commit: its after state is derived.
   INSERT INTO entity_history(tenant,entity,entity_id,transaction_id,actor,source,reason,before_state,compact,finalized,batch_id)
   VALUES(t,kind,k,txid_current(),nullif(current_setting('veyndo.actor',true),''),coalesce(nullif(current_setting('veyndo.source',true),''),'system'),nullif(current_setting('veyndo.reason',true),''),s,true,s IS NULL,nullif(current_setting('veyndo.history_batch',true),''));
  END IF;
 ELSE
  SELECT id,before_state,compact INTO h FROM entity_history WHERE tenant=t AND entity=kind AND entity_id=k AND transaction_id=txid_current() AND NOT finalized;
  IF NOT FOUND THEN RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END; END IF;
  a:=entity_history_snapshot(kind,t,k);
  IF NOT h.compact THEN
   UPDATE entity_history SET after_state=a,finalized=true WHERE id=h.id;
  ELSIF a IS NOT DISTINCT FROM h.before_state THEN
   UPDATE entity_history SET before_state=NULL,before_patch='{}',finalized=true WHERE id=h.id;
  ELSIF a IS NULL THEN
   UPDATE entity_history SET finalized=true WHERE id=h.id;
  ELSE
   SELECT count(*) FILTER (WHERE x.compact AND x.before_patch IS NOT NULL) INTO relative
   FROM (SELECT e.compact,e.before_patch FROM entity_history e WHERE e.tenant=t AND e.entity=kind AND e.entity_id=k AND e.id<h.id ORDER BY e.id DESC LIMIT 15) x
   HAVING count(*)=15;
   p:=entity_history_diff(a,h.before_state);
   IF coalesce(relative,0)>=15 OR pg_column_size(p)>=pg_column_size(h.before_state) THEN
    UPDATE entity_history SET finalized=true WHERE id=h.id;
   ELSE
    UPDATE entity_history SET before_state=NULL,before_patch=p,finalized=true WHERE id=h.id;
   END IF;
  END IF;
 END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

-- Versions of one entity older than `upper` (exclusive), newest first, with their before and
-- after states, at most `wanted` of them; `changes_only` skips versions that changed nothing.
CREATE OR REPLACE FUNCTION public.entity_history_states(p_tenant text, p_entity text, p_id text, upper bigint, wanted integer, changes_only boolean)
    RETURNS TABLE(id bigint, actor text, source text, reason text, created_at timestamp with time zone, batch_id text, before_state jsonb, after_state jsonb)
    LANGUAGE plpgsql STABLE
    AS $$
DECLARE anchor_id bigint; anchor_state jsonb; r record; cur jsonb; b jsonb; a jsonb; emitted integer := 0; started boolean := false;
BEGIN
 -- The nearest version above the window whose before state is stored in full.
 SELECT e.id,e.before_state INTO anchor_id,anchor_state FROM entity_history e
 WHERE e.tenant=p_tenant AND e.entity=p_entity AND e.entity_id=p_id AND e.id>=upper
   AND (NOT e.compact OR e.before_patch IS NULL)
 ORDER BY e.id LIMIT 1;
 IF anchor_id IS NOT NULL THEN cur:=anchor_state; started:=true; END IF;
 FOR r IN SELECT e.id,e.actor,e.source,e.reason,e.created_at,e.batch_id,e.compact,e.before_state,e.before_patch,e.after_state
  FROM entity_history e
  WHERE e.tenant=p_tenant AND e.entity=p_entity AND e.entity_id=p_id AND e.id<coalesce(anchor_id,9223372036854775807)
  ORDER BY e.id DESC
 LOOP
  IF NOT started THEN cur:=entity_history_snapshot(p_entity,p_tenant,p_id); started:=true; END IF;
  IF r.compact THEN
   a:=cur;
   b:=CASE WHEN r.before_patch IS NULL THEN r.before_state ELSE entity_history_apply(a,r.before_patch) END;
  ELSE
   a:=r.after_state; b:=r.before_state;
  END IF;
  cur:=b;
  CONTINUE WHEN r.id>=upper;
  CONTINUE WHEN changes_only AND b IS NOT DISTINCT FROM a;
  id:=r.id; actor:=r.actor; source:=r.source; reason:=r.reason; created_at:=r.created_at; batch_id:=r.batch_id;
  before_state:=b; after_state:=a;
  RETURN NEXT;
  emitted:=emitted+1;
  EXIT WHEN emitted>=wanted;
 END LOOP;
END $$;
