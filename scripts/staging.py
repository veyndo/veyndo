#!/usr/bin/env python3
"""Real PG proof: private sandbox, immutable app versions, selective release and conflicts. No paid inference."""
from concurrent.futures import ThreadPoolExecutor
from testing.database import psql
from urllib.parse import urlsplit
import re, subprocess
from testing.app_approval import consent
import json, os, urllib.request, urllib.error, uuid
base=os.getenv('BASE_URL','http://127.0.0.1:8787');checks=[]
def call(path,body=None,session=None,tenant=None,expected=200,method=None):
    headers={'Content-Type':'application/json','x-commerce-locale':'de-DE'}
    if session:headers.update({'Authorization':'Bearer '+session['token'],'x-tenant':tenant or session['workspace']})
    elif tenant:headers['x-tenant']=tenant
    if path == '/api/apps' and isinstance(body,dict) and ('manifest' in body or 'builtIn' in body): body=consent(body)
    r=urllib.request.Request(base+path,data=None if body is None else json.dumps(body).encode(),headers=headers,method=method)
    try:
        with urllib.request.urlopen(r,timeout=30) as out:code=out.status;v=json.load(out)
    except urllib.error.HTTPError as e:code=e.code;v=json.load(e)
    assert code==expected,(path,code,v)
    return v
def passed(s):checks.append(s);print('PASS',s)
def account():
    u=uuid.uuid4().hex[:12]
    return call('/api/auth/register',{'email':u+'@example.test','name':'Staging test','password':'Synthetic-test-2026!','workspaceId':'stg-'+u,'workspaceName':'Isolated release test'})
a=account();other=account()
def publish_with_abort(path,body,who):
    """Inject one confirmed abort after native writes, only on the disposable suite database."""
    db=os.getenv('TEST_DATABASE','')
    url=urlsplit(os.environ.get('DATABASE_URL',''))
    if not re.fullmatch(r'commerce_quality_[0-9a-f]{32}',db) or url.path!='/'+db:
        return call(path,body,who)
    def sql(statement):
        cmd=psql(os.environ['TEST_DB_CONTAINER'],url.username or 'commerce',db,'-Atq','-v','ON_ERROR_STOP=1')
        return subprocess.check_output(cmd,input=statement,text=True).strip()
    sql("""
        BEGIN;
        CREATE SEQUENCE decision_test_attempts;
        CREATE FUNCTION decision_test_abort() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF nextval('decision_test_attempts')=1 THEN
                RAISE EXCEPTION 'fixture transaction abort' USING ERRCODE='40001';
            END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER decision_test_abort BEFORE INSERT ON shop_releases
            FOR EACH ROW EXECUTE FUNCTION decision_test_abort();
        COMMIT;
    """)
    try:
        before=int(sql('SELECT count(*) FROM shop_releases'))
        result=call(path,body,who)
        assert sql('SELECT last_value FROM decision_test_attempts')=='2'
        assert int(sql('SELECT count(*) FROM shop_releases'))==before+1
        passed('A forced serialization abort after native writes repeats admission and commits one release')
        return result
    finally:
        sql('DROP TRIGGER decision_test_abort ON shop_releases; DROP FUNCTION decision_test_abort(); DROP SEQUENCE decision_test_attempts;')

