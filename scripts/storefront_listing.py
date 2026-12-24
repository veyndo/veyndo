#!/usr/bin/env python3
"""Real HTTP/PostgreSQL regression for the storefront listing projection (catalog/0007).

Synthetic isolated shops only. Checks that the projected list, category and search reads return
exactly what the live reads return (pages, cursors, language fallback, channel visibility,
nested categories, option names, literal wildcards), then facets, sorts, price and availability
filters, typo tolerance, incremental updates from committed writes (price, stock, content,
translation, category, deletion, variant options, sales), a full rebuild and tenant isolation.
"""
from testing.database import psql
from testing.held_lock import Held
import json, os, subprocess, time, urllib.error, urllib.request, uuid

base = os.getenv('BASE_URL', 'http://127.0.0.1:8787')
container = os.environ['TEST_DB_CONTAINER']
database = os.getenv('TEST_DATABASE', 'commerce')
checks = []
DE, FR, ES = '11111111111111111111111111111111', '22222222222222222222222222222222', '33333333333333333333333333333333'


def call(path, body=None, headers=None, expected=200, method=None):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
    for attempt in range(20):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                status, data = response.status, json.load(response)
        except urllib.error.HTTPError as response:
            status, data = response.code, json.load(response)
        if status != 429 or expected == 429:
            break
        time.sleep(.05 * (attempt + 1))
    assert status == expected, (path, body, status, data)
    return data


def sql(source):
    return subprocess.check_output(psql(container, 'commerce', database, '-qAt', '-v', 'ON_ERROR_STOP=1'),
                                   input='SET search_path=public;\n' + source, text=True).strip()


def ok(name):
    checks.append(name)
    print('PASS', name, flush=True)


def shop(label):
    tenant = f'listing-{label}-' + uuid.uuid4().hex[:10]
    user = call('/api/auth/register', {'email': uuid.uuid4().hex + '@example.test', 'name': 'Listing regression',
                                       'password': uuid.uuid4().hex + '!Aa1', 'workspaceId': tenant,
                                       'workspaceName': 'Synthetic listing test'})
    return tenant, {'x-tenant': tenant}, {'x-tenant': tenant, 'Authorization': 'Bearer ' + user['token']}


def category(merchant, name, parent, active=True):
    return call('/api/merchant/categories', {'revision': None, 'parentId': parent, 'position': 0, 'data': {
        'active': active, 'visible': True, 'type': 'page',
        'translations': {l: {'name': f'{name}-{l}', 'description': 'Synthetic category', 'slug': f'{name.lower()}-{l}'}
                         for l in ['en', 'de', 'fr', 'es']}}}, merchant)['id']


def fixture(tenant, names):
    """Sixty roots, one variant family with named option values, translations and visibility; the
    shop's template products are deactivated so only these are listed."""
    sql(f"""
UPDATE products SET active=false WHERE tenant='{tenant}';
INSERT INTO products(tenant,id,name,category,description,price_decimal,tax_rate_decimal,stock,properties,created_at)
SELECT '{tenant}','lst-'||lpad(i::text,3,'0'),
 CASE WHEN i%2=0 THEN '{names[0]} chair '||i ELSE '{names[1]} lamp '||i END,
 CASE WHEN i%2=0 THEN 'furniture' ELSE 'lighting' END,
 CASE WHEN i%3=0 THEN 'Solid oak with linen' ELSE 'Brushed steel and glass' END,
 ((i+1)*1.5)::numeric,19,i%7,
 jsonb_build_object('brand',(ARRAY['Acme','Birch','Corvid'])[i%3+1],'material',CASE WHEN i%3=0 THEN 'oak' ELSE 'steel' END),
 now()-make_interval(mins=>i)
FROM generate_series(0,59) i;
UPDATE products SET name='Literal 50%_off chair' WHERE tenant='{tenant}' AND id='lst-058';
INSERT INTO products(tenant,id,name,category,description,price_decimal,tax_rate_decimal,stock,properties,extra,created_at)
VALUES('{tenant}','lst-fam','Family sofa','furniture','Modular sofa family',40,19,0,'{{"brand":"Acme"}}',
 '{{"optionValues":{{"color":{{"red":{{"de":"Rot","en":"Red"}},"blue":{{"de":"Blau"}}}}}}}}',now()-interval '2 hours');
INSERT INTO products(tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,stock,options)
VALUES('{tenant}','lst-fam-r','lst-fam','Sofa red','furniture','Variant',35,19,4,'{{"color":"red","size":"L"}}'),
      ('{tenant}','lst-fam-b','lst-fam','Sofa blue','furniture','Variant',55,19,0,'{{"color":"blue","size":"M"}}');
INSERT INTO product_translations(tenant,product_id,language_id,name,description)
SELECT '{tenant}','lst-'||lpad(i::text,3,'0'),'{DE}','Eichenstuhl '||i,CASE WHEN i%4=0 THEN NULL ELSE 'Massive Eiche' END
FROM generate_series(0,59,2) i;
INSERT INTO product_translations(tenant,product_id,language_id,name,description)
SELECT '{tenant}','lst-'||lpad(i::text,3,'0'),'{ES}','Silla '||i,NULL FROM generate_series(0,59,2) i;
INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) VALUES('{tenant}','lst-004','default',false);
""")


