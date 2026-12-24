#!/usr/bin/env python3
"""Strict non-owner PostgreSQL runtime, pool isolation, inventory and two-replica invalidation regressions."""
import concurrent.futures
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from testing.runtime import ROOT, artifact_path, run, serve, stop
from testing.database import psql
from testing.pooler import Pooler
from security import core_hardening
from security import authenticated_scope
from testing import inventory_batch

env = dict(os.environ)
role = 'runtime_' + uuid.uuid4().hex[:12]
password = uuid.uuid4().hex
url = urllib.parse.urlsplit(env['DATABASE_URL'])
owner = urllib.parse.unquote(url.username or 'commerce')
database = env['TEST_DATABASE']
processes = []
pooler = None
tenant_pooler = None
tenant_role = None

def sql(text, fail=False):
    result = subprocess.run(psql(env['TEST_DB_CONTAINER'],owner,database,'-qAt','-v','ON_ERROR_STOP=1'), input=text, text=True, capture_output=True)
    if fail:
        assert result.returncode != 0, 'Unsafe SQL unexpectedly succeeded'
    else:
        assert result.returncode == 0, result.stderr
    return result.stdout.strip()

def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]

def call(base, path, body=None, h=None, method=None, expected=200):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
        headers={'Content-Type':'application/json', **(h or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=30) as r:
            code, value = r.status, json.load(r)
    except urllib.error.HTTPError as e:
        code, value = e.code, json.load(e)
    assert code == expected, (path, code, value, expected)
    return value

def scoped(t, statement):
    # Trusted test login sets no system scope; deliberately omit tenant WHERE clauses.
    return sql(f"BEGIN; SET LOCAL ROLE {role}; SELECT set_config('rac.tenant','{t}',true),set_config('rac.system','off',true); {statement}; COMMIT;")

try:
    sql(f"CREATE ROLE {role} LOGIN PASSWORD '{password}' NOSUPERUSER NOBYPASSRLS NOINHERIT; GRANT CONNECT ON DATABASE {database} TO {role}; GRANT USAGE ON SCHEMA public TO {role}; GRANT SELECT,INSERT,UPDATE,DELETE,REFERENCES ON ALL TABLES IN SCHEMA public TO {role}; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA public TO {role};")
    # Fixed app storage remains migration-owned; serving logins need neither CREATE nor table ownership.
    # Same role privileges as documented production runtime: no core TRUNCATE or owner membership.
    runtime_url = urllib.parse.urlunsplit(url._replace(netloc=f'{role}:{password}@{url.hostname}:{url.port}'))
    env.update(DATABASE_RUNTIME_URL=runtime_url, DB_RLS_REQUIRED='true', DB_POOL_MAX='2', DB_POOL_MIN='0',
        PROCESS_ROLE='http', BOOTSTRAP_MODE='serve', TENANT_AI_DAILY_QUOTA='3')
    if env.get('TEST_SIGNED_SCOPE')=='1':
        tenant_role,tenant_url=authenticated_scope.configure(sql,env,role,runtime_url)
        env['PUBLIC_DEFAULT_TENANT']='atelier'
        env['TENANT_AI_DAILY_QUOTA']='1000'
        authenticated_scope.verify(sql,tenant_url,role)
    if env.get('TEST_TRANSACTION_POOLING')=='1':
        pooler=Pooler(runtime_url)
        env.update(DATABASE_RUNTIME_URL=pooler.url,DATABASE_LISTENER_URL=runtime_url,DB_POOLER_MODE='transaction')
        if tenant_role:
            tenant_pooler=Pooler(tenant_url)
            env['DATABASE_TENANT_URL']=tenant_pooler.url
    # Strict startup must reject a role that has a whole-table RLS bypass operation.
    sql(f'GRANT TRUNCATE ON products TO {role};')
    with artifact_path('production-unsafe-role.log').open('w') as bad_log:
        rejected = subprocess.Popen([str(ROOT/'target/debug/veyndo')], cwd=ROOT,
            env={**env,'BIND_ADDR':f'127.0.0.1:{port()}'}, stdout=bad_log, stderr=bad_log)
        assert rejected.wait(timeout=20) != 0, 'Unsafe runtime role was admitted'
    assert 'Runtime role must not own core tables' in artifact_path('production-unsafe-role.log').read_text(), 'Startup failed before role audit'
    sql(f'REVOKE TRUNCATE ON products FROM {role};')
    print('PASS strict startup rejects a runtime with core TRUNCATE privilege')
    if not tenant_role:core_hardening.before_workers(sql)
    bases = []
    for index in range(2):
        base = f'http://127.0.0.1:{port()}'
        child = {**env, 'PROCESS_ROLE':'all' if index == 0 else 'http', 'BASE_URL':base, 'BIND_ADDR':base.removeprefix('http://')}
        log = artifact_path(f'production-replica-{index}.log').open('w')
        processes.append((serve(child, base, log), log))
        bases.append(base)
    one, two = bases
    h = {'x-tenant':'atelier', 'Authorization':'Bearer '+env['MERCHANT_TOKEN']}
    rotation_started=None
    if tenant_role:
        sql('SELECT public.veyndo_rotate_scope_key();')
        rotation_started=time.monotonic()
        # The direct signed suite repeats the HTTP registry. Pooler acceptance
        # retains native app stage/reactivation/diffs and linked translation work
        # as well as the two-replica/restart/rotation path below.
        registered=json.loads((ROOT/'scripts/testing/suites.json').read_text())['http']
        suites=['workspace_roles','staging','app_schema','app_core_extensions','app_ontology','business_capability','b2b_ucp','translations'] if tenant_pooler else registered
        if selected:=env.get('TEST_SIGNED_HTTP_SUITES'):
            requested=selected.split(',')
            assert set(requested)<=set(registered),'Only registered HTTP suites can be selected'
            suites=[s for s in registered if s in requested]
        for suite in [s for s in suites if s not in ['checkout_review','merchant_operations','tenant_isolation','translations']]:
            command=['python3',f'scripts/{suite}.py']
            if suite=='scalability':command+=['--container',env['TEST_DB_CONTAINER']]
            run(command,{**env,'PROCESS_ROLE':'all','BASE_URL':one,'TEST_SERVER_LOG':str(artifact_path('production-replica-0.log'))})
        # Keep the independent protocol suite free of this deliberately unsettled event.
        # The currency checkpoint restart below also verifies first-tick retirement of these rows.
        core_hardening.before_workers(sql)
    assert scoped('', 'SELECT count(*) FROM products').splitlines()[-1] == '0'
    assert scoped('atelier', "SELECT count(DISTINCT tenant) FROM products").splitlines()[-1] == '1'
    assert scoped('atelier', "SELECT count(*) FROM orders WHERE tenant='workshop'").splitlines()[-1] == '0'
    assert scoped('atelier', "UPDATE products SET stock=999 WHERE tenant='workshop' RETURNING id").splitlines()[-1] == 'atelier|off'
    # Forged same-ID write, not a SELECT that could merely hide a foreign row.
    sql(f"BEGIN; SET LOCAL ROLE {role}; SELECT set_config('rac.tenant','atelier',true); INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock) VALUES('workshop','rls-forged','forged','test','test',1,19,1);", fail=True)
    sql("INSERT INTO currency_price_jobs(tenant,id,data,state) VALUES('atelier','currency-own','{}','completed'),('workshop','currency-foreign','{}','completed');")
    assert scoped('atelier', 'SELECT count(*) FROM currency_price_jobs').splitlines()[-1] == '1'
    assert scoped('atelier', "DELETE FROM currency_price_jobs WHERE tenant='workshop' RETURNING id").splitlines()[-1] == 'atelier|off'
    sql(f"BEGIN; SET LOCAL ROLE {role}; SELECT set_config('rac.tenant','atelier',true); INSERT INTO currency_price_jobs(tenant,id,data) VALUES('workshop','forged','{{}}');",fail=True)
    print('PASS currency job FORCE-RLS hides foreign jobs and rejects foreign delete and forged insert')
    # Exercise a real checkpoint across worker shutdown/restart, not an in-memory queue.
    sql("INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock) SELECT 'atelier','fx_bulk_'||lpad(n::text,3,'0'),'FX batch fixture','test','Synthetic bulk currency fixture',2.14,19,10 FROM generate_series(1,205)n;")
    config = call(one, '/api/merchant/commerce', h=h)
    config['data']['currencies']['definitions'].append({'code':'USD','scale':2,'rate':'1.25','strategy':'fixed'})
    config['data']['currencies']['enabled'].append('USD')
    saved = call(one, '/api/merchant/commerce', {'revision':config['revision'],'data':config['data']},h,'PUT')
    job = call(one, '/api/merchant/currencies/price-jobs', {'revision':saved['revision'],'currency':'USD'},h)
    # A later product sorts inside the ID ceiling; its creation time must exclude it.
    sql("INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock) VALUES('atelier','fx_bulk_999','Future fixture','test','Created after job snapshot',2.14,19,10);")
    for _ in range(200):
        state = call(one, '/api/merchant/currencies/price-jobs/'+job['id'],h=h)
        if state['processed'] >= 100: break
        time.sleep(.03)
    assert state['state']=='queued' and state['processed']==100,state
    stop(processes[0][0])
    slots=int(env['DB_POOL_MAX'])+2
    assert sql(f"SELECT count(*) FROM resource_leases WHERE tenant='__runtime' AND class='db-connections' AND slots={slots}")=='1', 'Graceful shutdown retained a fleet connection reservation'
    # With a process for each role the replica answers and the role of the price jobs carries the job on.
    with artifact_path('production-translation-worker.log').open('w') as log:
        worker = subprocess.Popen([str(ROOT/'target/debug/veyndo')],cwd=ROOT,env={**env,'PROCESS_ROLE':'translation-worker'},stdout=log,stderr=log)
        try:
            for _ in range(300):
                state = call(two, '/api/merchant/currencies/price-jobs/'+job['id'],h=h)
                if state['state']=='completed': break
                time.sleep(.1)
        finally:
            stop(worker)
    assert state['state']=='completed' and state['processed']>=205,state
    resumed = {**env,'PROCESS_ROLE':'all','BASE_URL':one,'BIND_ADDR':one.removeprefix('http://')}
    processes[0] = (serve(resumed,one,processes[0][1]),processes[0][1])
    assert sql(f"SELECT count(*) FROM resource_leases WHERE tenant='__runtime' AND class='db-connections' AND slots={slots}")=='2', 'Restart lost the shared fleet budget'
    assert sql("SELECT count(*) FROM products WHERE tenant='atelier' AND id LIKE 'fx_bulk_%' AND id<>'fx_bulk_999' AND extra->'currencyPrices'->'USD'->>'price'='2.68';")=='205'
    assert sql("SELECT extra->'currencyPrices'->'USD' IS NULL FROM products WHERE tenant='atelier' AND id='fx_bulk_999';")=='t'
    print('PASS the translation worker alone resumes a committed 100-product checkpoint of a price job that another process began; 205 midpoint prices are exact and post-snapshot products excluded')
    sql("INSERT INTO knowledge_hypotheses(tenant,id,kind,evidence,state) VALUES('atelier','currency-recommendation','association','{\"left\":\"mug\",\"right\":\"fx_bulk_001\"}','published');")
    rec = call(one, '/store-api/intelligence/recommendations/mug', h={'x-tenant':'atelier','x-commerce-currency':'USD'})
    assert rec['currencyContext']['code']=='USD' and len(rec['elements'])==1,rec
    assert rec['elements'][0]['price']==2.68 and rec['elements'][0]['currency']=='USD',rec
    channel = {'name':{'en':'Restricted currency recommendations'},'kind':'storefront','active':True,'locales':['en-GB'],'productIds':['mug'],'navigationCategoryId':None}
    call(one, '/api/automation/channels/fx_restricted', {'revision':0,'data':channel},h,'PUT')
    rec = call(one, '/store-api/intelligence/recommendations/mug', h={'x-tenant':'atelier','x-commerce-currency':'USD','sw-sales-channel-id':'fx_restricted'})
    assert rec['elements']==[],rec
    print('PASS approved recommendations use shared currency prices and cannot leak products hidden by the sales channel')
    print('PASS core SQL denies unknown scope, foreign reads/writes and forged insertion without WHERE protection')
    def read(n):
        t = 'atelier' if n % 2 else 'workshop'
        value = call(bases[n % 2], '/store-api/product/mug', h={'x-tenant':t,'x-rac-tenant':'foreign','x-rac-role':'owner'})
        assert value['product']['id'] == 'mug'
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as executor:
        list(executor.map(read, range(40)))
    print('PASS two safe-runtime replicas reuse small pools without losing tenant scope')
    # Proof that personal foreign tenant checks still hold under the RLS runtime.
    sessions = []
    for label in ['alpha','beta']:
        t = label + '-' + uuid.uuid4().hex[:8]
        s = call(one, '/api/auth/register', {'name':label,'email':t+'@example.test','password':'Synthetic-strong-password!','workspaceId':t})
        sessions.append(s)
    call(two, '/api/search/product', {}, {'Authorization':'Bearer '+sessions[0]['token'],'x-tenant':sessions[1]['workspace']}, expected=403)
    print('PASS registration uses admitted provisioning scope; merchant cannot inherit another shop')
    # Platform grants cannot be self-issued. Quotas are optimistic, audited operator changes.
    user = sessions[0]['user']['id']
    operator = {'Authorization':'Bearer '+sessions[0]['token']}
    target = sessions[1]['workspace']
    call(one, f'/api/platform/shops/{target}/quotas', h=operator, expected=403)
    sql(f"INSERT INTO platform_operators(user_id) VALUES('{user}');")
    quota = call(one, f'/api/platform/shops/{target}/quotas', h=operator)
    updated = call(one, f'/api/platform/shops/{target}/quotas', {'dailyAi':2,'revision':quota['revision'],'reason':'two calls a day'}, operator, 'PUT')
    assert updated['dailyAi'] == 2 and updated['revision'] == 2
    call(two, f'/api/platform/shops/{target}/quotas', {'dailyAi':3,'revision':1,'reason':'stale'}, operator, 'PUT', 409)
    call(two, f'/api/platform/shops/{target}/quotas', {'dailyAi':0,'revision':2,'reason':'none'}, operator, 'PUT', 400)
    print('PASS quota administration requires platform grant, rejects stale revisions, and records bounded limits')
    # A corrupted/editable order snapshot cannot inflate a stock release.
    shopper = {'x-tenant':sessions[0]['workspace']}
    stock = call(one, '/store-api/product/lamp', h=shopper)['product']['stock']
    cart = call(one, '/store-api/checkout/cart', {'session':uuid.uuid4().hex}, shopper)
    shopper['sw-context-token'] = cart['token']
    call(one, '/store-api/checkout/cart/line-item', {'items':[{'referencedId':'lamp','quantity':2}]}, shopper)
    order = call(one, '/store-api/checkout/order', {}, {**shopper,'Idempotency-Key':uuid.uuid4().hex})
    oid = order['id']
    sql(f"UPDATE orders SET data=jsonb_set(data,'{{cart,lineItems,0,quantity}}','999') WHERE tenant='{sessions[0]['workspace']}' AND id='{oid}';")
    owner_h = {'x-tenant':sessions[0]['workspace'],'Authorization':'Bearer '+sessions[0]['token'],'Idempotency-Key':uuid.uuid4().hex}
    for _ in range(100):
        if any(j['flow']=='default_order_received' and j['state']=='completed' for j in call(one, '/api/automation/executions', h=owner_h)['jobs']): break
        time.sleep(.05)
    current = call(one, f'/api/merchant/orders/{oid}', h=owner_h)
    body = {'kind':'order','state':'cancelled','revision':current['revision']}
    call(one, f'/api/merchant/orders/{oid}/transition', body, owner_h)
    call(two, f'/api/merchant/orders/{oid}/transition', body, owner_h)
    assert call(two, '/store-api/product/lamp', h=shopper)['product']['stock'] == stock
    assert scoped(sessions[0]['workspace'], f"SELECT quantity,released_at IS NOT NULL FROM order_inventory_reservations WHERE order_id='{oid}'").splitlines()[-1] == '2|t'
    print('PASS allocations ignore corrupted snapshot quantity and release once across replicas')
    inventory_batch.verify(call, bases, owner_h, sessions[0]['workspace'])
    inventory_batch.verify_content(call, bases, owner_h, sessions[0]['workspace'])
    # Existing real SQL suites are repeated with the strict runtime, not only privileged DB fixtures.
    for suite in ['checkout_review', 'merchant_operations', 'tenant_isolation']:
        run(['python3', f'scripts/{suite}.py'], {**env,'BASE_URL':one})
    # Isolate the cache experiment from earlier shops' still-running outbox jobs.
    cache_id='cache-'+uuid.uuid4().hex[:10]
    cache_session=call(one,'/api/auth/register',{'name':'Cache proof','email':cache_id+'@example.test','password':'Synthetic-cache-password!','workspaceId':cache_id})
    cache_h={'x-tenant':cache_session['workspace'],'Authorization':'Bearer '+cache_session['token']}
    cache_id=cache_session['workspace']
    for base in bases:
        call(base, '/api/merchant/commerce', h=cache_h)
    before = [call(base, '/api/runtime', h=h)['performance']['reads']['eventInvalidations'] for base in bases]
    # A worker may invalidate the same new shop meanwhile, so only what this session itself sent counts.
    def sent(listened):
        own=re.search(r'^own:(\d+)$',listened,re.M)[1]
        return [line for line in listened.splitlines() if 'veyndo_read_invalidation' in line and cache_id in line and line.endswith(f'PID {own}.')]
    listen="LISTEN veyndo_read_invalidation; SELECT 'own:'||pg_backend_pid();"
    committed=sql(f"{listen} UPDATE commerce_settings SET revision=revision+1 WHERE tenant='{cache_id}'; SELECT pg_sleep(.2);")
    assert sent(committed),committed
    for _ in range(50):
        after = [call(base, '/api/runtime', h=h)['performance']['reads']['eventInvalidations'] for base in bases]
        if all(b > a for a,b in zip(before,after)): break
        time.sleep(.05)
    assert all(b > a for a,b in zip(before,after)), (before,after)
    revision=sql(f"SELECT revision FROM commerce_settings WHERE tenant='{cache_id}'")
    events=sql(f"SELECT count(*) FROM outbox WHERE tenant='{cache_id}' AND kind='cache.invalidate'")
    rolled_back=sql(f"{listen} BEGIN; UPDATE commerce_settings SET revision=revision+1 WHERE tenant='{cache_id}'; ROLLBACK; SELECT pg_sleep(.2);")
    assert not sent(rolled_back),rolled_back
    assert sql(f"SELECT revision FROM commerce_settings WHERE tenant='{cache_id}'")==revision
    assert sql(f"SELECT count(*) FROM outbox WHERE tenant='{cache_id}' AND kind='cache.invalidate'")==events
    for base in bases:
        assert call(base, '/api/merchant/commerce', h=cache_h)['revision']==int(revision)
    print('PASS committed event reaches both replicas; isolated rollback preserves revision/outbox and emits no notification')
    # Accepted native tasks consume one durable attempt across replicas; malformed chat does not create work.
    ai_h = {'x-tenant':sessions[0]['workspace'],'Authorization':'Bearer '+sessions[0]['token']}
    if tenant_role:
        sql(f"INSERT INTO tenant_resource_limits(tenant,daily_ai) VALUES('{sessions[0]['workspace']}',3) ON CONFLICT(tenant) DO UPDATE SET daily_ai=3")
    stage = call(one, '/api/environments', {'name':'Quota fixture'}, ai_h)['id']
    for index in range(3):
        call(bases[index%2], '/api/agent/chat', {'message':'Local unavailable model quota fixture','background':True,'inference':{'provider':'ollama','model':'unavailable-fixture'}}, {**ai_h,'x-tenant':stage if index==1 else sessions[0]['workspace']})
    call(two, '/api/agent/chat', {'message':'Over quota','background':True}, ai_h, expected=429)
    assert scoped(sessions[0]['workspace'], 'SELECT attempts FROM tenant_ai_usage').splitlines()[-1] == '3'
    print('PASS daily interactive AI quota is atomic and shared across replicas')
    core_hardening.verify(sql,call,bases,h)
    if tenant_role:
        authenticated_scope.verify(sql,tenant_url,role)
        while time.monotonic()-rotation_started<65:time.sleep(.1)
        sql("UPDATE veyndo_authority.keys SET verify_until=now()-interval '1 second' WHERE NOT active")
        for base in bases:call(base,'/store-api/product/mug',h={'x-tenant':'atelier'})
        print('PASS scope signing-key rotation survives both running replicas after the retired key is no longer accepted')
        # Retain the actual restricted logins but stop these owned workers:
        # they must not claim the next fixture's deliberately queued tasks.
        for process, log in processes:
            stop(process); log.close()
        processes.clear()
        # Translation acceptance owns its provider-configured worker. The shared
        # replicas intentionally use an unavailable provider and must not claim
        # its queued jobs. Keep the real restricted logins/poolers for this test.
        if 'translations' in suites:
            run(['python3','scripts/translations.py'],env)
        if not tenant_pooler:
            run(['python3','scripts/agent_authorities.py'],env)
        run(['python3','scripts/durable_agents.py'],env)
        if tenant_role and not tenant_pooler:
            run(['python3','scripts/agentic_scenarios.py'],env)
            # Repeat the real installed-app order callback under the production
            # split logins and signed tenant scope, including batched name reads.
            run(['python3','scripts/marketplaces.py'],{**env,'PROCESS_ROLE':'all'})
finally:
    for process, log in processes:
        stop(process); log.close()
    if pooler:pooler.close()
    if tenant_pooler:tenant_pooler.close()
    # Revoke this fixture's grants in its disposable DB; neither login owns the fixed app tables.
    if tenant_role: sql(f'DROP OWNED BY {tenant_role}; DROP ROLE {tenant_role};')
    sql(f'DROP OWNED BY {role}; DROP ROLE {role};')
