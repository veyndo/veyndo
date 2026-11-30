#!/usr/bin/env python3
"""Checkout and background processing under failure, through real HTTP and PostgreSQL.

1. Crash: the server is killed (SIGKILL) while buyers race for a few units; after the restart
   every buyer repeats its request with the same idempotency key.
2. Failover: every database connection of the server is dropped repeatedly during a race, as a
   primary failover does; buyers retry with their key until they get a definite answer.
3. Lane crash mid-delivery: an outbox lane that holds an event row of its open batch and then dies
   must not make the other lanes wait, must not let any lane skip ahead of the held event, and
   every lane delivers every event exactly once afterwards.
4. Quarantine: a quarantined event is listed for the merchant without its payload and replays once.

Invariants everywhere: no oversell, one order per idempotency key, stock decrement equals placed
orders, one allocation and one `order.placed` event per order, and every event projected once.
"""
import concurrent.futures
import json
import os
import pathlib
import signal
import socket
import subprocess
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

from testing.database import psql
from testing.runtime import serve, stop

ROOT = pathlib.Path(__file__).resolve().parents[1]
TENANT = "workshop"
APP = "checkout-failures"


def sql(text):
    return subprocess.check_output(
        psql(os.environ.get("TEST_DB_CONTAINER", "veyndo-postgres-1"), "commerce", os.environ["TEST_DATABASE"], "-XqAt", "-v", "ON_ERROR_STOP=1"),
        input="SET rac.system='on';\n" + text,
        text=True,
    ).strip()


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


PORT = free_port()
BASE = f"http://127.0.0.1:{PORT}"
url = urllib.parse.urlsplit(os.environ["DATABASE_URL"])
query = urllib.parse.parse_qsl(url.query) + [("application_name", APP)]
ENV = {
    **os.environ,
    "BIND_ADDR": f"127.0.0.1:{PORT}",
    "DATABASE_URL": urllib.parse.urlunsplit(url._replace(query=urllib.parse.urlencode(query))),
    "PROCESS_ROLE": "all",
    "BOOTSTRAP_MODE": "serve",
    "TENANT_CONCURRENCY": "128",
    "CHECKOUT_CONCURRENCY": "128",
}


