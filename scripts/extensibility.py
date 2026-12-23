#!/usr/bin/env python3
"""R5 extensibility over real HTTP: an order custom type created through the API, values set and filtered, an NDJSON/CSV export job, and OAuth client-credential tokens refused outside their scopes. No external services."""
import base64,json,os,time,urllib.error,urllib.parse,urllib.request,uuid
BASE=os.environ['BASE_URL'];checks=[]

def request(path,body=None,h=None,method=None,expected=200,form=None,raw=False):
 data=None;headers=dict(h or {})
 if form is not None:data=urllib.parse.urlencode(form).encode();headers['Content-Type']='application/x-www-form-urlencoded'
 elif body is not None:data=json.dumps(body).encode();headers['Content-Type']='application/json'
 req=urllib.request.Request(BASE+path,data=data,headers=headers,method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:code=r.status;payload=r.read();head={k.lower():v for k,v in r.headers.items()}
 except urllib.error.HTTPError as e:code=e.code;payload=e.read();head={k.lower():v for k,v in e.headers.items()}
 assert code==expected,(path,code,expected,payload[:400])
 if raw:return payload.decode(),head
 return json.loads(payload) if payload else None
def passed(message):checks.append(message);print('PASS',message)
def wait(fn,timeout=60):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  value=fn()
  if value:return value
  time.sleep(.25)
 raise AssertionError('Timed out waiting for the export worker')

def shop():
 uid=uuid.uuid4().hex[:12]
 user=request('/api/auth/register',{'name':'Extensibility fixture','email':uid+'@example.test','password':'Synthetic-extensibility-2026!','workspaceId':'ext-'+uid,'workspaceName':'Extensibility'})
 return user['workspace'],{'Authorization':'Bearer '+user['token'],'x-tenant':user['workspace']}
t,h=shop();other,oh=shop()

# An order placed through the existing storefront checkout.
pub={'x-tenant':t};email=uuid.uuid4().hex+'@example.test'
cart=request('/store-api/checkout/cart',{'session':'ext-'+uuid.uuid4().hex},pub);ch={**pub,'sw-context-token':cart['token']}
cart=request('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]},ch)
address={'name':'Custom Buyer','firstName':'Custom','lastName':'Buyer','street':'Fixture 1','postalCode':'10115','city':'Fixture','country':'DE'}
request('/store-api/checkout/context',{'revision':cart['revision'],'checkout':{'country':'DE','shippingMethodId':'pickup','paymentMethodId':'bank-transfer','address':address,'billingAddress':address,'customerEmail':email}},ch,'PUT')
order=request('/store-api/checkout/order',{},{**ch,'Idempotency-Key':'ext-'+uuid.uuid4().hex})['id']

# 1. Custom type through the API, validated against the shop's content languages.
types=request('/api/merchant/custom-types?resource=order',h=h);main=types['mainLocale']
definition={'id':'delivery-slot','resources':['order','line-item'],'label':{main:'Delivery slot'},'fields':[
 {'name':'slot','kind':'enum','label':{main:'Slot'},'indexed':True,'values':['morning','evening']},
 {'name':'gate','kind':'integer','label':{main:'Gate'},'indexed':True},
 {'name':'note','kind':'text','label':{main:'Note'},'localized':True}]}
request('/api/merchant/custom-types',{'definition':{**definition,'label':{'xx':'Missing main'}}},h,expected=400)
request('/api/merchant/custom-types',{'definition':{**definition,'id':'Bad Id'}},h,expected=400)
created=request('/api/merchant/custom-types',{'definition':definition},h)
assert created['revision']==1 and created['source']=='api'
request('/api/merchant/custom-types',{'definition':definition},h,expected=409)
request('/api/merchant/custom-types/delivery-slot',h=oh,expected=404)
# An incompatible change (an enum value removed) is refused; adding one is compatible.
narrowed={**definition,'fields':[{**definition['fields'][0],'values':['morning']},*definition['fields'][1:]]}
request('/api/merchant/custom-types/delivery-slot',{'definition':narrowed,'revision':1},h,'PUT',expected=400)
widened={**definition,'fields':[{**definition['fields'][0],'values':['morning','evening','night']},*definition['fields'][1:]]}
request('/api/merchant/custom-types/delivery-slot',{'definition':widened,'revision':0},h,'PUT',expected=409)
assert request('/api/merchant/custom-types/delivery-slot',{'definition':widened,'revision':1},h,'PUT')['revision']==2
passed('Custom order types are created over the API, validated against the main language and changed only compatibly at the current revision')

# 2. Values: validated, translatable, revision-checked; line items carry their own values.
values=f'/api/merchant/custom-fields/order/{order}'
assert request(values,h=h)['custom'] is None
request(values,{'type':'delivery-slot','fields':{'slot':'noon'}},h,'PUT',expected=400)
request(values,{'type':'delivery-slot','fields':{'gate':'seven'}},h,'PUT',expected=400)
request(values,{'type':'delivery-slot','fields':{'slot':'evening','unknown':1}},h,'PUT',expected=400)
saved=request(values,{'type':'delivery-slot','fields':{'slot':'evening','gate':7,'note':{main:'Ring twice'}},'revision':0},h,'PUT')
assert saved['revision']==1 and saved['custom']['fields']['slot']=='evening'
request(values,{'type':'delivery-slot','fields':{'slot':'morning'},'revision':0},h,'PUT',expected=409)
request(values,{'type':'delivery-slot','fields':{'slot':'morning'}},oh,'PUT',expected=404)
line=request('/api/merchant/orders/'+order,h=h)['cart']['lineItems'][0]['id']
request(values+'?lineItem='+urllib.parse.quote(line),{'type':'delivery-slot','fields':{'slot':'morning'}},h,'PUT')
request(values+'?lineItem=missing',{'type':'delivery-slot','fields':{'slot':'morning'}},h,'PUT',expected=400)
current=request(values,h=h)['custom'];assert current['fields']['note'][main]=='Ring twice' and current['lineItems'][line]['fields']['slot']=='morning'
passed('Order and line-item values are validated per kind, localized against the main language and written at the caller’s revision')

# 3. Filters: the custom-field search and the existing order list share the admitted exact filter.
f=json.dumps([{'field':'slot','value':'evening'}])
found=request('/api/merchant/custom-fields/order?'+urllib.parse.urlencode({'type':'delivery-slot','filter':f}),h=h)
assert [e['id'] for e in found['elements']]==[order]
none=request('/api/merchant/custom-fields/order?'+urllib.parse.urlencode({'type':'delivery-slot','filter':json.dumps([{'field':'slot','value':'morning'}])}),h=h)
assert none['elements']==[]
request('/api/merchant/custom-fields/order?'+urllib.parse.urlencode({'type':'delivery-slot','filter':json.dumps([{'field':'note','value':'x'}])}),h=h,expected=400)
listed=request('/api/merchant/orders?'+urllib.parse.urlencode({'customType':'delivery-slot','customFilter':f}),h=h)
assert order in json.dumps(listed)
empty=request('/api/merchant/orders?'+urllib.parse.urlencode({'customType':'delivery-slot','customFilter':json.dumps([{'field':'gate','value':8}])}),h=h)
assert order not in json.dumps(empty)
assert request('/api/merchant/custom-fields/order?'+urllib.parse.urlencode({'type':'delivery-slot','filter':f}),h=oh,expected=400)
passed('Indexed custom fields filter the custom-field search and the existing order list; unindexed fields and foreign shops are refused')

# 4. MCP exposes the same operations through the shared registry.
rpc=lambda name,args:request('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':name,'arguments':args}},h,'POST')
listed_mcp=rpc('merchant.custom.search',{'resource':'order','type':'delivery-slot','filter':[{'field':'slot','value':'evening'}]})
assert order in json.dumps(listed_mcp),listed_mcp
passed('MCP custom-field search reuses the HTTP operation and its rights')

