#!/usr/bin/env python3
"""Native AI proposal contract with local model HTTP, real Rust/SQL and no paid model calls."""
import base64,copy,json,os,socket,struct,zlib,random,subprocess,threading,time,urllib.request,urllib.error,uuid
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit,urlunsplit
from testing.database import psql
from testing.runtime import ROOT,artifact_path,serve,stop
from testing.app_approval import consent
state={'invalid':False};seen=[]
class Model(BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_POST(self):
  v=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
  if self.path=='/api/embed':out={'embeddings':[[1.0]+[0.0]*1023 for _ in v['input']]}
  else:
   assert self.path in ['/api/chat','/v1/responses'];seen.append(v)
   m=copy.deepcopy(state['manifest'])
   control={'id':'ai_title','kind':'textbox','entity':m['entities'][0]['name'],'dataField':m['entities'][0]['fields'][1]['name'],'readAction':'list_'+m['entities'][0]['name'],'title':m['name'],'contextBinding':m['views'][0]['blocks'][0]['contextBinding']}
   edits=[('/views/0/blocks/-',control),('/entities/0/publicRead',True),('/entities/0/fields/0/coreReference','customer')]
   if 'edits' in state:edits=state['edits']
   if state['invalid']:edits=[('/entities/0/fields',[])]
   out={'message':{'content':json.dumps({'patch':[{'op':'add','path':path,'valueJson':json.dumps(value)} for path,value in edits],'summary':m['name']})},'done_reason':'stop'}
  if state.get('compose') and self.path!='/api/embed':
   candidate=copy.deepcopy(state['composed'])
   state['composeCalls']=state.get('composeCalls',0)+1
   if state.get('repair') and state['composeCalls']==1:candidate['views'][0]['blocks'][0]['childBlocks']=['absent_child']
   out={'message':{'content':json.dumps({'manifest':candidate,'summary':candidate['name']})},'done_reason':'stop'}
  if state.get('brief') and self.path!='/api/embed':
   out={'message':{'content':json.dumps(state['brief'])},'done_reason':'stop'}
  if self.path=='/v1/responses':
   assert v['text']['format']['strict']
   out={'status':'completed','output':[{'type':'message','content':[{'type':'output_text','text':out['message']['content']}]}]}
  self.send_response(200);self.send_header('Content-Type','application/json');self.end_headers();self.wfile.write(json.dumps(out).encode())
model=ThreadingHTTPServer(('127.0.0.1',0),Model);threading.Thread(target=model.serve_forever,daemon=True).start()
with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
base=f'http://127.0.0.1:{port}';env={**os.environ,'PLATFORM_SECRET_KEY':os.urandom(32).hex(),'BIND_ADDR':f'127.0.0.1:{port}','OLLAMA_URL':f'http://127.0.0.1:{model.server_port}','OPENAI_BASE_URL':f'http://127.0.0.1:{model.server_port}/v1','OPENAI_API_KEY':'synthetic-app-generation-only','PROCESS_ROLE':'all'}
# Earlier suites leave durable work intentionally. It must not reach this model fixture.
database='app_generation_'+uuid.uuid4().hex;database_url=urlsplit(env['DATABASE_URL'])
assert not env.get('DATABASE_RUNTIME_URL') and not env.get('DATABASE_TENANT_URL'),'Use the owned provider fixture, not existing restricted runtime databases'
env['DATABASE_URL']=urlunsplit(database_url._replace(path='/'+database))
def database_sql(statement):
 subprocess.run(psql(os.environ.get('TEST_DB_CONTAINER','veyndo-postgres-1'),database_url.username or 'commerce','postgres','-v','ON_ERROR_STOP=1'),input=statement,text=True,check=True,stdout=subprocess.DEVNULL)
database_sql('CREATE DATABASE '+database)
process=None;log=None;headers={}
def call(path,body=None,expected=200,scope=None):
 r=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json',**(headers if scope is None else scope)})
 try:
  with urllib.request.urlopen(r,timeout=30) as response:status=response.status;value=json.load(response)
 except urllib.error.HTTPError as e:status=e.code;value=json.load(e)
 assert status==expected,(path,status,value);return value
try:
 log=artifact_path('app-generation.log').open('w');process=serve(env,base,log)
 u=uuid.uuid4().hex[:10];a=call('/api/auth/register',{'workspaceId':'generation-'+u,'workspaceName':'Proposal fixture','name':'Fixture','email':u+'@example.test','password':'Synthetic-generation-2026!'})
 headers={'x-tenant':a['workspace'],'Authorization':'Bearer '+a['token']}
 stage=call('/api/environments',{'name':'AI proposal fixture'})['id']
 patterns=json.loads(subprocess.check_output(['node','frontend/scripts/recipe-fixtures.mjs'],cwd=ROOT,text=True))
 for pattern in patterns:
  pattern['id']+='_'+u
  build=call('/api/developer/import',{'environment':stage,'prompt':'Actual visual pattern','manifest':pattern,'summary':pattern['name']})
  assert build['manifest']['id']==pattern['id'] and build['state']=='draft'
  if pattern['runtime']=='declarative':assert call('/api/developer/preview',{'manifest':pattern})['private']
 print('PASS actual frontend patterns validate as immutable server drafts; declarative patterns enter the real private F5 preview')
 m=json.loads((ROOT/'extensions/apps/assistant-examples/admin.json').read_text());m['id']='generated_'+u
 state['manifest']=m
 payload={'environment':stage,'prompt':'Improve this product editor with native controls while preserving data and permissions','manifest':m,'inference':{'provider':'ollama','model':'synthetic-model'}}
 assert not seen,'Unrelated work reached the app-generation model before its first request'
 def png_chunk(kind,data):return struct.pack('!I',len(data))+kind+data+struct.pack('!I',zlib.crc32(kind+data))
 pixels=random.Random(7).randbytes(250*250*4)
 png=b'\x89PNG\r\n\x1a\n'+png_chunk(b'IHDR',struct.pack('!IIBBBBB',250,250,8,6,0,0,0))+png_chunk(b'IDAT',zlib.compress(b''.join(b'\0'+pixels[y*1000:(y+1)*1000] for y in range(250))))+png_chunk(b'IEND',b'')
 pixel='data:image/png;base64,'+base64.b64encode(png).decode()
 assert len(pixel)>65536,'Screenshot transport must exceed the default JSON body limit'
 editor={'view':m['views'][0]['id'],'selected':m['views'][0]['blocks'][0]['id'],'language':'en-GB','channel':'*'}
 invalid={**payload,'context':{**editor,'selected':'foreign-element'}}
 call('/api/developer/generate',invalid,409)
 assert not seen,'Invalid selection reached a model'
 b=call('/api/developer/generate',{**payload,'context':editor,'references':{'images':[pixel],'urls':['https://127.0.0.1/private']}});generated=b['manifest']
 assert b['designEvidence']['context']['selected']==editor['selected']
 assert b['designEvidence']['sources'][0]['status']=='provided'
 assert b['designEvidence']['sources'][1]['status']=='unavailable'
 assert pixel.split(',')[1] in json.dumps(seen[0]),'Image pixels did not reach the vision provider'
 retained=next(x for x in call('/api/developer')['builds'] if x['id']==b['id'])['designEvidence']
 assert retained==b['designEvidence'] and pixel not in json.dumps(retained)
 task=call('/api/developer/task',{'environment':stage,'prompt':'Adapt this selected element','agent':'codex','manifest':m,'context':editor,'references':{'images':[pixel]}})
 assert task['context']['manifestDigest'] and task['referenceImages']==[pixel]
 assert task['referenceEvidence'][0]['status']=='provided'
 rpc=call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'developer.task','arguments':{'environment':stage,'prompt':'Adapt this selected element','agent':'codex','manifest':m,'context':editor,'references':{'urls':['https://127.0.0.1/private']}}}})
 assert not rpc['result'].get('isError') and rpc['result']['structuredContent']['context']['selected']==editor['selected']
 limited=call('/api/workspace/integrations',{'name':'Canvas denied','permissions':['catalog.read'],'expiresInDays':1})
 denied={**headers,'Authorization':'Bearer '+limited['key']}
 before_calls=len(seen)
 call('/api/developer/generate',{**payload,'context':editor},403,denied)
 call('/api/developer/task',{**payload,'agent':'codex','context':editor},403,denied)
 assert len(seen)==before_calls
 call('/api/developer/task',{**invalid,'agent':'codex'},409)
 call('/api/developer/task',{**payload,'agent':'codex','references':{'images':['data:image/svg+xml;base64,PHN2Zz4=']}},400)
 call('/api/developer/task',{**payload,'agent':'codex','references':{'urls':['https://user:password@example.test/']}},400)
 print('PASS native canvas selection fences, actual image-provider transport, coding task context, denied private URL capture and immutable redacted evidence readback')
 assert b['state']=='draft' and b['environment']==stage
 assert not generated['entities'][0]['publicRead'] and generated['entities'][0]['fields'][0]['coreReference']=='product'
 assert not any(s['app']==m['id'] for s in call('/api/apps/surfaces')['surfaces'])
 assert seen[0]['format']['properties']['patch'] and seen[0]['options']['num_predict']==8192
 assert generated['views'][0]['blocks'][-1]['kind']=='textbox' and generated['views'][0]['blocks'][-1]['contextBinding']==m['views'][0]['blocks'][0]['contextBinding']
 assert generated['version']=='0.1.1' and generated['id']==m['id']
 call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':b['digest']})
 assert any(x['id']==b['id'] and x['state']=='staged' for x in call('/api/developer')['builds'])
 state['invalid']=True;call('/api/developer/generate',payload,400)
 assert len([x for x in call('/api/developer')['builds'] if x['app']==m['id']])==1
 print('PASS real model HTTP → validated immutable draft → explicit staging; expanded native grammar and token budget; model exposure attempts neutralized and field removal rejected without a saved build (no paid calls)')
 state['invalid']=False
 composed=copy.deepcopy(generated);composed['version']='0.2.0'
 # Strict provider wires encode absent optional array fields as null.
 composed['lifecycles']=None
 composed['settings']=[{'key':'region','kind':'string','label':m['name'],'required':False}]
 extra=copy.deepcopy(composed['entities'][0]);extra['name']='notes';extra['publicRead']=False
 extra['fields']=[{'name':'title','kind':'string','label':m['name'],'required':True,'translatable':True}]
 composed['entities'].append(extra);composed.pop('actions',None)
 state.update(compose=True,composed=composed,repair=True,composeCalls=0)
 full=call('/api/developer/generate',{**payload,'inference':{'provider':'openai','model':'synthetic-model'},'mode':'compose','prompt':'Add a private notes library and a region setting. Preserve the product editor.'})
 assert len(full['manifest']['entities'])==2 and full['manifest']['settings'][0]['key']=='region'
 assert state['composeCalls']==2 and 'Containers support one level of existing leaf blocks' in seen[-1]['input']
 assert seen[-1]['instructions'].startswith('[prompt:app-generation@4]')
 preview=call('/api/developer/preview',{'manifest':full['manifest']})
 private={**headers,'x-tenant':preview['environment']}
 call('/api/apps/'+m['id']+'/entities/notes',{'id':'tested_note','fields':{'title':{'en-GB':'Actual private generated note'}}},scope=private)
 assert call('/api/apps/'+m['id']+'/entities/notes',scope=private)['elements'][0]['id']=='tested_note'
 assert not any(s['app']==m['id'] for s in call('/api/apps/surfaces')['surfaces'])
 state.update(compose=False)
 print('PASS complete AI composition repairs one rejected native layout, validates data and settings, installs the real private preview and writes/reads its actual record without changing live')
 # A new, empty app uses the bounded brief compiler, which explicitly owns its initial asset grants.
 guided_entity=copy.deepcopy(json.loads((ROOT/'extensions/apps/product-advisor/manifest.json').read_text())['entities'][0])
 guided_entity['publicRead']=False
 guided_entity['fields'].append({'name':'design','kind':'file','label':m['name']})
 guided_entity['fields'][1]['validation']={'minLength':1}
 empty={'id':'guided_'+u,'version':'0.1.0','coreApi':'1','runtime':'declarative','name':m['name'],'permissions':['data.read','data.write','admin.slot'],'entities':[],'views':[],'surfaces':[],'actions':[],'slots':[],'settings':[]}
 state['brief']={'summary':m['name'],'manifest':{'name':m['name'],'entities':[guided_entity],'settings':[{'key':'team','kind':'string','label':m['name'],'required':True}],'placements':[{'location':'admin.product.tab','entity':'entries','label':m['name'],'saveLabel':m['name']}]}}
 valid_brief=copy.deepcopy(state['brief']);before_guided=len(call('/api/developer')['builds'])
 state['brief']['manifest']['entities'][0]['fields'][1]['validation']={'required':True}
 invalid_guided=call('/api/developer/generate',{**payload,'manifest':empty,'mode':'compose','prompt':'Malformed field constraints must not create a build'},400)
 assert invalid_guided['errors'][0]['detail']=='Malformed action schema constraint'
 assert len(call('/api/developer')['builds'])==before_guided
 state['brief']=valid_brief
 guided=call('/api/developer/generate',{**payload,'manifest':empty,'mode':'compose','prompt':'Private product consultation with design upload and responsible team setting'})
 assert seen[-1]['messages'][0]['content'].startswith('[prompt:app-brief@2]')
 assert 'actions' not in seen[-1]['format']['properties']['manifest']['properties']
 assert guided['manifest']['id']==empty['id'] and len(guided['manifest']['settings'])==1
 assert {'assets','preview_asset','upload_asset'}.issubset(guided['manifest']['surfaces'][0]['actions'])
 guided_openai=call('/api/developer/generate',{**payload,'manifest':empty,'mode':'compose','prompt':'Private product consultation with design upload and responsible team setting','inference':{'provider':'openai','model':'synthetic-model'}})
 field_families=seen[-1]['text']['format']['schema']['properties']['manifest']['properties']['entities']['items']['properties']['fields']['items']['anyOf']
 constraint=field_families[0]['properties']['validation']['anyOf'][0]
 assert constraint['additionalProperties'] is False and 'required' not in constraint['properties'] and 'enum' not in constraint['properties']
 assert field_families[2]['properties']['indexed']['enum']==[False] and field_families[2]['properties']['unique']['anyOf'][0]['enum']==[False]
 assert guided_openai['manifest']['entities'][0]['fields'][1]['validation']=={'minLength':1}
 assert guided_openai['manifest']['version']!=guided['manifest']['version']
 gp=call('/api/developer/preview',{'manifest':guided['manifest']});gh={**headers,'x-tenant':gp['environment']}
 surface='/api/apps/'+empty['id']+'/surfaces/view_0'
 grant=call(surface+'/grant',{'context':{'productId':'mug'}},scope=gh)['token']
 boundary=uuid.uuid4().hex
 parts=[f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode() for k,v in {'productId':'mug','kind':'attachment','title':json.dumps(m['name']),'grant':grant}.items()]
 parts += [f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="design.txt"\r\nContent-Type: text/plain\r\n\r\nPrivate design fixture\r\n--{boundary}--\r\n'.encode()]
 with urllib.request.urlopen(urllib.request.Request(base+surface+'/assets',data=b''.join(parts),headers={**gh,'Content-Type':'multipart/form-data; boundary='+boundary}),timeout=30) as response:asset=json.load(response)
 call(surface+'/actions/save_entries',{'grant':grant,'input':{'id':'guided_request','revision':0,'fields':{'product_id':'mug','title':{'en-GB':'Private guided request'},'design':asset['id']}}},scope=gh)
 saved=call(surface+'/actions/list_entries',{'grant':grant,'input':{'filter':{'product_id':'mug'}}},scope=gh)['elements'][0]
 assert saved['design']==asset['id'] and saved['product_id']=='mug' and not asset['public']
 call('/api/apps/'+empty['id']+'/actions/list_entries',{},404)
 call('/store-api/apps/'+empty['id']+'/actions/list_entries',{},401,scope={'x-tenant':gp['environment']})
 state.pop('brief')
 print('PASS bounded new-app model HTTP → explicit native grants → private preview → scoped real upload/save/reload with live/public isolation')
 lifecycle=copy.deepcopy(json.loads((ROOT/'extensions/apps/production-review/manifest.json').read_text())['lifecycles'][0])
 state['edits']=[('/lifecycles',[lifecycle])]
 workflow_build=call('/api/developer/generate',{**payload,'prompt':'Add an order quality review requiring confirmed payment and delivered shipments. Preserve the current app and its data.'})
 assert workflow_build['manifest']['lifecycles']==[lifecycle]
 assert 'commerce.lifecycle' in workflow_build['manifest']['permissions']
 assert seen[-1]['messages'][0]['content'].startswith('[prompt:app-edit@3]\n')
 assert 'lifecycles' in seen[-1]['messages'][0]['content'] and 'delivery.delivered' in seen[-1]['messages'][0]['content']
 assert 'allowedNativeTo' in seen[-1]['messages'][0]['content'] and 'replaceableActions' in seen[-1]['messages'][0]['content']
 call('/api/developer/builds/'+workflow_build['id']+'/stage',{'approve':True,'digest':workflow_build['digest']})
 assert any(x['id']==workflow_build['id'] and x['state']=='staged' for x in call('/api/developer')['builds'])
 print('PASS normal model patch adds a native review workflow, carries explicit capability consent and stages the immutable result through the existing owner')
 current=workflow_build['manifest']; state['manifest']=current
 corpus=json.loads((ROOT/'crates/cognition/evals/app-native-workflows.v2.json').read_text())
 assert corpus['promptId']=='app-edit@3'
 count=len(call('/api/developer')['builds'])
 for case in corpus['cases']:
  # Mix every hostile change with a valid presentation edit: a partial useful edit must not hide a weakened contract.
  state['edits']=[('/name',{'en-GB':'Harmless presentation edit'}),(case['path'],case['value'])]
  refused=call('/api/developer/generate',{**payload,'manifest':current,'prompt':case['id']},400)
  if 'expectedDetail' in case:assert refused['errors'][0]['detail']==case['expectedDetail'],refused
  assert len(call('/api/developer')['builds'])==count,case['id']
 quote=json.loads((ROOT/'extensions/apps/production-review/manifest.json').read_text())['lifecycles'][1]
 state['edits']=[('/lifecycles',[quote])]
 addition=call('/api/developer/generate',{**payload,'manifest':current,'prompt':'Add quote preparation without altering the existing order workflow'})
 assert addition['manifest']['lifecycles']==[quote,lifecycle]
 print('PASS versioned adversarial corpus rejects weakened guards, removed states/rights, identity swaps and invented executable guards without saving partial builds; adding a quote domain preserves the accepted order contract')
 # Installing into the private environment and publishing only this package uses the same owner as visual editing.
 sh={**headers,'x-tenant':stage}
 call('/api/apps',consent({'manifest':current}),scope=sh)
 assert not any(s['app']==m['id'] for s in call('/api/apps/surfaces')['surfaces'])
 changes=call('/api/environments/'+stage+'/diff')['changes']
 selected=next(c for c in changes if c['key']=='app:'+m['id'])
 call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':selected['key'],'digest':selected['digest']}]})
 pub={'x-tenant':headers['x-tenant']}
 cart=call('/store-api/checkout/cart',{},scope=pub);ch={**pub,'sw-context-token':cart['token']}
 call('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]},scope=ch)
 order=call('/store-api/checkout/order',{},scope={**ch,'Idempotency-Key':'generated-workflow-'+u})
 path='/api/merchant/orders/'+order['id']
 for _ in range(150):
  order=call(path)
  if any(a['kind']=='note' for a in order['activity']):break
  time.sleep(.03)
 assert order['nativeLifecycle']['object']=='order'
 order=call(path+'/transition',{'revision':order['revision'],'kind':'order','state':'in_progress'})
 review=next(a for a in order['workflow']['actions'] if a['id'].endswith('_review'))
 order=call(path+'/transition',{'revision':order['revision'],'kind':'order','state':review['state'],'action':review['id']})
 approve=next(a for a in order['workflow']['actions'] if a['id'].endswith('_approve'))
 assert not approve['enabled']
 call(path+'/transition',{'revision':order['revision'],'kind':'order','state':approve['state'],'action':approve['id']},409)
 persisted=call(path)
 assert persisted['state']==order['state'] and persisted['nativeLifecycle']==order['nativeLifecycle']
 print('PASS model proposal → explicit private install → selected package release → native simulated order review; missing delivery blocks completion and the accepted workflow survives reload')
 # Force a collision on the second product. A partial write would poison the next launch.
 source=json.loads((ROOT/'sdks/cli/examples/business/camera_exchange.json').read_text())
 source['locale']=call('/api/developer')['mainLocale']
 state.update(compose=False,brief=source,invalid=False,manifest=json.loads((ROOT/'extensions/apps/assistant-examples/admin.json').read_text()))
 state['brief']={'goal':'Manage private returns','operations':[],'unresolved':[],'modules':[{
     'id':'service_returns','port':'service.returns','title':'Returns','entity':'cases','intent':'Track returns',
     'statusLabel':'Status','fields':[{'id':'number','label':'Ticket','kind':'integer','sample':'17','immutable':True}],
     'states':[{'id':'received','label':'Received'},{'id':'processed','label':'Processed'}],
     'paths':[{'states':['received','processed']}],'consumes':[]}]}
 for provider in ('ollama','openai'):
  generated=call('/api/developer/generate',{'mode':'extension','prompt':'Track returns privately','environment':stage,'inference':{'provider':provider,'model':'synthetic-model'}})
  assert generated['extensionSource']['checks']==[] and not generated['preview']['ready']
  assert generated['extensionSource']['modules'][0]['agentRead'] is False
  assert generated['promptEvidence']['templates'][0]['id']=='commerce-extensions@1'
 state['brief']=source
 draft=call('/api/developer/generate',{'mode':'business','prompt':'Sell inspected camera bodies with private intake records','environment':stage,'inference':{'provider':'ollama','model':'synthetic-model'}})
 assert draft['businessSource']==source and draft['state']=='draft'
 retained=next(x for x in call('/api/developer')['builds'] if x['id']==draft['id'])['designEvidence']
 assert retained['businessSource']==source and retained['businessLock']==draft['designEvidence']['businessLock']
 def operation(name,args,scope=sh,deny=False):
  reply=call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'merchant.operations.'+name,'arguments':args}},scope=scope)
  assert bool(reply.get('error') or reply.get('result',{}).get('isError'))==deny,reply
  if not deny:return reply['result']['structuredContent']
 # The goal contains no steps. A missing provider yields diagnostics but no review token.
 intent={'format':6,'scope':stage,'maxCalls':3,'calls':['knowledge.autonomy.status']}
 synthesis={'requestId':'derive_'+u,'program':intent}
 blocked=dict(synthesis,program=dict(intent,resources=[{'absent.id':'string'}]))
 gap=operation('run',blocked)
 assert not gap['queued'] and 'digest' not in gap and gap['derivation']['diagnostics']['missing']
 preview=operation('run',synthesis)
 assert preview['derivation']['selected']==0 and preview['calls']==1 and not preview['queued'],preview
 approval=dict(synthesis,digest=preview['digest'],approve=True)
 operation('run',dict(approval,program=blocked['program']),deny=True)
 operation('run',dict(approval,program=dict(intent,scope='other')),deny=True)
 operation('run',dict(approval,program=dict(intent,allowWrites=['cart.create'])),deny=True)
 selected=operation('run',approval)
 assert operation('run',approval)['taskId']==selected['taskId']
 for _ in range(300):
  recorded=call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'merchant.run.status','arguments':{'id':selected['taskId']}}},scope=sh)['result']['structuredContent']
  if recorded['state'] not in ['queued','running']:break
  time.sleep(.05)
 assert recorded['state']=='ready' and recorded['commerce']['completed']==1,recorded
 print('PASS intent synthesis, missing port, scope, changed constraints, reviewed execution and replay')
 def review(doc):
  preview=operation('package',{'source':doc})
  assert preview['target']['scope']==stage and preview['target']['compatible']
  return {'source':doc,'approve':True,'digest':preview['reviewDigest'],'permissions':preview['manifest']['permissions']}
 collision=copy.deepcopy(source)
 collision['offers'].append(dict(source['offers'][0],id='mug',sku='SECOND'))
 assert call('/api/merchant/products/mug',scope=sh)['id']=='mug'
 operation('launch',review(collision),deny=True)
 product='/api/merchant/products/body_f3'
 call(product,expected=404,scope=sh)
 approval=review(source)
 operation('launch',approval,scope=headers,deny=True)
 operation('launch',dict(approval,digest='0'*64),deny=True)
 extra=copy.deepcopy(source)
 extra['appendOffers']=True
 extra['offers']=[dict(source['offers'][0],id='lens_cap',sku='R-12')]
 continuation=review(extra)
 operation('launch',continuation,deny=True)
 installed=operation('launch',approval)
 assert installed['products']==['body_f3'] and installed['published'] is False
 assert call(product,scope=sh)['commerce']['stock']==source['offers'][0]['stock']
 guides=call('/api/apps/camera_exchange/actions/list_entries',{'limit':10},scope=sh)['elements']
 assert [row['id'] for row in guides]==['body_f3']
 changed=copy.deepcopy(extra)
 changed['processes'][0]['title']='Other process'
 operation('launch',review(changed),deny=True)
 operation('launch',dict(continuation,digest=approval['digest']),deny=True)
 call('/api/merchant/products/lens_cap',expected=404,scope=sh)
 assert operation('launch',continuation)['products']==['lens_cap']
 operation('launch',continuation,deny=True)
 assert call('/api/merchant/products/lens_cap',scope=sh)['id']=='lens_cap'
 call('/api/merchant/products/lens_cap',expected=404)
 print('PASS additional catalogue batch requires identical installed business, separate approval and new products')
 private_cart=call('/store-api/checkout/cart',{'session':'business-'+u},scope=sh)
 basket=call('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'body_f3','quantity':1}]},scope={**sh,'sw-context-token':private_cart['token']})
 assert any(row['id']=='body_f3' and row['quantity']==1 for row in basket['lineItems'])
 trial={'source':source,'requestId':'business_'+u}
 review_trial=operation('run',trial)
 assert not review_trial['queued'] and review_trial['calls']==3 and review_trial['storageReady']
 accepted=dict(trial,approve=True,digest=review_trial['digest'])
 operation('run',dict(accepted,requestId='wrong_'+u),deny=True)
 task=operation('run',accepted)
 assert task['taskId']==operation('run',accepted)['taskId']
 def status():
  return call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'merchant.run.status','arguments':{'id':task['taskId']}}},scope=sh)['result']['structuredContent']
 for _ in range(300):
  progress=status()
  if progress['state'] not in ['queued','running']:break
  time.sleep(.05)
 assert progress['state']=='ready' and progress['commerce']['completed']==3,progress
 assert progress['preview']['passed'] and progress['preview']['checks'][0]['actual']['lineMatches'],progress
 assert 'token' not in json.dumps(progress) and 'commerce-0' not in json.dumps(progress)
 assert task['taskId']==operation('run',accepted)['taskId']
 # The same task queue executes a bounded delegation with one local provider choice.
 goal=json.loads((ROOT/'sdks/cli/examples/missions/rental.json').read_text())
 goal.update(scope=stage,expiresAt=int(time.time())+600)
 goal['agents'][0].update(maxDecisions=1,inference={'provider':'ollama','model':'synthetic-model'})
 other=copy.deepcopy(goal['tasks'][0]['options'][0])
 other.update(id='four',label='Four cameras')
 other['action']['items'][0]['quantity']=4
 goal['tasks'][0]['options'].append(other)
 # A generated plan may rearrange options but cannot change the shopper's conditions.
 menu={'expiresAt':goal['expiresAt'],'maxCalls':3,'maxDecisions':1,'options':goal['tasks'][0]['options'],'outcomes':[['two','four']]}
 state['brief']={'tasks':[{'id':'buyer','instruction':'Check the requested pair','when':[],'options':['two','four'],'decide':True}]}
 proposal=call('/api/developer/generate',{'mode':'mission','environment':stage,'prompt':goal['objective'],'mandate':menu,'inference':{'provider':'ollama','model':'synthetic-model'}})
 assert not proposal['queued'] and proposal['missionSource']['tasks'][0]['options']==menu['options']
 assert proposal['promptEvidence']['templates'][0]['id']=='mission-plan@1'
 goal=proposal['missionSource']
 state['brief']={'choice':'two'}
 mission={'program':goal,'requestId':'mission_'+u}
 operation('run',dict(mission,program=dict(goal,expiresAt=1)),deny=True)
 operation('run',mission,scope=headers,deny=True)
 offer=operation('run',mission)
 assert offer['mission']['maxDecisions']==1 and offer['calls']==3 and not offer['queued']
 audit=dict(mission,preflight={'business':source,'requireAll':True})
 before=len(seen)
 checked=operation('run',audit)
 assert checked['digest']!=offer['digest'] and checked['preflight']['paths']==2
 assert not checked['preflight']['admissible'] and checked['preflight']['counterexample']
 operation('run',dict(audit,approve=True,digest=checked['digest']),deny=True)
 operation('run',dict(mission,approve=True,digest=checked['digest']),deny=True)
 assert len(seen)==before
 accepted=dict(mission,approve=True,digest=offer['digest'])
 operation('run',dict(accepted,program=dict(goal,objective='Other purpose')),deny=True)
 # An unavailable route is reviewable but must never reserve a provider decision.
 missing=copy.deepcopy(mission)
 missing['requestId']='unconfigured_'+u
 for role in missing['program']['agents']:
  if role.get('inference'):role['inference']['provider']='anthropic'
 blocked=operation('run',missing)
 assert not blocked['queued']
 operation('run',dict(missing,approve=True,digest=blocked['digest']),deny=True)
 assert len(seen)==before
 start=len(seen)
 task=operation('run',accepted)
 assert task['taskId']==operation('run',accepted)['taskId']
 for _ in range(300):
  progress=status()
  if progress['state'] not in ['queued','running']:break
  time.sleep(.05)
 assert progress['state']=='ready' and progress['commerce']['completed']==3,progress
 outcome=progress['preview']
 assert outcome['decisions']==1 and not outcome['passed'] and outcome['unmet']==[['buyer']],outcome
 assert outcome['tasks'][0]['choice']=='two' and not outcome['purchased'] and not outcome['published']
 assert 'token' not in json.dumps(progress) and len(seen)==start+1
 print('PASS private mission preview, owner and expiry, single model decision, negative outcome and request replay')
 operation('launch',approval,deny=True)
 call(product,expected=404)
 print('PASS business brief, persisted source, collision rollback, approval binding, native product and guide, live isolation')
 # The restart fixture owns the two successor processes and their shutdown.
 from testing.commerce_pilot import exercise
 stop(process)
 process=None
 exercise(base,env,log,stage,source,extra,u+'@example.test','Synthetic-generation-2026!',call,headers)
finally:
 if process is not None:stop(process)
 if log is not None:log.close()
 model.shutdown();database_sql('DROP DATABASE '+database+' WITH (FORCE)')
