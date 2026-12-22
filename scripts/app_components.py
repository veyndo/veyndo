#!/usr/bin/env python3
"""Real typed WIT host reads, all four quote hooks and checkout persistence/CAS/tenant negative cases."""
import copy,json,os,pathlib,urllib.request,urllib.error,uuid
from testing import app_price_rules
from testing.app_approval import consent
from testing.app_reviews import reviewed
base=os.environ['BASE_URL'];t='wit-'+uuid.uuid4().hex[:10]
def call(path,body=None,h=None,status=200,method=None):
 if path=='/api/apps' and body is not None:body=consent(body)
 req=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json',**(h or {})},method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:code=r.status;v=json.load(r)
 except urllib.error.HTTPError as e:code=e.code;v=json.load(e)
 assert code==status,(path,code,status,v);return v
u=call('/api/auth/register',{'workspaceId':t,'name':'WIT owner','email':t+'@example.test','password':'Synthetic-component-password!'})
h={'x-tenant':t,'Authorization':'Bearer '+u['token']};ch={'x-tenant':t}
m=json.loads((pathlib.Path(__file__).resolve().parents[1]/'extensions/apps/snapshot-pricing/manifest.json').read_text())
# Frozen cases are executed before installation, not trusted as stored pass flags.
wrong=copy.deepcopy(m);wrong['id']='wrong_examples';wrong['capability']['examples'][1]['expected']['adjustment']['minor']+=1
error=call('/api/apps',{'manifest':wrong},h,400)
assert error['errors'][0]['pointer']=='/capability/examples/1/expected',error
assert all(p['id']!='wrong_examples' for p in call('/api/apps',h=h)['packages'])
# The bench names every observed value instead of only the first wrong case, and stores nothing.
bench=call('/api/developer/examples',{'manifest':wrong},h)
assert bench['passed'] is False and [c['passed'] for c in bench['examples']]==[True,False,True,True,True],bench
case=bench['examples'][1];assert case['kind']=='commerce' and case['pointer']=='/capability/examples/1' and case['error'] is None,case
assert case['expected']['adjustment']['minor']==101 and case['observed']=={'adjustment':{'minor':100,'currency':'EUR','scale':2},'accepted':True,'reasonCode':'snapshot_price'},case
cart=copy.deepcopy(m);cart['capability']['examples']=[{**cart['capability']['examples'][1],'id':'mug','snapshot':{'subtotal':{'minor':2489-24,'currency':'EUR','scale':2}},'expected':{'adjustment':{'minor':25,'currency':'EUR','scale':2},'accepted':True,'reasonCode':'snapshot_price'}}]
case=call('/api/developer/examples',{'manifest':cart},h)['examples'][0];assert case['passed'] is False and case['observed']['adjustment']['minor']==24,case
cart['capability']['examples'][0]['expected']['adjustment']['minor']=24;assert call('/api/developer/examples',{'manifest':cart},h)['passed'] is True
assert not call('/api/developer',h=h)['builds'] and all(p['id']!=m['id'] for p in call('/api/apps',h=h)['packages'])
loop=copy.deepcopy(m);loop['commerceHooks']['source']=loop['commerceHooks']['source'].replace('i32.const 256 call $cart','(loop $again i32.const 256 call $cart br $again)')
endless=call('/api/developer/examples',{'manifest':loop},h);assert endless['passed'] is False and all(c['observed'] is None and 'budget' in c['error'] for c in endless['examples']),endless
broken=copy.deepcopy(m);broken['commerceHooks']['source']='(component'
error=call('/api/developer/examples',{'manifest':broken},h,400)['errors'][0];assert error['pointer']=='/commerceHooks/source' and ':1:' in error['detail'],error
furniture=json.loads((pathlib.Path(__file__).resolve().parents[1]/'extensions/apps/furniture-configurator/manifest.json').read_text())
bench=call('/api/developer/examples',{'manifest':furniture},h);assert bench['passed'] is True and len(bench['examples'])==len(furniture['configuration']['inputs']['examples']),bench
furniture['configuration']['wasmSource']=furniture['configuration']['wasmSource'].replace('i64.const 4800','i64.const 5800')
bench=call('/api/developer/examples',{'manifest':furniture},h);changed=[c for c in bench['examples'] if not c['passed']]
assert [(c['kind'],c['expected'],c['observed']) for c in changed]==[('configuration',4800,5800),('configuration',6800,7800)],bench
assert next(c for c in bench['examples'] if c['id']=='too_wide')=={'kind':'configuration','id':'too_wide','pointer':'/configuration/inputs/examples/4','expected':None,'observed':None,'error':'Action input /value: number outside declared bounds','passed':True},bench
call('/api/developer/examples',{'manifest':m},{'x-tenant':t},401)
print('PASS the test bench runs a draft in its real component, returns expected and observed values for every example, names the failing source and stores nothing')
call('/api/apps',{'manifest':m},h)
expected_contract=next(p for p in call('/api/apps',h=h)['packages'] if p['id']==m['id'])['manifest']['capability']
# The inventory names what really runs the hooks: the sandboxed component, although the package is declarative.
hooks=next(a for a in call('/api/apps/capability-inventory',h=h)['apps'] if a['appId']==m['id'])
assert (hooks['runtime'],hooks['substrate'])==('declarative','wasm'),hooks
assert {c['id']:c['runtime'] for c in hooks['contracts']}=={'app.snapshot_pricing.hook.'+k:'wasm_component' for k in ['price','discount','shipping','validation']},hooks['contracts']
assert sum(len(c['tests']['examples']) for c in hooks['contracts'])==len(m['capability']['examples'])
print('PASS failed frozen decisions reject installation without creating a package; correct cases execute through the real WIT runtime')
c=call('/store-api/checkout/cart',{'session':uuid.uuid4().hex},ch);ch['sw-context-token']=c['token']
c=call('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]},ch)
out=c['appHookOutcomes'];assert [r['hook'] for r in out]==['price','discount','shipping','validation'];assert [r['minor'] for r in out]==[24,25,24,0],out
assert c['price']['positionPrice']==24.89 and c['shippingCosts']['totalPrice']==0.24 and c['price']['totalPrice']==25.13,c['price']
c=call('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':2}]},ch);assert c['appHookOutcomes'][0]['minor']>24,c['appHookOutcomes']
address={'name':'WIT Buyer','firstName':'WIT','lastName':'Buyer','street':'Fixture Street 1','postalCode':'10115','city':'Berlin','country':'DE'}
ctx=call('/store-api/checkout/context',{'revision':c['revision'],'checkout':{'country':'DE','shippingMethodId':'pickup','paymentMethodId':'bank-transfer','address':address,'billingAddress':address,'customerEmail':t+'@example.test'}},ch,method='PUT');c=call('/store-api/checkout/cart',h=ch)
key=uuid.uuid4().hex;oh={**ch,'Idempotency-Key':key,'x-commerce-cart-revision':str(c['revision']),'x-commerce-total-minor':str(round(c['price']['totalPrice']*100))};order=call('/store-api/checkout/order',{},oh);assert order['cart']['appHookOutcomes']==c['appHookOutcomes'];assert call('/store-api/checkout/order',{},oh)['id']==order['id']
print('PASS WIT actual cart reads drive price, discount, shipping and validation; native tax/FX owner, reviewed checkout and idempotent order persist the outcomes')
other=t+'-other';u2=call('/api/auth/register',{'workspaceId':other,'name':'Other WIT owner','email':other+'@example.test','password':'Synthetic-component-password!'})
c2=call('/store-api/checkout/cart',{'session':uuid.uuid4().hex},{'x-tenant':other});assert not c2['appHookOutcomes'];assert all(p['id']!='snapshot_pricing' for p in call('/api/apps',h={'x-tenant':other,'Authorization':'Bearer '+u2['token']})['packages'])
# The same cases fence developer imports, actor-private staging and selected publication.
stage=call('/api/environments',{'name':'Decision examples sandbox'},h)['id']
wrong['version']='1.2.0'
call('/api/developer/import',{'environment':stage,'prompt':'Wrong decision example','summary':wrong['name'],'manifest':wrong},h,400)
assert all(b['app']!='wrong_examples' for b in call('/api/developer',h=h)['builds'])
updated=copy.deepcopy(m);updated['version']='1.2.0'
rpc=call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':'developer.import','arguments':{'environment':stage,'prompt':'Keep frozen examples with a new version','summary':updated['name'],'manifest':updated}}},h)
assert 'error' not in rpc and not rpc['result'].get('isError'),rpc
build=rpc['result']['structuredContent']
assert build['manifest']['capability']==expected_contract
staging_rpc=call('/mcp',{'jsonrpc':'2.0','id':2,'method':'tools/call','params':{'name':'developer.stage','arguments':{'buildId':build['id'],'approve':True,'digest':build['digest']}}},h)
assert 'error' not in staging_rpc and not staging_rpc['result'].get('isError'),staging_rpc
staged=next(p for p in call('/api/apps',h={**h,'x-tenant':stage})['packages'] if p['id']==m['id'])
assert staged['manifest']['capability']==expected_contract
change=next(c for c in call('/api/environments/'+stage+'/diff',h=h)['changes'] if c['key']=='app:'+m['id'])
release={'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]}
held=call('/api/environments/'+stage+'/release',release,h,409);assert 'review' in held['errors'][0]['detail'].lower(),held
reviewed(base,h,build)
call('/api/environments/'+stage+'/release',release,h)
live=next(p for p in call('/api/apps',h=h)['packages'] if p['id']==m['id'])
assert live['version']=='1.2.0' and live['manifest']['capability']==expected_contract
assert m['id'] not in [p['id'] for p in call('/api/apps',h={'x-tenant':other,'Authorization':'Bearer '+u2['token']})['packages']]
print('PASS frozen examples survive developer import, native staged installation and selected release; invalid cases and foreign tenants cannot join the path')
invalid=copy.deepcopy(m);invalid['id']='invalid_wit';invalid['commerceHooks']['source']='(component)';call('/api/apps',{'manifest':invalid},h,400)
trapped=copy.deepcopy(m);trapped['id']='trapped_wit';trapped['commerceHooks']['source']=trapped['commerceHooks']['source'].replace('i32.const 256 call $cart','(loop $again i32.const 256 call $cart br $again)');call('/api/apps',{'manifest':trapped},h,400)
assert all(p['id']!='trapped_wit' for p in call('/api/apps',h=h)['packages'])
# Legacy components without declared examples still receive the existing ABI and per-call runtime guards.
trapped['capability']['examples']=[];call('/api/apps',{'manifest':trapped},h)
call('/store-api/checkout/cart',{'session':uuid.uuid4().hex},{'x-tenant':t},400)
call('/health')
print('PASS component ABI rejection, tenant isolation and bounded malicious host-call loops leave commerce alive')
# Price rules of an app: measured, registered for one shop and gone with the app.
def rule_call(path,body=None,h=None,expected=200,method=None):return call(path,body,h,expected,method)
rule_call.base=base
def rule_owner(name):
 shop=name+'-'+uuid.uuid4().hex[:10];session=call('/api/auth/register',{'workspaceId':shop,'name':'Price rule owner','email':shop+'@example.test','password':'Synthetic-component-password!'})
 return {'x-tenant':session['workspace'],'Authorization':'Bearer '+session['token']}
app_price_rules.verify(rule_call,rule_owner)
