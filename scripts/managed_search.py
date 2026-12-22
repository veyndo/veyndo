#!/usr/bin/env python3
"""Real PostgreSQL/Qdrant synchronization; synthetic embeddings test transport, not AI quality."""
from testing.database import psql
import hashlib, json, os, pathlib, socket, subprocess, uuid, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, urlunsplit
root=pathlib.Path(__file__).resolve().parents[1]
qdrant_url=os.environ.get("QDRANT_URL")
if not qdrant_url:raise SystemExit("Managed-search verification requires an explicitly configured QDRANT_URL")
state={"outage":False,"batches":[],"rerank":[],"bad_rerank":False}
old_request=threading.Event()
release_old=threading.Event()
class Embed(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def forward(self):
        if state['outage']:
            self.send_response(503);self.end_headers();return
        data=self.rfile.read(int(self.headers.get('Content-Length',0))) or None
        req=urllib.request.Request(qdrant_url+self.path,data=data,method=self.command,headers={'Content-Type':'application/json'})
        try:
            with urllib.request.urlopen(req,timeout=15) as response: code=response.status;body=response.read()
        except urllib.error.HTTPError as e:code=e.code;body=e.read()
        self.send_response(code);self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(body)
    def do_GET(self): self.forward()
    def do_PUT(self): self.forward()
    def do_POST(self):
        if self.path=='/rerank':
            body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            state['rerank'].append(body)
            assert len(body['texts'])<=24 and all(len(t)<=4000 for t in body['texts'])
            result=[{'index':i if not state['bad_rerank'] else 0,'score':float(i)} for i in range(len(body['texts']))]
            self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(json.dumps(result).encode());return
        if self.path!='/api/embed':return self.forward()
        body=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        assert self.path=='/api/embed' and body['truncate'] is False
        state['batches'].append(body['input'])
        if body['model']==state.get('hold_model') and any('Edit before model rollout' in text for text in body['input']):
            old_request.set()
            if not release_old.wait(20):
                self.send_error(503)
                return
        self.send_response(200); self.send_header('Content-Type','application/json'); self.end_headers()
        # A business model lies farther from every query than the rest, so only the domain filter can let it through.
        texts=body['input'] if isinstance(body['input'],list) else [body['input']]
        self.wfile.write(json.dumps({'embeddings':[([0.8,0.6]+[0.0]*382) if t.startswith('Business model ') else [1.0]+[0.0]*383 for t in texts]}).encode())
fixture=ThreadingHTTPServer(('127.0.0.1',0),Embed)
threading.Thread(target=fixture.serve_forever,daemon=True).start()
with socket.socket() as probe:
    probe.bind(('127.0.0.1',0)); port=probe.getsockname()[1]
env={**os.environ,'BIND_ADDR':f'127.0.0.1:{port}','SHOP_DOMAIN_SUFFIX':'veyndo.ai','OLLAMA_URL':f'http://127.0.0.1:{fixture.server_port}','EMBEDDING_MODEL':'synthetic-managed-contract-'+uuid.uuid4().hex[:8],'EMBEDDING_MODEL_REVISION':'0','QDRANT_URL':f'http://127.0.0.1:{fixture.server_port}','RERANKER_URL':f'http://127.0.0.1:{fixture.server_port}'}
base=f'http://127.0.0.1:{port}'; token=os.environ['MERCHANT_TOKEN']
def qdrant(path,body=None,method=None):
    req=urllib.request.Request(qdrant_url+path,data=None if body is None else json.dumps(body).encode(),method=method,headers={'Content-Type':'application/json'})
    with urllib.request.urlopen(req,timeout=15) as response:return json.load(response)['result']
def call(path,body=None,tenant='atelier',host=None,status=200):
    headers={'Content-Type':'application/json','Authorization':'Bearer '+token,'x-tenant':tenant}
    if host: headers['Host']=host
    req=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers=headers)
    try:
        with urllib.request.urlopen(req,timeout=30) as r: code=r.status; value=json.load(r)
    except urllib.error.HTTPError as e: code=e.code;value=json.load(e)
    assert code==status,(code,value)
    return value

def sql(text):
    return subprocess.check_output(psql(os.environ['DB_CONTAINER'],'commerce',os.environ['TEST_DATABASE'],'-XqAt','-v','ON_ERROR_STOP=1'),input=text,text=True).strip()