def state(tenant):
    return sql(f"SELECT status||':'||served_chains::text FROM storefront_listing_state WHERE tenant='{tenant}'")


def wait_ready(tenant, timeout=90):
    deadline = time.time() + timeout
    while time.time() < deadline:
        done = sql(f"""SELECT EXISTS(SELECT 1 FROM storefront_listing_state WHERE tenant='{tenant}' AND status='ready' AND served_chains<>'[]')
                       AND NOT EXISTS(SELECT 1 FROM storefront_listing_dirty WHERE tenant='{tenant}')""")
        if done == 't':
            return
        time.sleep(.2)
    raise AssertionError(('projection not ready', tenant, state(tenant)))


def until(name, probe, timeout=30):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        last = probe()
        if last is True:
            return
        time.sleep(.2)
    raise AssertionError((name, last))


def live(path, body, headers, tenant):
    """The live read: without a projection state the read starts a rebuild and answers live."""
    sql(f"DELETE FROM storefront_listing_state WHERE tenant='{tenant}'")
    data = call(path, body, headers)
    assert 'listingSource' not in data, data.get('listingSource')
    return data


def traverse(body, headers, read):
    pages, cursor = [], None
    while True:
        page = read({**body, **({'after': cursor} if cursor else {})}, headers)
        pages.append(page)
        cursor = page['nextCursor']
        if not cursor:
            return pages


def strip(page):
    """A projected page without the fields only projected pages carry (source and search mode)."""
    page = dict(page)
    page.pop('listingSource', None)
    page.pop('searchMode', None)
    return page


def differences(got, want):
    if len(got) != len(want):
        return ('pages', len(got), len(want), [[p['id'] for p in g['elements']] for g in got], [[p['id'] for p in w['elements']] for w in want])
    for i, (g, w) in enumerate(zip(got, want)):
        if g != w:
            return ('page', i, {k: (g.get(k), w.get(k)) for k in set(g) | set(w) if g.get(k) != w.get(k) and k != 'elements'},
                    [p['id'] for p in g['elements']], [p['id'] for p in w['elements']])


tenant, headers, merchant = shop('main')
fixture(tenant, ['Oak', 'Steel'])
top = category(merchant, 'Top', 'catalog-root')
middle = category(merchant, 'Middle', top)
closed = category(merchant, 'Closed', middle, active=False)
deep = category(merchant, 'Deep', closed)
sql(f"""INSERT INTO product_categories(tenant,product_id,category_id) VALUES
('{tenant}','lst-002','{top}'),('{tenant}','lst-003','{middle}'),('{tenant}','lst-005','{deep}'),('{tenant}','lst-fam','{middle}'),('{tenant}','lst-fam-r','{top}')""")

locales = ['en-GB', 'de-DE', 'fr-FR', 'es-ES', 'de-CH']
requests = [{}, {'category': 'lighting'}, {'categoryId': top}, {'search': 'chair'},
            {'search': 'eichen'}, {'search': 'eiche'}, {'search': 'silla'}, {'search': 'rot'}, {'search': 'red'},
            {'search': 'oak chair'}, {'search': '50%_'}, {'search': '%'}, {'search': 'linen', 'category': 'furniture'},
            {'search': 'steel', 'categoryId': top}, {'ids': ['lst-001', 'lst-004', 'lst-fam', 'lst-033']},
            {'ids': ['lst-001', 'lst-002', 'lst-fam'], 'search': 'lamp'}, {'search': 'nothing-matches-this'}]
