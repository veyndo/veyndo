#!/usr/bin/env python3
"""Signed app packages as agent tools: effects on MCP tools, refused unauthorized calls, typed port wiring and version refusal, contract tamper refusal, upgrade/rollback with a data migration, incompatible providers and versions refused with their reasons, and Wasm hot swap without restart."""
import base64,copy,json,os,socket,subprocess,tempfile,urllib.request,urllib.error,uuid
from testing.runtime import ROOT,artifact_path,serve,stop
from testing.app_approval import consent
from testing.app_reviews import reviewed
from testing.project_workspace import project, resolution
seed=base64.b64encode(bytes([11])*32).decode()
def signed(manifest,contract=None):
    """Signs with the real offline CLI; the seed only ever travels on stdin."""
    with tempfile.NamedTemporaryFile(mode='w',suffix='.json') as m,tempfile.NamedTemporaryFile(mode='w',suffix='.json') as c:
        json.dump(manifest,m);m.flush();args=[str(ROOT/'target/debug/veyndo'),'--sign-app',m.name]
        if contract is not None:json.dump(contract,c);c.flush();args.append(c.name)
        return json.loads(subprocess.check_output(args,input=seed,text=True))
def model(app,version,fields,actions,migrations=None,signed_by=True):
    m={'id':app,'version':version,'coreApi':'1','runtime':'declarative','name':{'en':app,'de':app,'fr':app,'es':app},
       'permissions':['data.read','data.write'],'entities':[{'name':'ledger','fields':fields,'publicRead':False}],'slots':[],'actions':actions,'events':[]}
    if migrations:m['schemaMigrations']=migrations
    if signed_by:m['distribution']={'publisher':'fixture','keyId':'first','signature':'','channel':'stable','dependencies':[]}
    return m
LIST={'name':'entries','description':'Read ledger entries','handler':'list','entity':'ledger','inputSchema':{'type':'object','properties':{},'additionalProperties':False},'outputSchema':{'type':'object'},'public':False}
SAVE={'name':'save_entry','description':'Write a ledger entry','handler':'save','entity':'ledger','inputSchema':{'type':'object','properties':{'id':{'type':'string'},'revision':{'type':'integer'},'fields':{'type':'object'}},'required':['id','fields'],'additionalProperties':False},'public':False}
def port(version):return {'name':'fixture.ledger','version':version,'action':'entries','inputSchema':LIST['inputSchema'],'outputSchema':LIST['outputSchema']}
def contract(app,version,**extra):return {'app':app,'version':version,**extra}
keys=signed(model('fixture_probe','1.0.0',[{'name':'label','kind':'string','required':False,'indexed':False}],[LIST]))['publicKey']
with socket.socket() as probe:probe.bind(('127.0.0.1',0));port_number=probe.getsockname()[1]
base=f'http://127.0.0.1:{port_number}';env={**os.environ,'BIND_ADDR':f'127.0.0.1:{port_number}','APP_PUBLISHERS':json.dumps({'fixture':{'first':keys}})}
def call(path,body=None,h=None,status=200,method=None):
    if path=='/api/apps' and body is not None:body=consent(body)
    req=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json',**(h or {})},method=method)
    try:
        with urllib.request.urlopen(req,timeout=30) as r:code=r.status;value=json.load(r)
    except urllib.error.HTTPError as e:code=e.code;value=json.load(e)
    assert code==status,(path,code,status,value);return value
def owner():
    t='agentpkg-'+uuid.uuid4().hex[:10];u=call('/api/auth/register',{'workspaceId':t,'name':'Package fixture','email':t+'@example.test','password':'Synthetic-package-password!'})
    return {'x-tenant':t,'Authorization':'Bearer '+u['token']}
def tools(h):return {t['name']:t for t in call('/mcp',{'jsonrpc':'2.0','id':1,'method':'tools/list'},h)['result']['tools']}
def install(m,c,h,status=200):
    body={'manifest':m} if c is None else {'manifest':m,'contract':c}
    return call('/api/apps',body,h,status)
