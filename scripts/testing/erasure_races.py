"""An erasure at the same time as an order, a new cart, a sign-in or a flow, and beside a customer with a similar address."""
import concurrent.futures
import contextlib
import time
import uuid

from testing.erasure_checks import BUSINESS_RECORDS, PASSWORD, RECORDING, buy, fill, holding, person, recorded_steps, recording_flow, settle, shop_tables, sql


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


class Case:
    """One shop of the suite with what every check below asks of it."""

    def __init__(self, call, shop):
        made, self.merchant = shop("erasure-race-")
        self.call, self.tenant, self.tables = call, made["workspace"], shop_tables()
        self.public = {"x-tenant": self.tenant, "x-commerce-locale": "de-DE"}

    def person(self, name, addresses=True):
        return person(self.call, self.public, name, addresses)

    def erasure(self, email):
        """The request that erases the customer as they are now."""
        path = f"/api/merchant/customers/{email}"
        revision = self.call(path, h=self.merchant)["revision"]
        return lambda: answer(self.call, path, {"revision": revision}, self.merchant, method="DELETE")

    def forgotten(self, what, words, allowed=BUSINESS_RECORDS):
        settle(self.tenant)
        left = {line.split(":")[0] for line in holding(self.tenant, self.tables, words)}
        assert left <= allowed, (what, left)


def during(first, second):
    """Answers of both requests; the second one arrives while the first is under way."""
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        started = pool.submit(first)
        time.sleep(.5)
        late = second()
        return started.result(), late


def similar_address(case):
    """An address that ends with the erased one belongs to someone else, whose waiting flow and events stay."""
    email, _, _, _ = case.person("ann")
    _, _, registration, _ = case.person("someone")
    longer = "jo-" + email
    session = {**case.public, "x-customer-token": case.call("/store-api/account/register", {**registration, "email": longer}, case.public)["customerToken"]}
    order = buy(case.call, session)["id"]
    settle(case.tenant)
    waiting = sql(f"UPDATE flow_jobs SET state='queued',available_at=now()+interval '14 days' WHERE tenant='{case.tenant}' AND definition->>'orderId'='{order}' RETURNING id")
    assert waiting, "no flow reacted to the order"
    kept = f"SELECT (SELECT state FROM flow_jobs WHERE id='{waiting}')||':'||(SELECT count(*) FROM outbox WHERE tenant='{case.tenant}' AND strpos(data::text,'{longer}')>0)"
    before = sql(kept)
    assert before.startswith("queued:") and not before.endswith(":0"), before
    assert case.erasure(email)()[0] == 200
    assert sql(kept) == before, ("another customer keeps their flow and events", before, sql(kept))
    sql(f"UPDATE flow_jobs SET state='cancelled' WHERE id='{waiting}'")


def running_flow(case):
    """The job of a flow that runs at this moment ends, and its worker, which no longer holds it, writes nothing."""
    email, _, _, session = case.person("flow")
    order = buy(case.call, session)["id"]
    settle(case.tenant)
    job = sql(f"UPDATE flow_jobs SET state='running',lease_until=now()+interval '1 hour' WHERE tenant='{case.tenant}' AND definition->>'orderId'='{order}' RETURNING id")
    assert job, "no flow reacted to the order"
    assert case.erasure(email)()[0] == 200
    ended = sql(f"SELECT state||':'||(strpos(to_jsonb(j)::text,'{email}')>0)||':'||(lease_until IS NULL) FROM flow_jobs j WHERE id='{job}'")
    sql(f"UPDATE flow_jobs SET state='cancelled',lease_until=NULL WHERE id='{job}'")
    assert ended == "cancelled:false:true", ("a running flow of an erased person ends", ended)


@contextlib.contextmanager
def held_steps(tenant):
    """Every step of a flow of the shop takes a moment to start, after its worker took the job."""
    sql(f"""CREATE FUNCTION erasure_step() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
        IF EXISTS(SELECT 1 FROM flow_jobs WHERE id=NEW.job AND tenant='{tenant}') THEN PERFORM pg_sleep(4); END IF; RETURN NEW; END $$;
      CREATE TRIGGER erasure_step BEFORE INSERT ON flow_steps FOR EACH ROW EXECUTE FUNCTION erasure_step()""")
    try:
        yield
    finally:
        sql("DROP TRIGGER erasure_step ON flow_steps; DROP FUNCTION erasure_step()")


def reached(query, value, what):
    for _ in range(100):
        if sql(query) == value:
            return
        time.sleep(.1)
    raise AssertionError((what, sql(query)))


