#!/usr/bin/env python3
"""Native App Studio exercised through real HTTP/PostgreSQL: shared IR, version isolation, data, routes, MCP and selective release."""
from testing.app_approval import consent
from testing.app_reviews import reviewed
from testing import hook_waiting,native_module_checks
import copy,json,os,pathlib,subprocess,time,urllib.request,urllib.error,uuid
base=os.getenv('BASE_URL','http://127.0.0.1:8787');checks=[]
def call(path,body=None,session=None,tenant=None,expected=200,method=None):
 h={'Content-Type':'application/json','x-commerce-locale':'de-DE'}
 if session:h.update({'Authorization':'Bearer '+session['token'],'x-tenant':tenant or session['workspace']})
 elif tenant:h['x-tenant']=tenant
 if path == '/api/apps' and isinstance(body,dict) and ('manifest' in body or 'builtIn' in body): body=consent(body)
 r=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers=h,method=method)
 try:
  with urllib.request.urlopen(r,timeout=30) as out:status=out.status;value=json.load(out)
 except urllib.error.HTTPError as e:status=e.code;value=json.load(e)
 assert status==expected,(path,status,expected,value)
 return value
def account():
 u=uuid.uuid4().hex[:12]
 return call('/api/auth/register',{'email':u+'@example.test','name':'App Studio fixture','password':'Synthetic-app-studio-2026!','workspaceId':'appstudio-'+u,'workspaceName':'App Studio isolated'})
def passed(text):checks.append(text);print('PASS',text)
a=account();other=account()
conf=call('/api/merchant/commerce',session=a);s=conf['data'];s['mainLocale']='es-ES';s['locales'].append('it-IT')
call('/api/merchant/commerce',{'data':s,'revision':conf['revision']},a,method='PUT')
schema=call('/api/developer/schema',session=a);label=schema['properties']['manifest']['properties']['views']['items']['properties']['blocks']['items']['properties']['title']
assert 'it-IT' in label['required'] and label['additionalProperties'] is False
assert 'it-IT' in schema['properties']['manifest']['properties']['settings']['items']['properties']['label']['required']
stage=call('/api/environments',{'name':'Native App Studio'},a)['id']
m=json.loads((pathlib.Path(__file__).resolve().parents[1]/'extensions/apps/care-studio/manifest.json').read_text())
m['id']='studio_'+uuid.uuid4().hex[:8]
# A single package can mount the same reviewed public native view in several real shop locations.
shopper=next(surface for surface in m['surfaces'] if not surface['location'].startswith('admin.'))
for i,location in enumerate(['storefront.header','checkout.content','checkout.summary']):
 surface=copy.deepcopy(shopper);surface.update(id='mount_'+str(i),location=location);m['surfaces'].append(surface)

# The actual Studio import/release path carries the same typed behavior as the independent compiler.
form=next(block for block in m['views'][0]['blocks'] if block['kind']=='form')['id']
m['views'][0]['blocks'].append({'id':'save_button','kind':'button','title':m['name'],'handlers':{'click':[{'op':'validate','target':form},{'op':'call','action':'save_guides','input':{'kind':'record','block':form}}]}})

def save(manifest,expected=200):return call('/api/developer/import',{'environment':stage,'prompt':'Native care app','summary':manifest['name'],'manifest':manifest},a,expected=expected)
b=save(m);assert b['manifest']['views'] and b['digest'];save(m,409)
task=call('/api/developer/task',{'environment':stage,'prompt':'Extend the same app','manifest':m,'agent':'codex'},a)
assert task['currentManifest']==m and 'it-IT' in task['appSchema']['properties']['summary']['required'] and a['token'] not in json.dumps(task)
passed('Visual and agent builds share native Manifest IR; schema uses actual languages, immutable versions and no credential export')
for mutation in ['write','entity','allowlist','html','script','behavior','geometry','budget']:
 bad=copy.deepcopy(m);bad['version']='1.0.1'
 if mutation=='write':bad['views'][1]['blocks'][0]={'id':'bad','kind':'form','title':m['name'],'entity':'guides','readAction':'list_guides','writeAction':'save_guides'}
 elif mutation=='entity':bad['views'][0]['blocks'][0]['entity']='unknown'
 elif mutation=='allowlist':bad['surfaces'][0]['actions']=[]
 elif mutation=='html':bad['views'][0]['blocks'][0]['html']='<script>bad</script>'
 elif mutation=='script':bad['views'][0]['blocks'][0]['kind']='javascript'
 elif mutation=='behavior':bad['views'][0]['blocks'][-1]['handlers']['click'][1]['action']='undeclared'
 elif mutation=='geometry':bad['views'][0]['blocks'][0]['geometry']={'x':65535,'y':0,'w':65535,'h':1}
 else:bad['views'][0]['blocks'][-1]['handlers']['click']=[{'op':'validate','target':form}]*257
 save(bad,400)