def compare_decisions(package):
    who=account()
    call('/api/apps',{'manifest':package},who)
    doc=call('/api/knowledge/documents',{'title':'Source','content':'Restricted evidence for this decision'},who)
    products=call('/store-api/product',{},session=who)['elements']
    ids=['mug',next(row['id'] for row in products if row['id']!='mug')]
    keys=['product:'+i for i in ids]
    # The seed may display a fallback title without a translation row.
    # Persist both actual observations before capture so restoration has an explicit target.
    for i in ids:
        path='/api/merchant/products/'+i
        original=call(path,session=who)
        original['translations']['en']['name']='Original '+i
        call(path,original,who,method='PUT')
    branch=call('/api/environments',{'name':'Decisions'},who)['id']
    prefix='/api/environments/'+branch
    compare=prefix+'/compare'
    release=prefix+'/release'
    def names():
        return [call('/api/merchant/products/'+i,session=who)['translations']['en']['name'] for i in ids]
    before=names()
    after=['Alternative A','Alternative B']
    for i,name in zip(ids,after):
        path='/api/merchant/products/'+i
        draft=call(path,session=who,tenant=branch)
        draft['translations']['en']['name']=name
        call(path,draft,who,branch,method='PUT')
    changes=call(prefix+'/diff',session=who)['changes']
    translations=next(x['after']['translations'] for x in changes if x['key']==keys[0])
    language=next(t['language_id'] for t in translations if t['name']==after[0])
    field='/translations/'+language+'/name'
    model={
        'inputs':{'first':{'unit':keys[0],'field':field},
                  'second':{'unit':keys[1],'field':field},
                  'source':{'unit':'document:'+doc['id'],'field':'/archived'}},
        'assumptions':{'wantA':after[0],'wantB':after[1]},
        'rules':{'okA':{'op':'equal','left':'first','right':'wantA'},
                 'okB':{'op':'equal','left':'second','right':'wantB'},
                 'both':{'op':'and','left':'okA','right':'okB'}},
        'expect':{'both':True,'source':False},
        'variants':{'single':[keys[0]],'joint':[keys[1]]},
        'requires':{keys[1]:[keys[0]]}}
    def choose(result,variant='joint'):
        return {'approve':True,'comparison':{'ticket':result['ticket'],'variant':variant,
                'digest':result['variants'][variant]['digest']}}
    def repeat(old):
        frozen=call(compare,{'ticket':old['ticket']},who)
        assert frozen['replayed'] and frozen==dict(old,replayed=True)
    old=call(compare,{'model':model},who)
    assert 'Restricted evidence' not in json.dumps(old) and not old['published'] and not old['externalEffects']
    assert old['control']['passed'] is False,old['control']
    assert old['variants']['single']['result']['passed'] is False
    assert old['variants']['joint']['result']['passed'] is True,old['variants']
    assert old['variants']['joint']['units']==sorted(keys)
    assert old['variants']['joint']['delta']['first']=={'before':before[0],'after':after[0]}
    assert 'second' not in old['variants']['single']['delta']
    assert old['externalOutcome'] is None
    model['variants']=dict(reversed(list(model['variants'].items())))
    repeated=call(compare,{'model':model},who)
    assert old['snapshot']==repeated['snapshot'] and old['variants']==repeated['variants']
    repeat(old)
    call(compare,{'ticket':old['ticket']},other,expected=404)
    call(compare,{'ticket':'corrupt'+old['ticket']},who,expected=409)
    call(compare,{'model':dict(model,requires={keys[0]:keys,keys[1]:keys})},who,expected=400)
    call(compare,{'model':dict(model,inputs=dict(model['inputs'],source={'unit':'document:'+doc['id'],'field':'/content'}))},who,expected=400)
    call(release,dict(choose(old),approve=False),who,expected=400)
    call(release,dict(choose(old),selections=[]),who,expected=400)
    call(release,choose(old,'single'),who,expected=409)
    altered=choose(old)
    altered['comparison']['digest']='unreviewed'
    call(release,altered,who,expected=409)
    unknown=call(compare,{'model':dict(model,rules=dict(model['rules'],both={'op':'multiply','left':'first','right':'second'}))},who)
    assert unknown['variants']['joint']['result']['passed'] is None
    call(release,choose(unknown),who,expected=409)
    assert names()==before
    passed('One immutable comparison, isolated alternatives, explicit unknowns, no live changes or foreign replay')
    invitation=call('/api/workspace/invitations',{'email':uuid.uuid4().hex+'@example.test','role':'admin'},who)
    peer=call('/api/auth/accept',{'invitationToken':invitation['token'],'name':'Reviewer','password':'Synthetic-test-2026!'})
    call(compare,{'ticket':old['ticket']},peer,expected=409)
    own=call(compare,{'model':model},peer)
    call('/api/workspace/members/'+peer['user']['id'],{'role':'viewer','active':True},who,method='PUT')
    call(release,choose(own),peer,expected=403)
    assert names()==before
    passed('Decision tickets bind the actor and do not preserve revoked write permissions')
    with ThreadPoolExecutor(max_workers=2) as pool:
        replay=pool.submit(repeat,old)
        call('/api/knowledge/documents/'+doc['id']+'/lifecycle',{'revision':1,'archived':True,'approve':True},who)
        replay.result()
    repeat(old)
    call(release,choose(old),who,expected=409)
    assert names()==before
    passed('Historical calculation still replays after source withdrawal while current execution is refused')
    del model['inputs']['source'],model['expect']['source']
    pinned=call(compare,{'model':model},who)
    pack=next(p for p in call('/api/apps',session=who)['packages'] if p['id']==package['id'])
    call('/api/apps/'+pack['id'],{'active':False,'revision':pack['revision']},who,method='PUT')
    repeat(pinned)
    call(release,choose(pinned),who,expected=409)
    assert names()==before
    passed('Removing a provider invalidates adoption without changing the historical comparison')
    fresh=call(compare,{'model':model},who)
    assert fresh['snapshot']!=pinned['snapshot']
    done=call(release,choose(fresh),who)
    assert done['published']==sorted(keys) and names()==after
    assert done['comparison']['observed']==fresh['variants']['joint']['result']
    call(release,choose(fresh),who,expected=409)
    repeat(fresh)
    model.update(variants={'restore':[keys[1]]},undo=dict.fromkeys(keys,done['id']),
                 assumptions={'wantA':before[0],'wantB':before[1]})
    reverse=call(compare,{'model':model},who)
    assert reverse['variants']['restore']['result']['passed'] is True
    restored=call(release,choose(reverse,'restore'),who)
    assert restored['comparison']['observed']==reverse['variants']['restore']['result'] and names()==before
    passed('Dependent native changes commit together, match predicted observations and reverse through fresh approval')
    # A second proposal may leave a perfectly valid but unselected draft pending.
    separate=['First only','Keep private']
    for i,name in zip(ids,separate):
        path='/api/merchant/products/'+i
        draft=call(path,session=who,tenant=branch)
        draft['translations']['en']['name']=name
        call(path,draft,who,branch,method='PUT')
    model.update(variants={'single':[keys[0]],'joint':[keys[1]]},undo={},
                 assumptions={'wantA':separate[0],'wantB':before[1]})
    options=call(compare,{'model':model},who)
    assert options['variants']['single']['result']['passed'] is True
    assert options['variants']['joint']['result']['passed'] is False
    done=publish_with_abort(release,choose(options,'single'),who)
    assert done['published']==keys[:1] and names()==[separate[0],before[1]]
    pending=call(prefix+'/diff',session=who)['changes']
    assert [row['key'] for row in pending if row['key'] in keys]==keys[1:]
    passed('Only the approved branch becomes live, leaving the other proposed unit pending')



