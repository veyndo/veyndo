-- One authoritative identity snapshot: credential, active grants and selected workspace (environment, app digest and channel resolve via core/ports).
WITH credential AS (
 SELECT user_id,default_tenant,scopes,app_id,package_digest,app_permissions,agent_key,key_expiry,simulated FROM (
  SELECT user_id,default_tenant,NULL::jsonb AS scopes,NULL::text AS app_id,NULL::text AS package_digest,NULL::jsonb AS app_permissions,NULL::text AS agent_key,NULL::bigint AS key_expiry,false AS simulated,0 AS priority FROM user_sessions WHERE digest=$1 AND expires_at>now()
  UNION ALL SELECT i.user_id,i.tenant,i.permissions,i.app_id,i.package_digest,i.app_permissions,CASE WHEN i.agent_budget IS NOT NULL THEN i.id END,CASE WHEN isfinite(i.expires_at) THEN floor(extract(epoch FROM i.expires_at))::bigint END,false,1 FROM integration_keys i
  WHERE i.digest=$1 AND i.expires_at>now()
  UNION ALL SELECT k.user_id,k.tenant,k.scopes,NULL,NULL,NULL,NULL,floor(extract(epoch FROM k.expires_at))::bigint,false,1 FROM oauth_tokens k JOIN oauth_clients c ON c.tenant=k.tenant AND c.id=k.client_id
  WHERE k.digest=$1 AND k.expires_at>now() AND c.revoked_at IS NULL AND c.expires_at>now()
  UNION ALL SELECT m.id,m.tenant,m.permissions,NULL,NULL,NULL,NULL,floor(extract(epoch FROM m.expires_at))::bigint,true,1 FROM simulated_members m WHERE m.digest=$1 AND m.expires_at>now()
 ) c ORDER BY priority LIMIT 1
), members AS (
 SELECT tenant,role,permissions FROM membership_grants WHERE user_id=(SELECT user_id FROM credential) AND active
), chosen AS (
 SELECT coalesce($2,CASE WHEN EXISTS(SELECT 1 FROM members WHERE tenant=c.default_tenant) THEN c.default_tenant ELSE (SELECT min(tenant) FROM members) END) AS tenant FROM credential c
)
SELECT c.user_id AS "user_id!",c.default_tenant AS "default_tenant!",c.scopes,c.app_id,c.package_digest,c.app_permissions,c.agent_key,c.key_expiry,c.simulated AS "simulated!",s.tenant,
 coalesce((SELECT jsonb_agg(jsonb_build_object('tenant',tenant,'role',role,'permissions',permissions)) FROM members),'[]'::jsonb) AS "memberships!"
FROM credential c CROSS JOIN chosen s;
