"""Install three native applications into fresh forks of a new synthetic owner on a disposable test server."""
from pathlib import Path
import argparse
import json
import os
import secrets
import subprocess
import sys
import tempfile
import urllib.request
import uuid
from urllib.parse import urlsplit
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from testing.venture_world import CLI
from testing.venture_catalogue import fixture

PATHS = {
    'store':'initial accepted dispatched delivered return_review refund_approved',
    'lease':'initial reservation handover active renewal active return inspection damaged completed',
    'resale':'initial review approved on_sale sold handover settled'
}


def exercise(server, folder, count, note):
    root = Path(folder)
    env = {k:v for k,v in os.environ.items() if not k.startswith('VEYNDO_')}
    env.update(VEYNDO_CONFIG_DIR=str(root),VEYNDO_SERVER=server)
    def cli(*args,password=None,expected=0):
        job = subprocess.run([CLI,'--json',*args],env=env,text=True,input=password,capture_output=True,timeout=1800)
        if job.returncode!=expected:
            raise RuntimeError(job.stderr[:250])
        return json.loads(job.stdout) if not expected else None

    def request(path,body=None,scope=None,cart=None):
        headers={'Content-Type':'application/json'}
        if scope:
            headers.update({'x-tenant':scope,'Authorization':'Bearer '+owner['token']})
        if cart:
            headers['sw-context-token']=cart
        req=urllib.request.Request(server+path,headers=headers,data=None if body is None else json.dumps(body).encode())
        with urllib.request.urlopen(req,timeout=90) as r:
            return json.load(r)

    email=uuid.uuid4().hex+'@example.test'
    password='Test4!'+secrets.token_hex(18)
    owner=request('/api/auth/register',dict(email=email,password=password,name='Atelier',workspaceName='Fixture',
                                             workspaceId='atelier'+uuid.uuid4().hex[:12]))
    cli('login','--email',email,'--password-stdin',password=password+'\n')
    spec=fixture()
    spec['catalogue']=spec['catalogue'][:count]
    path=root/'fixture.json'
    path.write_text(json.dumps(spec))
    for model in spec['models']:
        app=model['source']['id']
        scope=cli('commerce','bootstrap',app)['sandbox']
        assert scope!=owner['workspace']
        journal=root/(app+'.jsonl')
        command=['commerce','stage-model',scope,path,app,journal]
        plan=cli(*command)
        assert not journal.exists() and plan['review']['private'] and not plan['written']
        assert all(set(row['permissions'])=={'data.read','data.write','admin.slot','storefront.slot'}
                   for row in plan['review']['batches'])
        cli(*command,'--approve','0'*64,expected=7)
        assert not journal.exists()
        result=cli(*command,'--approve',plan['reviewDigest'])
        assert not result['published'] and result['products']==count
        progress=[json.loads(line) for line in journal.read_text().splitlines()]
        assert [x['confirmed'] for x in progress if 'confirmed' in x]==list(range((count+19)//20))
        for batch in plan['review']['batches']:
            products=batch['offers']
            cart=request('/store-api/checkout/cart',{'session':uuid.uuid4().hex},scope)
            data={'items':[{'referencedId':item['id'],'quantity':1} for item in products]}
            basket=request('/store-api/checkout/cart/line-item',data,scope,cart['token'])
            assert sorted(x['id'] for x in basket['lineItems'])==sorted(x['id'] for x in products)
            assert basket['price']['currency']=='EUR' and basket['price']['currencyScale']==2
            assert int(basket['price']['totalMinor'])==sum(x['priceMinor'] for x in products)
        process=model['source']['processes'][0]['id']
        url='/api/apps/'+app+'/actions/'
        for i,state in enumerate(PATHS[app].split()):
            saved=request(url+'save_'+process,dict(id='case_1',revision=i,
                          fields=dict(item_code=spec['catalogue'][0]['id'],status=state)),scope)
            assert saved['revision']==i+1
        rows=request(url+'list_'+process,dict(limit=10),scope)['elements']
        assert len(rows)==1 and rows[0]['status']==state
        print('PASS',app,count,'staged and quoted, workflow',state,flush=True)
    if note:
        review=cli('commerce','remember',note)
        assert not review['written'] and '[Simulation]' in review['review']['document']['title']
        cli('commerce','remember',note,'--approve','0'*64,expected=7)
        record=cli('commerce','remember',note,'--approve',review['reviewDigest'])
        assert record['written'] and record['visibility']=='private'
        print('PASS synthetic summary read back privately')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('server')
    parser.add_argument('--all',action='store_true')
    parser.add_argument('--note',type=Path)
    args=parser.parse_args()
    base=urlsplit(args.server)
    if base.scheme!='http' or base.hostname!='127.0.0.1' or not base.port or os.getenv('TEST_PERSONAL')!='1':
        raise SystemExit('Use a disposable local integration fixture')
    with tempfile.TemporaryDirectory() as folder:
        exercise(args.server,folder,500 if args.all else 21,args.note)