expected = {}
for locale in locales:
    h = {**headers, 'x-commerce-locale': locale}
    for body in requests:
        expected[(locale, json.dumps(body, sort_keys=True))] = traverse({**body, 'limit': 7}, h,
                                                                        lambda b, hh: live('/store-api/product', b, hh, tenant))
wait_ready(tenant)
for locale in locales:
    h = {**headers, 'x-commerce-locale': locale}
    for body in requests:
        projected = traverse({**body, 'limit': 7}, h, lambda b, hh: call('/store-api/product', b, hh))
        # de-CH is no content language of the shop: its chain is not projected and stays live.
        source = None if locale == 'de-CH' else 'projection'
        assert all(p.get('listingSource') == source for p in projected), (locale, body, state(tenant))
        want = expected[(locale, json.dumps(body, sort_keys=True))]
        assert [strip(p) for p in projected] == want, (locale, body, differences([strip(p) for p in projected], want))
call('/store-api/product', {'categoryId': deep}, headers, 404)
ok('Projected list, category and search pages equal the live pages in four content-language chains (cursors included); another chain stays live')

assert [p['id'] for p in call('/store-api/product', {'search': 'silla 2'}, {**headers, 'x-commerce-locale': 'es-ES'})['elements']][:1] == ['lst-002']
fr = call('/store-api/product', {'search': 'chair', 'limit': 100}, {**headers, 'x-commerce-locale': 'fr-FR'})
en = call('/store-api/product', {'search': 'chair', 'limit': 100}, {**headers, 'x-commerce-locale': 'en-GB'})
assert [p['id'] for p in fr['elements']] == [p['id'] for p in en['elements']] and fr.get('listingSource') == 'projection', ([p['id'] for p in fr['elements']], [p['id'] for p in en['elements']], fr.get('listingSource'), en.get('listingSource'), state(tenant))
es_desc = call('/store-api/product', {'search': 'linen', 'limit': 100}, {**headers, 'x-commerce-locale': 'es-ES'})
assert 'lst-000' in [p['id'] for p in es_desc['elements']], 'a missing translated description falls back on its own'
assert 'lst-004' not in [p['id'] for p in call('/store-api/product', {'limit': 100}, headers)['elements']]
ok('Language fallback per field (fr without, es with name-only translations) and channel visibility hold in the projection')

page = call('/store-api/product', {'search': 'chair', 'facets': True, 'limit': 5}, headers)
want_total = int(sql(f"SELECT count(*) FROM products WHERE tenant='{tenant}' AND parent_id IS NULL AND active AND lower(name||' '||description) LIKE '%chair%' AND id<>'lst-004'"))
assert page['total'] == want_total and len(page['elements']) == 5 and page['searchMode'] == 'exact', page
brands = {g['name']: {v['value']: v['count'] for v in g['values']} for g in page['facets']['properties']}
want_brands = dict(kv.split('=') for kv in sql(f"""SELECT string_agg(b||'='||n,',') FROM (SELECT properties->>'brand' b,count(*) n FROM products
 WHERE tenant='{tenant}' AND parent_id IS NULL AND active AND lower(name||' '||description) LIKE '%chair%' AND id<>'lst-004' GROUP BY 1) x""").split(','))
assert brands['brand'] == {k: int(v) for k, v in want_brands.items()}, (brands, want_brands)
filtered = call('/store-api/product', {'search': 'chair', 'facets': True, 'filters': {'properties': {'brand': ['Acme']}}, 'limit': 100}, headers)
assert filtered['total'] == int(want_brands['Acme']) and all(p['properties']['brand'] == 'Acme' for p in filtered['elements'])
fbrands = {v['value']: v['count'] for g in filtered['facets']['properties'] if g['name'] == 'brand' for v in g['values']}
assert fbrands == brands['brand'], 'values of a selected group are counted without that group (disjunctive)'
both = call('/store-api/product', {'search': 'chair', 'facets': True, 'limit': 100,
                                   'filters': {'properties': {'brand': ['Acme', 'Birch'], 'material': ['oak']}}}, headers)
