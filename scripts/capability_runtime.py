"""Prove contract synthesis, independent installation and receipt recovery on a disposable Rust server."""
import copy
import hashlib
import json
import os
import socket
import subprocess
import time
import urllib.error
import urllib.request
import uuid
from urllib.parse import urlsplit, urlunsplit

from testing.database import psql
from testing.runtime import ROOT, artifact_path, serve, stop

suffix = uuid.uuid4().hex[:12]
database = 'capabilities_' + suffix
url = urlsplit(os.environ['DATABASE_URL'])
assert not os.getenv('DATABASE_RUNTIME_URL') and not os.getenv('DATABASE_TENANT_URL')
with socket.socket() as sock:
    sock.bind(('127.0.0.1', 0))
    address = f"127.0.0.1:{sock.getsockname()[1]}"
base = 'http://' + address
env = dict(os.environ, DATABASE_URL=urlunsplit(url._replace(path='/'+database)), BIND_ADDR=address,
           PROCESS_ROLE='all', PLATFORM_SECRET_KEY=os.urandom(32).hex(), APP_SERVICES='{}')


def sql(statement, db=database):
    command = psql(os.environ.get('TEST_DB_CONTAINER', 'veyndo-postgres-1'),
                   url.username or 'commerce', db, '-v', 'ON_ERROR_STOP=1', '-Atq')
    return subprocess.check_output(command, input=statement, text=True, timeout=45).strip()


def call(path, body=None, actor=None):
    req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json', **(actor or {})})
    with urllib.request.urlopen(req, timeout=60) as response:
        return json.load(response)


def op(actor, name, args, deny=False):
    reply = call('/mcp', {'jsonrpc':'2.0', 'id':1, 'method':'tools/call',
                 'params':{'name':'merchant.'+name, 'arguments':args}}, actor)
    assert bool(reply.get('error') or reply.get('result', {}).get('isError')) == deny, (name, reply.get('error'))
    if not deny:
        return reply['result']['structuredContent']


def extend(owner, sandbox):
    invite = call('/api/workspace/invitations', {'email':suffix+'review@example.test','role':'admin'}, owner)
    user = call('/api/auth/accept', {'invitationToken':invite['token'],'name':'Reviewer','password':password})
    colleague = {**sandbox, 'Authorization':'Bearer '+user['token']}
    library = json.loads((ROOT/'sdks/cli/examples/commerce/extension.json').read_text())
    for module in library['modules']:
        module['locale'] = call('/api/developer', actor=owner)['mainLocale']
    library['operations'] = []
    target = [{'name':library['modules'][0]['port'], 'version':'^1'}]
    goal = dict(library, targets=target, modules=[], checks=[])
    def plan(source, actor=sandbox):
        return op(actor, 'operations.package', {'source':source})
    missing = plan(goal)
    assert not missing['ready'] and not missing['satisfied'] and missing['gaps'][0]['kind']=='missingPort'
    source = dict(library, targets=target)
    incompatible = dict(source, targets=[dict(target[0],version='^2')])
    assert not plan(incompatible)['ready']
    negative = copy.deepcopy(source)
    negative['checks'][1]['allowed'] = True
    assert not plan(negative)['ready']
    proposed = plan(source, colleague)
    assert proposed['ready'] and not proposed['satisfied'] and len(proposed['lock']['order'])==2, proposed['gaps']
    ticketed = dict(source,ticket=proposed['ticket'])
    approved = {'source':ticketed,'permissions':proposed['permissions'],'approve':True,'digest':proposed['reviewDigest']}
    assert not plan(ticketed, colleague)['independentReviewer']
    op(sandbox,'operations.launch',dict(approved,source=source),True)
    reviewed = plan(ticketed)
    assert reviewed['independentReviewer'] and reviewed['reviewDigest']==approved['digest']
    op(sandbox,'operations.launch',dict(approved,permissions=['unauthorized']),True)
    assert not plan(goal)['satisfied']
    # Lose the final contract inside a real transaction. Even the first install must roll back.
    last = source['modules'][0]['id']
    assert last.replace('_','').isalnum() and stage.replace('-','').replace('_','').isalnum()
    sql(f"""CREATE FUNCTION lose_binding() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN IF NEW.id='{last}' THEN NEW.contract=NULL; END IF; RETURN NEW; END $$;
        CREATE TRIGGER lose_binding BEFORE UPDATE OF contract ON app_packages
        FOR EACH ROW EXECUTE FUNCTION lose_binding()""")
    op(sandbox,'operations.launch',approved,True)
    sql("DROP TRIGGER lose_binding ON app_packages; DROP FUNCTION lose_binding()")
    installed = {p['id'] for p in call('/api/apps',actor=sandbox)['packages']}
    assert installed.isdisjoint(proposed['lock']['order'])
    result = op(sandbox,'operations.launch',approved)
    assert result['satisfied'] and not result['published'] and len(result['installations'])==2
    for request in [goal,source]:
        verified = plan(request)
        assert verified['satisfied'] and not verified['ready'] and not verified['lock']['order']
        assert all(p['installed'] for p in verified['lock']['providers'])
    assert not plan(incompatible)['satisfied']
    assert not plan(negative)['satisfied']
    for provider in result['providers']:
        reply = call('/api/apps/'+provider['provider']+'/actions/'+provider['action'], {}, sandbox)
        assert isinstance(reply['elements'],list)
    assert not any(p['id'] in proposed['lock']['order'] for p in call('/api/apps',actor=owner)['packages'])
    assert plan(goal,colleague)['satisfied']
    revoke = urllib.request.Request(base+'/api/workspace/members/'+user['user']['id'],method='PUT',
                  data=json.dumps({'role':'admin','active':False}).encode(),headers={'Content-Type':'application/json',**owner})
    with urllib.request.urlopen(revoke,timeout=30) as reply:
        assert reply.status==200
    try:
        op(colleague,'operations.package',{'source':goal},True)
    except urllib.error.HTTPError as error:
        assert error.code in (401,403)
    assert plan(goal)['satisfied']
    print('PASS missing port, version, held-out tests, review, rollback, original goal on active providers and revoked caller',flush=True)