# 5. Bulk export: bounded, persisted, resumable jobs with NDJSON and CSV downloads.
request('/api/merchant/exports',{'resource':'invoices'},h,expected=400)
request('/api/merchant/exports',{'resource':'orders','format':'xml'},h,expected=400)
request('/api/merchant/exports',{'resource':'orders','customType':'delivery-slot'},h,expected=400)
job=request('/api/merchant/exports',{'resource':'orders','format':'ndjson','customType':'delivery-slot','customFilter':[{'field':'slot','value':'evening'}]},h)
assert job['state']=='queued' and job['download'] is None
# The worker can finish one row before this request: anything but a refusal needs a completed job.
def refused_until_completed(id):
 try:request(f'/api/merchant/exports/{id}/download',h=h,raw=True)
 except AssertionError as refusal:assert refusal.args[0][1]==409,refusal
 else:assert request(f'/api/merchant/exports/{id}',h=h)['state']=='completed'
refused_until_completed(job['id'])
request(f"/api/merchant/exports/{job['id']}",h=oh,expected=404)
done=wait(lambda:(lambda j:j if j['state']=='completed' else None)(request(f"/api/merchant/exports/{job['id']}",h=h)))
assert done['rowsWritten']==1 and done['chunks']==1,done
body,head=request(done['download'],h=h,raw=True)
assert head.get('content-type','').startswith('application/x-ndjson') and 'no-store' in head.get('cache-control',''),head
rows=[json.loads(l) for l in body.splitlines()];assert [r['id'] for r in rows]==[order] and rows[0]['custom']['fields']['slot']=='evening'
csv=request('/api/merchant/exports',{'resource':'products','format':'csv'},h)
done=wait(lambda:(lambda j:j if j['state']=='completed' else None)(request(f"/api/merchant/exports/{csv['id']}",h=h)))
body,head=request(done['download'],h=h,raw=True)
lines=body.split('\r\n');assert lines[0].startswith('id,productNumber,name') and done['rowsWritten']==len([l for l in lines[1:] if l])>0
assert any(e['id']==csv['id'] for e in request('/api/merchant/exports',h=h)['elements'])
cancelled=request('/api/merchant/exports',{'resource':'categories'},h)
stopped=request(f"/api/merchant/exports/{cancelled['id']}/cancel",{},h,'POST')['cancelled']
if stopped:request(f"/api/merchant/exports/{cancelled['id']}/download",h=h,expected=409)
else:refused_until_completed(cancelled['id'])
passed('Export jobs persist progress in bounded batches, honour the custom filter and stream NDJSON/CSV only once completed and only in their shop')