assert all(p['properties']['brand'] in ['Acme', 'Birch'] and p['properties']['material'] == 'oak' for p in both['elements'])
assert both['total'] == len(both['elements'])
options = call('/store-api/product', {'facets': True, 'limit': 1}, {**headers, 'x-commerce-locale': 'de-DE'})['facets']['options']
colors = {v['value']: v.get('label') for g in options if g['name'] == 'color' for v in g['values']}
assert colors == {'red': 'Rot', 'blue': 'Blau'}, colors
price = call('/store-api/product', {'facets': True, 'limit': 1}, headers)['facets']['price']
assert price['currency'] == 'EUR' and price['min'] == '1.5' and sum(b['count'] for b in price['buckets']) == 60, price
ok('Facet counts (disjunctive per group), exact totals, localized option names and the price facet come from the projection')

asc = traverse({'sort': 'price-asc', 'limit': 9}, headers, lambda b, h: call('/store-api/product', b, h))
ids = [p['id'] for pg in asc for p in pg['elements']]
prices = {r.split('|')[0]: float(r.split('|')[1]) for r in sql(f"SELECT id||'|'||price_decimal FROM products WHERE tenant='{tenant}' AND parent_id IS NULL AND active").splitlines()}
prices['lst-fam'] = 35.0
assert len(ids) == len(set(ids)) == 60 and [prices[i] for i in ids] == sorted(prices[i] for i in ids), ids
desc = [p['id'] for pg in traverse({'sort': 'price-desc', 'limit': 11}, headers, lambda b, h: call('/store-api/product', b, h)) for p in pg['elements']]
assert [prices[i] for i in desc] == sorted((prices[i] for i in desc), reverse=True) and set(desc) == set(ids)
newest = [p['id'] for pg in traverse({'sort': 'newest', 'limit': 8}, headers, lambda b, h: call('/store-api/product', b, h)) for p in pg['elements']]
assert newest[:3] == ['lst-000', 'lst-001', 'lst-002'] and set(newest) == set(ids)
named = [p['name'] for p in call('/store-api/product', {'sort': 'name-asc', 'limit': 100}, headers)['elements']]
assert [n.lower() for n in named] == sorted(n.lower() for n in named)
cheap = call('/store-api/product', {'minPrice': '10', 'maxPrice': 20, 'limit': 100}, headers)['elements']
assert cheap and all(10 <= prices[p['id']] <= 20 for p in cheap)
assert len(cheap) == sum(1 for i, v in prices.items() if 10 <= v <= 20 and i != 'lst-004')
sold_out = call('/store-api/product', {'available': False, 'limit': 100}, headers)['elements']
assert {p['id'] for p in sold_out} == {f'lst-{i:03d}' for i in range(60) if i % 7 == 0 and i != 4}
assert 'lst-fam' in [p['id'] for p in call('/store-api/product', {'available': True, 'limit': 100}, headers)['elements']], 'a variant in stock makes its family available'
call('/store-api/product', {'sort': 'newest', 'after': asc[0]['nextCursor']}, headers, 400)
call('/store-api/product', {'sort': 'cheapest'}, headers, 400)
call('/store-api/product', {'sort': 'relevance'}, headers, 400)
call('/store-api/product', {'minPrice': 'ten'}, headers, 400)
ok('Price, newest and name sorts page completely by keyset; price and availability filters; invalid sorts and cursors are refused')

relevance = call('/store-api/product', {'search': 'chairs', 'sort': 'relevance', 'limit': 100}, headers)
assert relevance['searchMode'] == 'relevance' and len(relevance['elements']) == want_total, len(relevance['elements'])
fuzzy = call('/store-api/product', {'search': 'chiar', 'sort': 'relevance'}, headers)
assert fuzzy['searchMode'] == 'fuzzy' and fuzzy['elements'] and not fuzzy['hasMore'], fuzzy
assert 'chair' in fuzzy['elements'][0]['name'].lower()
exact = call('/store-api/product', {'search': 'chiar'}, headers)
assert exact['elements'] == [] and exact['searchMode'] == 'exact', 'the default search keeps exact semantics'
assert call('/store-api/product', {'search': 'chiar', 'sort': 'relevance', 'limit': 5}, headers)['elements'][0]['id'] == fuzzy['elements'][0]['id']
ok('Relevance search adds stemmed matches and falls back to similar words without a match (typo tolerance); the default search stays exact')


def projected_ids(body, h=None):
    page = call('/store-api/product', {**body, 'facets': True, 'limit': 100}, h or headers)
    assert page['listingSource'] == 'projection'
    return [p['id'] for p in page['elements']]