def enqueue(intent, key):
    args = {'program':intent,'requestId':key+'_'+suffix}
    review = op(sandbox,'operations.run',args)
    assert not review['queued'] and review['derivation']['selected']==0, review.get('derivation',{}).get('diagnostics')
    return op(sandbox,'operations.run',dict(args,approve=True,digest=review['digest']))['taskId']


def finished(task):
    for _ in range(400):
        status = op(sandbox,'run.status',{'id':task})
        if status['state'] not in ['queued','running']:
            return status
        time.sleep(.1)
    raise AssertionError('Worker did not finish')


def source_guard(server):
    """Archive the basis after approval while the queue has no worker."""
    passage = "Prüfung π "+suffix
    doc = call('/api/knowledge/documents', {'title':'Reference','content':'Ω '+passage+' end'},sandbox)
    path = '/api/knowledge/documents/'+doc['id']
    detail = call(path,actor=sandbox)
    pin = dict(scope=stage, operation=name, purpose='read_authority',documentId=doc['id'],
               revision=doc['revision'], locale=detail['locale'],contentHash=doc['contentHash'],
               start=2,length=len(passage),
               passageDigest=hashlib.sha256(json.dumps(passage,ensure_ascii=False).encode()).hexdigest())
    intent = dict(basic,expect=[observe],basis=[pin])
    args = dict(program=intent, requestId='basis_'+suffix)
    preview = op(sandbox,'operations.run',args)
    assert passage not in json.dumps(preview,ensure_ascii=False)
    for change in [dict(scope=owner['x-tenant']),dict(passageDigest='0'*64),dict(revision=2),dict(start=3)]:
        op(sandbox,'operations.run',dict(args,program=dict(intent,basis=[dict(pin,**change)])),True)
    accepted = dict(args, approve=True, digest=preview['digest'])
    op(sandbox,'operations.run',dict(accepted,program=dict(intent,basis=[dict(pin,purpose='changed')])),True)
    done = finished(op(sandbox,'operations.run',accepted)['taskId'])
    assert done['state']=='ready' and done['preview']['passed']
    stop(server)
    http = serve(dict(env,PROCESS_ROLE='http',BOOTSTRAP_MODE='serve'),base,log)
    try:
        # Even the first mutation must not start when an assumption for its downstream read expires.
        before = sql(f"SELECT count(*) FROM carts WHERE tenant='{stage}'")
        queued = enqueue(dict(intent,allowWrites=['cart.create'],expect=[dict(observe,after=['cart.create'])]),'waiting')
        assert op(sandbox,'run.status',{'id':queued})['state']=='queued'
        call(path+'/lifecycle',{'revision':1,'archived':True,'approve':True},sandbox)
        op(sandbox,'operations.run',args,True)
    finally:
        stop(http)
    worker = serve(dict(env,BOOTSTRAP_MODE='serve'),base,log)
    try:
        result = finished(queued)
        assert result['state']=='failed' and result['commerce']['completed']==0, result
        assert before==sql(f"SELECT count(*) FROM carts WHERE tenant='{stage}'")
        print('PASS scoped text, purpose, revision, accepted source and withdrawal after review before dispatch',flush=True)
        return worker
    except BaseException:
        stop(worker)
        raise


