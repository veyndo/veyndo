#!/usr/bin/env python3
"""Incremental overview order totals and review aggregates equal live aggregation, including a bounded rebuild under concurrent writes."""
from decimal import Decimal
import json
import os
import subprocess
import threading
import time
import urllib.error
import urllib.request
from testing.database import psql

env = dict(os.environ)
base = env['BASE_URL']
owner = env.get('TEST_DB_USER', 'commerce')
shop = 'workshop'
merchant = {'x-tenant': shop, 'Authorization': 'Bearer ' + env['MERCHANT_TOKEN']}


def sql(text):
    result = subprocess.run(psql(env['TEST_DB_CONTAINER'], owner, env['TEST_DATABASE'], '-qAt', '-v', 'ON_ERROR_STOP=1'),
                            input=text, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


def call(path, headers=None):
    request = urllib.request.Request(base + path, headers={'Content-Type': 'application/json', **(headers or {})})
    try:
        with urllib.request.urlopen(request, timeout=60) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        raise AssertionError((path, e.code, e.read()[:400]))


# Live aggregation exactly as the overview computed it before the projection (UTC days).
LIVE = f"""
WITH o AS (SELECT created_at, coalesce(data->'cart'->'price'->>'currency','EUR') AS currency,
  coalesce((data->'cart'->'price'->>'totalPrice')::numeric,0) AS total FROM orders WHERE tenant='{shop}'),
 today AS (SELECT (now() AT TIME ZONE 'UTC')::date AS d)
SELECT json_build_object(
 'orders', (SELECT count(*) FROM o),
 'today', (SELECT count(*) FROM o WHERE (created_at AT TIME ZONE 'UTC')::date=(SELECT d FROM today)),
 'revenue', (SELECT coalesce(json_object_agg(currency, amount),'{{}}') FROM (SELECT currency, sum(total)::text AS amount FROM o GROUP BY 1) x),
 'days', (SELECT coalesce(json_object_agg(day, n),'{{}}') FROM (SELECT (created_at AT TIME ZONE 'UTC')::date::text AS day, count(*) AS n
   FROM o WHERE (created_at AT TIME ZONE 'UTC')::date > (SELECT d FROM today)-7 GROUP BY 1) y))
"""


def wait_folded(timeout=60):
    """The memory worker folds every pending delta of the shop (readers are exact before that too)."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        state = sql(f"SELECT (SELECT count(*) FROM order_total_deltas WHERE tenant='{shop}')||'|'||coalesce((SELECT status FROM order_projection_state WHERE tenant='{shop}'),'ready')")
        if state == '0|ready':
            return
        time.sleep(.25)
    raise AssertionError('Order totals were not folded: ' + state)


def compare(label):
    live = json.loads(sql(LIVE))
    overview = call('/api/merchant/overview', merchant)
    summary = overview['summary']
    assert summary['orders'] == live['orders'], (label, summary['orders'], live['orders'])
    assert summary['ordersToday'] == live['today'], (label, summary['ordersToday'], live['today'])
    projected = {r['currency']: Decimal(r['amount']) for r in summary['revenueByCurrency']}
    assert projected == {k: Decimal(v) for k, v in live['revenue'].items()}, (label, projected, live['revenue'])
    days = {d['day']: d['orders'] for d in overview['timeline'] if d['orders']}
    assert days == live['days'], (label, days, live['days'])
    return overview


def insert_orders(prefix, count, start=0):
    # Synthetic history in two currencies across 30 days; the trigger captures every row.
    sql(f"""INSERT INTO carts(id,tenant,token,data,status)
SELECT '{prefix}-cart-'||n,'{shop}','{prefix}-token-'||n,'{{}}','ordered' FROM generate_series({start + 1},{start + count}) n;
INSERT INTO orders(id,tenant,cart_id,idempotency_key,fingerprint,data,created_at)
SELECT '{prefix}-'||n,'{shop}','{prefix}-cart-'||n,'{prefix}-'||n,'synthetic',
 jsonb_build_object('orderNumber','{prefix}-'||n,'cart',jsonb_build_object('price',jsonb_build_object(
  'totalPrice',(n % 97)+0.25,'currency',CASE WHEN n % 5 = 0 THEN 'USD' ELSE 'EUR' END))),
 now()-((n % 30)||' days')::interval-((n % 1440)||' minutes')::interval
FROM generate_series({start + 1},{start + count}) n;""")


try:
    wait_folded()
    compare('initial')
    print('PASS overview order totals equal live aggregation before synthetic history')

    insert_orders('proj-a', 6500)
    overview = compare('pending deltas')
    assert overview['summary']['totalsSource'] == 'incremental'
    wait_folded()
    compare('folded')
    sql(f"UPDATE orders SET data=jsonb_set(data,'{{cart,price,totalPrice}}','1000.5') WHERE tenant='{shop}' AND id IN ('proj-a-7','proj-a-8');"
        f"UPDATE orders SET data=jsonb_set(data,'{{cart,price,currency}}','\"CHF\"') WHERE tenant='{shop}' AND id='proj-a-9';"
        f"UPDATE orders SET data=jsonb_set(data,'{{orderNumber}}','\"renamed\"') WHERE tenant='{shop}' AND id='proj-a-11';"
        f"DELETE FROM orders WHERE tenant='{shop}' AND id IN ('proj-a-12','proj-a-13');")
    compare('re-priced, re-currencied and deleted (pending)')
    wait_folded()
    compare('re-priced, re-currencied and deleted (folded)')
    print('PASS inserts, re-pricing, currency change and deletes keep incremental totals exact (pending and folded)')

    # Bounded rebuild with concurrent order writes on both sides of the moving cursor.
    sql(f"SELECT public.order_totals_rebuild_start('{shop}');")
    assert call('/api/merchant/overview', merchant)['summary']['totalsSource'] == 'rebuilding'
    compare('rebuilding (live fallback)')
    writer_error = []

    def writer():
        try:
            for round in range(10):
                insert_orders('proj-b', 50, start=round * 50)
                sql(f"DELETE FROM orders WHERE tenant='{shop}' AND id IN ('proj-a-{100 + round}','proj-b-{round * 50 + 1}');"
                    f"UPDATE orders SET data=jsonb_set(data,'{{cart,price,totalPrice}}','7') WHERE tenant='{shop}' AND id='proj-a-{300 + round}';")
                time.sleep(.05)
        except Exception as error:  # noqa: BLE001 - reported below
            writer_error.append(error)

    thread = threading.Thread(target=writer)
    thread.start()
    thread.join()
    assert not writer_error, writer_error
    wait_folded(120)
    batches = sql(f"SELECT status FROM order_projection_state WHERE tenant='{shop}'")
    assert batches == 'ready', batches
    compare('rebuilt under concurrent writes')
    print('PASS a bounded per-shop rebuild under concurrent inserts, updates and deletes ends equal to live aggregation')

    # The overview reads no order history: with 6,500+ orders in the shop, every plan node over
    # `orders` returns or filters only the bounded recent rows (recent list and activity feed).
    # The rows of this suite came in seconds; a planner without statistics about them is no measure of the statement.
    sql('ANALYZE orders')
    plan = json.loads(sql("EXPLAIN (ANALYZE, FORMAT JSON) " + open('components/intelligence/src/store/overview.sql').read().replace('$1', f"'{shop}'")))
    touched = []

    def walk(node):
        if node.get('Relation Name') == 'orders':
            touched.append(node.get('Actual Rows', 0) * node.get('Actual Loops', 1) + node.get('Rows Removed by Filter', 0))
        for child in node.get('Plans', []):
            walk(child)

    walk(plan[0]['Plan'])
    assert touched and sum(touched) <= 60, touched
    print(f'PASS the overview statement touches {sum(touched)} order rows of a 6,500-order shop')
finally:
    sql(f"DELETE FROM orders WHERE tenant='{shop}' AND id LIKE 'proj-%'; DELETE FROM carts WHERE tenant='{shop}' AND id LIKE 'proj-%';")

wait_folded()
compare('after cleanup')
print('PASS removing the synthetic history returns the totals to live aggregation')

# Review aggregates: every family row equals live aggregation over the family's approved reviews.
REVIEWS_LIVE = """SELECT coalesce(json_object_agg(t||'/'||f, json_build_array(n, s)),'{}') FROM (
 SELECT r.tenant t, coalesce(p.parent_id, r.product_id) f, count(*) n, sum(r.rating) s FROM product_reviews r
 JOIN products p ON p.tenant=r.tenant AND p.id=r.product_id WHERE r.approved GROUP BY 1,2) x"""
REVIEWS_PROJECTED = """SELECT coalesce(json_object_agg(tenant||'/'||family_id, json_build_array(reviews, rating_sum)),'{}')
 FROM product_review_stats WHERE reviews<>0 OR rating_sum<>0"""


def reviews_equal(label):
    live, projected = json.loads(sql(REVIEWS_LIVE)), json.loads(sql(REVIEWS_PROJECTED))
    assert live == projected, (label, live, projected)


reviews_equal('initial')
shop = sql("SELECT p.tenant FROM products p WHERE p.tenant IN ('atelier','workshop') AND p.parent_id IS NULL AND p.active AND EXISTS(SELECT 1 FROM products c WHERE c.tenant=p.tenant AND c.parent_id=p.id) ORDER BY p.tenant LIMIT 1")
family = sql(f"SELECT p.id FROM products p WHERE p.tenant='{shop}' AND p.active AND p.parent_id IS NULL AND EXISTS(SELECT 1 FROM products c WHERE c.tenant=p.tenant AND c.parent_id=p.id) ORDER BY p.id LIMIT 1")
variant = sql(f"SELECT id FROM products WHERE tenant='{shop}' AND parent_id='{family}' ORDER BY id LIMIT 1")
assert family and variant, 'The demo shop needs a product family'
try:
    sql(f"""INSERT INTO product_reviews(id,tenant,product_id,session,author,rating,title,content,verified,approved)
SELECT 'proj-review-'||n,'{shop}',CASE WHEN n % 2 = 0 THEN '{family}' ELSE '{variant}' END,'proj-session-'||n,'Synthetic',1+(n % 5),'Title','Text',false,n % 3 <> 0
FROM generate_series(1,40) n;""")
    reviews_equal('inserted')
    sql(f"UPDATE product_reviews SET approved=NOT approved WHERE tenant='{shop}' AND id IN ('proj-review-3','proj-review-4');"
        f"UPDATE product_reviews SET rating=5 WHERE tenant='{shop}' AND id='proj-review-5';"
        f"DELETE FROM product_reviews WHERE tenant='{shop}' AND id='proj-review-7';")
    reviews_equal('moderated, re-rated and deleted')
    sql(f"UPDATE product_review_stats SET reviews=reviews+99 WHERE tenant='{shop}' AND family_id='{family}';")
    after = None
    while True:
        after = sql(f"SELECT public.product_review_stats_rebuild('{shop}',{'NULL' if after is None else repr(after)},2)") or None
        if after is None:
            break
    reviews_equal('rebuilt in batches of two families')
    detail = call(f'/store-api/product/{family}', {'x-tenant': shop})
    count, total = json.loads(sql(f"SELECT json_build_array(count(*),coalesce(sum(rating),0)) FROM product_reviews r JOIN products p ON p.tenant=r.tenant AND p.id=r.product_id WHERE r.tenant='{shop}' AND r.approved AND coalesce(p.parent_id,p.id)='{family}'"))
    assert detail['reviews']['count'] == count, (detail['reviews']['count'], count)
    assert abs(detail['reviews']['average'] - (total / count if count else 0)) < 1e-9
    print('PASS review aggregates stay equal to live family aggregation through moderation, rating changes, deletes and a bounded rebuild; product detail reads them')
finally:
    sql(f"DELETE FROM product_reviews WHERE tenant='{shop}' AND id LIKE 'proj-review-%';")
reviews_equal('after cleanup')
print('PASS order and review projections match live aggregation')
