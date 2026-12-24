#!/usr/bin/env python3
"""Real HTTP/PostgreSQL regression for product feed syndication (catalog/0011 and the surface apps).

Synthetic isolated shops and local fixtures only; nothing reaches Google, Meta or OpenAI. Starts the
commerce server, two Rust connector processes on a restricted database role and one fixture server
that answers as Google's token endpoint and Merchant API, Meta's Graph API and the model provider.
Checks the neutral items (variants, language fallback, prices, validation), the three file formats
and the recorded API requests against fixtures/product-feeds/, signed URL rotation, deltas and
tombstones from committed product changes, push and diagnostics, per-product decisions, reviewed
enrichment and tenant isolation. `--record` (or PRODUCT_FEEDS_RECORD=1) rewrites the recorded fixtures after a deliberate change.
"""
from testing.database import psql
from testing.held_lock import Held
from testing.mail_contracts.wire import http
from testing.runtime import ROOT, await_ready, serve, stop
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import base64, json, os, signal, socket, subprocess, sys, tempfile, threading, time, urllib.error, urllib.parse, urllib.request, uuid

RECORD = '--record' in sys.argv or os.getenv('PRODUCT_FEEDS_RECORD') == '1'
FIXTURES = ROOT / 'fixtures/product-feeds'
binary = os.getenv('CONNECTORS_BINARY', str(ROOT / 'target/debug/connectors'))
SHOP_URL = 'https://shop.example.test'
checks = []


def ok(name):
    checks.append(name)
    print('PASS', name, flush=True)


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def wait(fn, what, tries=300):
    for _ in range(tries):
        try:
            value = fn()
        except (OSError, AssertionError, KeyError, IndexError, StopIteration):
            value = None
        if value:
            return value
        time.sleep(.1)
    raise AssertionError('Timed out waiting for ' + what)


def sql(query):
    result = subprocess.run(psql(os.getenv('DB_CONTAINER', 'veyndo-postgres-1'), 'commerce', os.environ['TEST_DATABASE'],
                                 '-X', '-q', '-At', '-v', 'ON_ERROR_STOP=1'), input=query, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


def raw(url):
    try:
        with urllib.request.urlopen(url, timeout=15) as r:
            return r.status, r.headers.get('Content-Type', ''), r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get('Content-Type', ''), e.read().decode()


def compare(name, actual):
    path = FIXTURES / name
    if RECORD:
        path.write_text(actual)
        print('RECORDED', path)
        return
    expected = path.read_text()
    assert actual == expected, f'{name} differs from the recorded fixture:\n--- expected\n{expected}\n--- actual\n{actual}'


def b64json(part):
    return json.loads(base64.urlsafe_b64decode(part + '=' * (-len(part) % 4)))


class Wire(BaseHTTPRequestHandler):
    """Google token + Merchant API, Meta Graph API and the model, with recorded requests."""

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.respond()

    def do_POST(self):
        self.respond()

    def do_DELETE(self):
        self.respond()

    def respond(self):
        body = self.rfile.read(int(self.headers.get('Content-Length', 0) or 0))
        url = urllib.parse.urlsplit(self.path)
        self.server.calls.append((self.command, self.path, body, dict(self.headers)))
        code, value = 200, {}
        if url.path == '/token':
            form = urllib.parse.parse_qs(body.decode())
            jwt = form['assertion'][0].split('.')
            header, claims = b64json(jwt[0]), b64json(jwt[1])
            assert form['grant_type'] == ['urn:ietf:params:oauth:grant-type:jwt-bearer'] and header['alg'] == 'RS256'
            assert claims['scope'] == 'https://www.googleapis.com/auth/content' and claims['iss'].endswith('.iam.gserviceaccount.com')
            value = {'access_token': 'fixture-google-token', 'expires_in': 3600}
        elif url.path.endswith('/productInputs:insert'):
            assert self.headers['Authorization'] == 'Bearer fixture-google-token'
            offer = json.loads(body)['offerId']
            code, value = (400, {'error': {'message': 'rejected'}}) if offer == self.server.reject else (200, {'name': 'accounts/123/productInputs/' + offer})
        elif self.command == 'DELETE' and '/productInputs/' in url.path:
            value = {}
        elif '/products/v1/accounts/123/products/' in url.path:
            name = url.path.rsplit('/', 1)[1]
            issues = [{'code': 'missing_google_product_category', 'severity': 'DISAPPROVED', 'attribute': 'google_product_category',
                       'description': 'Missing value [google_product_category]'}] if name.endswith('~fd-lamp') else []
            value = {'productStatus': {'itemLevelIssues': issues}}
        elif url.path.endswith('/items_batch'):
            assert self.headers['Authorization'] == 'Bearer fixture-meta-token'
            requests = json.loads(body)['requests']
            value = {'handles': ['fixture-handle-' + str(len(self.server.batches))],
                     'validation_status': [{'retailer_id': 'fd-sofa-blue', 'errors': [], 'warnings': [{'message': 'Image is small'}]}]}
            self.server.batches.append(requests)
        elif url.path.endswith('/check_batch_request_status'):
            value = {'data': [{'handle': urllib.parse.parse_qs(url.query)['handle'][0], 'status': 'finished',
                               'ids_of_invalid_requests': ['fd-lamp'], 'warnings': []}]}
        elif url.path in ('/v1/responses', '/v1/chat/completions'):
            proposals = {'products': [{'productId': 'fd-mug', 'proposals': [
                {'field': 'brand', 'value': 'Hearth', 'quote': 'Made by Hearth'},
                {'field': 'material', 'value': 'stoneware', 'quote': 'glazed stoneware'},
                {'field': 'color', 'value': 'Ikea blue', 'quote': 'Ikea blue'},
                {'field': 'googleProductCategory', 'value': 'Home & Garden > Kitchen & Dining > Tableware > Drinkware > Mugs', 'quote': ''},
            ]}]}
            text = json.dumps(proposals)
            value = ({'status': 'completed', 'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': text}]}],
                      'usage': {'input_tokens': 10, 'output_tokens': 20}} if url.path == '/v1/responses'
                     else {'choices': [{'finish_reason': 'stop', 'message': {'content': text}}], 'usage': {'prompt_tokens': 10, 'completion_tokens': 20}})
        else:
            code, value = 404, {'error': 'unknown fixture path'}
        data = json.dumps(value).encode()
        self.send_response(code)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def service_account(directory):
    pem = subprocess.run(['openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048'],
                         capture_output=True, text=True, check=True).stdout
    assert '-----BEGIN PRIVATE KEY-----' in pem
    return json.dumps({'type': 'service_account', 'client_email': 'feeds@fixture-project.iam.gserviceaccount.com', 'private_key': pem})