def linked_program(server):
    """Two names, two records, one operation. Change one branch, then revoke after a receipt."""
    docs = [call('/api/knowledge/documents', {'title':key,'content':'Evidence '+key},sandbox) for key in ['one','two']]
    saved = '/api/apps/collective_quality/actions/save_batches'
    def save(index, rev):
        fields = {'lot':docs[index]['id'],'status':'inspected' if rev else 'received'}
        result = call(saved, {'id':'reference'+str(index),'revision':rev,'fields':fields},sandbox)
        assert result['revision']==rev+1
    for i in range(2):
        save(i,0)
    links = ['installed.left','installed.right']
    reads = ['@left','@right']
    intent = dict(basic, maxCalls=4, providers={},instances={},expect=[])
    for i in range(2):
        intent['providers'][links[i]]=dict(port='supply.quality',version='^1',record='reference'+str(i),
              revision=1,field='lot',semantic='source.id',expectedId=docs[i]['id'])
        intent['instances'][reads[i]]=dict(operation='knowledge.source.detail',revision=docs[i]['revision'],inputs={'source':links[i]})
        intent['expect'].append(dict(operation=reads[i],field='revision',equals=docs[i]['revision']))
    def inspect(program,deny=False,actor=sandbox):
        return op(actor,'operations.run',dict(program=program,requestId='inspect_'+suffix),deny)
    for change in [dict(field='sample'),dict(expectedId=docs[1]['id']),dict(version='^2'),
                   dict(semantic='cart.credential'),dict(revision=2),dict(port='logistics.dispatch')]:
        bad = copy.deepcopy(intent)
        bad['providers'][links[0]].update(change)
        inspect(bad,True)
    inspect(dict(intent,scope=owner['x-tenant']),True,owner)
    sister=call('/api/environments',{'name':'Unrelated environment'},owner)['id']
    inspect(dict(intent,scope=sister),True,{**owner,'x-tenant':sister})
    review=inspect(intent)
    assert review.get('calls')==4,review.get('derivation',{}).get('diagnostics')
    assert review['providers'][links[0]]['version']=='1.0.0'
    choice=review['derivation']['choices'][0]
    assert len(choice['stamps'])==4 and set(choice['stamps'])==set(links+reads)
    assert all(len(s['bindings'])==1 for s in choice['program']['steps'] if 'instance' in s)
    outcome=finished(enqueue(intent,'linked'))
    assert outcome['state']=='ready' and outcome['preview']['passed'] and outcome['commerce']['completed']==4,outcome
    assert len(outcome['preview']['evidence'][0]['checks'])==2
    save(0,1)
    inspect(intent,True)
    intent['providers'][links[0]]['revision']=2
    intent['previous']=choice['stamps']
    changed=inspect(intent)
    assert changed['digest']!=review['digest']
    assert set(changed['derivation']['choices'][0]['changed'])=={links[0],reads[0]}
    op(sandbox,'operations.run',dict(program=intent,requestId='inspect_'+suffix,approve=True,digest=review['digest']),True)
    print('PASS two managed references, two native reads, scoped identity and selective revision invalidation',flush=True)
    # A real worker is killed after the provider receipt, before the next receipt commits.
    one=dict(basic,providers={links[0]:intent['providers'][links[0]]},instances={reads[0]:intent['instances'][reads[0]],
        '@write':dict(operation='cart.create',after=[reads[0]])},calls=['@write'],allowWrites=['@write'],expect=intent['expect'][:1])
    count=f"SELECT count(*) FROM carts WHERE tenant='{stage}'"
    independent=dict(basic,instances={'@unrelated':dict(operation='knowledge.source.detail',revision=docs[1]['revision'])},
          arguments={'@unrelated':{'id':docs[1]['id']}},expect=[dict(operation='@unrelated',field='revision',equals=docs[1]['revision'])])
    mixed=dict(one,maxCalls=4,instances={**one['instances'],**independent['instances']},
               arguments=independent['arguments'],expect=one['expect']+independent['expect'])
    original=inspect(mixed)['derivation']['choices'][0]['stamps']
    assert len(original)==4
    for revoke in [False,True]:
        prefix='revoked' if revoke else 'replay'
        before=int(sql(count))
        sql(f"""CREATE FUNCTION hold_link() RETURNS trigger LANGUAGE plpgsql AS $$
          BEGIN IF NEW.run_key='{prefix}_{suffix}' AND NEW.run_checkpoint ? 'commerce-1' AND NOT (OLD.run_checkpoint ? 'commerce-1')
          THEN PERFORM pg_sleep(10); RAISE EXCEPTION 'fixture'; END IF; RETURN NEW; END $$;
          CREATE TRIGGER hold_link BEFORE UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION hold_link()""")
        task=enqueue(one,prefix)
        for _ in range(150):
            if sql("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep' AND query LIKE '%UPDATE tasks%')")=='t':
                break
            time.sleep(.1)
        else:
            raise AssertionError('No native receipt attempt')
        server.kill()
        server.wait(timeout=15)
        assert task.replace('-','').replace('_','').isalnum()
        where=f"tenant='{stage}' AND id='{task}'"
        sql("DROP TRIGGER hold_link ON tasks; DROP FUNCTION hold_link()")
        proof=sql(f"SELECT md5((run_checkpoint->'commerce-0')::text) FROM tasks WHERE {where}")
        assert proof and int(sql(count))==before
        if revoke:
            sql(f"UPDATE app_packages SET active=false WHERE tenant='{stage}' AND id='collective_quality'")
        sql(f"UPDATE tasks SET run_until=now()-interval '1 second' WHERE {where}")
        server=serve(dict(env,BOOTSTRAP_MODE='serve'),base,log)
        try:
            state=finished(task)
            assert state['state']==('failed' if revoke else 'ready'),state
            assert int(sql(count))==before+(0 if revoke else 1)
            assert proof==sql(f"SELECT md5((run_checkpoint->'commerce-0')::text) FROM tasks WHERE {where}")
            if revoke:
                inspect(one,True)
                survivor=inspect(independent)['derivation']['choices'][0]['stamps']
                assert survivor=={'@unrelated':original['@unrelated']}
                assert finished(enqueue(independent,'independent'))['preview']['passed']
            print('PASS provider receipt after restart, revoked =',revoke,flush=True)
        except BaseException:
            stop(server)
            raise
    # Both reads and authenticated replay must retain version constraints until the write.
    docid=docs[1]['id']
    assert docid.replace('-','').replace('_','').isalnum()
    final=copy.deepcopy(independent)
    final['instances']['@effect']=dict(operation='cart.create',after=['@unrelated'])
    final.update(calls=['@effect'],allowWrites=['@effect'])
    sql(f"""CREATE FUNCTION hold_pending() RETURNS trigger LANGUAGE plpgsql AS $$
      BEGIN IF NEW.run_key='stale_{suffix}' AND NEW.run_pending='commerce-1'
      THEN PERFORM pg_sleep(10); RAISE EXCEPTION 'fixture'; END IF; RETURN NEW; END $$;
      CREATE TRIGGER hold_pending BEFORE UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION hold_pending()""")
    before=sql(count)
    task=enqueue(final,'stale')
    for _ in range(120):
        if sql("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep' AND query LIKE '%UPDATE tasks%')")=='t':
            break
        time.sleep(.1)
    else:
        raise AssertionError('No dependent mutation attempt')
    source=f"tenant='{stage}' AND id='{docid}'"
    # A competing owner cannot win the race at the admission boundary.
    sql(f"""DO $$ BEGIN PERFORM 1 FROM knowledge_documents WHERE {source} FOR UPDATE NOWAIT;
          RAISE EXCEPTION 'write not protected'; EXCEPTION WHEN lock_not_available THEN NULL; END $$""")
    server.kill()
    server.wait(timeout=15)
    sql("DROP TRIGGER hold_pending ON tasks; DROP FUNCTION hold_pending()")
    assert task.replace('-','').replace('_','').isalnum()
    sql(f"""UPDATE knowledge_documents SET revision=revision+1,archived=true WHERE {source};
         UPDATE tasks SET run_until=now()-interval '1 second' WHERE tenant='{stage}' AND id='{task}'""")
    server=serve(dict(env,BOOTSTRAP_MODE='serve'),base,log)
    try:
        state=finished(task)
        assert state['state']=='failed' and state['commerce']['completed']==1 and sql(count)==before,state
        print('PASS native revision locked during dispatch and stale receipt blocked before the dependent write',flush=True)
    except BaseException:
        stop(server)
        raise
    return server