# 6. OAuth 2.0 client credentials: scoped machine tokens on the existing permissions.
request('/api/workspace/oauth-clients',{'name':'Bad','scopes':['nonexistent.right'],'expiresInDays':30},h,'POST',expected=400)
request('/api/workspace/oauth-clients',{'name':'Bad','scopes':['orders.read'],'expiresInDays':999},h,'POST',expected=400)
client=request('/api/workspace/oauth-clients',{'name':'ERP sync','scopes':['orders.read','customers.pii','developer.read'],'expiresInDays':30,'tokenLifetimeSeconds':600},h,'POST')
cid,secret=client['clientId'],client['clientSecret']
assert secret not in json.dumps(request('/api/workspace/oauth-clients',h=h))
def token(form,expected=200,headers=None):return request('/api/oauth/token',form=form,h=headers,expected=expected)
assert token({'grant_type':'password','client_id':cid,'client_secret':secret},400)['error']=='unsupported_grant_type'
assert token({'grant_type':'client_credentials','client_id':cid,'client_secret':'vyo_cs_wrong'},401)['error']=='invalid_client'
assert token({'grant_type':'client_credentials','client_id':cid,'client_secret':secret,'scope':'orders.write'},400)['error']=='invalid_scope'
basic={'Authorization':'Basic '+base64.b64encode(f'{cid}:{secret}'.encode()).decode()}
assert token({'grant_type':'client_credentials','client_id':cid,'client_secret':secret},401,basic)['error']=='invalid_client'
issued=token({'grant_type':'client_credentials','scope':'orders.read customers.pii'},headers=basic)
assert issued['token_type']=='Bearer' and issued['scope']=='orders.read customers.pii' and issued['expires_in']==600
mh={'Authorization':'Bearer '+issued['access_token'],'x-tenant':t}
assert order in json.dumps(request('/api/merchant/orders',h=mh))
assert request(values,h=mh)['custom']['fields']['slot']=='evening'
# Wrong resource, wrong action, wrong shop and personal-only administration are all refused.
for path,method,body in [('/api/merchant/customers',None,None),('/api/merchant/products',None,None),(values,'PUT',{'type':None,'revision':1}),('/api/merchant/exports','POST',{'resource':'products'}),('/api/workspace/oauth-clients',None,None)]:
 request(path,body,mh,method,expected=403)
request('/api/merchant/orders',h={**mh,'x-tenant':other},expected=403)
full=token({'grant_type':'client_credentials','client_id':cid,'client_secret':secret})
assert set(full['scope'].split())=={'orders.read','customers.pii','developer.read'}
assert all(e['resource']=='orders' for e in request('/api/merchant/exports',h=mh)['elements'])
tools={x['name'] for x in request('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/list'},mh,'POST')['result']['tools']}
assert 'merchant.custom.values' in tools and 'merchant.custom.type.save' not in tools,sorted(tools)
denied=request('/mcp',{'jsonrpc':'2.0','id':2,'method':'tools/call','params':{'name':'merchant.custom.values.set','arguments':{'resource':'order','id':order,'type':'delivery-slot','fields':{'slot':'morning'},'revision':1}}},mh,'POST')
assert 'error' in denied or denied.get('result',{}).get('isError'),denied
assert request(values,h=h)['custom']['fields']['slot']=='evening'
passed('Client-credential tokens carry only granted scopes; a scoped M2M token is refused on another resource, action, shop and on administration')

# Rotation keeps the previous secret for its grace period; revocation ends every token at once.
rotated=request(f'/api/workspace/oauth-clients/{cid}/rotate',{'graceSeconds':0},h,'POST')
assert rotated['clientSecret']!=secret
token({'grant_type':'client_credentials','client_id':cid,'client_secret':secret},401)
fresh=token({'grant_type':'client_credentials','client_id':cid,'client_secret':rotated['clientSecret']})
request(f'/api/workspace/oauth-clients/{cid}',h=h,method='DELETE')
request('/api/merchant/orders',h={'Authorization':'Bearer '+fresh['access_token'],'x-tenant':t},expected=401)
token({'grant_type':'client_credentials','client_id':cid,'client_secret':rotated['clientSecret']},401)
request(f'/api/workspace/oauth-clients/{cid}/rotate',{'graceSeconds':0},oh,'POST',expected=404)
passed('Secret rotation and revocation take effect immediately and stay within the owning shop')
print(json.dumps({'passed':len(checks),'checks':checks},indent=2))
