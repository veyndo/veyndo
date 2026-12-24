"""Erasing a customer removes the person everywhere an account reaches, and leaves what their orders owe verifiable."""
import json
import os
import subprocess
import time
import uuid

from testing.database import psql

PASSWORD = "Synthetic-erasure-2026!"
# The business records of a purchase, which the shop keeps for as long as the law asks it to
BUSINESS_RECORDS = {"orders", "order_receipts"}
RECORDING = "erasure_steps"


def sql(query):
    database = os.environ["TEST_DATABASE"]
    assert database.startswith("commerce_"), "the check reads and prepares an isolated test database"
    run = subprocess.run(psql(os.environ["TEST_DB_CONTAINER"], "commerce", database, "-X", "-qAt", "-v", "ON_ERROR_STOP=1"), input=query, text=True, capture_output=True)
    assert run.returncode == 0, run.stderr
    return run.stdout.strip()


def holding(tenant, tables, words):
    """Every table with a row of the shop that holds one of the words."""
    pattern = "|".join(words)
    found = sql(" UNION ALL ".join(
        f"SELECT '{table}:' || count(*) FROM {table} t WHERE tenant='{tenant}' AND to_jsonb(t)::text ~* '{pattern}' HAVING count(*)>0" for table in tables))
    return found.splitlines()


def shop_tables():
    """Every table with rows of a shop."""
    return sql("""SELECT table_name FROM information_schema.columns JOIN information_schema.tables USING(table_schema,table_name)
      WHERE table_schema='public' AND column_name='tenant' AND table_type='BASE TABLE' ORDER BY 1""").splitlines()


def settle(tenant):
    """Wait until the shop's events are delivered and the flows they started have ended."""
    waiting = f"""SELECT (SELECT count(*) FROM outbox WHERE tenant='{tenant}' AND delivered_at IS NULL)
      +(SELECT count(*) FROM flow_jobs WHERE tenant='{tenant}' AND state NOT IN ('completed','failed','cancelled'))"""
    for _ in range(240):
        if sql(waiting) == "0":
            return
        time.sleep(.5)
    raise AssertionError(f"events of {tenant} are still being delivered")


def recording_flow(call, merchant):
    """A flow of the shop whose one step records what it did to an order."""
    words = {"en-GB": "Mark the order"}
    step = {"kind": "action", "id": "mark", "action": "action.add.order.tag", "config": {"tags": ["seen"]}, "next": None}
    flow = {"name": words, "active": True, "event": "order.placed", "condition": {"type": "alwaysValid"}, "action": "pipeline", "instruction": words, "locale": "en-GB",
            "pipeline": {"entry": "mark", "nodes": [step]}}
    call(f"/api/automation/flows/{RECORDING}", {"revision": 0, "data": flow}, merchant, method="PUT")


def recorded_steps(tenant, *orders):
    """How many steps of that flow for these orders keep a result or a reason. The table names no shop, its job does."""
    listed = ",".join(f"'{order}'" for order in orders)
    return int(sql(f"""SELECT count(*) FROM flow_steps s JOIN flow_jobs j ON j.id=s.job WHERE j.tenant='{tenant}' AND j.flow='{RECORDING}'
      AND j.definition->>'orderId' IN ({listed}) AND (s.result IS NOT NULL OR s.error IS NOT NULL)"""))


def saved_method(tenant, customer, order):
    """A payment method the customer saved with that order, and the subscription it pays."""
    attempt = "attempt-" + order
    sql(f"""INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,bn_code,amount_minor,currency,state)
      VALUES('{attempt}','{tenant}','{order}','fixture','1.0.0','Veyndo_Fixture_Only',100,'EUR','captured');
    INSERT INTO payment_instruments(tenant,id,customer_id,provider,adapter_version,account_ref,environment,method,reference,attempt_id,consent_version)
      VALUES('{tenant}','instrument','{customer}','fixture','1.0.0','account','contract-fixture','card','reference','{attempt}','1');
    INSERT INTO payment_consents(tenant,id,customer_id,instrument_id,scope,text_version,channel) VALUES('{tenant}','consent','{customer}','instrument','off_session','1','default');
    INSERT INTO payment_subscriptions(tenant,id,customer_id,instrument_id,consent_id,initial_order_id,initial_attempt_id,product_id,plan,amount_minor,currency,currency_scale,interval_unit,interval_count,current_period_start,current_period_end)
      VALUES('{tenant}','subscription','{customer}','instrument','consent','{order}','{attempt}','mug','{{}}',100,'EUR',2,'month',1,now(),now()+interval '30 days');""")