def interrupt(server, saved):
    # A test-only trigger blocks the database statement at a precise boundary.
    # Roll back that statement even if the client disconnect is detected late.
    key = ('saved_' if saved else 'pending_')+suffix
    boundary = "NEW.run_state='ready'" if saved else "OLD.run_pending IS NOT NULL AND NEW.run_checkpoint ? 'commerce-0'"
    sql(f"""CREATE FUNCTION hold_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN IF NEW.run_key='{key}' AND {boundary} THEN PERFORM pg_sleep(8);
        RAISE EXCEPTION 'interrupted fixture'; END IF; RETURN NEW; END $$;
        CREATE TRIGGER hold_receipt BEFORE UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION hold_receipt()""")
    count = f"SELECT count(*) FROM carts WHERE tenant='{stage}'"
    before = int(sql(count))
    intent = dict(basic, calls=['cart.create'],allowWrites=['cart.create'],
                  expect=[dict(observe,after=['cart.create'])])
    task = enqueue(intent,'saved' if saved else 'pending')
    for _ in range(100):
        if sql("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep' AND query LIKE '%UPDATE tasks%')")=='t':
            break
        time.sleep(.08)
    else:
        raise AssertionError('Expected worker at receipt boundary')
    server.kill()
    server.wait(timeout=15)
    sql("DROP TRIGGER hold_receipt ON tasks; DROP FUNCTION hold_receipt()")
    assert int(sql(count))==before+1
    assert task.replace('-','').replace('_','').isalnum() and stage.replace('-','').replace('_','').isalnum()
    where = f"tenant='{stage}' AND id='{task}'"
    checkpoint = sql(f"SELECT md5(run_checkpoint::text) FROM tasks WHERE {where}")
    assert sql(f"SELECT run_pending IS NULL FROM tasks WHERE {where}")==('t' if saved else 'f')
    sql(f"UPDATE tasks SET run_until=now()-interval '1 second' WHERE {where}")
    resumed = serve(dict(env,BOOTSTRAP_MODE='serve'),base,log)
    try:
        status = finished(task)
        assert status['state']==('ready' if saved else 'uncertain'),status
        assert int(sql(count))==before+1 and sql(f"SELECT md5(run_checkpoint::text) FROM tasks WHERE {where}")==checkpoint
        if saved:
            assert status['preview']['evidence'][0]['state']=='satisfied' and status['commerce']['completed']==2
        else:
            assert status['preview'] is None and not status['commerce']['completed']
        print('PASS real worker restart with', 'authenticated receipt replay' if saved else 'ambiguous effect blocked',flush=True)
        return resumed
    except BaseException:
        stop(resumed)
        raise