call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':b['digest']},a)
private=call('/api/apps/surfaces',session=a,tenant=stage)['surfaces'];native=next(v for v in private if v['app']==m['id'])['native'];assert native['view']['blocks'][-1]['handlers']['click'][1]['action']=='save_guides';assert next(v for v in private if v['app']==m['id'])['native']['view']['id']=='workspace'
public=call('/store-api/apps/surfaces',session=a,tenant=stage)['surfaces'];assert {'storefront.header','checkout.content','checkout.summary'} <= {s['surface']['location'] for s in public if s['app']==m['id']};v=next(v for v in public if v['app']==m['id']);assert v['mainLocale']=='es-ES' and 'it-IT' in v['locales'] and all(b['kind']!='form' for b in v['native']['view']['blocks'])
call('/store-api/apps/surfaces',tenant=stage,expected=401)
passed('Native admin/shop registries resolve installed definitions and reject public forms, wrong bindings, unlisted actions and code injection')
fields={'title':{'es':'Origen'},'instructions':{'es':'Contenido original','de':None,'it-IT':'Istruzioni'}}
call('/api/apps/'+m['id']+'/actions/save_guides',{'id':'care','revision':0,'fields':fields},a,stage)
record=call('/store-api/apps/'+m['id']+'/http/guides?limit=1',session=a,tenant=stage)['elements'][0];assert record['title']=={'es':'Origen'} and record['instructions']['de'] is None and record['revision']==1
call('/api/apps/'+m['id']+'/actions/save_guides',{'id':'care','revision':0,'fields':fields},a,stage,409)
invalid=copy.deepcopy(fields);invalid['title']={'de':'Missing main'}
call('/api/apps/'+m['id']+'/actions/save_guides',{'id':'invalid','revision':0,'fields':invalid},a,stage,400)
invalid=copy.deepcopy(fields);invalid['instructions']={'ja-JP':'Not enabled'}
call('/api/apps/'+m['id']+'/actions/save_guides',{'id':'invalid','revision':0,'fields':invalid},a,stage,400)
call('/store-api/apps/'+m['id']+'/actions/save_guides',{'id':'attack','revision':0,'fields':fields},tenant=stage,expected=401)
call('/api/apps/'+m['id']+'/http/guides',{'id':'other','fields':fields},other,stage,403)
tools=call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/list'},a,stage)['result']['tools'];assert any(t['name']=='app.'+m['id']+'.list_guides' for t in tools)
passed('Real typed app records, dynamic translations/main inheritance, keyset API and MCP work; stale writes, disabled languages and cross-shop reads fail')
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='app:'+m['id'])
reviewed(base,{'x-tenant':a['workspace'],'Authorization':'Bearer '+a['token']},b)
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]},a)
assert call('/store-api/apps/'+m['id']+'/http/guides',tenant=a['workspace'])['elements']==[]
assert next(s for s in call('/store-api/apps/surfaces',tenant=a['workspace'])['surfaces'] if s['app']==m['id'])['native']
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]},a,expected=409)
call('/store-api/apps/'+m['id']+'/actions/save_guides',{'id':'attack','revision':0,'fields':fields},tenant=a['workspace'],expected=401)
passed('Selected package release activates real native surfaces/API, leaves test records private and rejects stale release replay/public writes')
# A contract of the installed app becomes one action of another draft; the draft's own compiler and import decide.
inventory=call('/api/apps/capability-inventory',session=a)
binary=pathlib.Path(__file__).resolve().parents[1]/'target/debug/veyndo';compiled=json.loads(subprocess.check_output([str(binary),'--module-contracts']))
native=[x for x in inventory['apps'] if x['substrate']=='native']
assert inventory['substrateCounts']['native']==len(native)==len(compiled) and {x['appId'] for x in native}==set(compiled)
assert {c['id'] for x in native for c in x['contracts']}=={r['id'] for r in compiled.values() if r['operations']}
care=next(x for x in inventory['apps'] if x['appId']==m['id'])['contracts'];contract=next(c for c in care if c['id']=='app.'+m['id']+'.save_guides')
source=next(x for x in m['actions'] if x['name']=='save_guides')
draft={**{k:m[k] for k in ['coreApi','runtime','name','entities','permissions']},'id':'projected_'+uuid.uuid4().hex[:8],'version':'1.0.0','slots':[],'events':[],'actions':[x for x in m['actions'] if x['name']=='list_guides']}
projected=call('/api/apps/capability-contracts/to-manifest-action',{'contract':contract,'manifest':draft},a)
assert {k:v for k,v in projected['action'].items() if v not in (None,[])}=={k:v for k,v in source.items() if v not in (None,[])},projected['action']
assert [x['name'] for x in projected['manifest']['actions']]==['list_guides','save_guides']
imported=save(projected['manifest']);assert [x['name'] for x in imported['manifest']['actions']]==['list_guides','save_guides']
# The merchant's wording and rights stay; an update of the same contract changes nothing technical.
edited=copy.deepcopy(projected['manifest']);edited['version']='1.0.1';own=edited['actions'][1];own.update(description='Eigener Text',permission='settings.write',mcp=False);own['inputSchema']['properties']['note']={'type':'string'}
merged=call('/api/apps/capability-contracts/merge-action',{'contract':contract,'manifest':edited},a)
assert merged['preservedFields']==['description','permission','mcp'] and [c['field'] for c in merged['conflicts']]==['inputSchema'],merged
kept=merged['manifest']['actions'][1];assert (kept['description'],kept['permission'],kept['mcp'],kept['handler'])==('Eigener Text','settings.write',False,source['handler']) and 'note' in kept['inputSchema']['properties']
assert save(merged['manifest'])['manifest']['actions'][1]['description']=='Eigener Text'
# Nothing becomes an action by name alone: a native module, a draft without the records and an unknown action are refused.
def refused(path,body,status=400):return call('/api/apps/capability-contracts/'+path,body,a,expected=status)['errors'][0]
shop=next(c for x in native for c in x['contracts'] if x['appId']=='checkout')
assert refused('to-manifest-action',{'contract':shop,'manifest':draft})['detail']=='capabilityWithoutAction'
assert refused('to-manifest-action',{'contract':contract,'manifest':{**draft,'entities':[],'actions':[]}})['kind']=='validation_error'
assert refused('merge-action',{'contract':contract,'manifest':draft})['detail']=='capabilityActionNotInDraft'
call('/api/apps/capability-contracts/to-manifest-action',{'contract':contract,'manifest':draft},other,expected=409)
passed('Native modules and apps share one inventory; a contract becomes a compiled, importable draft action, an update keeps the merchant edits, and refusals name their reason')
flow={'name':m['name'],'active':True,'event':'order.placed','condition':{'type':'alwaysValid'},'action':'app_action','instruction':m['name'],'locale':'es-ES','appAction':{'app':m['id'],'action':'save_guides','arguments':{'id':'from_flow','revision':0,'fields':{'title':{'es':'Creado por evento'}}}}}
call('/api/automation/flows/native_app_event',{'revision':0,'data':flow},a,method='PUT')
cart=call('/store-api/checkout/cart',{'session':'studio-'+uuid.uuid4().hex},tenant=a['workspace'])
# Checkout context is bound to the cart token; no external payment is made.
def checkout(path,body,method=None):
 headers={'Content-Type':'application/json','x-tenant':a['workspace'],'sw-context-token':cart['token'],'Idempotency-Key':'studio-order-'+m['id']}
 request=urllib.request.Request(base+path,data=json.dumps(body).encode(),headers=headers,method=method)
 with urllib.request.urlopen(request,timeout=30) as out:return json.load(out)
