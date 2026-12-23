"""Control-plane regressions on the real HTTP/database path; disposable synthetic shops and local model wire fixtures only."""
import json, threading, time, urllib.request, urllib.error, os, pathlib, subprocess, socket, tempfile, signal
from testing.native_tools import response as native_response
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def sovereign_mode(req,save,written,settings,captured,owner,seed,oh,h,check,base):
    """One operator switch refuses hosted providers on the real HTTP path; a local sink proves no request leaves for them."""
    hits=[]
    class Sink(BaseHTTPRequestHandler):
        def log_message(self,*args): pass
        def do_POST(self):
            self.rfile.read(int(self.headers.get('Content-Length',0)));hits.append(self.path)
            self.send_response(500);self.end_headers()
    sink=ThreadingHTTPServer(('127.0.0.1',0),Sink)
    threading.Thread(target=sink.serve_forever,daemon=True).start()
    def chat(provider):
        r=urllib.request.Request(base+'/api/agent/chat',data=json.dumps({'message':'Describe the shop without changes','inference':{'provider':provider}}).encode(),headers={'Content-Type':'application/json',**h(owner,seed)})
        try:
            with urllib.request.urlopen(r,timeout=90) as response:return response.status,json.load(response)
        except urllib.error.HTTPError as e:return e.code,json.load(e)
    try:
        hosted=json.loads(json.dumps(settings))
        hosted['providers']['openai']={'endpoint':f'http://127.0.0.1:{sink.server_address[1]}','enabled':True,'model':'hosted-fixture'}
        open_mode=save({'revision':written['revision'],'settings':hosted,'keys':{'openai':'synthetic-hosted-key-not-a-real-credential'}})
        assert open_mode['effective']['sovereignty']['enabled'] is False
        # With the mode off the hosted route is live: the request reaches the sink.
        chat('openai');assert hits, 'the hosted provider fixture must be reachable before the switch'
        before,chats=len(hits),len([v for v in captured if v[0]=='/api/chat'])
        foreign=json.loads(json.dumps(hosted));foreign['sovereign']=True
        foreign['providers']['ollama']={**hosted['providers']['ollama'],'endpoint':'https://ollama.example.com'}
        refused=req('/api/platform/ai',{'revision':open_mode['revision'],'settings':foreign},oh,422,method='PUT')
        assert 'text' in json.dumps(refused)
        on=save({'revision':open_mode['revision'],'settings':{**hosted,'sovereign':True}})
        report=on['effective']['sovereignty']
        assert on['settings']['sovereign'] is True and report['enabled'] and report['holds'] and report['refusedProviders']==['openai','anthropic']
        merchant=req('/api/agent/providers',headers=h(owner,seed))
        listed={v['id']:v['configured'] for v in merchant['providers']}
        assert listed=={'platform':True,'ollama':True,'openai':False,'anthropic':False} and merchant['defaultProvider']=='ollama'
        routes={v['use']:v for v in merchant['sovereignty']['routes']}
        assert routes['text']['host']=='127.0.0.1' and routes['text']['selfHosted'] and routes['text']['admitted'] and not routes['images']['admitted']
        assert 'synthetic' not in json.dumps(merchant) and str(sink.server_address[1]) not in json.dumps(merchant)
        for provider in ['openai','anthropic']:
            status,body=chat(provider)
            assert status!=200 or body['messages'][-1]['data'].get('preview',{}).get('inference')!=provider,(provider,status,body)
        assert len(hits)==before, 'a hosted provider received a request in sovereign mode'
        status,body=chat('platform')
        assert status==200 and body['messages'][-1]['data']['preview']['inference']=='ollama'
        assert len([v for v in captured if v[0]=='/api/chat'])>chats
        check('sovereign AI mode: hosted providers receive no request and are listed as unavailable, the self-hosted route still answers, an external endpoint cannot be saved')
        current=req('/api/platform/ai',headers=oh)
        save({'revision':current['revision'],'settings':settings,'clearKeys':{'openai':True}})
    finally:
        sink.shutdown();sink.server_close()


