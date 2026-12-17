"""Run a private trial across a process restart and check selective publication with a synthetic buyer."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.request
from .runtime import ROOT, serve, stop


def exercise(base, env, log, stage, source, continuation, email, password, call, headers):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / 'source.json'
        path.write_text(json.dumps(source))
        child = {k: v for k, v in os.environ.items() if not k.startswith('VEYNDO_')}
        child.update(VEYNDO_CONFIG_DIR=folder, VEYNDO_SERVER=base)
        binary = ROOT / 'sdks/cli/target/debug/veyndo'

        def cli(*args, expected=0, stdin=None):
            result = subprocess.run([binary, '--json', *args], env=child, input=stdin,
                                    capture_output=True, text=True, timeout=100)
            assert result.returncode == expected, (args, result.stderr[:300], result.stdout[:200])
            return json.loads(result.stdout) if not expected else None

        def pilot(*args, expected=0):
            return cli('commerce', 'pilot', stage, path, *args, expected=expected)

        # Pause execution without mutating tasks or advancing the lease clock.
        http = serve(dict(env, PROCESS_ROLE='http', BOOTSTRAP_MODE='serve'), base, log)
        try:
            cli('login', '--email', email, '--password-stdin', stdin=password+'\n')
            review = pilot()
            assert not review['published'] and not review['queued']
            first = review['result']['reviewDigest']
            pilot('--approve', '0'*64, expected=7)
            task = pilot('--approve', first)['result']['taskId']
            assert cli('commerce', 'status', stage, task)['runs'][0]['state'] == 'queued'
            pilot('--task', task, expected=7)
        finally:
            stop(http)
        worker = serve(dict(env, PROCESS_ROLE='all', BOOTSTRAP_MODE='serve'), base, log)
        try:
            for _ in range(90):
                outcome = cli('commerce', 'status', stage, task)['runs'][0]
                if outcome['state'] not in ('running', 'queued'):
                    break
                time.sleep(.25)
            assert outcome['state'] == 'ready' and outcome['trialReport']['passed'], outcome
            assert pilot('--approve', first)['result']['taskId'] == task
            pilot('--task', task, '--approve', first, expected=7)
            review = pilot('--task', task)
            assert not review['published'] and not review['inventoryCopied']
            key = source['offers'][0]['id']
            product = '/api/merchant/products/'+key
            call(product, expected=404)
            decision = ('--task', task, '--approve', review['reviewDigest'])
            released = pilot(*decision)
            assert set(released['receipt']['published']) == {
                'app:'+source['id'], 'product:'+key, f'appdata:{source["id"]}:entries:{key}'}
            pilot(*decision, expected=7)
            assert call(product)['commerce']['stock'] == 0
            call('/api/merchant/products/lens_cap', expected=404)
            path.write_text(json.dumps(continuation))
            token = pilot()['result']['reviewDigest']
            append = pilot('--approve',token)['result']['taskId']
            for _ in range(90):
                outcome = cli('commerce','status',stage,append)['runs'][0]
                if outcome['state'] not in ('running','queued'):
                    break
                time.sleep(.25)
            assert outcome['trialReport']['passed']
            token = pilot('--task',append)['reviewDigest']
            receipt = pilot('--task',append,'--approve',token)['receipt']
            assert set(receipt['published']) == {'product:lens_cap',f'appdata:{source["id"]}:entries:lens_cap'}
            assert call('/api/merchant/products/lens_cap')['commerce']['stock']==0
            path.write_text(json.dumps(source))
            print('PASS second batch reuses the enrolled app and releases only new product and guide')
            assert cli('commerce', 'observe', path)['offers'][0]['suggestion'] == 'reviewAvailability'
            check_sale(base, call, product, key, headers)
            observed = cli('commerce', 'observe', path)
            assert observed['offers'][0]['reportedUnits'] == 2 and observed['offers'][0]['stock'] == 1, observed
            assert observed['offers'][0]['suggestion'] == 'reviewReplenishment'
            assert not observed['written'] and 'example.test' not in json.dumps(observed)
            # Re-enter the loop with an independently reviewed candidate. Do not copy simulated stock.
            candidate = json.loads(path.read_text())
            candidate['offers'][0]['priceMinor'] -= 100
            path.write_text(json.dumps(candidate))
            cli('commerce', 'observe', path, expected=7)
            change = ('commerce', 'reprice', stage, path, key)
            price = cli(*change)
            cli(*change, '--approve', first, expected=7)
            assert cli(*change, '--approve', price['reviewDigest'])['staged']
            cli(*change, '--approve', price['reviewDigest'], expected=7)
            pilot('--prices-only', '--task', task, expected=7)
            # The parent stock update also wrote visibility and translations.
            # The previous sandbox must reject that concurrent edit, even without a task.
            pilot('--prices-only', expected=7)
            stage = call('/api/environments', {'name':'Fresh price review'})['id']
            change = ('commerce', 'reprice', stage, path, key)
            price = cli(*change)
            assert cli(*change, '--approve', price['reviewDigest'])['staged']
            second = pilot('--prices-only')['result']['reviewDigest']
            new = pilot('--prices-only', '--approve', second)['result']['taskId']
            for _ in range(90):
                outcome = cli('commerce', 'status', stage, new)['runs'][0]
                if outcome['state'] not in ('running', 'queued'):
                    break
                time.sleep(.25)
            assert outcome['trialReport']['passed']
            price_review = pilot('--prices-only', '--task', new)
            receipt = pilot('--prices-only', '--task', new, '--approve', price_review['reviewDigest'])
            assert receipt['receipt']['published'] == ['product:'+key]
            after = call(product)['commerce']
            assert after['stock'] == 1 and after['price'] == candidate['offers'][0]['priceMinor']/100
            print('PASS price review, stale trial refused, new quote checked, stock preserved after selective release')
            print('PASS queued before restart, resumed, validated, released only tested units, observed native checkout')
        finally:
            stop(worker)


def check_sale(base, call, product, key, headers):
    """Supply three synthetic units separately from publication. Verify order idempotency."""
    item = call(product)
    item['commerce']['stock'] = 3
    req = urllib.request.Request(base+product, data=json.dumps(item).encode(), method='PUT',
                                 headers={'Content-Type':'application/json', **headers})
    with urllib.request.urlopen(req, timeout=40) as response:
        assert response.status == 200
    pub = {'x-tenant':headers['x-tenant']}
    cart = call('/store-api/checkout/cart', {}, scope=pub)
    buyer = {**pub, 'sw-context-token':cart['token']}
    call('/store-api/checkout/cart/line-item', {'items':[{'referencedId':key,'quantity':2}]}, scope=buyer)
    h = {**buyer, 'Idempotency-Key':'pilot-'+cart['token'][:16]}
    order = call('/store-api/checkout/order', {}, scope=h)
    assert call('/store-api/checkout/order', {}, scope=h)['id'] == order['id']