cart=checkout('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]})
address={'name':'Synthetic Buyer','firstName':'Synthetic','lastName':'Buyer','street':'Fixture Street 1','postalCode':'10115','city':'Fixture city','country':'DE'}
cart=checkout('/store-api/checkout/context',{'revision':cart['revision'],'checkout':{'country':'DE','shippingMethodId':'pickup','paymentMethodId':'bank-transfer','address':address,'billingAddress':address,'customerEmail':'fixture@example.test'}},'PUT')
checkout('/store-api/checkout/order',{})
for _ in range(100):
 jobs=call('/api/automation',session=a)['jobs']
 if any(j['flow']=='native_app_event' and j['state']=='completed' for j in jobs):break
 time.sleep(.1)
else:raise AssertionError(('Native flow failed',jobs))
assert next(r for r in call('/api/apps/'+m['id']+'/actions/list_guides',{},a)['elements'] if r['id']=='from_flow')['title']['es']=='Creado por evento'
passed('Committed core order event executes a permitted native app save through the existing durable Flow Builder')
call('/api/developer/apps/'+m['id'],{},a,expected=400,method='DELETE')
call('/api/developer/apps/'+m['id'],{'approve':True},other,expected=404,method='DELETE')
call('/api/developer/apps/'+m['id'],{'approve':True},a,method='DELETE')
library=call('/api/developer',session=a)
assert not any(v['app']==m['id'] for v in library['builds']) and any(v['app']==m['id'] for v in library['archivedBuilds'])
call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':b['digest']},a,expected=404)
assert next(v for v in call('/store-api/apps/surfaces',tenant=a['workspace'])['surfaces'] if v['app']==m['id'])['native']
assert call('/api/apps/'+m['id']+'/actions/list_guides',{},a)['elements']
reply=call('/mcp',{'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':'developer.archive','arguments':{'app':m['id'],'archived':False,'approve':True}}},a)
assert reply['result']['isError'] is False and reply['result']['structuredContent']['archived'] is False
assert any(v['id']==b['id'] and v['digest']==b['digest'] for v in call('/api/developer',session=a)['builds'])
passed('Recoverable app-project deletion/restore uses HTTP and MCP, protects tenant ownership/approval and archived staging, and retains installed packages/data/immutable digests')
# The typed configuration editor saves the whole package: changed module, inputs and situations decide together.
extensions=pathlib.Path(__file__).resolve().parents[1]/'extensions/apps'
oak=json.loads((extensions/'furniture-configurator/manifest.json').read_text());oak['id']='oak_'+uuid.uuid4().hex[:8];oak['version']='1.1.0'
rules=oak['configuration'];rules['wasmSource']=rules['wasmSource'].replace('i64.const 4800','i64.const 5200')
refused=save(oak,400)['errors'][0];assert refused['pointer']=='/configuration/inputs/examples/1/expectedFeeMinor',refused
seen={c['id']:c['observed'] for c in call('/api/developer/examples',{'manifest':oak},a)['examples']};assert seen['boundary']==5200 and seen['combined']==7200,seen
rename=lambda name:'width_total' if name=='width_cm' else name
inputs=rules['inputs'];inputs['arguments']=[rename(n) for n in inputs['arguments']];inputs['fields'][1].update(name='width_total');inputs['fields'][1]['validation']['maximum']=380
for case in inputs['examples']:case.update(expectedFeeMinor=seen[case['id']],fields={rename(k):v for k,v in case['fields'].items()})
rules['inputField']='width_total';edited=save(oak)
# The stored contract spells out field defaults; every authored member must be unchanged.
def authored(stored):
 fields=[{k:v for k,v in field.items() if k in sent} for field,sent in zip(stored['inputs']['fields'],inputs['fields'],strict=True)]
 return {**stored,'inputs':{**stored['inputs'],'fields':fields}}