sql(f"UPDATE products SET price_decimal=0.25 WHERE tenant='{tenant}' AND id='lst-040'")
fresh = call('/store-api/product', {'search': 'chair 40'}, headers)
assert fresh['elements'][0]['price'] == 0.25 or fresh['elements'][0]['id'] == 'lst-040'
until('price change', lambda: projected_ids({'sort': 'price-asc'})[0] == 'lst-040')
sql(f"UPDATE products SET stock=0 WHERE tenant='{tenant}' AND id='lst-008'")
until('stock change', lambda: 'lst-008' in projected_ids({'available': False}))
sql(f"UPDATE products SET stock=stock+5 WHERE tenant='{tenant}' AND id='lst-009'")
assert sql(f"SELECT count(*) FROM storefront_listing_dirty WHERE tenant='{tenant}' AND product_id='lst-009'") == '0', 'a stock change within stock marks nothing'
sql(f"UPDATE product_translations SET name='Zaubersessel' WHERE tenant='{tenant}' AND product_id='lst-020' AND language_id='{DE}'")
de = {**headers, 'x-commerce-locale': 'de-DE'}
until('translation change', lambda: projected_ids({'search': 'zaubersessel'}, de) == ['lst-020'])
assert call('/store-api/product', {'search': 'zaubersessel'}, headers)['elements'] == []
sql(f"UPDATE products SET description='Hand woven rattan' WHERE tenant='{tenant}' AND id='lst-031'")
until('content change', lambda: projected_ids({'search': 'rattan'}) == ['lst-031'])
sql(f"INSERT INTO product_categories(tenant,product_id,category_id) VALUES('{tenant}','lst-030','{middle}')")
until('category assignment', lambda: 'lst-030' in projected_ids({'categoryId': top}))
sql(f"DELETE FROM product_translations WHERE tenant='{tenant}' AND product_id='lst-059'; DELETE FROM products WHERE tenant='{tenant}' AND id='lst-059'")
until('deletion', lambda: 'lst-059' not in projected_ids({'sort': 'newest'}))
sql(f"""INSERT INTO products(tenant,id,parent_id,name,category,description,price_decimal,tax_rate_decimal,stock,options)
VALUES('{tenant}','lst-fam-g','lst-fam','Sofa green','furniture','Variant',30,19,2,'{{"color":"green","size":"S"}}')""")
until('variant option', lambda: any(v['value'] == 'green' for g in call('/store-api/product', {'facets': True, 'limit': 1}, headers)['facets']['options'] if g['name'] == 'color' for v in g['values']))
sql(f"INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) VALUES('{tenant}','lst-006','default',false)")
until('channel visibility', lambda: 'lst-006' not in projected_ids({'sort': 'newest'}))
cart = 'cart-' + uuid.uuid4().hex
sql(f"""INSERT INTO carts(id,tenant,token,data) VALUES('{cart}','{tenant}','{uuid.uuid4().hex}','{{}}');
INSERT INTO orders(id,tenant,cart_id,idempotency_key,fingerprint,data) VALUES('{uuid.uuid4().hex}','{tenant}','{cart}','{uuid.uuid4().hex}','fixture',
 '{{"lineItems":[{{"id":"lst-fam-r","parentId":"lst-fam","quantity":7}},{{"id":"lst-033","parentId":null,"quantity":2}}]}}')""")
until('bestseller', lambda: projected_ids({'sort': 'bestseller'})[:2] == ['lst-fam', 'lst-033'])
ok('Committed price, stock, translation, content, category, deletion, variant, visibility and order changes reach the projection')

# Two people save the same two products at once, in opposite order. Neither waits for the mark of the other, and the listing
# follows each of them when it commits.
soon = "SET LOCAL lock_timeout='5s'"
hide = f"INSERT INTO product_channel_visibility(tenant,product_id,channel_id,visible) VALUES('{tenant}','%s','default',false)"
first = Held(f"{soon};UPDATE products SET description='Hand cut cork' WHERE tenant='{tenant}' AND id='lst-010'")
second = Held(f"{soon};UPDATE products SET description='Hand cut slate' WHERE tenant='{tenant}' AND id='lst-012'")
first.run(hide % 'lst-012')
second.run(hide % 'lst-010')
assert projected_ids({'search': 'hand cut'}) == [], 'nobody reads what is not committed'
first.commit()
until('the first of two savers', lambda: projected_ids({'search': 'hand cut'}) == ['lst-010'] and 'lst-012' not in projected_ids({'sort': 'newest'}))
second.commit()
until('the second of two savers', lambda: not {'lst-010', 'lst-012'} & set(projected_ids({'sort': 'newest'})))
until('no mark is left', lambda: sql(f"SELECT count(*) FROM storefront_listing_dirty WHERE tenant='{tenant}'") == '0')