# Own database: prior suites' tenant catalogs, central providers and index leases are unrelated work.
fixture_db='commerce_managed_'+uuid.uuid4().hex[:12]
db=urlsplit(env['DATABASE_URL']); db_user=db.username or 'commerce'
subprocess.run(psql(os.environ['DB_CONTAINER'],db_user,'postgres','-v','ON_ERROR_STOP=1','-c','CREATE DATABASE '+fixture_db),check=True)
env['DATABASE_URL']=urlunsplit(db._replace(path='/'+fixture_db))
env['TEST_DATABASE']=fixture_db
os.environ['TEST_DATABASE']=fixture_db
log=open(root/'.run/managed-search.log','w')
process=None
replacement=None
old_namespace='legacy-'+uuid.uuid4().hex[:8]
suffix='product_v2_'+hashlib.sha256(env['EMBEDDING_MODEL'].encode()).hexdigest()[:16]+'_384'
old_collection=old_namespace+'_'+suffix
canonical_collection='veyndo_'+suffix
conflict_collection='identity-conflict-'+uuid.uuid4().hex[:8]
try:
    shape={'vectors':{'text':{'size':384,'distance':'Cosine'}}}
    qdrant('/collections/'+old_collection,shape,'PUT')
    sentinel=str(uuid.uuid4())
    qdrant('/collections/'+old_collection+'/points?wait=true',{'points':[{'id':sentinel,'vector':{'text':[1.0]+[0.0]*383},'payload':{'tenant':'identity-fixture','object_id':'retained-before-rename'}}]},'PUT')
    def migrate_namespace(success=True):
        job=subprocess.run([str(root/'target/debug/veyndo')],cwd=root,env={**env,'BOOTSTRAP_MODE':'migrate','QDRANT_NAMESPACE_MIGRATE_FROM':old_namespace},stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,timeout=60)
        assert (job.returncode==0)==success,('Unexpected migration job result',job.returncode)
        return job.stdout
    migrate_namespace()
    assert qdrant('/collections/'+canonical_collection+'/points/'+sentinel)['id']==sentinel
    assert qdrant('/collections/'+old_collection+'/points/'+sentinel)['payload']['object_id']=='retained-before-rename'
    assert 'Qdrant namespace aliases created: 0' in migrate_namespace()
    qdrant('/collections/'+conflict_collection,shape,'PUT')
    qdrant('/collections/aliases',{'actions':[{'delete_alias':{'alias_name':canonical_collection}},{'create_alias':{'alias_name':canonical_collection,'collection_name':conflict_collection}}]})
    migrate_namespace(False)
    assert next(a for a in qdrant('/aliases')['aliases'] if a['alias_name']==canonical_collection)['collection_name']==conflict_collection
    assert qdrant('/collections/'+old_collection+'/points/'+sentinel)['id']==sentinel
    qdrant('/collections/aliases',{'actions':[{'delete_alias':{'alias_name':canonical_collection}},{'create_alias':{'alias_name':canonical_collection,'collection_name':old_collection}}]})
    print('PASS real migration job preserves existing Qdrant point IDs, reuses physical collections, retries idempotently and rejects alias collisions without changing data')
    process=subprocess.Popen([str(root/'target/debug/veyndo')],cwd=root,env=env,stdout=log,stderr=log)
    for _ in range(100):
        if process.poll() is not None: raise RuntimeError('Managed search app failed; see .run/managed-search.log')
        try: call('/health');break
        except OSError: time.sleep(.1)
    assert sql("SELECT count(*) FROM pg_extension WHERE extname IN ('age','vector')")=='0'
    assert sql("SELECT udt_name FROM information_schema.columns WHERE table_name='semantic_products' AND column_name='embedding'")=='_float4'
    print('PASS ordinary PostgreSQL has no AGE/vector dependency')
    # Existing sources must rebuild automatically when the configured model changes.
    name='veyndo_product_v2_'+hashlib.sha256(env['EMBEDDING_MODEL'].encode()).hexdigest()[:16]+'_384'
    for _ in range(200):
        if sql("SELECT (SELECT count(*) FROM vector_index_queue WHERE tenant IN ('atelier','workshop'))+(SELECT count(*) FROM embedding_jobs WHERE tenant IN ('atelier','workshop'))")=='0' and sql("SELECT count(*) FROM embedding_generations WHERE tenant IN ('atelier','workshop') AND phase='complete'")=='2':break
        time.sleep(.1)
    assert sql("SELECT (SELECT count(*) FROM vector_index_queue WHERE tenant IN ('atelier','workshop'))+(SELECT count(*) FROM embedding_jobs WHERE tenant IN ('atelier','workshop'))")=='0',sql("SELECT tenant,kind,object_id,attempts FROM vector_index_queue UNION ALL SELECT tenant,kind,object_id,attempts FROM embedding_jobs")
    assert sql("SELECT count(*) FROM embedding_generations WHERE tenant IN ('atelier','workshop') AND phase='complete' AND model='"+env['EMBEDDING_MODEL']+"'")== '2'
    for tenant in ['atelier','workshop']:
        found=call('/api/knowledge/search',{'query':'contract candidate'},tenant)
        assert found['mode']=='hybrid' and found['hasIndexedProducts'] and len(found['hits'])==6,found
        assert found['graph']['tenant']==tenant and found['reranked']
        assert [h['rerankScore'] for h in found['hits']]==sorted([h['rerankScore'] for h in found['hits']],reverse=True)
    assert sql("SELECT count(*) FROM pg_indexes WHERE indexname IN ('knowledge_confirmed_query_type','knowledge_confirmed_query_text')")=='2'
    # Terminal synthetic jobs cannot be consumed; assert the actual API projection at every delta.
    sql("INSERT INTO embedding_jobs(tenant,kind,object_id,attempts,error_code) SELECT 'workshop','product','diagnostic-'||g,8,'embedding_provider_failed' FROM generate_series(1,1000) g")
    def diagnostics():return {v['code']:v['count'] for v in call('/api/knowledge/status',tenant='workshop')['errors']}
    assert diagnostics()=={'embedding_provider_failed':1000}
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=4) as concurrent_updates:
        list(concurrent_updates.map(lambda start:sql("UPDATE embedding_jobs SET error_code='embedding_geometry_invalid' WHERE tenant='workshop' AND object_id LIKE 'diagnostic-%' AND substring(object_id FROM 12)::integer BETWEEN "+str(start)+" AND "+str(start+124)),[1,126,251,376]))
    assert diagnostics()=={'embedding_provider_failed':500,'embedding_geometry_invalid':500}
    sql("UPDATE embedding_jobs SET error_code=NULL WHERE tenant='workshop' AND object_id LIKE 'diagnostic-%' AND substring(object_id FROM 12)::integer<=250")
    assert diagnostics()=={'embedding_provider_failed':500,'embedding_geometry_invalid':250}
    assert call('/api/knowledge/status',tenant='atelier')['errors']==[]
    sql("DELETE FROM embedding_jobs WHERE tenant='workshop' AND object_id LIKE 'diagnostic-%'")
    assert diagnostics()=={}
    # Readers add the shop's unfolded deltas to the base row; the indexing worker folds them in later.
    assert sql("SELECT s.pending_jobs+COALESCE((SELECT sum(d.pending_jobs) FROM knowledge_index_deltas d WHERE d.tenant=s.tenant),0) FROM knowledge_index_status s WHERE s.tenant='workshop'")=='0'
    print('PASS 1000 historical failed jobs backfill native diagnostic counters exactly across concurrent error changes, reset, deletion and foreign-shop reads')
    state['bad_rerank']=True
    assert not call('/api/knowledge/search',{'query':'lamp'},'workshop')['reranked']
    state['bad_rerank']=False
    print('PASS bounded real reranker transport validates candidate mapping and safely falls back on malformed responses')
    # 90 nearer enterprise passages fill the 64 vector candidates; a business model must still be found in its domain.
    sql("INSERT INTO knowledge_documents(tenant,id,title,content_hash,content,source_type,kind) SELECT 'workshop','crowd-'||g,'Crowd '||g,'crowd-'||g,'Crowding passage '||g,'text','document' FROM generate_series(1,90) g; INSERT INTO knowledge_chunks(tenant,document_id,position,text) SELECT 'workshop','crowd-'||g,0,'Crowding passage '||g FROM generate_series(1,90) g")
    call('/api/merchant/commerce/models/compile',{'rootId':'crowded-rental','versionReq':'=1.0.0','definitions':[{'id':'crowded-rental','version':'1.0.0','parameters':{},'entries':[{'kind':'capability','entryId':'main','capability':'orders.fulfilment','version':'^1.0.0'}],'exports':['main']}]},'workshop')
    for _ in range(300):
        if int(sql("SELECT count(*) FROM knowledge_chunks WHERE tenant='workshop' AND embedding IS NOT NULL AND (document_id LIKE 'crowd-%' OR document_id LIKE 'model-%')"))>90 and sql("SELECT count(*) FROM vector_index_queue WHERE tenant='workshop' AND kind='document'")=='0':break
        time.sleep(.1)
    domain=lambda name,tenant='workshop':call('/api/knowledge/domains/search',{'domain':name,'query':'zzqqxx'},tenant)
    crowded=domain('business_model')
    assert crowded['semantic']=={'state':'used'} and {s['origin']['id'] for s in crowded['sources']}=={'crowded-rental'},crowded
    assert domain('enterprise')['sources'] and all('origin' not in s for s in domain('enterprise')['sources'])
    assert not domain('business_model','atelier')['sources']
    state['outage']=True
    hidden=domain('business_model')
    assert hidden['sources']==[] and hidden['semantic']=={'state':'unavailable','reason':'vector_index_unavailable'},hidden
    state['outage']=False
    sql("DELETE FROM knowledge_documents WHERE tenant='workshop' AND (id LIKE 'crowd-%' OR origin_kind IS NOT NULL)")
    # The timed recovery below must measure its own deletion, not the 91 deletions of this case.
    for _ in range(1200):
        if sql("SELECT count(*) FROM vector_index_queue WHERE tenant='workshop' AND kind='document'")=='0':break
        time.sleep(.1)
    assert sql("SELECT count(*) FROM vector_index_queue WHERE tenant='workshop' AND kind='document'")=='0'
    print('PASS Qdrant filters by the stored knowledge domain before its candidate limit; an unreachable index is reported as unavailable, never as an empty domain')
    result=qdrant('/collections/'+name+'/points/query',{'query':[1.0]+[0.0]*383,'using':'text','filter':{'must':[{'key':'tenant','match':{'value':'workshop'}}]},'limit':100,'with_payload':True})
    assert len(result['points'])==int(sql("SELECT count(*) FROM products WHERE tenant='workshop'")) and all(p['payload']['tenant']=='workshop' for p in result['points'])
    print('PASS real Qdrant persists tenant/model-scoped vectors and Core hydrates current commerce rows')
    call('/store-api/product',{},'atelier','workshop.veyndo.ai',400)
    call('/store-api/product',{},'missing','missing.veyndo.ai',404)
    assert len(call('/store-api/product',{},'workshop','workshop.veyndo.ai')['elements'])==6
    print('PASS shop hostname rejects unknown shops and conflicting tenant headers')
    state['outage']=True
    sql("DELETE FROM semantic_products WHERE tenant='workshop' AND product_id='lamp'")
    # Observe a real failed publication before recovery; sleeping can miss the
    # worker or consume several backoff attempts on a loaded integration database.
    for _ in range(300):
        failed=sql("SELECT coalesce(error_code,'') FROM vector_index_queue WHERE tenant='workshop' AND kind='product' AND object_id='lamp'")
        if failed=='vector_publication_unavailable':break
        time.sleep(.1)
    assert failed=='vector_publication_unavailable', failed
    assert sql("SELECT count(*) FROM vector_index_queue WHERE tenant='workshop' AND kind='product' AND object_id='lamp'")=='1'
    assert call('/api/knowledge/search',{'query':'lamp'},'workshop')['mode']=='lexical'
    state['outage']=False
    print('PASS unavailable Qdrant retains durable deletion and commerce search falls back to SQL')
    recovered_at=time.monotonic()
    for _ in range(300):
        points=qdrant('/collections/'+name+'/points/count',{'exact':True,'filter':{'must':[{'key':'tenant','match':{'value':'workshop'}},{'key':'object_id','match':{'value':'lamp'}}]}})
        if points['count']==0:break
        time.sleep(.1)
    assert points['count']==0, sql("SELECT attempts,error_code,available_at,lease_until FROM vector_index_queue WHERE tenant='workshop' AND object_id='lamp'")
    print(f'Index deletion recovered in {time.monotonic()-recovered_at:.2f}s after observed provider outage')
    assert qdrant('/collections/'+name+'/points/count',{'exact':True,'filter':{'must':[{'key':'tenant','match':{'value':'atelier'}}]}})['count']==int(sql("SELECT count(*) FROM products WHERE tenant='atelier'"))
    assert qdrant('/collections/'+canonical_collection+'/points/'+sentinel)['id']==sentinel
    print('PASS durable delete through the migrated alias removes the right tenant vector without deleting another shop or the retained pre-rename point')
    sql("INSERT INTO products(tenant,id,name,category,description,price,tax_rate,stock) SELECT 'workshop','batch-'||g,'Batch '||g,'fixtures','Automatic source '||g,10,19,10 FROM generate_series(1,150) g")
    for _ in range(400):
        if sql("SELECT count(*) FROM semantic_products WHERE tenant='workshop' AND product_id LIKE 'batch-%'")=='150':break
        time.sleep(.1)
    assert sql("SELECT count(*) FROM semantic_products WHERE tenant='workshop' AND product_id LIKE 'batch-%'")=='150'
    assert all(len(batch)<=32 for batch in state['batches']) and any(len(batch)>1 for batch in state['batches'])
    before=sql("SELECT content_hash FROM semantic_products WHERE tenant='workshop' AND product_id='batch-1'")
    sql("UPDATE products SET description='Changed automatic source' WHERE tenant='workshop' AND id='batch-1'")
    for _ in range(100):
        after=sql("SELECT content_hash FROM semantic_products WHERE tenant='workshop' AND product_id='batch-1'")
        if after!=before:break
        time.sleep(.1)
    assert after!=before
    sql("UPDATE products SET price=11,stock=9 WHERE tenant='workshop' AND id='batch-1'")
    assert sql("SELECT count(*) FROM embedding_jobs WHERE tenant='workshop' AND object_id='batch-1'")=='0'
    print('PASS 150 products index automatically in bounded batches; source changes re-embed, commerce-only changes do not')
    with socket.socket() as probe:
        probe.bind(('127.0.0.1',0))
        replacement_port=probe.getsockname()[1]
    new_model=env['EMBEDDING_MODEL']+'-changed'
    state['hold_model']=env['EMBEDDING_MODEL']
    sql("UPDATE products SET description='Edit before model rollout' WHERE tenant='workshop' AND id='batch-1'")
    assert old_request.wait(15), 'Old worker did not start the held embedding request'
    replacement_env={**env,'BIND_ADDR':f'127.0.0.1:{replacement_port}',
                     'EMBEDDING_MODEL':new_model,'EMBEDDING_MODEL_REVISION':'1'}
    replacement=subprocess.Popen([str(root/'target/debug/veyndo')],cwd=root,
                                 env=replacement_env,stdout=log,stderr=log)

    for _ in range(100):
        if sql("SELECT model_revision FROM embedding_generations WHERE tenant='workshop'")=='1':
            break
        time.sleep(.1)
    else:
        raise AssertionError('New generation did not take ownership during the old provider call')
    release_old.set()

    def current_batch():
        return sql(f"SELECT count(*) FROM semantic_products WHERE tenant='workshop' AND product_id LIKE 'batch-%' AND embedding_model='{new_model}'")

    for _ in range(400):
        assert replacement.poll() is None and process.poll() is None, 'An embedding worker stopped during rollout'
        complete=sql(f"SELECT count(*) FROM embedding_generations WHERE tenant IN ('atelier','workshop') AND phase='complete' AND model='{new_model}' AND model_revision=1")
        if complete=='2' and current_batch()=='150':break
        time.sleep(.1)
    assert complete=='2' and current_batch()=='150'
    # Prove a later tick and a real edit cannot be claimed by the still-running old worker.
    sql("UPDATE products SET description='Edited during model rollout' WHERE tenant='workshop' AND id='batch-1'")
    for _ in range(150):
        if sql(f"SELECT count(*) FROM semantic_products WHERE tenant='workshop' AND product_id='batch-1' AND embedding_model='{new_model}' AND content_hash=encode(sha256(convert_to('Batch 1'||chr(10)||'fixtures'||chr(10)||'Edited during model rollout','UTF8')),'hex')")=='1':break
        time.sleep(.1)
    else:
        raise AssertionError('An edit during rollout did not reach the new model')
    assert process.poll() is None
    assert sql("SELECT count(*) FROM embedding_generations WHERE tenant IN ('atelier','workshop') AND model_revision=1")=='2'
    assert current_batch()=='150'
    assert call('/api/knowledge/search',{'query':'lamp'},'workshop')['hits']
    print('PASS overlapping model revisions converge, index new edits and keep search available')

finally:
    release_old.set()
    for runtime in (replacement,process):
        if runtime is not None:runtime.terminate();runtime.wait(timeout=15)
    log.close();fixture.shutdown()
    # These physical collections and their alias were created solely by this fixture.
    for collection in [old_collection,conflict_collection]:
        try:qdrant('/collections/'+collection,method='DELETE')
        except urllib.error.HTTPError as error:
            if error.code!=404:raise
    subprocess.run(psql(os.environ['DB_CONTAINER'],db_user,'postgres','-v','ON_ERROR_STOP=1','-c','DROP DATABASE '+fixture_db+' WITH (FORCE)'),check=True)