process=None
try:
    with open(artifact_path('app-agent-packages.log'),'wb') as log:process=serve(env,base,log)
    h=owner();foreign=owner()

    # 1. Installed app operations are MCP tools with planning effects; undescribed writes are conservative.
    call('/api/apps',{'builtIn':'engraving'},h)
    listed=tools(h);rules=listed['app.engraving.rules'];save=listed['app.engraving.save_rules']
    assert rules['facts']=={'audience':'merchant','permissions':[],'writes':False,'reversibility':{'kind':'reversible'},'risk':'low','data':{'entities':['app'],'pii':False,'money':True,'stock':False},'effects':[],'requires':[],'conditions':[]},rules
    assert rules['cost']=='free' and rules['requiresApproval'] is False and rules['declared'] is True
    assert save['facts']['writes'] and save['facts']['risk']=='medium' and save['facts']['requires']==['app.engraving.rules'],save
    assert save['facts']['permissions']==['catalog'] and 'cart' in save['facts']['data']['entities'] and save['cost']=='standard'
    assert save['requiresApproval'] is False and save['annotations']['readOnlyHint'] is False
    local=model('notes_'+uuid.uuid4().hex[:6],'1.0.0',[{'name':'label','kind':'string','required':False,'indexed':False}],[LIST,SAVE],signed_by=False)
    install(local,None,h)
    plain=tools(h)[f"app.{local['id']}.save_entry"]
    assert plain['facts']['risk']=='high' and plain['facts']['reversibility']=={'kind':'irreversible'} and plain['requiresApproval'] and not plain['declared'],plain
    # The capability contracts state the same rights, approval and cost as the tools; a package nobody described says so.
    for app,names in [('engraving',['rules','save_rules','orders']),(local['id'],['entries','save_entry'])]:
        report=call(f'/api/apps/{app}/capability-contracts',h=h);offered=tools(h)
        for name in names:
            row=offered[f'app.{app}.{name}'];stated=next(c for c in report['contracts'] if c['id']==row['name'])
            assert stated['permissions']==row['facts']['permissions'] and stated['costModel']['computeClass']==row['cost'],(stated,row)
            assert [t['requiresApproval'] for t in stated['transitions']]==[row['requiresApproval']] and 'agent' in stated['uiRequirements']['channels'],stated
            assert (f'undeclared_tool_facts:{name}' in report['unmappedGaps'])==(row['facts']['writes'] and not row['declared']),report['unmappedGaps']
    print('PASS installed app operations are MCP tools with native-shaped planner facts; an undescribed write is high risk and needs approval')

    # 2. A call without the actor's rights is refused by the gateway, never routed around it.
    anonymous={'x-tenant':h['x-tenant']}
    assert not any(n.startswith('app.') for n in tools(anonymous))
    refused=call('/mcp',{'jsonrpc':'2.0','id':2,'method':'tools/call','params':{'name':'app.engraving.save_rules','arguments':{'id':'default','fields':{'fee_minor':1}}}},anonymous)
    assert 'error' in refused or refused['result'].get('isError'),refused
    call('/api/apps/engraving/actions/save_rules',{'id':'default','revision':1,'fields':{'fee_minor':1}},{**foreign,'x-tenant':h['x-tenant']},status=403)
    assert call('/api/apps/engraving/entities/rules',h=h)['elements'][0]['fee_minor']==300
    print('PASS an unauthorized MCP or HTTP call of an app tool is refused and changes nothing')

    # 3. Typed ports: a consumer needs a compatible provider; incompatible versions are refused at install.
    fields=[{'name':'label','kind':'string','required':False,'indexed':False},{'name':'amount','kind':'integer','required':False,'indexed':False}]
    shop=model('fixture_shop','1.0.0',fields,[LIST]);shop_c=contract('fixture_shop','1.0.0',consumes=[{'name':'fixture.ledger','version':'^1.0'}])
    s=signed(shop,shop_c);install(s['manifest'],s['contract'],h,409)
    ledger=model('fixture_ledger','1.0.0',fields,[LIST,SAVE]);ledger_c=contract('fixture_ledger','1.0.0',provides=[port('1.0.0')])
    v1=signed(ledger,ledger_c);install(v1['manifest'],v1['contract'],h)
    install(s['manifest'],s['contract'],h)
    call('/api/apps/fixture_ledger/entities/ledger',{'id':'first','revision':0,'fields':{'label':'Opening','amount':1200}},h)
    wired=call('/api/apps/fixture_shop/ports/fixture.ledger',{},h)
    assert wired['provider']=='fixture_ledger' and wired['version']=='1.0.0' and wired['result']['elements'][0]['amount']==1200,wired
    call('/api/apps/fixture_shop/ports/fixture.other',{},h,403)
    call('/api/apps/fixture_shop/ports/fixture.ledger',{},{**foreign,'x-tenant':h['x-tenant']},403)
    too_new=signed(model('fixture_shop','1.1.0',fields,[LIST]),contract('fixture_shop','1.1.0',consumes=[{'name':'fixture.ledger','version':'^2'}]))
    install(too_new['manifest'],too_new['contract'],h,409)
    major=signed(model('fixture_ledger','2.0.0',fields,[LIST,SAVE]),contract('fixture_ledger','2.0.0',provides=[port('2.0.0')]))
    install(major['manifest'],major['contract'],h,409)
    call('/api/apps/fixture_ledger',{'active':False,'revision':1},h,409,'PUT')
    sandbox=call('/api/apps/fixture_shop/sandbox',h=h)
    assert sandbox['declared']['ports']['consumes']==[{'name':'fixture.ledger','version':'^1.0','provider':{'app':'fixture_ledger','version':'1.0.0'}}],sandbox
    locked=resolution(call,h,project('fixture_shop'))['resolution']['lock']
    binding=locked['providers']['app.fixture_shop']['package']['ports']['fixture.ledger']
    assert (binding['provider'],binding['version'],binding['action'])==('app.fixture_ledger','1.0.0','entries')
    assert locked['order'].index('app.fixture_ledger')<locked['order'].index('app.fixture_shop')
    print('PASS ports wire a consumer to the installed provider; missing, too-new and stranding versions are refused at install and deactivation')

    # 4. Signatures: the contract is bound to the signed manifest; tampering with either is refused.
    tampered=copy.deepcopy(v1['contract']);tampered['provides'][0]['version']='1.0.1'
    install(v1['manifest'],tampered,h,403)
    install(v1['manifest'],{**v1['contract'],'signature':None},h,403)
    other=copy.deepcopy(v1['manifest']);other['permissions'].append('customers.pii')
    install(other,v1['contract'],h,403)
    review=call('/api/apps/review',{'manifest':v1['manifest'],'contract':v1['contract']},h)
    install(v1['manifest'],v1['contract'],{**h},200)
    assert review['contractDigest'] and review['contract']['provides'][0]['name']=='fixture.ledger'
    stale=consent({'manifest':v1['manifest'],'contract':v1['contract']});stale['contractDigest']='0'*64
    call('/api/apps',stale,h,409)
    print('PASS a tampered contract, an unsigned contract of a signed package and a changed manifest are refused; review binds the contract digest')

    # 5. Upgrade and explicit rollback with a per-version data migration, no restart.
    renamed=[fields[0],{'name':'amount_minor','kind':'integer','required':False,'indexed':False}]
    up=model('fixture_ledger','1.1.0',renamed,[LIST,SAVE],migrations=[{'fromVersion':'1.0.0','steps':[{'op':'rename','entity':'ledger','field':'amount','to':'amount_minor'}]}])
    up_c=contract('fixture_ledger','1.1.0',provides=[port('1.1.0')],rollbacks=[{'toVersion':'1.0.0','steps':[{'op':'rename','entity':'ledger','field':'amount_minor','to':'amount'}]}])
    v2=signed(up,up_c);install(v2['manifest'],v2['contract'],h)
    row=call('/api/apps/fixture_ledger/entities/ledger',h=h)['elements'][0];assert row['amount_minor']==1200 and 'amount' not in row,row
    assert call('/api/apps/fixture_shop/ports/fixture.ledger',{},h)['version']=='1.1.0'
    install(v1['manifest'],v1['contract'],h,409)
    call('/api/apps/fixture_ledger/rollback',{'version':'1.0.0'},h,400)
    call('/api/apps/fixture_ledger/rollback',{'version':'0.9.0','approve':True},h,400)
    sandbox=call('/api/apps/fixture_ledger/sandbox',h=h)
    assert [v['version'] for v in sandbox['versions'] if v['rollback']]==['1.0.0'],sandbox['versions']
    assert any(w['entity']=='ledger' and w['record']=='first' for w in sandbox['observed']['writes']),sandbox['observed']
    back=call('/api/apps/fixture_ledger/rollback',{'version':'1.0.0','approve':True},h)
    assert back['version']=='1.0.0',back
    row=call('/api/apps/fixture_ledger/entities/ledger',h=h)['elements'][0];assert row['amount']==1200 and 'amount_minor' not in row,row
    call('/api/apps/fixture_ledger/rollback',{'version':'1.1.0','approve':True},h,409)
    install(v2['manifest'],v2['contract'],h)
    assert call('/api/apps/fixture_ledger/entities/ledger',h=h)['elements'][0]['amount_minor']==1200
    print('PASS upgrade migrates app data, a plain downgrade is refused, the explicit rollback converts data back and the same version upgrades again')

    # 6. Hot swap: a new Wasm module serves the next call without a restart.
    engraving=json.loads((ROOT/'extensions/apps/engraving/manifest.json').read_text())
    hot=copy.deepcopy(engraving);hot['id']='hotswap_'+uuid.uuid4().hex[:6];hot['version']='1.0.0'
    install(hot,None,foreign)
    def fee():
        ch={'x-tenant':foreign['x-tenant']};c=call('/store-api/checkout/cart',{'session':uuid.uuid4().hex},ch);ch['sw-context-token']=c['token']
        c=call(f"/store-api/apps/{hot['id']}/configure",{'productId':'mug','fields':{'text':'Ada'},'revision':c['revision']},ch)
        c=call('/store-api/checkout/cart/line-item',{'items':[{'referencedId':'mug','quantity':1}]},ch)
        return next(i for i in c['lineItems'] if i['id']=='mug')['configuration']['feeMinor']
    assert fee()==300
    swapped=copy.deepcopy(hot);swapped['version']='1.1.0'
    swapped['configuration']['wasmSource']=hot['configuration']['wasmSource'].replace('if (result i64) local.get $fee else','if (result i64) local.get $fee i64.const 2 i64.mul else')
    install(swapped,None,foreign)
    assert fee()==600
    assert process.poll() is None
    print('PASS an upgrade swaps the Wasm module for the next call on the running server')

    # 7. The swap guard: whoever answers a port, or an app's own operations, must keep what callers rely on.
    keep=owner();unique=uuid.uuid4().hex[:6];number,text={'type':'integer'},{'type':'string'}
    def rates(app,version,port_version,total,actions=(),**extra):
        """A provider of `fixture.rates`; its answer declares the type of one amount."""
        action={**LIST,'name':'rates','outputSchema':{'type':'object','properties':{'feeMinor':total}}}
        m=model(f'{app}_{unique}',version,fields,[action,*actions],signed_by=False)
        serves={'name':'fixture.rates','version':port_version,'action':'rates','inputSchema':action['inputSchema'],'outputSchema':action['outputSchema']}
        return m,contract(m['id'],version,provides=[serves],**extra)
    def shop_front(name,range_):
        m=model(f'{name}_{unique}','1.0.0',fields,[LIST],signed_by=False)
        return m,contract(m['id'],'1.0.0',consumes=[{'name':'fixture.rates','version':range_}])
    def installed(m,h):return next((a['version'] for a in call('/api/apps',h=h)['packages'] if a['id']==m['id']),None)
    def answers(front,h):
        reply=call(f"/api/apps/{front['id']}/ports/fixture.rates",{},h);return reply['provider'],reply['version']
    def broken(report):return [(b['capability'],b['consumer'],b['kind'],b['subject'],b['announced']) for b in report['breaks']]
    def refused(m,c,h,pointer,*reasons):
        """The review explains the refusal, the installer enforces it, and the shop stays as it was."""
        before=installed(m,h);report=call('/api/apps/review',{'manifest':m,'contract':c},h)['upgrade']
        assert report['ready'] is False and report['issue']['kind']=='conflict' and report['issue']['pointer']==pointer,report
        problem=install(m,c,h,409)['errors'][0]
        assert problem['pointer']==pointer and all(r in problem['detail'] for r in reasons),problem
        assert installed(m,h)==before
        return report
    provider,ui=rates('rates','1.2.0','1.2.0',number),shop_front('rates_ui','^1.2')
    install(*provider,keep);install(*ui,keep);rates_id,ui_id=provider[0]['id'],ui[0]['id']
    assert answers(ui[0],keep)==(rates_id,'1.2.0')
    report=refused(*rates('rates','1.3.0','1.3.0',text),keep,'/manifest/version',"'output.feeMinor' type changed: integer -> string",f'fixture.rates used by {ui_id} 1.2.0 -> 1.3.0')
    assert broken(report)==[(f'app.{rates_id}.rates',None,'type_changed','output.feeMinor',False),('fixture.rates',ui_id,'type_changed','output.feeMinor',False)],report
    assert (report['breaks'][1]['from'],report['breaks'][1]['to'],report['breaks'][1]['fromVersion'],report['breaks'][1]['toVersion'])==('integer','string','1.2.0','1.3.0')
    assert answers(ui[0],keep)==(rates_id,'1.2.0')
    # A new major version of the package cannot hide that its port breaks within the same major version.
    refused(*rates('rates','2.0.0','1.3.0',text),keep,'/contract/provides',f'fixture.rates used by {ui_id}')
    # What only adds is no break, and a consumer that accepts the next major version may get it.
    extra={**SAVE,'name':'import_rate'};grown=rates('rates','1.3.0','1.3.0',number,[extra])
    fine=call('/api/apps/review',{'manifest':grown[0],'contract':grown[1]},keep)['upgrade'];assert fine['ready'] and fine['breaks']==[],fine
    install(*grown,keep);assert answers(ui[0],keep)==(rates_id,'1.3.0')
    call(f'/api/apps/{ui_id}',{'active':False,'revision':1},keep,method='PUT')
    install(*shop_front('open_ui','>=1.2, <3'),keep);front=shop_front('open_ui','')[0]
    major=rates('rates','2.0.0','2.0.0',text,rollbacks=[{'toVersion':'1.3.0','steps':[]}])
    announced=call('/api/apps/review',{'manifest':major[0],'contract':major[1]},keep)['upgrade']
    assert announced['ready'] and announced['issue'] is None and broken(announced)==[
        (f'app.{rates_id}.import_rate',None,'capability_removed',f'app.{rates_id}.import_rate',True),
        (f'app.{rates_id}.rates',None,'type_changed','output.feeMinor',True),
        ('fixture.rates',front['id'],'type_changed','output.feeMinor',True)],announced
    install(*major,keep);assert answers(front,keep)==(rates_id,'2.0.0')
    call(f'/api/apps/{rates_id}/rollback',{'version':'1.3.0','approve':True},keep);assert answers(front,keep)==(rates_id,'1.3.0')
    print('PASS an incompatible provider version is refused with its reasons in review and installation; additions pass and a new major version announces a break')

    # 8. Another app taking the port over, by installation, activation, deactivation or a rollback.
    swap=owner();first=rates('rates','1.0.0','1.0.0',number);second=rates('later','1.0.0','1.2.0',text);same=rates('same','1.0.0','1.5.0',number)
    front=shop_front('rates_ui','^1.0');install(*first,swap);install(*second,swap)
    call(f"/api/apps/{second[0]['id']}",{'active':False,'revision':1},swap,method='PUT')
    install(*front,swap);assert answers(front[0],swap)==(rates_id,'1.0.0')
    taken=call(f"/api/apps/{second[0]['id']}",{'active':True,'revision':2},swap,409,'PUT')['errors'][0]
    assert taken['pointer']=='/contract/provides' and 'integer -> string' in taken['detail'],taken
    refused(*rates('third','1.0.0','1.1.0',text),swap,'/contract/provides',f"fixture.rates used by {front[0]['id']} 1.0.0 -> 1.1.0")
    install(*same,swap);assert answers(front[0],swap)==(same[0]['id'],'1.5.0')
    call(f"/api/apps/{same[0]['id']}",{'active':False,'revision':1},swap,method='PUT');assert answers(front[0],swap)==(rates_id,'1.0.0')
    # The provider in use steps back below an incompatible one: a rollback or removal would hand the port over.
    call(f"/api/apps/{front[0]['id']}",{'active':False,'revision':1},swap,method='PUT')
    install(*rates('rates','1.1.0','1.4.0',number,rollbacks=[{'toVersion':'1.0.0','steps':[]}]),swap)
    call(f"/api/apps/{second[0]['id']}",{'active':True,'revision':2},swap,method='PUT')
    call(f"/api/apps/{front[0]['id']}",{'active':True,'revision':2},swap,method='PUT');assert answers(front[0],swap)==(rates_id,'1.4.0')
    back=call(f'/api/apps/{rates_id}/rollback',{'version':'1.0.0','approve':True},swap,409)['errors'][0]
    assert back['pointer']=='/contract/provides' and f"{front[0]['id']} 1.2.0 -> 1.4.0" in back['detail'],back
    revision=next(a['revision'] for a in call('/api/apps',h=swap)['packages'] if a['id']==rates_id)
    call(f'/api/apps/{rates_id}',{'active':False,'revision':revision},swap,409,'PUT')
    assert installed(first[0],swap)=='1.1.0' and answers(front[0],swap)==(rates_id,'1.4.0')
    call(f"/api/apps/{second[0]['id']}",{'active':False,'revision':3},swap,method='PUT')
    call(f'/api/apps/{rates_id}/rollback',{'version':'1.0.0','approve':True},swap);assert answers(front[0],swap)==(rates_id,'1.0.0')
    print('PASS another app cannot take a port over with an incompatible interface, neither by installation or activation nor after a rollback or deactivation')

    # 9. An app's own operations: a dropped approval, a missing translation and a stage draft.
    own=owner();only={'en-GB':'Notes'};labelled=[{**f,'label':only} for f in fields]
    plain=model(f'notes_{unique}','1.0.0',labelled,[LIST,SAVE],signed_by=False);plain['name']=only;plain['entities'][0]['label']=only
    install(plain,None,own);step={**plain,'version':'1.1.0'}
    easy=contract(plain['id'],'1.1.0',tools={'save_entry':{'reversibility':{'kind':'reversible'},'risk':'low'}})
    report=refused(step,easy,own,'/manifest/version','no longer requires approval');assert broken(report)==[(f"app.{plain['id']}.save_entry",None,'approval_removed','save_entry',False)],report
    dropped={**step,'actions':[LIST]};refused(dropped,None,own,'/manifest/version',f"capability 'app.{plain['id']}.save_entry' is removed")
    assert tools(own)[f"app.{plain['id']}.save_entry"]['requiresApproval'] is True
    stage=call('/api/environments',{'name':'Swap guard stage'},own)['id']
    def draft(m,status=200):
        build=call('/api/developer/import',{'environment':stage,'prompt':'Swap guard','summary':m['name'],'manifest':m},own)
        call(f"/api/developer/builds/{build['id']}/stage",{'approve':True,'digest':build['digest']},own,status)
        return build
    seen=call('/api/apps/review',{'manifest':dropped,'environment':stage},own)['upgrade'];assert not seen['ready'] and broken(seen)[0][2]=='capability_removed',seen
    draft(dropped,409)
    # Drafts are measured against the live shop: an app it does not have yet may change with every build.
    fresh={**plain,'id':f'draft_{unique}','version':'0.1.0'};draft(fresh);draft({**fresh,'version':'0.1.1','actions':[LIST]})
    reviewed(base,own,draft({**dropped,'version':'2.0.0'}));change=next(c for c in call(f'/api/environments/{stage}/diff',h=own)['changes'] if c['key']==f"app:{plain['id']}")
    call(f'/api/environments/{stage}/release',{'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]},own)
    assert installed(plain,own)=='2.0.0' and f"app.{plain['id']}.save_entry" not in tools(own)
    print('PASS a dropped approval or operation needs a new major version, also in a stage and for an app without all translations; unpublished drafts change freely')
finally:
    if process is not None:stop(process)