e=call('/api/environments',{'name':'Feature branch'},a);stage=e['id']
assert call('/api/environments',session=a)['environments'][0]['id']==stage
call('/store-api/product',{},tenant=stage,expected=401)
call('/store-api/product',{},session=other,tenant=stage,expected=403)
ps=call('/store-api/product',{},session=a,tenant=stage)['elements'];assert len(ps)==6
call('/api/environments',session=a,tenant=stage,expected=403)
assert not call('/api/environments/'+stage+'/diff',session=a)['changes']
passed('Sandbox is private, inherits current membership, starts without artificial integration changes')
name={'en':'Care guide','de':'Pflegehinweise','fr':'Entretien','es':'Cuidados'}
m={'id':'care_guide','version':'1.0.0','coreApi':'1','runtime':'declarative','name':name,'permissions':['data.read','data.write','storefront.slot','admin.slot'],'entities':[{'name':'guides','label':name,'publicRead':True,'fields':[{'name':'title','label':name,'kind':'string','required':True,'indexed':False}]}],'slots':[{'location':'product.detail','component':'entity-list','label':name}]}
compare_decisions(m)
b=call('/api/developer/import',{'environment':stage,'prompt':'Product care app','summary':name,'manifest':m},a)
assert b['state']=='draft' and b['digest']
assert not any(p['id']=='care_guide' for p in call('/api/apps',session=a)['packages'])
call('/api/developer/import',{'environment':stage,'prompt':'Again','summary':name,'manifest':m},a,expected=409)
call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':'tampered'},a,expected=409)
call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':b['digest']},other,expected=404)
assert not any(p['id']=='care_guide' for p in call('/api/apps',session=other)['packages'])
call('/api/developer/builds/'+b['id']+'/stage',{'approve':True,'digest':b['digest']},a)
call('/api/apps/care_guide/entities/guides',{'id':'test','fields':{'title':'Sandbox only'}},a,stage)
assert call('/store-api/apps/care_guide/actions/list_guides',{},a,stage)['elements'][0]['title']=='Sandbox only'
call('/api/apps/care_guide/entities/guides',session=a,expected=404)
passed('Imported immutable build has working own data/API in staging and cannot mutate live before publication')
diff=call('/api/environments/'+stage+'/diff',session=a)['changes'];app=next(c for c in diff if c['key']=='app:care_guide')
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':app['key'],'digest':app['digest']}]},a)
assert call('/api/apps/care_guide/entities/guides',session=a)['elements']==[]
assert any(p['id']=='care_guide' for p in call('/api/apps',session=a)['packages'])
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':app['key'],'digest':app['digest']}]},a,expected=409)
passed('Selected app release installs schema/slots/actions, excludes sandbox records, records history and rejects replay')
record_change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='appdata:care_guide:guides:test')
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':record_change['key'],'digest':record_change['digest']}]},a)
assert call('/api/apps/care_guide/entities/guides',session=a)['elements'][0]['title']=='Sandbox only'
passed('A separately selected app record is published through the same typed tenant-scoped data contract')
# Stage a second app then race actual live content through a published version.
m['id']='second_guide';b2=call('/api/developer/import',{'environment':stage,'prompt':'Another app','summary':name,'manifest':m},a)
call('/api/developer/builds/'+b2['id']+'/stage',{'approve':True,'digest':b2['digest']},a)
m['version']='1.1.0';call('/api/apps',{'manifest':m},a)
diff=call('/api/environments/'+stage+'/diff',session=a)['changes'];changed=next(c for c in diff if c['key']=='app:second_guide');assert changed['conflict']
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':changed['key'],'digest':changed['digest']}]},a,expected=409)
assert next(p for p in call('/api/apps',session=a)['packages'] if p['id']=='second_guide')['version']=='1.1.0'
passed('A newer live version rejects stale stage release and preserves the live package')
call('/api/environments/'+stage+'/diff',session=other,expected=404)
inv=call('/api/workspace/invitations',{'email':'viewer-'+uuid.uuid4().hex[:8]+'@example.test','role':'viewer'},a)
reader=call('/api/auth/accept',{'invitationToken':inv['token'],'name':'Viewer','password':'Synthetic-test-2026!'})
call('/api/developer/import',{'environment':stage,'prompt':'x','summary':name,'manifest':m},reader,expected=403)
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[]},reader,expected=403)
call('/api/environments',{'name':'No'},reader,expected=403)
passed('Cross-shop access and viewer create/import/release attempts are rejected')
# Environment management is not a delegation of catalog or app administration rights.
product=call('/api/merchant/products/mug',session=a,tenant=stage)
product['translations']['en']['name']='Reviewed staged mug'
call('/api/merchant/products/mug',product,a,stage,method='PUT')
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='product:mug')
selection={'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]}
call('/api/workspace/members/'+reader['user']['id'],{'role':'viewer','active':True,'permissions':['team.manage','settings.read','settings.write']},a,method='PUT')
call('/api/environments/'+stage+'/release',selection,reader,expected=403)
call('/api/environments/'+stage+'/release',selection,a)
assert call('/api/merchant/products/mug',session=a)['translations']['en']['name']=='Reviewed staged mug'
passed('Releasing catalog content requires current catalog rights in addition to environment management')
# One review covers the native product unit. Changing operational stock does not change it.
def product_review(direction='changes'):
    plan=call('/api/environments/'+stage+'/diff',session=a)
    change=next(c for c in plan[direction] if c['key']=='product:mug')
    selection={k:change[k] for k in ('key','digest','revertId') if k in change}
    return change, {'approve':True,'revision':plan['lock']['revision'],'selections':[selection]}

draft=call('/api/merchant/products/mug',session=a,tenant=stage)
draft['translations']['en']['name']='Second revision'
call('/api/merchant/products/mug',draft,a,stage,method='PUT')
_,stale=product_review()
current=call('/api/merchant/products/mug',session=a)
price=current['commerce']['price']+1
current['commerce']['price']=price
call('/api/merchant/products/mug',current,a,method='PUT')
call('/api/environments/'+stage+'/release',stale,a,expected=409)
merged,reviewed=product_review()
assert merged['strategy']=='merge' and not merged['conflict'],merged
current=call('/api/merchant/products/mug',session=a)
stock=current['commerce']['stock']+7
current['commerce']['stock']=stock
call('/api/merchant/products/mug',current,a,method='PUT')
released=call('/api/environments/'+stage+'/release',reviewed,a)
current=call('/api/merchant/products/mug',session=a)
assert current['commerce']['price']==price and current['commerce']['stock']==stock
assert current['translations']['en']['name']=='Second revision'
undo,inverse=product_review('reverts')
assert undo['revertId']==released['id'] and not undo['conflict']
call('/api/environments/'+stage+'/release',inverse,a)
call('/api/environments/'+stage+'/release',inverse,a,expected=409)
current=call('/api/merchant/products/mug',session=a)
assert current['commerce']['price']==price and current['commerce']['stock']==stock
assert current['translations']['en']['name']=='Reviewed staged mug'
passed('Shop revision refuses stale content, preserves stock during review and restores only published copy')
call('/api/apps/care_guide/entities/guides',{'id':'restricted_record','fields':{'title':'Reviewed app data'}},a,stage)
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='appdata:care_guide:guides:restricted_record')
selection={'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]}
call('/api/environments/'+stage+'/release',selection,reader,expected=403)
assert len(call('/api/apps/care_guide/entities/guides',session=a)['elements'])==1
call('/api/environments/'+stage+'/release',selection,a)
flow={'name':{'en-GB':'Staged order tag'},'active':True,'event':'order.placed','condition':{'type':'alwaysValid'},'action':'pipeline','instruction':{'en-GB':'Tag'},'locale':'en-GB','pipeline':{'entry':'tag','nodes':[{'kind':'action','id':'tag','action':'action.add.order.tag','config':{'tags':['reviewed']},'next':None}]}}
call('/api/automation/flows/staged_tag',{'revision':0,'data':flow},a,stage,method='PUT')
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='flow:staged_tag')
selection={'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]}
call('/api/environments/'+stage+'/release',selection,reader,expected=403)
call('/api/environments/'+stage+'/release',selection,a)
assert next(f for f in call('/api/automation',session=a)['flows']if f['id']=='staged_tag')['data']['actor']==a['user']['id']
passed('App-data publication requires app administration; Flow publication checks native action rights and rebinds its current actor')
# Selectively publishing a POS channel must initialize the same native cash/pickup defaults.
pos={'name':{'en-GB':'Staged register'},'kind':'pos','active':True,'locales':['en-GB','de-DE'],'productIds':[],'pos':{'country':'DE','columns':4}}
call('/api/automation/channels/staged_register',{'revision':0,'data':pos},a,stage,method='PUT')
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='channel:staged_register')
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]},a)
context=call('/api/pos/staged_register/context',{},a)
assert any(p['id']=='pos-cash' for p in context['options']['payments']),context
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes'] if c['key']=='settings-channel:staged_register')
assert not change['conflict']
call('/api/environments/'+stage+'/release',{'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]},a)
history=call('/api/history/channel/staged_register',session=a)
assert history['elements'][0]['actor']==a['user']['id'] and history['elements'][0]['source']=='staging.release'
passed('Selective POS publication initializes native cash and pickup without a parallel payment engine')
# App Flow release checks the CURRENT live installed target, action schema and actor rights.
appflow={'name':{'en-GB':'Staged app record'},'active':True,'event':'order.placed','condition':{'type':'alwaysValid'},'action':'app_action','instruction':{'en-GB':'Save guide'},'locale':'en-GB','appAction':{'app':'care_guide','action':'save_guides','arguments':{'id':'from_release','revision':0,'fields':{'title':'Flow guide'}}}}
call('/api/automation/flows/staged_app_record',{'revision':0,'data':appflow},a,stage,method='PUT')
change=next(c for c in call('/api/environments/'+stage+'/diff',session=a)['changes']if c['key']=='flow:staged_app_record')
selection={'approve':True,'selections':[{'key':change['key'],'digest':change['digest']}]}
call('/api/workspace/members/'+reader['user']['id'],{'role':'viewer','active':True,'permissions':['team.manage','settings.read','settings.write','apps.manage']},a,method='PUT')
call('/api/environments/'+stage+'/release',selection,reader,expected=403)
pack=next(p for p in call('/api/apps',session=a)['packages']if p['id']=='care_guide')
call('/api/apps/care_guide',{'active':False,'revision':pack['revision']},a,method='PUT')
call('/api/environments/'+stage+'/release',selection,a,expected=409)
assert not any(f['id']=='staged_app_record'for f in call('/api/automation',session=a)['flows'])
pack=next(p for p in call('/api/apps',session=a)['packages']if p['id']=='care_guide')
call('/api/apps/care_guide',{'active':True,'revision':pack['revision']},a,method='PUT')
call('/api/environments/'+stage+'/release',selection,a)
assert next(f for f in call('/api/automation',session=a)['flows']if f['id']=='staged_app_record')['data']['actor']==a['user']['id']
passed('App Flow publication validates current installed target, action-specific rights and transactional activation before any live effect')
print(json.dumps({'passed':len(checks),'checks':checks,'paidInference':False},indent=2))