def paid_through_a_provider(tenant, order, words):
    """What a payment provider answers and reports about a payment names the payer."""
    payer = json.dumps({"payer": {"email_address": words[0], "name": {"surname": words[1]}}})
    sql(f"""UPDATE payment_attempts SET provider_order='PROVIDER-{order}' WHERE tenant='{tenant}' AND order_id='{order}';
    INSERT INTO payment_jobs(id,tenant,attempt_id,operation,fingerprint,state,response)
      SELECT 'capture-{order}',tenant,id,'capture','fixture','succeeded','{payer}' FROM payment_attempts WHERE tenant='{tenant}' AND order_id='{order}';
    INSERT INTO payment_inbox(tenant,provider,event_id,data)
      VALUES('{tenant}','fixture','notice-{order}','{payer}'::jsonb||jsonb_build_object('resource',jsonb_build_object('id','PROVIDER-{order}')))""")


def fill(call, session, product="mug", unit=None):
    """A cart ready to be ordered; the answer is its buyer's headers."""
    cart = call("/store-api/checkout/cart", {}, session)
    buyer = {**session, "sw-context-token": cart["token"]}
    policy = call("/store-api/legal", h=buyer)["policyVersion"]
    call("/store-api/privacy/consent", {"policyVersion": policy, "choices": {"analytics": True, "personalization": True}}, buyer, method="PUT")
    if unit:
        call("/store-api/b2b/select", {"unitId": unit, "revision": call("/store-api/checkout/cart", h=buyer)["revision"]}, buyer)
    call("/store-api/checkout/cart/line-item", {"items": [{"referencedId": product, "quantity": 1}]}, buyer)
    return buyer


def buy(call, session):
    return call("/store-api/checkout/order", {}, {**fill(call, session), "Idempotency-Key": uuid.uuid4().hex})


