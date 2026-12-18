"""Probe real minimal projects on disposable PostgreSQL databases, independent of the full-shop suites."""
import argparse
from decimal import Decimal
import json
import os
from pathlib import Path
import subprocess
import tempfile
import uuid

from urllib.request import Request, urlopen

from module_isolation import (ROOT, database, migrate, module_not_installed_no_schema_or_worker,
                              replica, request)


def meter(base, merchant):
    record = "/api/merchant/commerce/metering/record"
    rate = "/api/merchant/commerce/metering/rate"
    key = dict(subscriptionId="usage", periodKey="2030-03", meterUnit="sample")
    event = dict(**key, source="sensor", externalEventId="m1", quantity=3)
    assert request(base, record, event, merchant)["acceptedAsNew"]
    request(base, record, {**event, "quantity": 4}, merchant, status=409)
    request(base, record, {**event, "source": "other", "externalEventId": "m2"}, merchant, status=409)
    close = dict(**key, tariffVersion="1", currency="EUR",
                 tariff=dict(baseMinor=300, includedUnits=2, minorPerUnit=17))
    sealed = request(base, rate, close, merchant)
    assert sealed["rated"]["totalMinor"] == 317
    assert request(base, rate, close, merchant) == sealed
    assert request(base, record, event, merchant)["acceptedAsNew"] is False
    request(base, record, {**event, "externalEventId": "late"}, merchant, status=409)
    request(base, rate, {**close, "currency": "USD"}, merchant, status=409)
    request(base, rate, {**close, "tariff": {**close["tariff"], "capMinor": 900}}, merchant, status=409)


def accept_external(base, merchant, shop, with_capacity):
    # Same test model on different projects. Does not claim twelve distinct industry lifecycles.
    buyer = {"x-tenant": shop, "x-commerce-buyer-token": uuid.uuid4().hex}
    capability = "inventory.reservations" if with_capacity else "orders.fulfilment"
    model = dict(id="independent", version="1.0.0", entries=[
        dict(kind="capability", entryId="access", capability=capability, version="^1")])
    compiled = request(base, "/api/merchant/commerce/models/compile",
                       dict(rootId=model["id"], definitions=[model]), merchant)
    subject = dict(tenant=shop, source="app:training", resourceType="access", id="lab", version="1")
    line = dict(entry="access", subject=subject, commitment={"kind": "grant_access"},
                charge={"kind": "once"}, grossMinor=0, taxRateBasisPoints=1900)
    if with_capacity:
        request(base, "/api/merchant/commerce/capacity/pools",
                dict(resourceKey="lab", totalCapacity=1, unit="session"), merchant)
        request(base, "/store-api/commerce/capacity/unknown", headers=buyer, status=404)
        line.update(subject={**subject, "source": "inventory", "resourceType": "room"},
                    commitment={"kind": "reserve_window"},
                    term={"startEpochSecs": 2100000000, "endEpochSecs": 2100003600})
    offer = dict(modelId=model["id"], modelVersion=model["version"], compiledDigest=compiled["digest"],
                 offerId="admission", offerVersion=1, currency="EUR", ttlSeconds=300, lines=[line])
    request(base, "/api/merchant/commerce/offers/publish", offer, merchant)
    quote = request(base, "/store-api/commerce/offers/quote",
                    dict(offerId="admission", offerVersion=1, quantity=1), buyer)
    key = dict(quoteId=quote["quoteId"], idempotencyKey=uuid.uuid4().hex)
    receipt = request(base, "/store-api/commerce/quotes/accept", key, buyer)
    assert receipt["terms"]["modelLock"]["digest"] == compiled["digest"] and receipt["records"]
    assert request(base, "/store-api/commerce/quotes/receipt", key, buyer) == receipt
    if not with_capacity:
        mine = "/store-api/commerce/entitlements/me"
        assert len(request(base, mine, headers=buyer)["entitlements"]) == 1
        stranger = {**buyer, "x-commerce-buyer-token": uuid.uuid4().hex}
        assert request(base, mine, headers=stranger)["entitlements"] == []
    return buyer, key, receipt


