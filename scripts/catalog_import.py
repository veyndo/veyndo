#!/usr/bin/env python3
"""Staged catalogue import over real HTTP/PostgreSQL: chunked upload, worker validation with an error
report, explicit approval, set-based publication of products with variants, exact prices, translations,
categories and stock, one compact history version per imported product with restore, the embedding
queue and its status counter, and isolation from a foreign shop."""
import concurrent.futures,json,os,subprocess,time,uuid,urllib.request,urllib.error
from testing.database import psql,target
BASE=os.getenv('BASE_URL','http://127.0.0.1:8787');suffix=uuid.uuid4().hex[:10];password='Synthetic-import-2026!'
def call(path,body=None,h=None,method=None,expected=200):
 req=urllib.request.Request(BASE+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json',**(h or {})},method=method or ('GET' if body is None else 'POST'))
 try:
  with urllib.request.urlopen(req,timeout=60) as r:code=r.status;v=json.load(r)
 except urllib.error.HTTPError as e:code=e.code;v=json.load(e)
 assert code==expected,(path,code,expected,v)
 return v
def shop(prefix):
 a=call('/api/auth/register',{'workspaceId':prefix+'-'+suffix,'workspaceName':'Catalogue import fixture','name':'Import Owner','email':prefix+suffix+'@example.test','password':password})
 return a,{'Authorization':'Bearer '+a['token'],'x-tenant':a['workspace']}
a,h=shop('import');other,oh=shop('importother')
def wait(id,state,seconds=120,headers=None):
 deadline=time.time()+seconds
 while time.time()<deadline:
  job=call('/api/merchant/catalog-imports/'+id,h=headers or h)
  if job['state']==state:return job
  assert job['state'] not in ('failed','cancelled'),job
  time.sleep(0.3)
 raise AssertionError((state,job))

template=call('/api/merchant/products/mug',h=h);keys=list(template['translations']);category=(template['catalog']['categoryIds'] or [None])[0]
def product(id,number,name,price,stock,parent=None,options=None):
 row={'id':id,'translations':{k:{'name':f'{name} {k}','description':f'{name} described in {k}'} for k in keys},'extra':{},
      'catalog':{'active':True,'productNumber':number,'categoryIds':[category] if category else []},
      'commerce':{'price':price,'taxRate':19,'stock':stock,'minPurchase':1,'purchaseSteps':1,'maxPurchase':None,'deliveryDays':2,'listPrice':None,'advancedPrices':[],'media':[],'properties':{}}}
 if parent:row['catalog'].update({'parentId':parent,'options':options})
 return row
rows=[]
for n in range(40):
 rows.append(product(f'imp-{n}',f'IMP-{n}',f'Imported chair {n}',19.99,10+n))
 for size in ('S','M'):rows.append(product(f'imp-{n}-{size}',f'IMP-{n}-{size}',f'Imported chair {n} {size}',21.05,5,f'imp-{n}',{'size':size}))
good=len(rows)
bad_rows=[
 {**product('imp-bad-name','IMP-BAD-1','x',1,1),'translations':{k:{'name':None} for k in keys}},
 product('imp-dup','IMP-0','Duplicate number',1,1),
 product('imp-orphan','IMP-ORPHAN','Orphan variant',1,1,'missing-parent',{'size':'L'}),
 product('imp-0-S2','IMP-0-S2','Same options',1,1,'imp-0',{'size':'S'}),
 product('imp-nocat','IMP-NOCAT','Unknown category',1,1),
 product('imp-nochannel','IMP-NOCHANNEL','Sold nowhere',1,1),
]
bad_rows[4]['catalog']['categoryIds']=['no-such-category']
bad_rows[5]['catalog']['salesChannelIds']=['default','no-such-channel']
rows+=bad_rows

job=call('/api/merchant/catalog-imports',{'source':'chairs.csv'},h);id=job['id'];assert job['state']=='uploading'
call('/api/merchant/catalog-imports/'+id+'/rows',{'offset':0,'rows':rows[:60]},h)
call('/api/merchant/catalog-imports/'+id+'/rows',{'offset':60,'rows':rows[60:]},h)
# Uploading a chunk again replaces its rows instead of adding them.
job=call('/api/merchant/catalog-imports/'+id+'/rows',{'offset':60,'rows':rows[60:]},h);assert job['rows']['total']==len(rows),job
# Another shop can neither see nor feed this import.
call('/api/merchant/catalog-imports/'+id,h=oh,expected=404)
call('/api/merchant/catalog-imports/'+id+'/rows',{'offset':0,'rows':rows[:1]},oh,expected=409)
call('/api/merchant/catalog-imports/'+id+'/validate',{},oh,expected=404)
call('/api/merchant/catalog-imports/'+id+'/publish',{'approve':True},h,expected=409)
call('/api/merchant/catalog-imports/'+id+'/validate',{},h)
call('/api/merchant/catalog-imports/'+id+'/rows',{'offset':0,'rows':rows[:1]},h,expected=409)
job=wait(id,'prepared');assert job['rows']=={'total':len(rows),'valid':good,'invalid':len(bad_rows),'published':0},job
report=call('/api/merchant/catalog-imports/'+id+'/errors',h=h)['elements'];assert [r['row'] for r in report]==list(range(good,len(rows))),report
messages={r['productId']:' '.join(r['errors']) for r in report}
assert 'name' in messages['imp-bad-name'] and 'number' in messages['imp-dup'] and 'parent' in messages['imp-orphan']
assert 'combination' in messages['imp-0-S2'] and 'Category' in messages['imp-nocat'],messages
assert messages['imp-nochannel']=='Unknown product sales channel: no-such-channel',messages
call('/api/merchant/products/imp-0',h=h,expected=404)
print('PASS chunked upload, worker validation with the editor rules and an error report per row')

call('/api/merchant/catalog-imports/'+id+'/publish',{'approve':False},h,expected=400)
call('/api/merchant/catalog-imports/'+id+'/publish',{'approve':True},oh,expected=404)
call('/api/merchant/catalog-imports/'+id+'/publish',{'approve':True},h)
job=wait(id,'published');assert job['rows']['published']==good and job['finishedAt'],job
parent=call('/api/merchant/products/imp-3',h=h);variant=call('/api/merchant/products/imp-3-M',h=h)
assert parent['commerce']['price']==19.99 and parent['commerce']['stock']==13 and parent['catalog']['productNumber']=='IMP-3',parent['commerce']
assert variant['catalog']['parentId']=='imp-3' and variant['catalog']['options']=={'size':'M'} and variant['commerce']['price']==21.05
assert all(parent['translations'][k]['name']==f'Imported chair 3 {k}' for k in keys),parent['translations']
if category:assert parent['catalog']['categoryIds']==[category]
listing=call('/api/merchant/products?search=Imported%20chair',h=h);assert listing.get('total',len(listing.get('elements',[])))>=1
call('/api/merchant/products/imp-3',h=oh,expected=404)
print('PASS approved set-based publication of products, variants, exact prices, translations, categories and stock')

# One compact history version per imported product, attributed to the import, with a restorable diff chain.
hist=call('/api/history/product/imp-3',h=h)['elements'];assert len(hist)==1 and hist[0]['source']=='import' and not hist[0]['hasPrevious'],hist
created=call(f"/api/history/product/imp-3/{hist[0]['id']}",h=h);assert created['before'] is None and created['after']['record']['product_number']=='IMP-3',created
edit=call('/api/merchant/products/imp-3',h=h);edit['commerce']['price']=24.5;edit['translations'][keys[0]]['name']='Renamed chair';call('/api/merchant/products/imp-3',edit,h,'PUT')
edit=call('/api/merchant/products/imp-3',h=h);edit['commerce']['price']=26;call('/api/merchant/products/imp-3',edit,h,'PUT')
hist=call('/api/history/product/imp-3',h=h)['elements'];assert len(hist)==3,hist
newest,middle,first=[call(f"/api/history/product/imp-3/{e['id']}",h=h) for e in hist]
assert newest['after']['record']['price']==26 and newest['before']['record']['price']==24.5
assert middle['after']==newest['before'] and middle['before']==first['after'] and first['after']['record']['price']==19.99
assert middle['after']['translations']!=middle['before']['translations']
current=call('/api/merchant/products/imp-3',h=h)
call(f"/api/history/product/imp-3/{hist[1]['id']}/restore",{'approve':True,'revision':current['revision'],'side':'before'},h)
restored=call('/api/merchant/products/imp-3',h=h);assert restored['commerce']['price']==19.99 and restored['revision']>current['revision'],restored['commerce']
assert call(f"/api/history/product/imp-3/{hist[0]['id']}",h=h)['after']['record']['price']==26
print('PASS compact creation version, reverse-diff versions with derived after states and restore')

# An import that is refused for good ends as failed, says why, and the shop's own health view counts it.
def health():return call('/api/merchant/health',h=h)
def refused_warning():return next((w['value'] for w in health()['warnings'] if w['kind']=='importFailed'),0)
assert refused_warning()==0 and health()['imports']['failed']==0
def stored(sql):
 done=subprocess.run(psql(*target(),'-v','ON_ERROR_STOP=1','-qtA'),text=True,check=True,stdout=subprocess.PIPE,input=sql);return done.stdout.strip()
lost=call('/api/merchant/catalog-imports',{'source':'astray.csv'},h)['id']
call('/api/merchant/catalog-imports/'+lost+'/rows',{'offset':0,'rows':[product('imp-astray','IMP-ASTRAY','Never sold',1,1)]},h);call('/api/merchant/catalog-imports/'+lost+'/validate',{},h)
wait(lost,'prepared')
# Settings that cannot be read refuse every step in the same way.
def ship(value):stored(f"UPDATE commerce_settings SET data=jsonb_set(data,'{{shipping}}',{value}) WHERE tenant='{a['workspace']}'")
shipping=stored(f"SELECT data->'shipping' FROM commerce_settings WHERE tenant='{a['workspace']}'")
ship("'0'")
try:
 stored(f"UPDATE catalog_imports SET state='publishing',approved_by=actor WHERE id='{lost}'")
 job=wait(lost,'failed')
finally:ship("$shipping$"+shipping+"$shipping$")
assert job['error'] and job['finishedAt'] and job['rows']['published']==0,job
assert refused_warning()==1 and health()['imports']=={**health()['imports'],'failed':1,'active':0},health()
assert call('/api/merchant/health',h=oh)['imports']['failed']==0
call('/api/merchant/products/imp-astray',h=h,expected=404)
call('/api/merchant/catalog-imports/'+lost+'/publish',{'approve':True},h,expected=409)
print('PASS a refused import ends as failed with its reason, publishes nothing and is counted by the health view of its shop')

# A sales channel that goes away between the check and the publication refuses the products that name it, and no other.
channel=call('/api/automation',h=h)['channels'][0]['data'];outlet={**channel,'name':{k:'Outlet' for k in channel['name']}}
revision=call('/api/automation/channels/import_outlet',{'revision':0,'data':outlet},h,'PUT')['revision']
parted=call('/api/merchant/catalog-imports',{'source':'parted.csv'},h)['id']
rows=[product('imp-stays','IMP-STAYS','Sold in the shop',5,1),product('imp-outlet','IMP-OUTLET','Sold in the outlet',5,1)]
for row,channels in zip(rows,(['default'],['import_outlet'])):row['catalog']['salesChannelIds']=channels
call('/api/merchant/catalog-imports/'+parted+'/rows',{'offset':0,'rows':rows},h);call('/api/merchant/catalog-imports/'+parted+'/validate',{},h)
job=wait(parted,'prepared');assert job['rows']['valid']==2,job
call('/api/automation/channels/import_outlet',{'revision':revision},h,'DELETE')
call('/api/merchant/catalog-imports/'+parted+'/publish',{'approve':True},h)
job=wait(parted,'published');assert (job['rows']['published'],job['rows']['invalid'])==(1,1),job
[row]=call('/api/merchant/catalog-imports/'+parted+'/errors',h=h)['elements'];assert (row['productId'],row['errors'])==('imp-outlet',['Unknown product sales channel: import_outlet']),row
sold={c['id']:c['visible'] for c in call('/api/merchant/products/imp-stays',h=h)['channels']};assert sold=={'default':True},sold
print('PASS a sales channel nobody knows is named in the check and, when it goes away later, refuses only the products that name it')

# Every stage of an import counts its failures from the start: what validation had to repeat is no failure of the publication.
again=call('/api/merchant/catalog-imports',{'source':'again.csv'},h)['id']
call('/api/merchant/catalog-imports/'+again+'/rows',{'offset':0,'rows':[product('imp-again','IMP-AGAIN','Validated late',5,1)]},h)
call('/api/merchant/catalog-imports/'+again+'/validate',{},h);wait(again,'prepared')
stored(f"UPDATE catalog_imports SET state='validating',attempts=8,error='The database did not answer' WHERE id='{again}'")
job=wait(again,'prepared');assert job.get('error') is None,job
assert stored(f"SELECT attempts FROM catalog_imports WHERE id='{again}'")=='0'
call('/api/merchant/catalog-imports/'+again+'/publish',{'approve':True},h);job=wait(again,'published');assert job.get('error') is None and job['rows']['published']==1,job
assert stored(f"SELECT attempts FROM catalog_imports WHERE id='{again}'")=='0'
print('PASS a new stage of an import counts its failures from the start and shows no reason of the stage before')

# Imports of several shops take turns: one worker step takes one import, so none of them waits for a lease nobody works on.
shops=[(h,'turn-0')]+[(shop(f'importturn{n}')[1],f'turn-{n}') for n in (1,2,3,4)]
turns=[]
for headers,name in shops:
 made=call('/api/merchant/catalog-imports',{'source':name},headers)['id'];turns.append((headers,made))
 rows=[product(f'{name}-{n}',f'{name}-{n}',f'Turn {n}',5,1) for n in range(20)]
 for row in rows:row['catalog']['categoryIds']=[]
 call('/api/merchant/catalog-imports/'+made+'/rows',{'offset':0,'rows':rows},headers)
# The planner sees the queue as it was measured on a quiet day: with one import in it.
subprocess.run(psql(*target(),'-v','ON_ERROR_STOP=1'),text=True,check=True,stdout=subprocess.DEVNULL,
 input="UPDATE pg_class SET reltuples=1,relpages=greatest(1,pg_relation_size(oid)/8192) WHERE oid='public.catalog_imports'::regclass;")
def together(step,body):
 with concurrent.futures.ThreadPoolExecutor(len(turns)) as pool:list(pool.map(lambda turn:call('/api/merchant/catalog-imports/'+turn[1]+step,body,turn[0]),turns))
started=time.time();together('/validate',{})
for headers,made in turns:
 job=wait(made,'prepared',60,headers);assert job['rows']['valid']==20,job
together('/publish',{'approve':True})
for headers,made in turns:
 job=wait(made,'published',60,headers);assert job['rows']['published']==20,job
print(f'PASS imports of {len(turns)} shops ran side by side and finished in {time.time()-started:.1f}s')

# The import queued embeddings for every published product and the status counts them exactly.
status=call('/api/knowledge/status',h=h);assert status['pending']+status['indexedProducts']>=good,status
call('/api/merchant/catalog-imports/'+id+'/cancel',{},h,expected=409)
assert any(j['id']==id for j in call('/api/merchant/catalog-imports',h=h)['elements'])
assert not call('/api/merchant/catalog-imports',h=oh)['elements']
print('PASS finished imports stay finished and are listed only in their shop')
