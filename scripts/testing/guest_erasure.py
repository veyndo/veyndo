"""Erasing a guest: they prove their address with the link of a mail, or the shop erases them; what their orders owe stays verifiable."""
import concurrent.futures
import json
import time
import uuid

from testing.erasure_checks import BUSINESS_RECORDS, PASSWORD, fill, holding, person, settle, shop_tables, sql, standing
from testing.erasure_races import answer, during, reached, slowed


class Guest:
    """Someone who buys without an account, and the words that name them."""

    def __init__(self, name, email=None):
        mark = uuid.uuid4().hex[:8]
        self.email = email or f"{name}-{mark}@example.test"
        self.surname = f"Hopper{mark}"
        # A neighbour's address may end like this one, so the address counts only as a whole.
        self.words = (f"(?<![a-z0-9]){self.email}", self.surname, f"Pier{mark}")
        self.address = {"firstName": "Grace", "lastName": self.surname, "name": f"Grace {self.surname}", "street": f"Pier{mark} 2", "postalCode": "10115", "city": "Berlin", "country": "DE"}

    def buy(self, call, session):
        """An order of this guest: the headers of their cart and the order ID."""
        buyer = fill(call, session)
        cart = call("/store-api/checkout/cart", h=buyer)
        chosen = {**cart["checkout"], "customerEmail": self.email, "address": self.address, "billingAddress": self.address}
        call("/store-api/checkout/context", {"revision": cart["revision"], "checkout": chosen}, buyer, method="PUT")
        order = call("/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex})
        assert order["orderCustomer"]["guest"] and order["orderCustomer"]["email"] == self.email, order["orderCustomer"]
        return buyer, order["id"]

    def asks(self, call, session, email=None):
        """Their request from any browser; the answer is the request ID."""
        cart = call("/store-api/checkout/cart", {}, session)
        asked = call("/store-api/legal/requests", {
            "kind": "erase", "name": f"Grace {self.surname}", "email": email or self.email, "reference": "", "message": f"Please forget {self.words[2]}", "requestKey": uuid.uuid4().hex,
        }, {**session, "sw-context-token": cart["token"]})
        assert asked["state"] == "received" and "confirm" not in json.dumps(asked).lower(), asked
        kept = call(f"/store-api/legal/requests/{asked['id']}", h={**session, "sw-context-token": cart["token"]})
        assert "confirm" not in json.dumps(kept).lower(), "the one who asks cannot confirm for the mailbox"
        return asked["id"]


def mailed(tenant, request):
    """The secret of the link in the mail about a request; the mail app gets it with the event."""
    url = sql(f"SELECT data->'receipt'->>'confirmUrl' FROM outbox WHERE tenant='{tenant}' AND kind='consumer.erase.requested' AND data->>'requestId'='{request}'")
    page, _, link = url.partition("#privacy-erase/")
    assert tenant in page and page.startswith("http"), url
    named, secret = link.split("/")
    assert named == request and len(secret) >= 32, link
    return secret


def paid(tenant, order, guest):
    """What a payment provider answered about the guest who paid."""
    payer = json.dumps({"payer": {"email_address": guest.email, "name": {"surname": guest.surname}}})
    sql(f"""INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,bn_code,amount_minor,currency,state,provider_order)
      VALUES('attempt-{order}','{tenant}','{order}','fixture','1.0.0','Veyndo_Fixture_Only',100,'EUR','captured','PROVIDER-{order}');
    INSERT INTO payment_jobs(id,tenant,attempt_id,operation,fingerprint,state,response)
      VALUES('capture-{order}','{tenant}','attempt-{order}','capture','fixture','succeeded','{payer}');
    INSERT INTO payment_inbox(tenant,provider,event_id,data)
      VALUES('{tenant}','fixture','notice-{order}','{payer}'::jsonb||jsonb_build_object('resource',jsonb_build_object('id','PROVIDER-{order}')))""")


def request_row(tenant, request):
    return json.loads(sql(f"SELECT to_jsonb(r) FROM consumer_requests r WHERE tenant='{tenant}' AND id='{request}'"))


def by_mail_link(call, tenant, public, merchant, foreign):
    """The guest opens the link; a neighbour with nearly the same address keeps everything."""
    confirm = "/store-api/account/erasure"
    guest = Guest("grace")
    neighbour = Guest("grace", "x" + guest.email)
    buyer, order = guest.buy(call, public)
    _, later = guest.buy(call, public)
    _, other = neighbour.buy(call, public)
    call("/store-api/product/mug/reviews", {"author": f"Grace {guest.surname}", "rating": 4, "title": "Fine", "content": f"Seen at {guest.words[2]}"}, buyer)
    paid(tenant, order, guest)
    settle(tenant)
    waiting = sql(f"UPDATE flow_jobs SET state='queued',available_at=now()+interval '14 days' WHERE tenant='{tenant}' AND definition->>'orderId'='{later}' RETURNING id")
    assert waiting, "no flow reacted to the order"
    before, found = standing(call, merchant, order)
    assert any(party.startswith("principal:cart:") for party in found["agreement"]["parties"]), found["agreement"]
    tables = shop_tables()
    assert holding(tenant, [table for table in tables if table.startswith("kernel_")], guest.words) == [], "the kernel keeps references only"
    known = {line.split(":")[0] for line in holding(tenant, tables, guest.words)}
    assert {"orders", "carts", "flow_jobs", "product_reviews", "payment_jobs", "payment_inbox"} <= known, known
    untouched = {line for line in holding(tenant, tables, neighbour.words)}

    request = guest.asks(call, public, guest.email.upper())
    assert request in {row["id"] for row in call("/api/merchant/legal/requests", h=merchant)["elements"]}
    assert "confirmation" not in json.dumps(call("/api/merchant/legal/requests", h=merchant)), "the shop cannot confirm for the guest"
    secret = mailed(tenant, request)
    correct = {"request": request, "confirmation": secret}
    call(confirm, {**correct, "confirmation": uuid.uuid4().hex * 2}, public, expected=404)
    call(confirm, {**correct, "request": "0" * 64}, public, expected=404)
    call(confirm, correct, {"x-tenant": foreign}, expected=404)
    sql(f"UPDATE consumer_requests SET created_at=created_at-interval '8 days' WHERE tenant='{tenant}' AND id='{request}'")
    call(confirm, correct, public, expected=404)
    sql(f"UPDATE consumer_requests SET created_at=created_at+interval '8 days' WHERE tenant='{tenant}' AND id='{request}'")
    assert "carts" in {line.split(":")[0] for line in holding(tenant, tables, guest.words)}, "a refused link changes nothing"
    assert call(confirm, correct, public) == {"erased": True, "accountRemains": False}
    call(confirm, correct, public, expected=404)

    settle(tenant)
    left = {line.split(":")[0] for line in holding(tenant, tables, guest.words)}
    assert left <= BUSINESS_RECORDS, left
    assert {line for line in holding(tenant, tables, neighbour.words)} == untouched, "another address was touched"
    row = request_row(tenant, request)
    assert row["state"] == "completed" and row["data"]["identityVerified"] and row["data"]["name"] is None and row["data"]["email"] is None, row
    assert sql(f"SELECT state||':'||(definition->>'orderId') FROM flow_jobs WHERE id='{waiting}'") == "cancelled:" + later, "a waiting flow of an erased guest ends"
    event = json.loads(sql(f"SELECT data FROM outbox WHERE tenant='{tenant}' AND kind='customer.guest_erased'"))
    assert set(event["orderIds"]) == {order, later} and event["actor"] is None, event
    call("/store-api/checkout/cart", h=buyer, expected=404)
    call(f"/api/merchant/customers/{guest.email}", h=merchant, expected=404)
    listed = {row["email"] for row in call("/api/merchant/customers", h=merchant)["elements"]}
    assert guest.email not in listed and neighbour.email in listed, listed
    assert standing(call, merchant, order)[0] == before, "balances and obligations changed"
    assert call("/api/merchant/orders/" + other, h=merchant)["orderCustomer"]["email"] == neighbour.email
    print("PASS a guest erases themselves with the link sent to their address; wrong, foreign, old and used links change nothing", flush=True)


def by_the_shop(call, tenant, public, merchant, foreign):
    """The shop erases a guest on request; the right to contact data is needed."""
    guest = Guest("jean")
    _, order = guest.buy(call, public)
    # A second cart with their address still holds a place, and a flow of the shop writes to that address.
    call("/api/merchant/commerce/capacity/pools", {"resourceKey": "guest-room", "totalCapacity": 1, "unit": "place"}, merchant)
    basket = fill(call, public)
    cart = call("/store-api/checkout/cart", h=basket)
    call("/store-api/checkout/context", {"revision": cart["revision"], "checkout": {**cart["checkout"], "customerEmail": guest.email, "address": guest.address, "billingAddress": guest.address}}, basket, method="PUT")
    soon = int(time.time()) + 86400
    held = call("/store-api/commerce/capacity/reserve", {"resourceKey": "guest-room", "startsAt": soon, "endsAt": soon + 3600, "quantity": 1}, basket)["id"]
    call("/api/automation/inputs/guest_mail", {"revision": 0, "data": {"kind": "mail", "value": guest.email}}, merchant, method="PUT")
    settle(tenant)
    path = f"/api/merchant/customers/{guest.email}"
    before = standing(call, merchant, order)[0]
    call(path, {"guest": True}, public, method="DELETE", expected=401)
    call(path, {"guest": True}, foreign, method="DELETE", expected=409)
    assert call(path, {"guest": True}, merchant, method="DELETE") == {"erased": True, "orders": [order]}
    call(path, {"guest": True}, merchant, method="DELETE", expected=409)
    settle(tenant)
    left = {line.split(":")[0] for line in holding(tenant, shop_tables(), guest.words)}
    assert left <= BUSINESS_RECORDS, left
    assert standing(call, merchant, order)[0] == before
    assert sql(f"SELECT state||':'||(visitor IS NULL) FROM capacity_allocations WHERE tenant='{tenant}' AND id='{held}'") == "released:true", "their other cart ended with its holds"
    emptied = next(row for row in call("/api/automation", h=merchant)["inputs"] if row["id"] == "guest_mail")["data"]
    assert emptied["kind"] == "mail" and emptied.get("value") is None, "a flow still names the guest"
    print("PASS the shop erases a guest by their address, and their orders keep what they owe", flush=True)


def beside_an_account(call, tenant, public, merchant):
    """Who proves an address that also has an account erases the guest; the account waits for the shop."""
    email, _, _, session = person(call, public, "ada")
    guest = Guest("ada", email)
    buyer, _ = guest.buy(call, public)
    request = guest.asks(call, public)
    assert call("/store-api/account/erasure", {"request": request, "confirmation": mailed(tenant, request)}, public) == {"erased": True, "accountRemains": True}
    call("/store-api/checkout/cart", h=buyer, expected=404)
    assert call("/store-api/account/profile", h=session)["email"] == email, "the account stays signed in"
    shown = next(row for row in call("/api/merchant/legal/requests", h=merchant)["elements"] if row["id"] == request)
    assert shown["state"] == "received" and shown["data"]["identityVerified"] and shown["data"]["email"] == email, shown
    account = f"/api/merchant/customers/{email}"
    assert call(account, {"revision": call(account, h=merchant)["revision"]}, merchant, method="DELETE")["erased"]
    settle(tenant)
    left = {line.split(":")[0] for line in holding(tenant, shop_tables(), (email, guest.surname))}
    assert left <= BUSINESS_RECORDS, left
    call("/store-api/account/login", {"email": email, "password": PASSWORD}, public, expected=401)
    print("PASS an account with the address of a guest stays until the shop erases it, and then its requests name nobody", flush=True)


def beside_a_change(call, tenant, public, merchant):
    """The shop erases a guest while it changes their order, and while a flow notes something about it."""
    guest = Guest("busy")
    _, order = guest.buy(call, public)
    settle(tenant)
    revision = call("/api/merchant/orders/" + order, h=merchant)["revision"]
    change = lambda: answer(call, f"/api/merchant/orders/{order}/transition", {"revision": revision, "kind": "order", "state": "in_progress"}, merchant)
    with slowed(tenant, "orders", "UPDATE"):
        changed, erased = during(change, lambda: answer(call, f"/api/merchant/customers/{guest.email}", {"guest": True}, merchant, method="DELETE"))
    assert (changed[0], erased) == (200, (200, {"erased": True, "orders": [order]})), (changed, erased)
    settle(tenant)
    left = {line.split(":")[0] for line in holding(tenant, shop_tables(), guest.words)}
    assert left <= BUSINESS_RECORDS, left

    _, order = Guest("noted").buy(call, public)
    settle(tenant)
    job = f"FROM flow_jobs WHERE tenant='{tenant}' AND definition->>'orderId'='{order}' AND definition->'flow'->>'action'='note'"
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        held = pool.submit(sql, f"BEGIN; SELECT count(*) FROM (SELECT id FROM orders WHERE id='{order}' FOR UPDATE) held; SELECT pg_sleep(4); COMMIT;")
        reached("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event='PgSleep'", "1", "nobody holds the order")
        assert sql(f"WITH again AS (UPDATE flow_jobs SET state='queued',available_at=now(),lease_until=NULL WHERE id IN (SELECT id {job}) RETURNING id) SELECT count(*) FROM again") == "1", "no note about the order"
        reached("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'", "1", "the note does not wait for the order")
        free = sql(f"SELECT count(*) FROM (SELECT id {job} FOR UPDATE SKIP LOCKED) free")
        assert free == "1" and not held.done(), "a note that waits for the order keeps its flow from an erasure"
        held.result()
    settle(tenant)
    print("PASS a guest can be erased while the shop changes their order; neither stops the other", flush=True)


def check(call, shop):
    """`call` is the suite's HTTP client, `shop(prefix)` registers a shop and returns (registration, merchant headers)."""
    made, merchant = shop("guest-erasure-")
    other, foreign = shop("guest-erasure-other-")
    tenant, public = made["workspace"], {"x-tenant": made["workspace"], "x-commerce-locale": "de-DE"}
    by_mail_link(call, tenant, public, merchant, other["workspace"])
    by_the_shop(call, tenant, public, merchant, foreign)
    beside_an_account(call, tenant, public, merchant)
    beside_a_change(call, tenant, public, merchant)