def physical_order(base, merchant, shop, cart, submit=None):
    """A stocked catalog item through the native, marketing-free order endpoint."""
    sku = str(uuid.uuid4())
    catalog = dict(active=True, parentId=None, productNumber='TEST-' + sku[:8], options={}, categoryIds=[])
    commerce = dict(price=25, taxRate=19, stock=5, minPurchase=1, purchaseSteps=1, maxPurchase=None,
                    deliveryDays=2, listPrice=None, advancedPrices=[], media=[], properties={})
    request(base, '/api/merchant/products', dict(id=sku, revision=0, catalog=catalog, commerce=commerce,
            extra={}, translations={'en': dict(name='Sensor', description='Physical item')}), merchant)
    buyer = {'x-tenant': shop, 'sw-context-token': cart['token']}
    cart = request(base, '/store-api/checkout/cart/line-item',
                   dict(items=[dict(referencedId=sku, quantity=1)]), buyer)
    address = dict(name='Test Buyer', firstName='Test', lastName='Buyer', street='Hauptstr 1',
                   postalCode='10115', city='Berlin', country='DE')
    selection = dict(cart['checkout'], customerEmail='test@example.test',
                     address=address, billingAddress=address)
    body = json.dumps(dict(revision=cart['revision'], checkout=selection)).encode()
    with urlopen(Request(base + '/store-api/checkout/context', data=body, method='PUT',
                         headers={**buyer, 'Content-Type': 'application/json'}), timeout=30) as resp:
        cart = json.load(resp)
    headers = {**buyer, 'Idempotency-Key': uuid.uuid4().hex,
               'x-commerce-cart-revision': str(cart['revision']),
               'x-commerce-total-minor': str(int(Decimal(str(cart['price']['totalPrice'])) * 100)),
               'x-commerce-currency': 'EUR'}
    endpoint = '/store-api/checkout/order'
    order = (submit(endpoint, {}, headers) if submit else request(base, endpoint, {}, headers))
    assert order['id'] and request(base, endpoint, {}, headers)['id'] == order['id']


def probe(binary, paths):
    for path in paths:
        name = path.stem
        with tempfile.TemporaryDirectory() as tmp, database() as url:
            lock = Path(tmp) / "project.lock.json"
            lock.write_bytes(subprocess.check_output([binary, "--profile-lock", path]))
            selected = json.loads(lock.read_text())["lock"]["selected"]
            assert "marketing" not in selected["modules"]
            env = dict(os.environ, DATABASE_URL=url, SEED_DEMO="false", DB_POOL_MAX="4",
                       DB_POOL_MIN="0", RUST_LOG="error", APP_SERVICES="{}", ALLOW_PUBLIC_SIGNUP="true",
                       MERCHANT_TOKEN=uuid.uuid4().hex)
            for k in ("VEYNDO_PROJECTS_FILE", "DATABASE_RUNTIME_URL", "QDRANT_URL"):
                env.pop(k, None)
            migrate(binary, lock, env)
            with replica(binary, lock, env, "http") as base:
                shop = "case-" + uuid.uuid4().hex[:12]
                user = request(base, "/api/auth/register", dict(workspaceId=shop, workspaceName="Proof",
                               name="Operator", email="proof@example.test", password="Example-2030-only!"))
                merchant = {"x-tenant": shop, "Authorization": "Bearer " + user["token"]}
                if name == "usage-billing":
                    request(base, "/store-api/checkout/cart", {}, {"x-tenant": shop}, status=404)
                    meter(base, merchant)
                    outcome = "immutable rating"
                else:
                    cart = request(base, "/store-api/checkout/cart", {}, {"x-tenant": shop})
                    assert cart["token"]
                    accept_external(base, merchant, shop, "inventory" in selected["modules"])
                    outcome = "cart and external agreement"
                    if name == "physical-goods":
                        physical_order(base, merchant, shop, cart)
                        outcome += ", physical order and replay"
                overview = request(base, "/api/merchant/commerce/overview", headers=merchant)
                assert overview["periodRatings"] if name == "usage-billing" else overview["agreements"]
                plan = request(base, "/api/merchant/commerce/tasks/" + name + "/agent", headers=merchant)
                actions = {a["operation"] for t in plan["tasks"] for a in t["actions"]}
                assert actions and actions <= set(selected["operations"]), actions - set(selected["operations"])
                release = request(base, "/api/merchant/commerce/release/status", headers=merchant)["release"]
                assert release["status"] == "Unverified" and release["reasons"]
                assert not release["releaseLedger"]["designAuditsPassed"]
                module_not_installed_no_schema_or_worker(url, lock)
                print("PASS", name, outcome, len(actions), "active bindings", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/veyndo")
    parser.add_argument("profiles", nargs="*")
    args = parser.parse_args()
    profiles = {p.stem: p for p in (ROOT / "crates/host/profiles").glob("*.json")}
    assert len(profiles) >= 12
    probe(args.binary.resolve(), [profiles[name] for name in args.profiles or sorted(profiles)])
