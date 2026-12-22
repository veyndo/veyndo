"""An erasure at the same time as an order, a new cart, a sign-in or a flow, and beside a customer with a similar address."""
import concurrent.futures
import contextlib
import time
import uuid

from testing.erasure_checks import BUSINESS_RECORDS, PASSWORD, buy, fill, holding, person, settle, shop_tables, sql


def answer(call, *request, **how):
    """Status and body of a request that may be refused."""
    try:
        return 200, call(*request, **how)
    except AssertionError as refused:
        _, status, _, body = refused.args[0]
        return status, body


@contextlib.contextmanager
def slowed(tenant, table, operation):
    """Every such write of the shop takes a moment, so that the other request arrives in the middle of it."""
    sql(f"""CREATE FUNCTION erasure_pause() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
        IF OLD.tenant='{tenant}' THEN PERFORM pg_sleep(1.2); END IF; RETURN COALESCE(NEW,OLD); END $$;
      CREATE TRIGGER erasure_pause BEFORE {operation} ON {table} FOR EACH ROW EXECUTE FUNCTION erasure_pause()""")
    try:
        yield
    finally:
        sql(f"DROP TRIGGER erasure_pause ON {table}; DROP FUNCTION erasure_pause()")


def check(call, shop):
    """`call` is the suite's HTTP client, `shop(prefix)` registers a shop and returns (registration, merchant headers)."""
    made, merchant = shop("erasure-race-")
    tenant, public, tables = made["workspace"], {"x-tenant": made["workspace"], "x-commerce-locale": "de-DE"}, shop_tables()

    def erasure(email):
        path = f"/api/merchant/customers/{email}"
        revision = call(path, h=merchant)["revision"]
        return lambda: answer(call, path, {"revision": revision}, merchant, method="DELETE")

    def forgotten(what, words, allowed=BUSINESS_RECORDS):
        settle(tenant)
        left = {line.split(":")[0] for line in holding(tenant, tables, words)}
        assert left <= allowed, (what, left)

    neighbours(call, tenant, public, erasure)
    straight_after_an_order(call, tenant, public, erasure, forgotten)
    decided_later(call, tenant, public, merchant, erasure, forgotten)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        def during(first, second):
            """The second request arrives while the first one is under way."""
            started = pool.submit(first)
            time.sleep(.5)
            return second(), started.result()

        email, words, _, session = person(call, public, "order")
        buyer, erase = fill(call, session), erasure(email)
        with slowed(tenant, "customer_sessions", "DELETE"):
            order, erased = during(erase, lambda: answer(call, "/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex}))
        assert erased[0] == 200 and 400 <= order[0] < 500, ("an order during the erasure is refused, not broken", erased, order)
        forgotten("an order during the erasure", words, set())

        email, words, _, session = person(call, public, "cart")
        erase = erasure(email)
        with slowed(tenant, "carts", "UPDATE"):
            erased, cart = during(lambda: answer(call, "/store-api/checkout/cart", {}, session), erase)
        assert erased[0] == 200 and cart[0] in (200, 401), ("a new cart during the erasure", erased, cart)
        forgotten("a new cart during the erasure", words, set())

        email, words, _, _ = person(call, public, "login")
        cart, erase = call("/store-api/checkout/cart", {}, public), erasure(email)
        with slowed(tenant, "customer_sessions", "DELETE"):
            login, erased = during(erase, lambda: answer(call, "/store-api/account/login", {"email": email, "password": PASSWORD}, {**public, "sw-context-token": cart["token"]}))
        assert erased[0] == 200 and login[0] == 401, ("a sign-in during the erasure is refused", erased, login)
        forgotten("a sign-in during the erasure", words, set())
    print("PASS an order, a new cart, a sign-in, a payment decision and undelivered events around an erasure leave no copy of the person; a similar address stays", flush=True)


def neighbours(call, tenant, public, erasure):
    """An address that ends with the erased one belongs to someone else, whose waiting flow and events stay."""
    email, _, _, _ = person(call, public, "ann")
    _, _, registration, _ = person(call, public, "someone")
    longer = "jo-" + email
    session = {**public, "x-customer-token": call("/store-api/account/register", {**registration, "email": longer}, public)["customerToken"]}
    order = buy(call, session)["id"]
    settle(tenant)
    waiting = sql(f"UPDATE flow_jobs SET state='queued',available_at=now()+interval '14 days' WHERE tenant='{tenant}' AND definition->>'orderId'='{order}' RETURNING id")
    assert waiting, "no flow reacted to the order"
    kept = f"SELECT (SELECT state FROM flow_jobs WHERE id='{waiting}')||':'||(SELECT count(*) FROM outbox WHERE tenant='{tenant}' AND strpos(data::text,'{longer}')>0)"
    before = sql(kept)
    assert before.startswith("queued:") and not before.endswith(":0"), before
    assert erasure(email)()[0] == 200
    assert sql(kept) == before, ("another customer keeps their flow and events", before, sql(kept))
    # The step of a flow that runs at this moment: the job ends and its worker, which no longer holds it, writes nothing.
    sql(f"UPDATE flow_jobs SET state='running',lease_until=now()+interval '1 hour' WHERE id='{waiting}'")
    assert erasure(longer)()[0] == 200
    ended = sql(f"SELECT state||':'||(strpos(to_jsonb(j)::text,'{longer}')>0)||':'||(lease_until IS NULL) FROM flow_jobs j WHERE id='{waiting}'")
    assert ended == "cancelled:false:true", ("a running flow of an erased person ends", ended)


def straight_after_an_order(call, tenant, public, erasure, forgotten):
    """The events of an order are still on their way when the customer is erased."""
    email, words, _, session = person(call, public, "fast")
    buyer, erase = fill(call, session), erasure(email)
    call("/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex})
    assert erase()[0] == 200
    forgotten("an erasure straight after an order", words)


def decided_later(call, tenant, public, merchant, erasure, forgotten):
    """A payment decision on an order of an erased customer changes the order and nothing the erasure emptied."""
    email, words, _, session = person(call, public, "review")
    order = buy(call, session)["id"]
    sql(f"""INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,bn_code,amount_minor,currency,state)
      VALUES('risk-{order}','{tenant}','{order}','fixture','1.0.0','Veyndo_Fixture_Only',100,'EUR','captured');
    INSERT INTO payment_risk_assessments(tenant,id,attempt_id,order_id,signals,amount_minor,currency,currency_scale,status,decision,review,action)
      VALUES('{tenant}','risk-{order}','risk-{order}','{order}','{{}}',100,'EUR',2,'decided','review','open','hold')""")
    assert erasure(email)()[0] == 200
    call(f"/api/payments/risk/risk-{order}/review", {"decision": "approve", "revision": 1}, merchant)
    forgotten("a payment decision after the erasure", words)