def call(path, body=None, h=None, method=None, timeout=30):
    """Returns (status, body); status 0 when the server did not answer."""
    req = urllib.request.Request(
        BASE + path,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json", "x-tenant": TENANT, **(h or {})},
        method=method or ("GET" if body is None else "POST"),
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.load(e)
        except ValueError:
            return e.code, {}
    except (OSError, ValueError):
        return 0, {}


def product():
    """A purchasable demo product without variants; its stock is restored at the end."""
    return sql(
        f"SELECT id FROM products p WHERE tenant='{TENANT}' AND active AND parent_id IS NULL AND NOT EXISTS(SELECT 1 FROM products c WHERE c.tenant=p.tenant AND c.parent_id=p.id) AND NOT EXISTS(SELECT 1 FROM product_channel_visibility v WHERE v.tenant=p.tenant AND v.product_id=p.id AND NOT v.visible) ORDER BY id LIMIT 1"
    )


def stock(sku):
    return int(sql(f"SELECT stock FROM products WHERE tenant='{TENANT}' AND id='{sku}'"))


def buyers(sku, n):
    """n carts holding one unit each, with their idempotency keys."""
    out = []
    for _ in range(n):
        status, c = call("/store-api/checkout/cart", {"session": uuid.uuid4().hex})
        assert status == 200, (status, c)
        h = {"sw-context-token": c["token"], "Idempotency-Key": "failure-" + uuid.uuid4().hex}
        status, c = call("/store-api/checkout/cart/line-item", {"items": [{"referencedId": sku, "quantity": 1}]}, h)
        assert status == 200, (status, c)
        out.append({"h": h, "cart": c["id"]})
    return out


def order(b):
    return call("/store-api/checkout/order", {}, b["h"])


def settle(all_buyers, attempts=40):
    """Repeats every buyer's request with its key until it is definite (placed or refused)."""
    results = {}
    for b in all_buyers:
        for _ in range(attempts):
            status, body = order(b)
            # 409 is a definite refusal (sold out); 0, 5xx and 503 "high demand" are retried.
            if status in (200, 409):
                results[b["h"]["Idempotency-Key"]] = (status, body.get("id") if status == 200 else None)
                break
            time.sleep(0.25)
        else:
            raise AssertionError(("no definite answer", b["h"]["Idempotency-Key"], status, body))
    return results


def check(label, sku, units, all_buyers, results, before_attempts):
    placed = {k: v[1] for k, v in results.items() if v[0] == 200}
    ids = list(placed.values())
    assert len(ids) == len(set(ids)), ("duplicate order ids", label, ids)
    assert len(ids) == min(units, len(all_buyers)), ("not sold out exactly", label, len(ids), units)
    assert stock(sku) == 0, ("oversold or lost units", label, stock(sku))
    carts = ",".join(f"'{b['cart']}'" for b in all_buyers)
    orders = sql(f"SELECT count(*) FROM orders WHERE tenant='{TENANT}' AND cart_id IN ({carts})")
    assert int(orders) == len(ids), ("orders per cart", label, orders, len(ids))
    order_list = ",".join(f"'{i}'" for i in ids)
    allocations = sql(f"SELECT count(*), coalesce(sum(quantity),0) FROM order_inventory_reservations WHERE tenant='{TENANT}' AND order_id IN ({order_list})")
    assert allocations == f"{len(ids)}|{len(ids)}", ("allocations", label, allocations)
    events = sql(f"SELECT count(*), count(DISTINCT data->>'orderId') FROM outbox WHERE tenant='{TENANT}' AND kind='order.placed' AND data->>'orderId' IN ({order_list})")
    assert events == f"{len(ids)}|{len(ids)}", ("one order.placed per order", label, events)
    attempts = int(sql(f"SELECT count(*) FROM payment_attempts WHERE tenant='{TENANT}'"))
    assert attempts == before_attempts, ("simulated purchases create no provider payment", label)
    # Every buyer that was refused saw the sold-out SKU, never a second order for its key.
    for b in all_buyers:
        key = b["h"]["Idempotency-Key"]
        again = order(b)
        assert again[0] == results[key][0] and (again[0] != 200 or again[1]["id"] == results[key][1]), ("replay", label, key, again)
    return ids


def drained(ids, timeout=30):
    """Every order.placed event of `ids` is delivered to all four lanes, and audit projected once."""
    order_list = ",".join(f"'{i}'" for i in ids)
    deadline = time.time() + timeout
    while time.time() < deadline:
        pending = sql(f"SELECT count(*) FROM outbox WHERE tenant='{TENANT}' AND kind='order.placed' AND data->>'orderId' IN ({order_list}) AND delivered_at IS NULL")
        if pending == "0":
            break
        time.sleep(0.25)
    else:
        raise AssertionError(("outbox not drained", pending))
    audit = sql(f"SELECT count(*), count(DISTINCT p.event_id) FROM projections p JOIN outbox o ON o.id=p.event_id AND o.tenant=p.tenant WHERE o.tenant='{TENANT}' AND o.kind='order.placed' AND o.data->>'orderId' IN ({order_list})")
    assert audit == f"{len(ids)}|{len(ids)}", ("audit projected once per event", audit)
    receipts = sql(f"SELECT count(*) FROM knowledge_receipts r JOIN outbox o ON o.id=r.event_id AND o.tenant=r.tenant WHERE o.tenant='{TENANT}' AND o.kind='order.placed' AND o.data->>'orderId' IN ({order_list})")
    assert int(receipts) <= len(ids), ("cognition observed an event twice", receipts)


def race(all_buyers, during=None):
    """All buyers at once; `during` runs next to them (a crash or a failover)."""
    with concurrent.futures.ThreadPoolExecutor(max_workers=len(all_buyers) + 1) as pool:
        futures = [pool.submit(order, b) for b in all_buyers]
        if during:
            pool.submit(during).result()
        return [f.result() for f in futures]


log = open(ROOT / "artifacts/checkout-failures.log", "w") if (ROOT / "artifacts").exists() else open(os.devnull, "w")
server = serve(ENV, BASE, log)
sku = product()
original = stock(sku)
try:
    attempts_before = int(sql(f"SELECT count(*) FROM payment_attempts WHERE tenant='{TENANT}'"))

    # 1. Crash mid-purchase.
    units = 8
    sql(f"UPDATE products SET stock={units} WHERE tenant='{TENANT}' AND id='{sku}'")
    crowd = buyers(sku, 20)

    def crash():
        time.sleep(0.05)
        server.send_signal(signal.SIGKILL)
        server.wait(timeout=15)

    race(crowd, crash)
    server = serve(ENV, BASE, log)
    ids = check("crash", sku, units, crowd, settle(crowd), attempts_before)
    drained(ids)
    print(f"PASS server killed mid-purchase: {len(ids)} of {units} units sold once each after the restart, one order and one event per key, outbox drained once", flush=True)

    # 2. Database failover: every server connection dropped three times during the race.
    sql(f"UPDATE products SET stock={units} WHERE tenant='{TENANT}' AND id='{sku}'")
    crowd = buyers(sku, 20)

    def failover():
        for _ in range(3):
            time.sleep(0.04)
            sql(f"SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity WHERE datname=current_database() AND application_name='{APP}' AND pid<>pg_backend_pid()")

    race(crowd, failover)
    ids = check("failover", sku, units, crowd, settle(crowd), attempts_before)
    drained(ids)
    assert server.poll() is None, "the server must survive dropped connections"
    print(f"PASS connections dropped three times during the race: {len(ids)} of {units} units sold once each, retries replay the first order", flush=True)

    # 3. An outbox lane dies while it holds an event of its open batch.
    lanes = "('cognition','apps','flows','audit')"
    holder = subprocess.Popen(
        psql(os.environ.get("TEST_DB_CONTAINER", "veyndo-postgres-1"), "commerce", os.environ["TEST_DATABASE"], "-XqAt", "-v", "ON_ERROR_STOP=1"),
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    )

    def hold(statement):
        holder.stdin.write(statement + "\n\\echo HELD\n")
        holder.stdin.flush()
        while holder.stdout.readline().strip() != "HELD":
            if holder.poll() is not None:
                raise AssertionError(("held fixture transaction failed", holder.stderr.read()))

    hold(f"SET rac.system='on'; SET application_name='lane-holder'; BEGIN; SELECT subscriber FROM outbox_checkpoints WHERE tenant='{TENANT}' AND subscriber IN {lanes} FOR UPDATE;")
    sql(f"UPDATE products SET stock=3 WHERE tenant='{TENANT}' AND id='{sku}'")
    crowd = buyers(sku, 3)
    placed = [order(b) for b in crowd]
    assert all(s == 200 for s, _ in placed), placed
    ids = [body["id"] for _, body in placed]
    order_list = ",".join(f"'{i}'" for i in ids)
    events = sql(f"SELECT string_agg(id::text, ',' ORDER BY id) FROM outbox WHERE tenant='{TENANT}' AND kind='order.placed' AND data->>'orderId' IN ({order_list})").split(",")
    assert len(events) == 3 and sql(f"SELECT count(*) FROM outbox WHERE id IN ({','.join(events)}) AND subscriber_mask<>0") == "0"
    # The crashed lane: it holds the first event row of its batch, then the schedules open again.
    hold(f"COMMIT; BEGIN; SELECT id FROM outbox WHERE tenant='{TENANT}' AND id={events[0]} FOR NO KEY UPDATE;")
    time.sleep(2.0)
    waiting = sql(f"SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND application_name='{APP}' AND wait_event_type='Lock' AND query ILIKE '%outbox%'")
    assert waiting == "0", ("a lane waits for another lane's batch", waiting)
    skipped = sql(f"SELECT count(*) FROM outbox WHERE id IN ({','.join(events[1:])}) AND subscriber_mask<>0")
    assert skipped == "0", ("a lane skipped ahead of the held event", skipped)
    holder_pid = sql("SELECT pid FROM pg_stat_activity WHERE application_name='lane-holder'")
    sql(f"SELECT pg_terminate_backend({holder_pid})")
    holder.stdin.close()
    try:
        holder.wait(timeout=15)
    except subprocess.TimeoutExpired:
        holder.kill()
        holder.wait(timeout=5)
    drained(ids)
    masks = sql(f"SELECT string_agg(DISTINCT subscriber_mask::text, ',') FROM outbox WHERE id IN ({','.join(events)})")
    assert masks == "15", ("every lane acknowledged every event", masks)
    print("PASS a lane that dies holding an event of its batch blocks no other lane, no lane skips ahead of it, and every lane delivers each event once afterwards", flush=True)

    # 4. Quarantine is visible to the merchant without payloads and replays once.
    auth = {"Authorization": "Bearer " + os.environ["MERCHANT_TOKEN"]}
    held = sql(f"INSERT INTO outbox(tenant,kind,data,dead_letter_at) VALUES('{TENANT}','fixture.failure-held','{{\"secret\":\"payload\"}}',now()) RETURNING id")
    status, listed = call("/api/runtime/outbox/quarantine", h=auth)
    assert status == 200, (status, listed)
    entry = next(e for e in listed["events"] if str(e["eventId"]) == held)
    assert entry["kind"] == "fixture.failure-held" and entry["subscriber"] is None and "payload" not in json.dumps(listed)
    status, foreign = call("/api/runtime/outbox/quarantine", h={**auth, "x-tenant": "atelier"})
    assert status == 200 and all(str(e["eventId"]) != held for e in foreign["events"]), foreign
    assert call(f"/api/runtime/outbox/{held}/retry", {}, auth)[0] == 200
    deadline = time.time() + 20
    while sql(f"SELECT delivered_at IS NOT NULL FROM outbox WHERE id={held}") != "t":
        assert time.time() < deadline, "replayed event was not delivered"
        time.sleep(0.25)
    assert sql(f"SELECT count(*) FROM projections WHERE event_id={held}") == "1"
    assert call(f"/api/runtime/outbox/{held}/retry", {}, auth)[0] == 404
    print("PASS quarantined event listed for its shop only, without payload; replay delivers it once and cannot repeat", flush=True)
finally:
    sql(f"UPDATE products SET stock={original} WHERE tenant='{TENANT}' AND id='{sku}'")
    stop(server)
    log.close()