def disabled_providers(req,save,oh,h,other,fixture,check):
    """Disabled providers save beside an enabled, keyed default; placeholders inherit; tests list models without storing."""
    current=req('/api/platform/ai',headers=oh)
    form=json.loads(json.dumps(current['settings']))
    form['providers']['ollama']['enabled']=False
    form['providers']['anthropic']['enabled']=False
    refused=req('/api/platform/ai',{'revision':current['revision'],'settings':form},oh,400,method='PUT')
    assert 'default provider must be enabled' in json.dumps(refused)
    form['defaultProvider']='anthropic';form['providers']['anthropic']['enabled']=True
    keyless=req('/api/platform/ai',{'revision':current['revision'],'settings':form,'clearKeys':{'anthropic':True}},oh,422,method='PUT')
    assert 'no API key' in json.dumps(keyless)
    form['defaultProvider']='openai';form['providers']['anthropic']['enabled']=False
    saved=save({'revision':current['revision'],'settings':form,'keys':{'openai':'synthetic-openai-key-not-a-real-credential'}})
    stored=saved['stored']['providers']
    assert stored['ollama']['enabled'] is False and stored['anthropic']=={'enabled':False}, stored
    assert saved['readiness']['ollama']['issues'][0]=='disabled' and saved['readiness']['openai']['ready'] is True, saved['readiness']
    check('disabled Ollama and Claude are saved beside an enabled OpenAI default; a keyless default and a disabled default are refused; deployment values stay inherited')
    probe=req('/api/platform/ai/test',{'provider':'ollama','endpoint':f'http://127.0.0.1:{fixture.server_address[1]}','model':'inherited-fixture'},oh)
    assert probe['reachable'] and probe['reason'] in ('ok','notFound','httpError'), probe
    elsewhere=req('/api/platform/ai/test',{'provider':'openai','endpoint':'https://models.example.test/v1'},oh)
    assert elsewhere['reason']=='keyMissing' and 'synthetic' not in json.dumps(elsewhere), elsewhere
    req('/api/platform/ai/test',{'provider':'openai'},h(other),403)
    check('connection test reaches a model endpoint, never sends a stored key to another address and is operator-only')
    latest=req('/api/platform/ai',headers=oh)
    form['defaultProvider']='ollama';form['providers']['ollama']['enabled']=True;form['providers']['anthropic']['enabled']=True
    save({'revision':latest['revision'],'settings':form,'clearKeys':{'openai':True}})