def fixture(tenant, channel):
    """Five synthetic families: a variant family with option names, a branded lamp, an invalid product,
    a product hidden in the feed's channel and a mug without brand; the shop's templates are deactivated."""
    de = sql("SELECT id FROM languages WHERE locale='de-DE'")
    assert de, 'de-DE language missing'
    sql(f"""
UPDATE products SET active=false WHERE tenant='{tenant}';
INSERT INTO products(tenant,id,name,category,description,price_decimal,list_price_decimal,tax_rate_decimal,stock,options,media,properties,extra)
VALUES
 ('{tenant}','fd-sofa','Modular sofa','Furniture > Sofas','A modular three-seat sofa.',99,NULL,19,0,'{{}}',
  '[{{"id":"s1","url":"/media/sofa.jpg"}},{{"id":"s2","url":"/media/sofa-side.jpg"}}]','{{}}',
  '{{"manufacturer":"Acme","seo":{{"de-DE":{{"slug":"modulsofa"}}}},"optionValues":{{"color":{{"red":{{"de-DE":"Rot","en-GB":"Red"}},"blue":{{"en-GB":"Blue"}}}}}}}}'),
 ('{tenant}','fd-lamp','Desk lamp','Lighting','Brushed steel desk lamp with linen shade.',19.5,NULL,19,3,'{{}}',
  '[{{"id":"l1","url":"/media/lamp.jpg"}}]','{{"Brand":"Lumo","Colour":"Silver"}}','{{"manufacturerNumber":"LMP-1"}}'),
 ('{tenant}','fd-bad','Broken item','Misc','Has a wrong GTIN and no image.',5,NULL,19,1,'{{}}','[]','{{}}','{{"ean":"4006381333932","manufacturer":"Acme"}}'),
 ('{tenant}','fd-hidden','Hidden chair','Furniture','Not offered in this channel.',40,NULL,19,2,'{{}}','[{{"id":"h1","url":"/media/chair.jpg"}}]','{{}}','{{"manufacturer":"Acme"}}'),
 ('{tenant}','fd-mug','Stoneware mug','Kitchen','Made by Hearth from glazed stoneware.',12,NULL,19,9,'{{}}','[{{"id":"m1","url":"/media/mug.jpg"}}]','{{}}','{{}}');
INSERT INTO products(tenant,id,parent_id,name,category,description,price_decimal,list_price_decimal,tax_rate_decimal,stock,options,media,properties,extra)
VALUES
 ('{tenant}','fd-sofa-red','fd-sofa','Modular sofa red','Furniture > Sofas','',99,129,19,4,'{{"color":"red"}}',
  '[{{"id":"r1","url":"/media/sofa-red.jpg"}}]','{{}}','{{"ean":"4006381333931"}}'),
 ('{tenant}','fd-sofa-blue','fd-sofa','Modular sofa blue','Furniture > Sofas','',109,NULL,19,0,'{{"color":"blue"}}','[]','{{}}','{{}}');
INSERT INTO product_translations(tenant,product_id,language_id,name,description) VALUES
 ('{tenant}','fd-sofa','{de}','Modulsofa','Ein modulares Dreisitzer-Sofa.'),
 ('{tenant}','fd-sofa-red','{de}','Modulsofa rot',NULL),
 ('{tenant}','fd-lamp','{de}','Schreibtischlampe',NULL);
INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) VALUES ('{tenant}','fd-hidden','{channel}',false);
""")