# A mark that waits already does not swallow a change that is still open: the worker takes the mark, reads the product as it is,
# and comes back for the change. The worker is held at another product meanwhile, so the mark really waits.
busy = Held(f"SELECT 1 FROM storefront_listing WHERE tenant='{tenant}' AND product_id='lst-050' FOR UPDATE")
sql(f"UPDATE products SET description='Woven from reed' WHERE tenant='{tenant}' AND id='lst-050'")
until('the worker waits', busy.waits)
sql(f"UPDATE products SET description='Pressed from hemp' WHERE tenant='{tenant}' AND id='lst-016'")
saver = Held(f"{soon};{hide % 'lst-016'}")
busy.release()
until('the mark that waited', lambda: projected_ids({'search': 'hemp'}) == ['lst-016'])
until('the queue is empty', lambda: sql(f"SELECT count(*) FROM storefront_listing_dirty WHERE tenant='{tenant}'") == '0')
saver.commit()
until('the change behind the mark', lambda: projected_ids({'search': 'hemp'}) == [])
ok('Two savers of the same products never wait for each other, and no change is lost behind a mark that waited or was still open')

before = sql(f"SELECT md5(string_agg(chain_key||product_id||search_text||option_text||category_ids::text||hidden_channels::text||prices::text||available::text||facets::text||sales::text,'|' ORDER BY chain_key,product_id)) FROM storefront_listing WHERE tenant='{tenant}'")
sql(f"SELECT storefront_listing_rebuild('{tenant}')")
assert call('/store-api/product', {'sort': 'newest', 'limit': 3}, headers)['listingSource'] == 'projection', 'served chains stay readable during a rebuild'
wait_ready(tenant)
after = sql(f"SELECT md5(string_agg(chain_key||product_id||search_text||option_text||category_ids::text||hidden_channels::text||prices::text||available::text||facets::text||sales::text,'|' ORDER BY chain_key,product_id)) FROM storefront_listing WHERE tenant='{tenant}'")
assert before == after, 'a rebuild reproduces the incrementally maintained rows'
chains = int(sql(f"SELECT count(DISTINCT chain_key) FROM storefront_listing WHERE tenant='{tenant}'"))
assert chains == 4 and sql(f"SELECT count(*) FROM storefront_listing WHERE tenant='{tenant}'") == str(chains * 60)
ok('A rebuild reproduces the incremental rows; reads keep the served chains meanwhile; one row per root and content language')

other, other_headers, _ = shop('other')
fixture(other, ['Walnut', 'Brass'])
call('/store-api/product', {}, other_headers)
wait_ready(other)
assert call('/store-api/product', {'search': 'steel lamp', 'facets': True}, other_headers)['total'] == 0
assert call('/store-api/product', {'search': 'steel lamp', 'facets': True}, headers)['total'] == 29, 'thirty lamps, one deleted above'
foreign = call('/store-api/product', {'search': 'chair', 'facets': True, 'limit': 100}, other_headers)['elements']
assert foreign and not any(p['name'].startswith('Oak') for p in foreign)
assert call('/store-api/product', {'search': 'walnut', 'facets': True}, headers)['total'] == 0
role = 'listing_reader_' + uuid.uuid4().hex[:12]
sql(f'CREATE ROLE {role} NOLOGIN NOSUPERUSER NOBYPASSRLS; GRANT USAGE ON SCHEMA public TO {role}; GRANT SELECT ON storefront_listing,storefront_listing_state,storefront_listing_dirty,storefront_listing_sales TO {role};')
try:
    seen = sql(f"BEGIN; SET LOCAL ROLE {role}; SET LOCAL rac.tenant='{other}'; SET LOCAL rac.system='off'; SELECT count(*) FILTER (WHERE tenant='{tenant}')||'/'||count(*) FROM storefront_listing; ROLLBACK;").splitlines()[-1]
    assert seen == '0/' + str(4 * 61), seen  # 60 roots and one family per content language
finally:
    sql(f'DROP OWNED BY {role}; DROP ROLE IF EXISTS {role};')
ok('Two shops with equal product IDs stay apart in reads, facets and forced row security')

print(json.dumps({'checks': checks}))