assert authored(edited['manifest']['configuration'])==rules,edited['manifest']['configuration']
call('/api/developer/builds/'+edited['id']+'/stage',{'approve':True,'digest':edited['digest']},a)
staged=next(p for p in call('/api/apps',session=a,tenant=stage)['packages'] if p['id']==oak['id'])['manifest']['configuration'];assert authored(staged)==rules
legacy=json.loads((extensions/'gift-message/manifest.json').read_text());legacy['id']='gift_'+uuid.uuid4().hex[:8];save(legacy,400)
passed('An edited product configuration saves only when its real module gives every expected surcharge, reaches private staging unchanged, and the older form without inputs stays a reviewed package')
# A colleague who may read App Studio sees and tests modules, and hands nothing in.
seat=uuid.uuid4().hex[:12]+'@example.test'
invited=call('/api/workspace/invitations',{'email':seat,'role':'viewer'},a)
reader=call('/api/auth/accept',{'name':'Studio reader','password':'Synthetic-app-studio-2026!','invitationToken':invited['token']})
call('/api/workspace/members/'+reader['user']['id'],{'role':'viewer','active':True,'permissions':['developer.read']},a,method='PUT');reader['workspace']=a['workspace']
passed(native_module_checks.verify(lambda path,body=None,session=None,expected=200:call(path,body,session,expected=expected),a,reader,other))
own=lambda s:{'x-tenant':s['workspace'],'Authorization':'Bearer '+s['token']}
passed(hook_waiting.verify(base,own(a),own(other)))
print(json.dumps({'passed':len(checks),'checks':checks,'paidInference':False},indent=2))