sql('CREATE DATABASE '+database,'postgres')
server = None
try:
    with artifact_path('capability-runtime.log').open('w') as log:
        server = serve(env,base,log)
        password = 'Synthetic-capability-2026!'
        account = call('/api/auth/register', {'workspaceId':'kernel-'+suffix,'workspaceName':'Kernel',
                        'email':suffix+'@example.test','password':password,'name':'Owner'})
        owner = {'x-tenant':account['workspace'],'Authorization':'Bearer '+account['token']}
        stage = call('/api/environments',{'name':'Isolation'},owner)['id']
        sandbox = {**owner,'x-tenant':stage}
        basic = {'format':6,'scope':stage,'maxCalls':3}
        name = 'knowledge.autonomy.status'
        observed = finished(enqueue(dict(basic,calls=[name]),'observed'))['preview']
        assert observed['passed'] is None and observed['evidence'][0]['state']=='observed'
        observe = {'operation':name,'field':'enabled','equals':True}
        for expected in [True,False]:
            goal = dict(basic,expect=[dict(observe,equals=expected)])
            status = finished(enqueue(goal,'goal'+str(expected)))
            evidence = status['preview']['evidence'][0]
            assert status['state']=='ready' and evidence['validated']==1
            assert 'enabled' not in json.dumps(evidence)
            if status['preview']['passed']:
                observe = goal['expect'][0]
                assert evidence['state']=='satisfied'
            else:
                assert evidence['state']=='unmet'
            if expected:
                first = evidence['state']
            else:
                assert first!=evidence['state']
        print('PASS successful execution distinct from observed, satisfied and unmet expectations',flush=True)
        server = source_guard(server)
        extend(owner,sandbox)
        server = linked_program(server)
        server = interrupt(server,True)
        server = interrupt(server,False)
finally:
    if server is not None and server.poll() is None:
        stop(server)
    sql('DROP DATABASE '+database+' WITH (FORCE)','postgres')