def items_of(call, feed):
    out, cursor = [], ''
    while True:
        page = call(f'/api/merchant/feeds/{feed}/items?cursor={cursor}')
        out += page['items']
        if not page['nextCursor']:
            return out
        cursor = page['nextCursor']


def main():
    FIXTURES.mkdir(parents=True, exist_ok=True)
    provider = ThreadingHTTPServer(('127.0.0.1', 0), Wire)
    provider.calls, provider.batches, provider.reject = [], [], 'fd-bad'
    threading.Thread(target=provider.serve_forever, daemon=True).start()
    origin = f'http://127.0.0.1:{provider.server_port}'
    services, logs, core, role = [], [], None, None
    with tempfile.TemporaryDirectory(prefix='veyndo-product-feeds-') as directory:
        try:
            gateway = 'fixture-gateway-' + uuid.uuid4().hex
            p1, p2 = port(), port()
            base = f'http://127.0.0.1:{port()}'
            mappings = {a: {'url': f'http://127.0.0.1:{p1}/{a}', 'token': gateway} for a in ('google_merchant', 'meta_catalog', 'openai_feed')}
            env = {**os.environ, 'BIND_ADDR': base.removeprefix('http://'), 'APP_SERVICES': json.dumps(mappings), 'PROCESS_ROLE': 'all',
                   'OPENAI_API_KEY': 'fixture-openai', 'OPENAI_BASE_URL': origin + '/v1', 'COMMERCE_PUBLIC_ORIGIN': 'https://studio.example.test'}
            log = open(directory + '/core.log', 'w')
            logs.append(log)
            core = serve(env, base, log)
            role = 'feed_connector_' + uuid.uuid4().hex[:10]
            password = uuid.uuid4().hex
            sql(f"CREATE ROLE {role} LOGIN NOSUPERUSER NOBYPASSRLS PASSWORD '{password}'; GRANT USAGE ON SCHEMA public TO {role}; GRANT SELECT ON commerce_migrations TO {role}; GRANT SELECT,INSERT,UPDATE,DELETE ON connector_config,connector_limits,connector_jobs,connector_oauth,connector_sources,connector_changes TO {role}; GRANT USAGE,SELECT,UPDATE ON SEQUENCE connector_changes_seq_seq TO {role};")
            db = urllib.parse.urlsplit(env['DATABASE_URL'])
            ce = {**env, 'CONNECTOR_GATEWAY_TOKEN': gateway, 'CONNECTOR_SECRET_KEY': base64.urlsafe_b64encode(bytes([7]) * 32).decode(),
                  'CONNECTOR_DATABASE_URL': urllib.parse.urlunsplit(db._replace(netloc=f'{role}:{password}@{db.hostname}:{db.port}')),
                  'DB_RLS_REQUIRED': 'true', 'CONNECTOR_PUBLIC_URL': f'http://127.0.0.1:{p1}',
                  'CONNECTOR_TEST_ENDPOINTS': json.dumps({'google_token': origin + '/token', 'google_merchant': origin, 'meta_catalog': origin})}
            for p in (p1, p2):
                log = open(directory + f'/connector-{p}.log', 'w')
                logs.append(log)
                process = subprocess.Popen([binary], env={**ce, 'CONNECTOR_PORT': str(p)}, stdout=log, stderr=log)
                services.append(process)
                await_ready(process, f'http://127.0.0.1:{p}', 'the connector')
            run(base, provider, directory)
            print(f'PASS product feeds: {len(checks)} checks')
        finally:
            for process in services:
                if process.poll() is None:
                    process.send_signal(signal.SIGINT)
            for process in services:
                process.wait(timeout=70)
            if core is not None:
                stop(core)
            if role:
                sql(f'DROP OWNED BY {role}; DROP ROLE {role};')
            provider.shutdown()
            provider.server_close()
            for log in logs:
                log.close()