def verify(req, sql, owner, other, seed, empty, oh, h, check, base):
    for path in ['/api/platform/ai','/api/platform/infrastructure','/api/platform/shops/'+seed]:
        req(path, headers=h(other), expected=403)
    shop=req('/api/platform/shops/'+seed,headers=oh)
    assert shop['counts']['products']>0 and shop['members'][0]['email']==owner['user']['email']
    assert shop['status']=='active' and shop['createdAt'] and shop['salesChannels']
    assert 'studioUrl' in shop['urls']
    infra=req('/api/platform/infrastructure',headers=oh)
    assert infra['database']['healthy'] and infra['database']['bytes']>0 and infra['process']['poolConnections']>0
    assert 'containerCpuPercent' in infra['resources']
    check('operator-only shop dossier and real infrastructure measurements, including explicit unavailable resource values')
    captured=[]
    class Model(BaseHTTPRequestHandler):
        def log_message(self,*args): pass
        def do_POST(self):
            data=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            captured.append((self.path,self.headers.get('Authorization'),data['model']))
            if self.path=='/api/embed':
                self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers()
                self.wfile.write(json.dumps({'embeddings':[[1.0]+[0.0]*15 for _ in data['input']]}).encode())
                return
            answer={'summary':'Synthetic inherited provider wire fixture','changes':[],'experience':None,'expected_experience_revision':None}
            if data.get('tools'):answer={'tool_calls':[]}
            self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers()
            self.wfile.write(json.dumps(native_response(data,answer,'ollama') if data.get('tools') else {'message':{'content':json.dumps(answer)},'done_reason':'stop'}).encode())
    fixture=ThreadingHTTPServer(('127.0.0.1',0),Model)
    threading.Thread(target=fixture.serve_forever,daemon=True).start()
    original_data=sql('SELECT data::text FROM platform_ai WHERE id=true;')
    original=req('/api/platform/ai',headers=oh)
    settings=json.loads(json.dumps(original['settings']))
    settings['defaultProvider']='ollama'
    settings['providers']['ollama']={'endpoint':f'http://127.0.0.1:{fixture.server_address[1]}','enabled':True,'model':'inherited-fixture'}
    key='synthetic-encrypted-key-not-a-real-credential'
    def save(body,expected=200):return req('/api/platform/ai',body,oh,expected,method='PUT')
    try:
        written=save({'revision':original['revision'],'settings':settings,'keys':{'ollama':key}})
        assert written['keyStored']['ollama'] and key not in json.dumps(written)
        persisted=sql('SELECT secrets::text FROM platform_ai WHERE id=true;')
        assert key not in persisted and 'ollama' in persisted
        entry=req('/api/platform/audit?action=ai.updated&limit=1',headers=oh)['elements'][0]
        assert entry['details']=={'defaultProvider':'ollama','sovereign':False},entry
        save({'revision':original['revision'],'settings':settings},409)
        for tenant in [seed,other['workspace']]:
            account=owner if tenant==seed else other
            chat=req('/api/agent/chat',{'message':'Describe the shop without changes','inference':{'provider':'platform','model':'ignored-stale-client-model'}},h(account,tenant))
            assert chat['messages'][-1]['data']['preview']['inference']=='ollama'
        # A new independent process must decrypt the persisted key and use the same default.
        with socket.socket() as probe:
            probe.bind(('127.0.0.1',0));replica_port=probe.getsockname()[1]
        with tempfile.TemporaryFile() as log:
            root=pathlib.Path(__file__).resolve().parents[1]
            replica=subprocess.Popen([str(root/'target/debug/veyndo')],cwd=root,env={**os.environ,'BIND_ADDR':f'127.0.0.1:{replica_port}'},stdout=log,stderr=log)
            try:
                for _ in range(100):
                    try:
                        urllib.request.urlopen(f'http://127.0.0.1:{replica_port}/health',timeout=1).close();break
                    except OSError:time.sleep(.1)
                r=urllib.request.Request(f'http://127.0.0.1:{replica_port}/api/agent/chat',data=json.dumps({'message':'Restarted-process inheritance fixture'}).encode(),headers={'Content-Type':'application/json',**h(owner,seed)})
                with urllib.request.urlopen(r,timeout=20) as response:
                    assert json.load(response)['messages'][-1]['data']['preview']['inference']=='ollama'
            finally:
                replica.send_signal(signal.SIGINT);replica.wait(timeout=20)
        chats=[v for v in captured if v[0]=='/api/chat']
        # Automatic indexing may concurrently call the same inherited Ollama host.
        # Check each native endpoint/model explicitly rather than treating an embed as a fourth chat.
        expected_models={'/api/chat':'inherited-fixture','/api/embed':os.getenv('EMBEDDING_MODEL','qwen3-embedding:0.6b')}
        # Each merchant interaction has a read-decision phase and a final proposal phase.
        assert len(chats)==6 and all(auth=='Bearer '+key and model==expected_models.get(path) for path,auth,model in captured), [(path,model,auth=='Bearer '+key) for path,auth,model in captured]
        req('/api/platform/ai',{'revision':written['revision'],'settings':settings,'keys':{'ollama':'denied'}},h(other),403,method='PUT')
        check('encrypted write-only keys and central model reach two independent shops; stale revisions and foreign saves rejected')
        sovereign_mode(req,save,written,settings,captured,owner,seed,oh,h,check,base)
        disabled_providers(req,save,oh,h,other,fixture,check)
    finally:
        current=req('/api/platform/ai',headers=oh)
        save({'revision':current['revision'],'settings':original['settings'],'clearKeys':{'ollama':True}})
        sql("UPDATE platform_ai SET data='"+original_data.replace("'","''")+"'::jsonb WHERE id=true;")
        time.sleep(5.1)
        fixture.shutdown();fixture.server_close()
    for shop in [seed]:
        def change(state,revision,**extra):return req('/api/platform/shops/'+shop+'/status',{'status':state,'revision':revision,'reason':'Synthetic regression',**extra},oh)
        paused=change('paused',1)
        event=sql(f"INSERT INTO outbox(tenant,kind,data) VALUES('{shop}','platform.paused.fixture','{{}}') RETURNING id;").splitlines()[0]
        time.sleep(1.2)
        assert sql(f"SELECT delivered_at IS NULL FROM outbox WHERE id={int(event)}")=="t"
        req('/store-api/product',{}, {'x-tenant':shop},503)
        req('/api/search/product',{},h(owner,shop))
        req('/api/agent/chat',{'message':'must not run'},h(owner,shop),503)
        req('/api/platform/shops/'+shop+'/status',{'status':'active','revision':1,'reason':'stale'},oh,409)
        req('/api/platform/shops/'+shop+'/status',{'status':'archived','revision':paused['revision'],'reason':'missing confirmation'},oh,400)
        archived=change('archived',paused['revision'],confirmShopId=shop)
        req('/api/search/product',{},h(owner,shop),410)
        assert int(sql(f"SELECT count(*) FROM products WHERE tenant='{shop}'"))>0
        assert req('/api/platform/shops/'+shop,headers=oh)['status']=='archived'
        restored=change('active',archived['revision'])
        assert restored['status']=='active'
        for _ in range(30):
            if sql(f"SELECT delivered_at IS NOT NULL FROM outbox WHERE id={int(event)}")=="t":break
            time.sleep(.1)
        assert sql(f"SELECT delivered_at IS NOT NULL FROM outbox WHERE id={int(event)}")=="t"
        req('/store-api/product',{}, {'x-tenant':shop})
        req('/api/platform/shops/'+shop+'/status',{'status':'paused','revision':restored['revision'],'reason':'foreign'},h(other),403)
    check('pause blocks customer/AI actions; read-only merchant access survives; revision/confirmation guards protect recoverable trash and restoration')
    # Host selection uses actual middleware, without altering local/public DNS.
    def host(path,host,expected=200,extra=None):
        r=urllib.request.Request(base+path,headers={'Host':host,**(extra or {})})
        try:
            with urllib.request.urlopen(r) as response:status=response.status
        except urllib.error.HTTPError as e:status=e.code
        assert status==expected,(host,path,status)
    host('/health','admin.veyndo.ai');host('/','admin.veyndo.ai')
    host('/health',seed+'.veyndo.ai')
    host('/health',seed+'.veyndo.ai',400,{'x-tenant':other['workspace']})
    host('/health','unknown-'+seed+'.veyndo.ai',404)
    for id in ['admin','app','api','www','mail','platform','invalid-']:
        req('/api/platform/shops',{'id':id,'name':'Reserved'},oh,400)
    check('admin service host and real tenant subdomains resolve; conflicting/unknown tenant hosts and reserved/dangling IDs rejected')
    # Known HTTP failures preserve exact statuses; legacy totals stay explicitly unclassified.
    sql(f"INSERT INTO channel_metrics(tenant,channel,calls,failures) VALUES('{seed}','mcp',12,12) ON CONFLICT(tenant,channel) DO UPDATE SET calls=channel_metrics.calls+12,failures=channel_metrics.failures+12;")
    req('/mcp',{'jsonrpc':'2.0','id':1,'method':'initialize'}, {'x-tenant':seed,'Origin':'https://untrusted.example.test'},403)
    req('/store-api/product/not-a-real-product?diagnostic=private-query-canary',headers={'x-tenant':seed},expected=404)
    req('/store-api/product',{'limit':0},{'x-tenant':seed},400)
    # Wait only for the bounded telemetry flush; these are diagnostic counters, not commerce records.
    time.sleep(1.2)
    traffic=req('/api/platform/shops/'+seed,headers=oh)['traffic']
    assert any(r['channel']=='api' and r['timedCalls']>0 for r in traffic)
    assert all(r['totalMs']>=0 and r['maxMs']>=0 for r in traffic)
    check('persisted API latency uses measured-call counts, so historical unmeasured requests do not dilute averages')

    mcp=next(r for r in traffic if r['channel']=='mcp')
    assert mcp['responses']['403']>=1 and mcp['failures']-sum(mcp['responses'].values())>=12
    storefront=next(r for r in traffic if r['channel']=='storefront')
    assert storefront['responses']['404']>=1 and storefront['responses']['400']>=1
    summary=req('/api/platform/overview',headers=oh)
    # Overview and infrastructure use the same response aggregation; staging is excluded only in overview.
    assert next(r for r in summary['channels'] if r['channel']=='mcp')['responses']['403']>=1
    infra=req('/api/platform/infrastructure',headers=oh)
    assert next(r for r in infra['channels'] if r['channel']=='mcp')['responses']['403']>=1
    foreign=req('/api/platform/shops/'+other['workspace'],headers=oh)
    assert all(r.get('responses',{}).get('403',0)==0 for r in foreign['traffic'] if r['channel']=='mcp')
    check('HTTP response statuses persist across flushes; historical failures are unclassified and foreign shop metrics do not inherit them')

    req('/mcp',{'jsonrpc':'2.0','id':2,'method':'initialize'}, {'x-tenant':seed,'Origin':'https://untrusted.example.test'},403)
    time.sleep(1.2)
    second=next(r for r in req('/api/platform/shops/'+seed,headers=oh)['traffic'] if r['channel']=='mcp')
    assert second['responses']['403']==mcp['responses']['403']+1
    assert second['failures']-sum(second['responses'].values())==mcp['failures']-sum(mcp['responses'].values())
    logs=pathlib.Path(os.environ.get('TEST_SERVER_LOG',pathlib.Path(__file__).resolve().parents[1]/'artifacts/integration-server.log')).read_text()
    assert 'route=/store-api/product/{id} status=404' in logs
    assert 'private-query-canary' not in logs and 'not-a-real-product' not in logs
    check('second telemetry flush adds exact statuses without double counting; HTTP logs contain route templates and omit object IDs/query strings')