def step_during(case):
    """A step whose worker is in the middle of it when the customer is erased takes effect and records nothing."""
    recording_flow(case.call, case.merchant)
    email, _, _, session = case.person("step")
    buyer, erase = fill(case.call, session), case.erasure(email)
    with held_steps(case.tenant):
        order = case.call("/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex})["id"]
        job = f"FROM flow_jobs WHERE tenant='{case.tenant}' AND flow='{RECORDING}' AND definition->>'orderId'='{order}'"
        reached(f"SELECT count(*) {job} AND state='running'", "1", "no worker took the flow of the order")
        assert erase()[0] == 200
        steps = f"SELECT count(*) FROM flow_steps WHERE finished_at IS NOT NULL AND job IN (SELECT id {job})"
        reached(steps, "1", "the step under way never ended")
    assert sql(f"SELECT state {job}") == "cancelled" and recorded_steps(case.tenant, order) == 0, "a step under way records nothing about an erased person"


def straight_after_an_order(case):
    """The events of an order are still on their way when the customer is erased."""
    email, words, _, session = case.person("fast")
    buyer, erase = fill(case.call, session), case.erasure(email)
    case.call("/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex})
    assert erase()[0] == 200
    case.forgotten("an erasure straight after an order", words)


def decided_later(case):
    """A payment decision on an order of an erased customer changes the order and nothing the erasure emptied."""
    email, words, _, session = case.person("review")
    order, tenant = buy(case.call, session)["id"], case.tenant
    sql(f"""INSERT INTO payment_attempts(id,tenant,order_id,provider,adapter_version,bn_code,amount_minor,currency,state)
      VALUES('risk-{order}','{tenant}','{order}','fixture','1.0.0','Veyndo_Fixture_Only',100,'EUR','captured');
    INSERT INTO payment_risk_assessments(tenant,id,attempt_id,order_id,signals,amount_minor,currency,currency_scale,status,decision,review,action)
      VALUES('{tenant}','risk-{order}','risk-{order}','{order}','{{}}',100,'EUR',2,'decided','review','open','hold')""")
    assert case.erasure(email)()[0] == 200
    case.call(f"/api/payments/risk/risk-{order}/review", {"decision": "approve", "revision": 1}, case.merchant)
    case.forgotten("a payment decision after the erasure", words)


def order_during(case):
    """An order that arrives during the erasure is refused, and neither request blocks the other."""
    email, words, _, session = case.person("order")
    buyer, erase = fill(case.call, session), case.erasure(email)
    with slowed(case.tenant, "customer_sessions", "DELETE"):
        erased, order = during(erase, lambda: answer(case.call, "/store-api/checkout/order", {}, {**buyer, "Idempotency-Key": uuid.uuid4().hex}))
    assert erased[0] == 200 and 400 <= order[0] < 500, ("an order during the erasure is refused, not broken", erased, order)
    case.forgotten("an order during the erasure", words, set())


def cart_during(case):
    """A cart that takes on what the account holds while the account is erased is emptied with it."""
    for addresses in (True, False):
        email, words, _, session = case.person("cart", addresses)
        erase = case.erasure(email)
        with slowed(case.tenant, "carts", "UPDATE"):
            cart, erased = during(lambda s=session: answer(case.call, "/store-api/checkout/cart", {}, s), erase)
        assert erased[0] == 200 and cart[0] in (200, 401), ("a new cart during the erasure", erased, cart)
        case.forgotten(f"a new cart during the erasure, with addresses: {addresses}", words, set())


def sign_in_during(case):
    """A sign-in whose password was checked before the erasure ends finds no account."""
    email, words, _, _ = case.person("login")
    cart, erase = case.call("/store-api/checkout/cart", {}, case.public), case.erasure(email)
    with slowed(case.tenant, "customer_sessions", "DELETE"):
        erased, login = during(erase, lambda: answer(case.call, "/store-api/account/login", {"email": email, "password": PASSWORD}, {**case.public, "sw-context-token": cart["token"]}))
    assert erased[0] == 200 and login[0] == 401, ("a sign-in during the erasure is refused", erased, login)
    case.forgotten("a sign-in during the erasure", words, set())


CASES = (similar_address, running_flow, straight_after_an_order, decided_later, order_during, cart_during, sign_in_during, step_during)


def check(call, shop):
    """`call` is the suite's HTTP client, `shop(prefix)` registers a shop and returns (registration, merchant headers)."""
    case = Case(call, shop)
    for run in CASES:
        run(case)
    print("PASS an order, a new cart, a sign-in, a payment decision, a running flow, a step under way and undelivered events around an erasure leave no copy of the person; a similar address stays", flush=True)