def run(base, provider, directory):
    shops = []
    for _ in range(2):
        t = 'feeds-' + uuid.uuid4().hex[:10]
        user = http(base + '/api/auth/register', {'email': t + '@example.test', 'password': 'Synthetic-fixture-2026!', 'name': 'Fixture',
                                                  'workspaceId': t, 'workspaceName': 'Feed fixture'})
        shops.append((user['workspace'], {'Authorization': 'Bearer ' + user['token'], 'x-tenant': user['workspace']}))
    (t, h), (other, oh) = shops

    def call(path, body=None, method=None, expected=200, headers=None):
        return http(base + path, body, headers or h, method=method, expected=expected)

    for app in ('google_merchant', 'meta_catalog', 'openai_feed'):
        call('/api/apps', {'builtIn': app})
    listing = call('/api/merchant/feeds')
    shop = listing['shop']
    assert listing['feeds'] == [] and set(shop['surfaces']) == {'google_merchant', 'meta_catalog', 'openai_feed'}
    assert 'EUR' in shop['currencies'] and 'de-DE' in shop['locales'], shop
    channel = shop['channels'][0]['id']
    fixture(t, channel)
    seller = {'name': 'Fixture Shop', 'privacyPolicy': SHOP_URL + '/privacy', 'termsOfService': SHOP_URL + '/terms',
              'returnPolicy': SHOP_URL + '/returns', 'acceptsReturns': True, 'returnDays': 30}

    def feed(surface, name, push=False, **extra):
        config = {'country': 'DE', 'currency': 'EUR', 'language': 'de-DE', 'shopUrl': SHOP_URL,
                  'shipping': [{'service': 'Standard', 'price': '4.90'}], 'seller': seller,
                  'schedule': {'deltaMinutes': 5, 'fullHours': 24, 'push': push}, 'enableCheckout': True, **extra}
        return call('/api/merchant/feeds', {'revision': None, 'channelId': channel, 'surface': surface, 'name': name,
                                            'enabled': True, 'config': config})['feed']

    # Bounds are checked against the shop before anything is stored.
    base_config = {'country': 'DE', 'currency': 'EUR', 'language': 'de-DE', 'shopUrl': SHOP_URL}
    for bad in [{'currency': 'XXX'}, {'language': 'xx-XX'}, {'shopUrl': 'http://shop.example.test'}, {'country': 'Germany'},
                {'schedule': {'deltaMinutes': 1, 'fullHours': 24, 'push': False}}]:
        call('/api/merchant/feeds', {'revision': None, 'channelId': channel, 'surface': 'openai_feed', 'name': 'Bad',
                                     'enabled': True, 'config': {**base_config, **bad}}, expected=400)
    call('/api/merchant/feeds', {'revision': None, 'channelId': channel, 'surface': 'openai_feed', 'name': 'Push',
                                 'enabled': True, 'config': {**base_config, 'schedule': {'deltaMinutes': 15, 'fullHours': 24, 'push': True}}}, expected=400)
    call('/api/merchant/feeds', {'revision': None, 'channelId': 'not-a-channel', 'surface': 'openai_feed', 'name': 'Bad',
                                 'enabled': True, 'config': base_config}, expected=400)
    ok('Feed configuration is validated against the shop: currency, language, https origin, country, cadence, pull-only surface and channel')

    openai = feed('openai_feed', 'ChatGPT DE')
    google = feed('google_merchant', 'Google DE')
    meta = feed('meta_catalog', 'Meta DE')
    wait(lambda: all(f['feed']['status'] == 'ready' for f in call('/api/merchant/feeds')['feeds']), 'feed rebuilds')
    items = {i['itemId']: i for i in items_of(call, openai['id'])}
    assert set(items) == {'fd-sofa-red', 'fd-sofa-blue', 'fd-lamp', 'fd-bad', 'fd-mug'}, sorted(items)
    red = items['fd-sofa-red']['item']
    assert red['groupId'] == 'fd-sofa' and red['title'] == 'Modulsofa rot' and red['variantOptions'] == {'color': 'Rot'}
    assert red['description'] == 'Ein modulares Dreisitzer-Sofa.' and red['brand'] == 'Acme' and red['gtin'] == '4006381333931'
    assert red['price'] == {'amount': '129.00', 'currency': 'EUR'} and red['salePrice'] == {'amount': '99.00', 'currency': 'EUR'}
    assert red['link'] == SHOP_URL + '/products/fd-sofa-red/modulsofa?language=de-DE' and red['imageLink'] == SHOP_URL + '/media/sofa-red.jpg'
    blue = items['fd-sofa-blue']['item']
    assert blue['availability'] == 'out_of_stock' and blue['variantOptions'] == {'color': 'Blue'} and blue['imageLink'] == SHOP_URL + '/media/sofa.jpg'
    lamp = items['fd-lamp']['item']
    assert lamp['title'] == 'Schreibtischlampe' and lamp['description'] == 'Brushed steel desk lamp with linen shade.'
    assert lamp['brand'] == 'Lumo' and lamp['mpn'] == 'LMP-1' and lamp['color'] == 'Silver' and lamp['price']['amount'] == '19.50'
    assert lamp['enableCheckout'] is True and lamp['shipping'][0]['price'] == {'amount': '4.90', 'currency': 'EUR'}
    bad = items['fd-bad']
    assert not bad['valid'] and {e['code'] for e in bad['errors'] if e['severity'] == 'error'} == {'gtin_invalid', 'image_missing'}
    assert {e['code'] for e in items['fd-mug']['errors']} >= {'brand_missing', 'identifiers_missing'}
    ok('Neutral items: variants grouped with localized option names, language fallback per field, gross list/sale prices, identifiers, hidden channel products left out')
    ok('Validation keeps a wrong GTIN check digit and a missing image out; missing brand and identifiers are warnings')

    # Mapped files are served from the signed URL; each format equals the recorded fixture.
    files = {}
    for f, name, content in [(openai, 'openai.jsonl', 'application/x-ndjson'), (google, 'google.tsv', 'text/tab-separated-values'),
                             (meta, 'meta.csv', 'text/csv')]:
        url = next(x['fileUrl'] for x in call('/api/merchant/feeds')['feeds'] if x['feed']['id'] == f['id'])
        path = urllib.parse.urlsplit(url).path
        assert url.startswith('https://studio.example.test/feeds/' + t + '/'), url
        files[name] = path
        status, kind, text = wait(lambda: (lambda r: r if r[0] == 200 and r[2].count('\n') >= (4 if name != 'openai.jsonl' else 3) else None)(raw(base + path)), name)
        assert kind.startswith(content), kind
        compare(name, text)
    jsonl = [json.loads(l) for l in raw(base + files['openai.jsonl'])[2].splitlines()]
    assert {r['item_id'] for r in jsonl} == {'fd-sofa-red', 'fd-sofa-blue', 'fd-lamp'}
    assert next(r for r in jsonl if r['item_id'] == 'fd-sofa-red')['is_eligible_checkout'] is True
    mug = next(i for i in items_of(call, openai['id']) if i['itemId'] == 'fd-mug')
    assert mug['mappedErrors'][0]['code'] == 'brand_required'
    meta_mug = next(i for i in items_of(call, meta['id']) if i['itemId'] == 'fd-mug')
    assert meta_mug['mappedErrors'][0]['code'] == 'brand_required'
    ok('Surface apps map the same items to OpenAI JSONL, Google TSV and Meta CSV equal to the recorded fixtures; surface requirements stay out of the file')

    # Signed URLs: a wrong signature, another shop's path and a disabled feed answer 404; rotation invalidates.
    openai_path = files['openai.jsonl']
    assert raw(base + openai_path[:-4] + '0000')[0] == 404
    assert raw(base + openai_path.replace(f'/feeds/{t}/', f'/feeds/{other}/'))[0] == 404
    rotated = call(f'/api/merchant/feeds/{openai["id"]}/rotate', {})
    assert raw(base + openai_path)[0] == 404 and raw(base + urllib.parse.urlsplit(rotated['fileUrl']).path)[0] == 200
    current = call(f'/api/merchant/feeds/{openai["id"]}')['feed']
    disabled = call(f'/api/merchant/feeds/{openai["id"]}', {'revision': current['revision'], 'channelId': channel, 'surface': 'openai_feed',
                                                             'name': current['name'], 'enabled': False, 'config': current['config']}, 'PUT')
    assert raw(base + urllib.parse.urlsplit(rotated['fileUrl']).path)[0] == 404
    call(f'/api/merchant/feeds/{openai["id"]}', {'revision': current['revision'], 'channelId': channel, 'surface': 'openai_feed',
                                                  'name': current['name'], 'enabled': False, 'config': current['config']}, 'PUT', expected=409)
    call(f'/api/merchant/feeds/{openai["id"]}', {'revision': disabled['feed']['revision'], 'channelId': channel, 'surface': 'openai_feed',
                                                  'name': current['name'], 'enabled': True, 'config': current['config']}, 'PUT')
    ok('Signed file URLs: wrong signature, foreign shop and disabled feed are refused, rotation invalidates; stale revisions conflict')

    # Deltas follow committed product changes; a deletion becomes a tombstone.
    full = call(f'/api/merchant/feeds/{openai["id"]}/export?since=0')
    assert full['mode'] == 'full' and full['complete'] and {i['id'] for i in full['items']} == {'fd-sofa-red', 'fd-sofa-blue', 'fd-lamp', 'fd-mug'}
    mark = full['nextSince']
    sql(f"UPDATE products SET price_decimal=21 WHERE tenant='{t}' AND id='fd-lamp'; UPDATE products SET stock=stock+1 WHERE tenant='{t}' AND id='fd-mug';")
    delta = wait(lambda: (lambda d: d if d['items'] else None)(call(f'/api/merchant/feeds/{openai["id"]}/export?since={mark}')), 'price delta')
    assert [i['id'] for i in delta['items']] == ['fd-lamp'] and delta['items'][0]['price']['amount'] == '21.00' and delta['deleted'] == []
    sql(f"DELETE FROM products WHERE tenant='{t}' AND id='fd-sofa-blue';")
    gone = wait(lambda: (lambda d: d if d['deleted'] else None)(call(f'/api/merchant/feeds/{openai["id"]}/export?since={delta["nextSince"]}')), 'tombstone')
    assert gone['deleted'] == ['fd-sofa-blue'] and gone['items'] == []
    wait(lambda: 'fd-sofa-blue' not in raw(base + urllib.parse.urlsplit(rotated['fileUrl']).path)[2], 'file without deleted item')
    # Two people save the same product at once. The second one waits for nobody, and the feed follows both.
    since, soon = gone['nextSince'], "SET LOCAL lock_timeout='5s'"
    hide = f"INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) VALUES('{t}','fd-lamp','{channel}',false) ON CONFLICT(tenant,product_id,channel_id) DO UPDATE SET visible=false"
    first = Held(f"{soon};UPDATE products SET price_decimal=22 WHERE tenant='{t}' AND id='fd-lamp'")
    second = Held(f'{soon};{hide}')
    first.commit()
    delta = wait(lambda: (lambda d: d if d['items'] else None)(call(f'/api/merchant/feeds/{openai["id"]}/export?since={since}')), 'the first of two savers')
    assert [(i['id'], i['price']['amount']) for i in delta['items']] == [('fd-lamp', '22.00')] and delta['deleted'] == [], delta
    second.commit()
    gone = wait(lambda: (lambda d: d if d['deleted'] else None)(call(f'/api/merchant/feeds/{openai["id"]}/export?since={delta["nextSince"]}')), 'the second of two savers')
    assert gone['deleted'] == ['fd-lamp'], gone
    sql(f"UPDATE product_channel_visibility SET visible=true WHERE tenant='{t}' AND product_id='fd-lamp' AND channel_id='{channel}'; UPDATE products SET price_decimal=21 WHERE tenant='{t}' AND id='fd-lamp'")
    wait(lambda: any(i['id'] == 'fd-lamp' and i['price']['amount'] == '21.00' for i in call(f'/api/merchant/feeds/{openai["id"]}/export?since=0')['items']), 'the lamp is back')
    ok('Delta export carries only changed items (a stock change within stock adds nothing) and tombstones; the file drops deleted items; two savers of one product both arrive')

    # Push to Google through a service-account token, and to Meta through items_batch.
    call('/api/apps/google_merchant/actions/configure', {'revision': 0, 'settings': {'enabled': True, 'merchantId': '123', 'dataSource': '789'},
                                                         'credentials': {'apiKey': service_account(directory)}})
    call('/api/apps/meta_catalog/actions/configure', {'revision': 0, 'settings': {'enabled': True, 'catalogId': '456'},
                                                      'credentials': {'apiKey': 'fixture-meta-token'}})
    status = call('/api/apps/google_merchant/actions/status', {})
    assert status['credentialConfigured'] and 'PRIVATE KEY' not in json.dumps(status)
    for f in (google, meta):
        current = call(f'/api/merchant/feeds/{f["id"]}')['feed']
        current['config']['schedule']['push'] = True
        call(f'/api/merchant/feeds/{f["id"]}', {'revision': current['revision'], 'channelId': channel, 'surface': current['surface'],
                                                 'name': current['name'], 'enabled': True, 'config': current['config']}, 'PUT')
    inserts = wait(lambda: (lambda c: c if len(c) >= 3 else None)(
        [json.loads(b) for m, p, b, _ in provider.calls if p.split('?')[0].endswith('/productInputs:insert')]), 'google inserts')
    compare('google-insert.json', json.dumps(sorted(inserts, key=lambda b: b['offerId']), indent=2, ensure_ascii=False) + '\n')
    assert all(p.endswith('?dataSource=accounts/123/dataSources/789') for m, p, b, _ in provider.calls if 'productInputs:insert' in p)
    batch = wait(lambda: provider.batches[0] if provider.batches else None, 'meta batch')
    compare('meta-batch.json', json.dumps(sorted(batch, key=lambda r: r['data']['id']), indent=2, ensure_ascii=False) + '\n')
    wait(lambda: any(r['kind'] == 'full' and r['status'] == 'accepted' for r in call(f'/api/merchant/feeds/{google["id"]}')['runs']), 'google run')
    ok('Push: Google product inputs with a signed service-account token, Meta items_batch upserts; requests equal the recorded fixtures')

    # Diagnostics come back per item and count as surface errors.
    lamp_g = wait(lambda: next(i for i in items_of(call, google['id']) if i['itemId'] == 'fd-lamp' and i['issues']), 'google diagnostics')
    assert any(x['code'] == 'missing_google_product_category' and x['severity'] == 'error' for x in lamp_g['issues']), lamp_g['issues']
    lamp_m = wait(lambda: next(i for i in items_of(call, meta['id']) if i['itemId'] == 'fd-lamp' and i['issues']), 'meta diagnostics')
    assert any(x['code'] == 'meta_invalid_request' and x['severity'] == 'error' for x in lamp_m['issues']), lamp_m['issues']
    assert wait(lambda: next(f for f in call('/api/merchant/feeds')['feeds'] if f['feed']['id'] == google['id'])['counts']['surfaceErrors'] >= 1, 'counts')
    ok('Diagnostics: Google item-level issues and Meta batch status return per item and count as surface errors')

    # Merchant decisions: exclusion removes the item from the surface; checkout without policies is switched off.
    before = len([1 for m, p, *_ in provider.calls if m == 'DELETE'])
    call(f'/api/merchant/feeds/{google["id"]}/products', {'decisions': [{'productId': 'fd-lamp', 'included': False}]}, 'PUT')
    call(f'/api/merchant/feeds/{google["id"]}/products', {'decisions': [{'productId': 'fd-lamp', 'included': False}]}, 'PUT', expected=409)
    call(f'/api/merchant/feeds/{google["id"]}/products', {'decisions': [{'productId': 'fd-sofa-red', 'included': True}]}, 'PUT', expected=400)
    call(f'/api/merchant/feeds/{google["id"]}/products', {'decisions': [{'productId': 'fd-mug', 'attributes': {'gtin': '4006381333932'}}]}, 'PUT', expected=400)
    call(f'/api/merchant/feeds/{google["id"]}/sync', {'full': False})
    wait(lambda: any(m == 'DELETE' and p.split('?')[0].endswith('/productInputs/de~DE~fd-lamp') for m, p, *_ in provider.calls[before:] if True), 'google delete')
    current = call(f'/api/merchant/feeds/{meta["id"]}')['feed']
    current['config']['seller'] = {'name': 'Fixture Shop'}
    call(f'/api/merchant/feeds/{meta["id"]}', {'revision': current['revision'], 'channelId': channel, 'surface': 'meta_catalog',
                                                'name': current['name'], 'enabled': True, 'config': current['config']}, 'PUT')
    sofa = wait(lambda: next(i for i in items_of(call, meta['id']) if i['itemId'] == 'fd-sofa-red' and not i['item']['enableCheckout']), 'checkout off')
    assert any(e['code'] == 'checkout_policies_missing' for e in sofa['errors'])
    ok('Decisions: exclusion deletes the item at Google, stale decisions conflict, variants and invalid GTIN overrides are refused, checkout needs policies')

    # Reviewed enrichment: only evidenced proposals become pending suggestions; approval writes the override.
    result = call(f'/api/merchant/feeds/{openai["id"]}/enrich', {'productIds': ['fd-mug'], 'inference': {'provider': 'openai', 'model': 'fixture-model'}})
    assert result['suggested'] == 3 and result['refused'] == 1, result
    pending = call(f'/api/merchant/feeds/{openai["id"]}/suggestions')['suggestions']
    assert {s['field'] for s in pending} == {'brand', 'material', 'googleProductCategory'} and all(s['status'] == 'pending' for s in pending)
    assert all(i['item'].get('brand') is None for i in items_of(call, openai['id']) if i['itemId'] == 'fd-mug')
    call(f'/api/merchant/feeds/{openai["id"]}/suggestions', {'productId': 'fd-mug', 'field': 'brand', 'approve': True}, 'PUT')
    call(f'/api/merchant/feeds/{openai["id"]}/suggestions', {'productId': 'fd-mug', 'field': 'material', 'approve': False}, 'PUT')
    call(f'/api/merchant/feeds/{openai["id"]}/suggestions', {'productId': 'fd-mug', 'field': 'brand', 'approve': True}, 'PUT', expected=409)
    mug = wait(lambda: next(i for i in items_of(call, openai['id']) if i['itemId'] == 'fd-mug' and i['item'].get('brand') == 'Hearth'), 'approved brand')
    assert mug['item'].get('material') is None
    assert sql(f"SELECT extra->>'manufacturer' FROM products WHERE tenant='{t}' AND id='fd-mug'") == ''
    wait(lambda: '"item_id":"fd-mug"' in raw(base + urllib.parse.urlsplit(rotated['fileUrl']).path)[2], 'mug in file')
    ok('Enrichment: invented values are refused, proposals wait for review, approval sets only the feed override and publishes it')

    # Tenant isolation: the other shop sees nothing and changes nothing.
    assert call('/api/merchant/feeds', headers=oh)['feeds'] == []
    for path in [f'/api/merchant/feeds/{openai["id"]}', f'/api/merchant/feeds/{openai["id"]}/items', f'/api/merchant/feeds/{openai["id"]}/suggestions',
                 f'/api/merchant/feeds/{openai["id"]}/export?since=0', f'/api/merchant/feeds/{openai["id"]}/products?ids=fd-mug']:
        call(path, headers=oh, expected=404)
    call(f'/api/merchant/feeds/{openai["id"]}/products', {'decisions': [{'productId': 'fd-mug', 'included': False}]}, 'PUT', headers=oh, expected=404)
    call(f'/api/merchant/feeds/{openai["id"]}/rotate', {}, headers=oh, expected=404)
    call(f'/api/merchant/feeds/{openai["id"]}/sync', {'full': True}, headers=oh, expected=404)
    call(f'/api/merchant/feeds/{openai["id"]}/enrich', {'productIds': ['fd-mug']}, headers=oh, expected=404)
    call(f'/api/merchant/feeds/{openai["id"]}?revision=1', None, 'DELETE', headers=oh, expected=409)
    assert sql(f"SELECT count(*) FROM product_feeds WHERE tenant='{t}'") == '3'
    assert sql(f"SELECT count(*) FROM product_feed_products WHERE tenant='{t}' AND product_id='fd-mug' AND feed_id='{openai['id']}'") == '1'
    call(f'/api/merchant/feeds/{openai["id"]}/items', headers={'x-tenant': t}, expected=401)
    call('/api/platform/feeds', headers=h, expected=(401, 403))
    ok('Tenant isolation: foreign feeds, items, decisions, exports, suggestions and controls are refused without changing the owner shop; the fleet view needs an operator')


if __name__ == '__main__':
    main()
