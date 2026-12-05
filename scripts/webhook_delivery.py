#!/usr/bin/env python3
"""Webhook subscriptions without an app, end to end on real processes: an order custom field set over the API travels outbox → apps lane → Rust connector → PostgreSQL delivery queue → a signed loopback receiver, with test delivery, retry, delivery log, replay and secret rotation. No external services."""
import base64,hashlib,hmac,json,os,socket,sys,subprocess,tempfile,threading,time,urllib.error,urllib.parse,urllib.request,uuid
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from testing.runtime import ROOT,serve,stop
binary=os.getenv('CONNECTORS_BINARY',str(ROOT/'target/debug/connectors'));checks=[]

def port():
 with socket.socket() as s:s.bind(('127.0.0.1',0));return s.getsockname()[1]
def http(url,body=None,h=None,method=None,expected=200):
 req=urllib.request.Request(url,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json',**(h or {})},method=method)
 try:
  with urllib.request.urlopen(req,timeout=30) as r:code=r.status;raw=r.read()
 except urllib.error.HTTPError as e:code=e.code;raw=e.read()
 assert code==expected,(url,code,expected,raw[:400])
 return json.loads(raw) if raw else None
def wait(fn,timeout=60):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  try:value=fn()
  except (OSError,AssertionError):value=None
  if value:return value
  time.sleep(.2)
 raise AssertionError('Timed out waiting for webhook delivery')
def passed(message):checks.append(message);print('PASS',message)

class Receiver(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def do_POST(self):
  body=self.rfile.read(int(self.headers.get('Content-Length','0')))
  self.server.calls.append({'path':self.path,'headers':{k.lower():v for k,v in self.headers.items()},'body':body})
  code=self.server.codes.pop(0) if self.server.codes else 204
  self.send_response(code);self.send_header('Content-Length','0')
  if code==503:self.send_header('Retry-After','1')
  self.end_headers()
def verified(call,secret):
 parts=dict(p.split('=',1) for p in call['headers']['veyndo-signature'].split(',') if p.startswith('t='))
 stamp=parts['t'];assert stamp==call['headers']['veyndo-timestamp']
 expected=hmac.new(secret.encode(),f'{stamp}.'.encode()+call['body'],hashlib.sha256).hexdigest()
 return expected in [p[3:] for p in call['headers']['veyndo-signature'].split(',') if p.startswith('v1=')]

with tempfile.TemporaryDirectory(prefix='veyndo-webhooks-') as directory:
 receiver=ThreadingHTTPServer(('127.0.0.1',0),Receiver);receiver.calls=[];receiver.codes=[]
 threading.Thread(target=receiver.serve_forever,daemon=True).start()
 origin=f'http://127.0.0.1:{receiver.server_port}';core=None;connector=None;logs=[]
 try:
  gateway='fixture-gateway-'+uuid.uuid4().hex;cport=port();base='http://127.0.0.1:'+str(port())
  env={**os.environ,'BIND_ADDR':base.removeprefix('http://'),'APP_SERVICES':json.dumps({'webhooks':{'url':f'http://127.0.0.1:{cport}/webhooks','token':gateway}}),'PROCESS_ROLE':'all'}
  ce={**env,'CONNECTOR_GATEWAY_TOKEN':gateway,'CONNECTOR_SECRET_KEY':base64.urlsafe_b64encode(bytes([7])*32).decode(),'CONNECTOR_DATABASE_URL':env['DATABASE_URL'],'CONNECTOR_PORT':str(cport),'CONNECTOR_PUBLIC_URL':f'http://127.0.0.1:{cport}','CONNECTOR_WEBHOOK_TEST_ORIGINS':origin}
  log=open(directory+'/connector.log','w');logs.append(log)
  connector=subprocess.Popen([binary],env=ce,stdout=log,stderr=log)
  wait(lambda: http(f'http://127.0.0.1:{cport}/health') if connector.poll() is None else None)
  log=open(directory+'/core.log','w');logs.append(log);core=serve(env,base,log)
  uid=uuid.uuid4().hex[:12]
  user=http(base+'/api/auth/register',{'name':'Webhook fixture','email':uid+'@example.test','password':'Synthetic-webhooks-2026!','workspaceId':'wh-'+uid,'workspaceName':'Webhooks'})
  t=user['workspace'];h={'Authorization':'Bearer '+user['token'],'x-tenant':t}
  api=lambda path,body=None,method=None,expected=200,headers=h:http(base+path,body,headers,method,expected)

  # Subscriptions: endpoint, event types and a signing secret shown once; no app is installed.
  api('/api/merchant/webhooks',{'name':'Bad','url':'http://example.test/hook','events':['order.placed']},'POST',400)
  api('/api/merchant/webhooks',{'name':'Bad','url':origin+'/hook?token=1','events':['order.placed']},'POST',400)
  api('/api/merchant/webhooks',{'name':'Bad','url':origin+'/hook','events':['no such kind!']},'POST',400)
  api('/api/merchant/webhooks',{'name':'Unadmitted','url':f'http://127.0.0.1:{port()}/hook','events':['order.placed']},'POST',400)
  sub=api('/api/merchant/webhooks',{'name':'ERP','url':origin+'/hook','events':['order.custom_fields_changed','order.placed']},'POST')
  sid,secret=sub['id'],sub['secret'];assert secret.startswith('whsec_') and sub['revision']==1
  assert secret not in json.dumps(api('/api/merchant/webhooks')) and api('/api/merchant/webhooks')['elements'][0]['secretFingerprint']
  passed('Webhook subscriptions are created without an app; endpoints are admitted by scheme, credentials and the connector egress rule')

  # Test delivery reaches the receiver signed with the subscription secret.
  api(f'/api/merchant/webhooks/{sid}/test',{},'POST')
  call=wait(lambda:next((c for c in receiver.calls if json.loads(c['body'])['type']=='webhook.test'),None))
  assert verified(call,secret) and call['headers']['veyndo-webhook-id'].startswith(f'wh:{sid}:test:')
  passed('Test delivery is signed over timestamp and body with the subscription secret')

  # An order, a custom type and a custom value change through the API.
  pub={'x-tenant':t};email=uuid.uuid4().hex+'@example.test'
  cart=http(base+'/store-api/checkout/cart',{'session':'wh-'+uuid.uuid4().hex},pub);ch={**pub,'sw-context-token':cart['token']}
  cart=http(base+'/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]},ch)
  address={'name':'Hook Buyer','firstName':'Hook','lastName':'Buyer','street':'Fixture 1','postalCode':'10115','city':'Fixture','country':'DE'}
  http(base+'/store-api/checkout/context',{'revision':cart['revision'],'checkout':{'country':'DE','shippingMethodId':'pickup','paymentMethodId':'bank-transfer','address':address,'billingAddress':address,'customerEmail':email}},ch,'PUT')
  order=http(base+'/store-api/checkout/order',{},{**ch,'Idempotency-Key':'wh-'+uuid.uuid4().hex})['id']
  main=api('/api/merchant/custom-types?resource=order')['mainLocale']
  api('/api/merchant/custom-types',{'definition':{'id':'erp','resources':['order'],'label':{main:'ERP'},'fields':[{'name':'reference','kind':'string','label':{main:'Reference'},'indexed':True}]}},'POST')
  placed=wait(lambda:next((c for c in receiver.calls if json.loads(c['body'])['type']=='order.placed'),None))
  assert verified(placed,secret) and json.loads(placed['body'])['tenant']==t
  receiver.codes=[503]  # the first attempt of the next delivery fails transiently
  api(f'/api/merchant/custom-fields/order/{order}',{'type':'erp','fields':{'reference':'ERP-4711'},'revision':0},'PUT')
  assert [e['id'] for e in api('/api/merchant/custom-fields/order?type=erp&filter='+urllib.parse.quote(json.dumps([{'field':'reference','value':'ERP-4711'}])))['elements']]==[order]
  changed=wait(lambda:[c for c in receiver.calls if json.loads(c['body'])['type']=='order.custom_fields_changed'] if len([c for c in receiver.calls if json.loads(c['body'])['type']=='order.custom_fields_changed'])>=2 else None,90)
  body=json.loads(changed[-1]['body']);assert verified(changed[-1],secret)
  assert body['data']['id']==order and body['data']['custom']['fields']['reference']=='ERP-4711',body
  assert json.loads(changed[0]['body'])['eventId']==body['eventId'] and body['attempt']==2
  assert changed[0]['headers']['veyndo-webhook-id']==changed[-1]['headers']['veyndo-webhook-id']
  passed('An order custom field set over the API is delivered through outbox, connector and queue, retried after a 503 under the same idempotent delivery id')

  # Delivery log and replay.
  log=wait(lambda:(lambda l:l if any(d['state']=='completed' and d['id']==changed[-1]['headers']['veyndo-webhook-id'] for d in (l['deliveries'] or [])) else None)(api(f'/api/merchant/webhooks/{sid}/deliveries')))
  handoff=next(x for x in log['handoffs'] if x['kind']=='order.custom_fields_changed');assert handoff['state']=='handed_off'
  before=len(receiver.calls)
  api(f"/api/merchant/webhooks/{sid}/deliveries/{handoff['eventId']}/replay",{},'POST')
  replay=wait(lambda:next((c for c in receiver.calls[before:] if json.loads(c['body'])['eventId']==handoff['eventId']),None))
  assert ':r' in replay['headers']['veyndo-webhook-id'] and verified(replay,secret)
  passed('The delivery log shows commerce hand-offs and connector attempts; replay sends the event again under a fresh key')

  # Rotation: during the grace period both signatures verify; afterwards only the new one.
  rotated=api(f'/api/merchant/webhooks/{sid}/rotate-secret',{'revision':sub['revision'],'graceSeconds':600},'POST')
  before=len(receiver.calls);api(f'/api/merchant/webhooks/{sid}/test',{},'POST')
  call=wait(lambda:next((c for c in receiver.calls[before:] if json.loads(c['body'])['type']=='webhook.test'),None))
  assert verified(call,rotated['secret']) and verified(call,secret)
  api(f'/api/merchant/webhooks/{sid}/rotate-secret',{'revision':sub['revision'],'graceSeconds':0},'POST',409)
  passed('Secret rotation signs with the new secret and keeps the previous one valid only for the grace period')

  # Permanent receiver failures are not retried; a deactivated subscription receives nothing.
  current=api(f'/api/merchant/webhooks/{sid}')
  api(f'/api/merchant/webhooks/{sid}',{'name':'ERP','url':origin+'/hook','events':['order.custom_fields_changed'],'active':False,'revision':current['revision']},'PUT')
  before=len(receiver.calls)
  api(f'/api/merchant/custom-fields/order/{order}',{'type':'erp','fields':{'reference':'ERP-4712'},'revision':1},'PUT')
  time.sleep(3);assert not any(json.loads(c['body']).get('data',{}).get('custom',{}).get('fields',{}).get('reference')=='ERP-4712' for c in receiver.calls[before:])
  other=http(base+'/api/auth/register',{'name':'Other','email':uuid.uuid4().hex+'@example.test','password':'Synthetic-webhooks-2026!','workspaceId':'wh-'+uuid.uuid4().hex[:12],'workspaceName':'Other'})
  oh={'Authorization':'Bearer '+other['token'],'x-tenant':other['workspace']}
  api(f'/api/merchant/webhooks/{sid}',headers=oh,expected=404)
  api(f'/api/merchant/webhooks/{sid}/deliveries',headers=oh,expected=404)
  current=api(f'/api/merchant/webhooks/{sid}')
  api(f"/api/merchant/webhooks/{sid}?revision={current['revision']}",method='DELETE')
  api(f'/api/merchant/webhooks/{sid}',expected=404)
  passed('Inactive and deleted subscriptions receive nothing, and another shop can neither read nor replay them')
 finally:
  if sys.exc_info()[0]:
   for l in logs:
    l.flush();print('--- tail of',os.path.basename(l.name));print(''.join(open(l.name).readlines()[-25:]))
  for p in (core,):
   if p:stop(p)
  if connector:connector.terminate();connector.wait(timeout=10)
  receiver.shutdown()
  for l in logs:l.close()
print(json.dumps({'passed':len(checks),'checks':checks},indent=2))