def person(call, public, name, addresses=True):
    """A registered customer: their address, a pattern for each word that names them, the registration and the session."""
    mark = uuid.uuid4().hex[:8]
    email, surname, company = f"{name}-{mark}@example.test", f"Lovelace{mark}", f"Engine{mark}"
    address = {"firstName": "Ada", "lastName": surname, "name": f"Ada {surname}", "company": company, "street": f"Lane{mark} 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    registration = {"name": f"Ada {surname}", "firstName": "Ada", "lastName": surname, "company": company, "email": email, "password": PASSWORD, **({"billingAddress": address, "shippingAddress": address} if addresses else {})}
    session = {**public, "x-customer-token": call("/store-api/account/register", registration, public)["customerToken"]}
    return email, (email, surname, company, f"Lane{mark}"), registration, session


def company_requests(call, session, words):
    """A quote and an approval the customer asked for as an employee, and a review of a product."""
    for route in ("quote.request", "approval.request"):
        buyer = fill(call, session, unit="works")
        revision = call("/store-api/checkout/cart", h=buyer)["revision"]
        call(f"/store-api/b2b/{route}", {"revision": revision, "message": f"Please ask {words[1]}"}, buyer)
    call("/store-api/product/mug/reviews", {"author": f"Ada {words[1]}", "rating": 5, "title": "Good", "content": f"Greetings from {words[2]}"}, buyer)


def standing(call, merchant, order):
    """What the kernel says about an order: obligations, accounts, evidence and whether its history explains them."""
    found = call(f"/api/merchant/commerce/agreements/{order}?verify=replay", h=merchant)
    assert found["replay"]["matches"], found["replay"]
    kept = {name: found[name] for name in ("agreement", "obligations", "ledgerAccounts", "attestations") if name in found}
    assert "agreement" in kept and "obligations" in kept, sorted(found)
    return json.dumps(kept, sort_keys=True), found


def check(call, shop):
    """`call` is the suite's HTTP client, `shop(prefix)` registers a shop and returns (registration, merchant headers)."""
    made, merchant = shop("erasure-")
    _, foreign = shop("erasure-other-")
    tenant, public = made["workspace"], {"x-tenant": made["workspace"], "x-commerce-locale": "de-DE"}
    email, words, registration, session = person(call, public, "ada")
    customer = call("/store-api/account/profile", h=session)["id"]
    recording_flow(call, merchant)
    order, later = (buy(call, session)["id"] for _ in range(2))
    basket = {**session, "sw-context-token": call("/store-api/checkout/cart", {}, session)["token"]}
    call("/api/merchant/commerce/capacity/pools", {"resourceKey": "atelier", "totalCapacity": 1, "unit": "place"}, merchant)
    noon = (int(time.time()) // 86400 + 3) * 86400 + 43200
    window = {"resourceKey": "atelier", "startsAt": noon, "endsAt": noon + 3600, "quantity": 1}
    held = call("/store-api/commerce/capacity/reserve", window, basket)["id"]
    assert sql(f"SELECT visitor IS NOT NULL FROM capacity_allocations WHERE tenant='{tenant}' AND id='{held}'") == "t"
    unit = {"name": {"en-GB": "Engines"}, "active": True, "currency": "EUR", "approvalAboveMinor": 0}
    call("/api/b2b/company.save", {"id": "engines", "revision": 0, "data": {"name": {"en-GB": "Engines"}, "active": True}}, merchant)
    call("/api/b2b/unit.save", {"id": "works", "companyId": "engines", "revision": 0, "data": unit}, merchant)
    call("/api/b2b/member.save", {"unitId": "works", "customerId": customer, "revision": 0, "data": {"active": True, "permissions": ["buy", "quotes"]}}, merchant)
    for name, kind, value in (("mail_ada", "mail", email), ("mail_desk", "mail", f"desk@example.test, {email.upper()}"),
                              ("note", "text", f"Ask {email} first"), ("hook", "webhook", "https://hooks.example.test/?to=" + email.replace("@", "%40")),
                              ("other_hook", "webhook", "https://hooks.example.test/")):
        call(f"/api/automation/inputs/{name}", {"revision": 0, "data": {"kind": kind, "value": value}}, merchant, method="PUT")
    company_requests(call, session, words)
    view = {"revision": 0, "titles": {"en-GB": "Customers"}, "definition": {"source": "customers", "columns": ["name", "email"]}, "sharedRole": None}
    call("/api/studio/views/people", view, merchant, method="PUT")
    assert words[1] in json.dumps(call("/api/studio/views/people", h=merchant)["elements"]), "the saved list shows the person"
    saved_method(tenant, customer, order)
    paid_through_a_provider(tenant, order, words)
    started = {"revision": call("/api/merchant/orders/" + order, h=merchant)["revision"], "kind": "order", "state": "in_progress", "requestKey": "start-" + order}
    call(f"/api/merchant/orders/{order}/transition", started, merchant)
    settle(tenant)
    waiting = sql(f"UPDATE flow_jobs SET state='queued',available_at=now()+interval '14 days' WHERE tenant='{tenant}' AND flow<>'{RECORDING}' AND definition->>'orderId'='{later}' RETURNING id")
    assert waiting, "no flow reacted to the order"

    before, found = standing(call, merchant, order)
    assert customer in json.dumps(found["agreement"]["parties"]), found["agreement"]
    tables = shop_tables()
    kernel = [table for table in tables if table.startswith("kernel_")]
    assert "kernel_state_events" in kernel and len(kernel) > 15, kernel
    assert holding(tenant, kernel, words) == [], "the kernel keeps references only"
    assert recorded_steps(tenant, order, later) == 2, "the flow recorded what it did to both orders"
    assert call("/api/releases", {}, merchant)["units"] > 10
    kept_forever = ["release_manifests", "release_unit_values"]
    assert set(kept_forever) <= set(tables) and holding(tenant, kept_forever, words) == [], "what a release records of the shop names no customer"
    known = {line.split(":")[0] for line in holding(tenant, tables, words)}
    assert {"customers", "customer_addresses", "carts", "entity_history", "outbox", "orders", "b2b_quotes", "b2b_approvals", "product_reviews", "automation_inputs", "payment_jobs", "payment_inbox", "order_transition_requests"} <= known, known
    assert "studio_views" in tables and "studio_views" not in known, "a saved list keeps what to show and no record it showed"
    path = f"/api/merchant/customers/{email}"
    revision = call(path, h=merchant)["revision"]
    call(path, {"revision": revision}, public, method="DELETE", expected=401)
    call(path, {"revision": revision}, session, method="DELETE", expected=401)
    call(path, {"revision": revision}, foreign, method="DELETE", expected=409)
    call(path, {"revision": revision + 1}, merchant, method="DELETE", expected=409)
    call(path, {}, merchant, method="DELETE", expected=400)
    refused = call(path, {"revision": revision}, merchant, method="DELETE", expected=409)
    assert "subscription" in refused["errors"][0]["detail"], refused
    assert call("/store-api/account/profile", h=session)["id"] == customer, "a refused erasure changes nothing"
    assert sql(f"SELECT state FROM payment_instruments WHERE tenant='{tenant}'") == "active"
    sql(f"UPDATE payment_subscriptions SET status='cancelled' WHERE tenant='{tenant}'")
    assert call(path, {"revision": revision}, merchant, method="DELETE") == {"erased": True, "customerId": customer}

    settle(tenant)
    left = {line.split(":")[0] for line in holding(tenant, tables, words)}
    assert left <= BUSINESS_RECORDS, left
    assert recorded_steps(tenant, order, later) == 0, "the steps of a flow forget the person with their job"
    for asked in ("quotes", "approvals"):
        kept = sql(f"SELECT (data->'quote'->'lineItems'->0->>'id')||':'||(data->'quote'->'price'->>'currency') FROM b2b_{asked} WHERE tenant='{tenant}' AND buyer_id='{customer}'")
        assert kept.endswith(":EUR") and len(kept) > 4, (asked, "a company keeps what was asked for and at which price", kept)
    rest = {row["id"]: row["data"].get("value") for row in call("/api/automation", h=merchant)["inputs"]}
    assert rest == {"mail_ada": None, "mail_desk": "desk@example.test", "note": None, "hook": None, "other_hook": "https://hooks.example.test/"}, (
        "no named value holds the address of the person, the others stay", rest)
    shown = json.dumps(call("/api/studio/views/people", h=merchant)["elements"])
    assert not any(word in shown for word in words), ("the saved list forgets the person with their account", shown)
    call("/store-api/account/profile", h=session, expected=401)
    call("/store-api/checkout/cart", h=basket, expected=404)
    assert sql(f"SELECT state||':'||(visitor IS NULL) FROM capacity_allocations WHERE tenant='{tenant}' AND id='{held}'") == "released:true", "the cart ended with its holds"
    assert sql(f"SELECT state FROM kernel_allocations WHERE tenant='{tenant}' AND id='{held}'") == "released"
    call("/store-api/account/login", {"email": email, "password": PASSWORD}, public, expected=401)
    assert sql(f"SELECT active FROM customers WHERE tenant='{tenant}' AND id='{customer}'") == "f"
    assert sql(f"SELECT data->>'active' FROM b2b_members WHERE tenant='{tenant}' AND customer_id='{customer}'") == "false"
    assert sql(f"SELECT state FROM payment_instruments WHERE tenant='{tenant}'") == "revoked"
    assert sql(f"SELECT state||':'||(definition->>'orderId') FROM flow_jobs WHERE id='{waiting}'") == "cancelled:" + later, "a waiting flow of an erased person ends"
    assert sql(f"SELECT count(*) FROM payment_jobs WHERE tenant='{tenant}' AND operation='vault_revoke'") == "1"
    print("PASS erasure removes the person from every table of the shop except the order itself; foreign shops, stale revisions and running subscriptions are refused", flush=True)

    assert int(sql(f"SELECT count(*) FROM kernel_state_events WHERE tenant='{tenant}'")) > 0
    assert standing(call, merchant, order)[0] == before, "balances and obligations changed"
    call(f"/api/merchant/orders/{order}/transition", started, merchant, expected=409)
    stored = call("/api/merchant/orders/" + order, h=merchant)
    assert stored["orderCustomer"]["customerId"] == customer, stored["orderCustomer"]
    again = {**public, "x-customer-token": call("/store-api/account/register", registration, public)["customerToken"]}
    assert call("/store-api/account/profile", h=again)["id"] != customer
    assert call("/store-api/account/orders", h=again)["elements"] == [], "a new account with the same address owns none of the earlier orders"
    print("PASS after erasure the kernel names nobody, and balances, obligations and their replay are unchanged", flush=True)
