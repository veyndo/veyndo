#!/usr/bin/env python3
"""Real PostgreSQL/HTTP verification for P0.3 modular commerce primitives, concurrency, idempotency, splits and extensions."""
import concurrent.futures
import json
import os
import subprocess
import urllib.error
import urllib.request
import uuid
from decimal import Decimal

from testing import business_records
from testing.database import psql, target
from testing.kernel_replay import differences, rebuild
from testing.usage_agreement import bind, publish_tariff, usage_agreement
from testing.model_plans import Offers

BASE = os.environ.get("BASE_URL", "http://127.0.0.1:8787")
checks = []
# Every answer to a write that says who recorded it: `(path, request, answer)`.
answers = []


def check(name):
    checks.append(name)
    print("PASS", name, flush=True)


def req(path, body=None, headers=None, method=None, expected=200):
    data = None if body is None else json.dumps(body).encode()
    r = urllib.request.Request(
        BASE + path,
        data=data,
        headers={"Content-Type": "application/json", **(headers or {})},
        method=method or ("POST" if body is not None else "GET"),
    )
    try:
        with urllib.request.urlopen(r, timeout=30) as resp:
            status = resp.status
            payload = json.load(resp)
    except urllib.error.HTTPError as e:
        status = e.code
        try:
            payload = json.load(e)
        except Exception:
            payload = {"raw": e.read().decode("utf-8", errors="replace")}
    expected_codes = expected if isinstance(expected, (tuple, list, set)) else (expected,)
    assert status in expected_codes, (path, status, expected, str(payload)[:300])
    if body is not None and isinstance(payload, dict) and "authority" in payload:
        answers.append((path, body, payload))
    return payload


def product(auth, label, stock=5):
    sku = str(uuid.uuid4())
    req(
        "/api/merchant/products",
        {
            "id": sku,
            "revision": 0,
            "catalog": {"active": True, "parentId": None, "productNumber": f"KRN-{sku[:8]}", "options": {}, "categoryIds": []},
            "commerce": {"price": 25.0, "taxRate": 19, "stock": stock, "minPurchase": 1, "purchaseSteps": 1, "maxPurchase": None, "deliveryDays": 2, "listPrice": None, "advancedPrices": [], "media": [], "properties": {}},
            "extra": {},
            "translations": {"en": {"name": label, "description": label}},
        },
        headers=auth,
    )
    return sku


def offer(tenant, sku, line, commitment, resource, term=None):
    """One typed cart line; without a commitment it is an ordinary product line."""
    if commitment is None:
        return {"referencedId": sku, "quantity": 1}
    terms = {
        "lineId": line,
        "offerId": "kernel-offer",
        "offerVersion": 1,
        "subject": {"tenant": tenant, "source": "inventory", "resourceType": "resource", "id": resource, "version": "1"},
        "commitment": {"kind": commitment},
        "charge": {"kind": "once"},
    }
    if term:
        terms["term"] = {"startEpochSecs": term[0], "endEpochSecs": term[1]}
    return {"referencedId": sku, "quantity": 1, "offer": terms}


def filled_cart(public, items, name):
    """A storefront cart that only has to be ordered: consent, lines, address."""
    cart = req("/store-api/checkout/cart", {}, headers=public)
    buyer = {**public, "sw-context-token": cart["token"]}
    policy = req("/store-api/legal", headers=buyer)
    req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=buyer, method="PUT")
    cart = req("/store-api/checkout/cart/line-item", {"items": items}, headers=buyer)
    addr = {"name": "Kernel Buyer", "firstName": "Kernel", "lastName": "Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    selected = {**cart["checkout"], "customerEmail": f"{name}@example.test", "address": addr, "billingAddress": addr}
    cart = req("/store-api/checkout/context", {"revision": cart["revision"], "checkout": selected}, headers=buyer, method="PUT")
    minor = int(Decimal(str(cart["price"]["totalPrice"])) * 100)
    return minor, {
        **buyer,
        "Idempotency-Key": name,
        "x-commerce-cart-revision": str(cart["revision"]),
        "x-commerce-total-minor": str(minor),
        "x-commerce-currency": "EUR",
    }


def database(tenant, statement):
    """Read or tamper as the database owner, past the application."""
    result = subprocess.run(
        psql(*target(), "-qAt", "-v", "ON_ERROR_STOP=1", "-v", f"shop={tenant}"),
        input=statement, text=True, capture_output=True,
    )
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


class KernelOrder:
    """What the kernel holds for one order, read through the merchant API."""

    def __init__(self, auth, order):
        self.auth, self.order = auth, order

    def read(self, query=""):
        found = req(f"/api/merchant/orders/{self.order}/projection{query}", headers=self.auth)
        assert found["orderId"] == self.order, found
        return found

    def states(self):
        return {node["nodeKey"]: node["state"] for _, node in self.read()["obligations"]}

    def balances(self):
        return {account["id"]: account["balanceMinor"] for account in self.read()["ledgerAccounts"]}

    def attested(self, response, node, event):
        """The response names a stored attestation of this event on this obligation."""
        assert response["authority"] == "kernel", response
        found = [a for a in self.read()["attestations"] if a["id"] == response["kernelAttestationId"]]
        assert found and found[0]["attestationType"] == event, (response, found)
        nodes = {ob: n["nodeKey"] for ob, n in self.read()["obligations"]}
        assert nodes[found[0]["obligationId"]] == node == response["kernelNodeKey"], (response, nodes)
        return found[0]["evidence"]


def verify_kernel_order(tenant, auth, public, suffix):
    """One order from the real storefront checkout, and every modular write on its plain order id."""
    commerce = "/api/merchant/commerce"
    room, gear = f"kernel-room-{suffix}", f"kernel-gear-{suffix}"
    for key in (room, gear):
        req(f"{commerce}/capacity/pools", {"resourceKey": key, "totalCapacity": 1, "unit": "slot"}, headers=auth)
    items = [
        offer(tenant, product(auth, "Kernel goods"), "goods", "deliver", "goods"),
        offer(tenant, product(auth, "Kernel access"), "pass", "grant_access", f"pass-{suffix}"),
        offer(tenant, product(auth, "Kernel room"), "room", "reserve_window", room, (5000, 6000)),
        offer(tenant, product(auth, "Kernel gear"), "gear", "loan_and_return", gear, (5000, 6000)),
    ]
    total, headers = filled_cart(public, items, f"kernel-{suffix}")
    order = req("/store-api/checkout/order", {}, headers=headers)["id"]
    kernel = KernelOrder(auth, order)
    opened = {
        "allocate_stock": "satisfied", "book_receivable": "satisfied", "capture_payment": "ready",
        "ship_parcel": "pending", "attest_delivery": "pending",
        "access_1_grant": "satisfied",
        "capacity_1_reserve": "satisfied", "capacity_1_provide": "ready",
        "rental_1_reserve": "satisfied", "rental_1_hold_deposit": "satisfied", "rental_1_hand_over": "ready",
        "rental_1_return": "pending", "rental_1_settle_deposit": "pending",
    }
    assert kernel.states() == opened, kernel.states()
    receivable, revenue = f"acct:receivable:{order}:EUR", f"acct:revenue:{order}:EUR"
    assert kernel.balances() == {receivable: total, revenue: -total}
    placed = {a["attestationType"] for a in kernel.read()["attestations"]}
    assert {"checkout.stock_reserved", "ledger.receivable_booked", "access.granted", "capacity.reserved", "rental.reserved", "rental.deposit_held"} <= placed, placed
    # Both windows of the checkout belong to the agreement and to the window table.
    agreement = kernel.read()["agreement"]["id"]
    held = database(tenant, f"SELECT id||':'||quantity||':'||state FROM kernel_allocations WHERE tenant=:'shop' AND agreement_id='{agreement}' ORDER BY id;").split()
    assert held == [f"cap_{order}_gear:1:committed", f"cap_{order}_room:1:committed"], held
    check("K1 storefront checkout commits named obligations, evidence, windows and receivable for access, booking, rental and goods")

    # Split, payout and split refund on the order id
    shares = [("seller-a", "executor", 7000), ("platform", "commission", 2000), ("installer-b", "service", 1000)]
    split = req(f"{commerce}/splits", {"orderId": order, "split": {"currency": "EUR", "currencyScale": 2, "grossMinor": 10000, "shares": [
        {"partyId": p, "role": role, "obligationId": f"ob-{p}", "shareMinor": minor, "providerVerified": True} for p, role, minor in shares]}}, headers=auth)
    payout = req(f"{commerce}/splits/release", {"orderId": order, "partyId": "seller-a", "revision": split["revision"]}, headers=auth)
    refund = req(f"{commerce}/splits/refund", {"orderId": order, "refundMinor": 3333, "revision": split["revision"] + 1}, headers=auth)
    transactions = [r["kernelLedgerTxId"] for r in (split, payout, refund)]
    assert {r["authority"] for r in (split, payout, refund)} == {"kernel"} and len(set(transactions)) == 3, transactions
    assert {r["kernelAgreementId"] for r in (split, payout, refund)} == {agreement}
    parts = dict(refund["parts"])
    legs = {}
    for account, minor in (row.split("|") for row in database(
            tenant, f"SELECT account_id, SUM(credit_minor-debit_minor) FROM kernel_ledger_entries WHERE tenant=:'shop' AND transaction_id IN ({','.join(repr(t) for t in transactions)}) GROUP BY 1;").splitlines()):
        legs[account] = int(minor)
    assert sum(legs.values()) == 0 and sum(parts.values()) == 3333, legs
    # The seller's share was paid out, so only the refund part is left as a claim on the seller.
    assert legs["acct:party:seller-a:EUR"] == -parts["seller-a"], legs
    assert legs["acct:party:platform:EUR"] == 2000 - parts["platform"], legs
    stored = {a["id"]: a["balanceMinor"] for a in kernel.read()["ledgerAccounts"]}
    assert all(stored[account] == -minor for account, minor in legs.items() if account in stored), (stored, legs)
    check("K2 split, payout and split refund post balanced ledger transactions on the checkout's own agreement")

    # Rental with a deposit: a second rental line through an accepted amendment, then its whole life
    rental = req(f"{commerce}/rentals", {"id": f"rent-{suffix}", "orderId": order, "resourceKey": gear, "depositMinor": 5000}, headers=auth)
    kernel.attested(rental, "rental_2_hold_deposit", "rental.deposit_held")
    owed = f"acct:deposit_owed:{order}:rent-{suffix}"
    assert kernel.balances()[owed] == -5000 and len(rental["kernelLedgerTxIds"]) == 1, kernel.balances()

    def move(action, revision, **more):
        return req(f"{commerce}/rentals/transition", {"id": f"rent-{suffix}", "action": action, "revision": revision, **more}, headers=auth)

    out = move("handover", rental["revision"])
    kernel.attested(out, "rental_2_hand_over", "rental.handed_over")
    back = move("return_clean", out["rental"]["revision"])
    kernel.attested(back, "rental_2_return", "rental.returned")
    claim = move("claim_damage", back["rental"]["revision"], damageMinor=1200)
    evidence = kernel.attested(claim, "rental_2_settle_deposit", "rental.damage_claimed")
    assert evidence["amountMinor"] == 1200 and evidence["ledgerTransactionId"] == claim["kernelLedgerTxIds"][0]
    assert kernel.states()["rental_2_settle_deposit"] == "ready", "a claim documents, it does not settle"
    closed = move("close", claim["rental"]["revision"])
    evidence = kernel.attested(closed, "rental_2_settle_deposit", "rental.deposit_settled")
    assert evidence["amountMinor"] == 3800, evidence
    balances = kernel.balances()
    assert (balances[owed], balances[f"acct:deposit_held:{order}:rent-{suffix}"], balances[f"acct:deposit_claimed:{order}:rent-{suffix}"]) == (0, 1200, -1200), balances
    assert balances[receivable] == total, "a deposit never touches the price"
    req(f"{commerce}/rentals/transition", {"id": f"rent-{suffix}", "action": "close", "revision": claim["rental"]["revision"]}, headers=auth, expected=409)
    check("K3 rental reservation, deposit, handover, return, damage and release are attested and balanced in the deposit's own unit")

    # Entitlement: grant, redeem and revoke
    grant = req(f"{commerce}/entitlements", {"id": f"ent-{suffix}", "orderId": order, "subjectId": "kernel-course", "holderId": order, "paid": False, "maxUses": 3}, headers=auth)
    kernel.attested(grant, "access_2_grant", "access.grant")
    assert kernel.states()["access_2_grant"] == "ready", "unpaid access is not granted"
    active = req(f"{commerce}/entitlements/cycle", {"entitlementId": f"ent-{suffix}", "revision": grant["revision"], "subscriptionStatus": "active", "cycleOutcome": "paid", "newValidUntil": 9999999}, headers=auth)
    kernel.attested(active, "access_2_grant", "access.renew")
    assert kernel.states()["access_2_grant"] == "satisfied"
    revoked = req(f"{commerce}/entitlements/transition", {"id": f"ent-{suffix}", "action": "revoke", "revision": active["entitlement"]["revision"]}, headers=auth)
    evidence = kernel.attested(revoked, "access_2_grant", "access.revoke")
    assert evidence["state"] == revoked["state"] == "revoked", evidence
    check("K4 entitlement grant, renewal and revocation are attested; nothing settles before the payment")

    def told(kind, field, name):
        """What the shop told its subscribers about one record of the order, in order."""
        return json.loads(database(tenant, f"SELECT COALESCE(jsonb_agg(data ORDER BY id), '[]') FROM outbox WHERE tenant=:'shop' AND kind='{kind}' "
                                           f"AND data->>'orderId'='{order}' AND data->>'{field}'='{name}';"))

    # Every change is told once with its own transaction; the steps refused above told nothing.
    paid = {"orderId": order, "partyId": "seller-a", "releasedMinor": payout["releasedMinor"], "currency": "EUR", "last": False}
    assert payout["releasedMinor"] == 7000 and told("payout.released", "partyId", "seller-a") == [paid]
    lent = {"rentalId": f"rent-{suffix}", "orderId": order, "resourceKey": gear, "depositMinor": 5000, "depositCapturedMinor": 0}
    for kind, answer in (("rental.handed_over", out), ("rental.returned", back)):
        assert told(kind, "rentalId", f"rent-{suffix}") == [{**lent, "state": answer["rental"]["state"], "revision": answer["rental"]["revision"]}], kind
    access = told("entitlement.changed", "entitlementId", f"ent-{suffix}")
    assert [(event["change"], event["state"], event["revision"]) for event in access] == [
        ("grant", grant["state"], grant["revision"]), ("renew", active["entitlement"]["state"], active["entitlement"]["revision"]),
        ("revoke", "revoked", revoked["revision"])], access
    assert access[1]["validUntil"] == 9999999 and not any("holderId" in event for event in access), access
    check("K4 a payout, a handover, a return and every change of an access right are told once, without the holder")

    # Settling named obligations by order id
    parity = req(f"{commerce}/agreements/{order}", headers=auth)
    assert parity["parity"]["matches"] and parity["agreementId"] == f"agr_{order}", parity
    req(f"{commerce}/agreements/settle", {"agreementId": order, "revision": parity["revision"], "obligation": "ship_parcel"}, headers=auth, expected=409)
    # Money is due here, but only the payment of the order settles it.
    refused = req(f"{commerce}/agreements/settle", {"agreementId": order, "revision": parity["revision"], "obligation": "capture_payment"}, headers=auth, expected=409)
    assert "settles this step" in refused["errors"][0]["detail"], refused
    req(f"{commerce}/agreements/settle", {"agreementId": order, "revision": parity["revision"], "obligation": "no_such_step"}, headers=auth, expected=400)
    settled = req(f"{commerce}/agreements/settle", {"agreementId": order, "revision": parity["revision"], "obligation": "veyndo:capacity:provide"}, headers=auth)
    kernel.attested(settled, "capacity_1_provide", "merchant_settlement")
    assert settled["kernelOpenObligations"] == settled["openObligations"] == parity["openObligations"] - 1, settled
    req(f"{commerce}/agreements/settle", {"agreementId": order, "revision": parity["revision"]}, headers=auth, expected=409)
    check("K5 settlement by order id attests the named obligation, refuses waiting ones, stale revisions and steps the order's own records settle")
    return kernel, order


def verify_untyped_order(tenant, auth, public, suffix):
    """A plain retail order has no mirror row: its settlement revision comes from the kernel, its steps follow its records."""
    total, headers = filled_cart(public, [offer(tenant, product(auth, "Plain goods"), "", None, "")], f"plain-{suffix}")
    order = req("/store-api/checkout/order", {}, headers=headers)["id"]
    kernel = KernelOrder(auth, order)
    before = kernel.read()
    assert before["agreement"]["modelLockId"] == "dtc-retail@1.0.0" and len(before["obligations"]) == 5
    receivable, cash = f"acct:receivable:{order}:EUR", f"acct:cash:{order}:EUR"
    revisions = [before["settlementRevision"]]
    steps = (("capture_payment", "payment", "paid"), ("ship_parcel", "delivery", "shipped"), ("attest_delivery", "delivery", "delivered"))
    for done, (node, kind, state) in enumerate(steps, 1):
        books = kernel.balances()
        for named in ({}, {"obligation": node}):
            refused = req("/api/merchant/commerce/agreements/settle", {"agreementId": order, "revision": revisions[-1], **named}, headers=auth, expected=409)
            assert "settles this step" in refused["errors"][0]["detail"], refused
        assert kernel.states()[node] == "ready" and kernel.balances() == books, node
        document = req(f"/api/merchant/orders/{order}", headers=auth)
        req(f"/api/merchant/orders/{order}/transition", {"kind": kind, "state": state, "revision": document["revision"]}, headers=auth)
        assert [kernel.states()[name] for name, _, _ in steps[:done]] == ["satisfied"] * done, kernel.states()
        revisions.append(kernel.read()["settlementRevision"])
    assert len(set(revisions)) == 4 and set(kernel.states().values()) == {"satisfied"}, (revisions, kernel.states())
    assert (kernel.balances().get(receivable, 0), kernel.balances()[cash]) == (0, total), kernel.balances()
    check("K6 payment, shipment and delivery of a plain retail order settle with its records and never by hand")


def verify_last_window(tenant, auth, public, suffix):
    """Parallel storefront checkouts for the last place: one order, and the kernel pool equals the window table."""
    room = f"last-room-{suffix}"
    req("/api/merchant/commerce/capacity/pools", {"resourceKey": room, "totalCapacity": 2, "unit": "seat"}, headers=auth)
    # One place is booked past the kernel, the way a release without kernel allocations did it.
    database(tenant, f"INSERT INTO capacity_allocations(tenant,id,resource_key,starts_at,ends_at,quantity,state) VALUES (:'shop','old-{suffix}','{room}',7000,8000,1,'committed');")
    sku = product(auth, "Last seat", stock=50)
    seat = offer(tenant, sku, "seat", "reserve_window", room, (7000, 8000))

    def fill(n):
        return filled_cart(public, [seat], f"last-{n}-{suffix}")[1]

    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        carts = list(pool.map(fill, range(5)))

    def buy(headers):
        request = urllib.request.Request(BASE + "/store-api/checkout/order", data=b"{}", headers={"Content-Type": "application/json", **headers}, method="POST")
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return response.status, ""
        except urllib.error.HTTPError as error:
            return error.code, json.load(error)["errors"][0]["detail"]

    with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:
        results = sorted(pool.map(buy, carts))
    assert [status for status, _ in results] == [200, 409, 409, 409, 409], results
    assert all("capacity" in detail for _, detail in results[1:]), results
    windows = database(tenant, f"SELECT id, quantity, starts_at, ends_at FROM capacity_allocations WHERE tenant=:'shop' AND resource_key='{room}' AND state<>'released' ORDER BY id;").splitlines()
    pool_rows = database(tenant, f"SELECT id, quantity, extract(epoch FROM slot_start)::bigint, extract(epoch FROM slot_end)::bigint FROM kernel_allocations WHERE tenant=:'shop' AND pool_id='pool:{room}' AND state IN ('held','committed') ORDER BY id;").splitlines()
    assert len(windows) == 2 and windows == pool_rows, (windows, pool_rows)
    check("K7 five parallel checkouts for the last place admit one; kernel pool and window table hold the same rows")


def verify_metered_billing(auth, suffix):
    """A bound agreement bills its own tariff once, in the rating and in the kernel, and no other."""
    commerce = "/api/merchant/commerce"
    subscription, model = f"sub-kernel-{suffix}", f"metered-{suffix}"
    tariff = {"unit": "reading", "baseMinor": 2900, "includedUnits": 1000, "minorPerUnit": 2}
    bound = usage_agreement(req, auth, subscription, tariff, model)

    def record(event, quantity):
        return req(f"{commerce}/metering/record", {"subscriptionId": subscription, "externalEventId": event, "source": "meter-1", "meterUnit": "reading", "quantity": quantity, "periodKey": "2026-12"}, headers=auth)

    rate = {"subscriptionId": subscription, "periodKey": "2026-12"}
    assert record("m1", 800)["authority"] == "kernel"
    assert record("m2", 500)["kernelAgreementId"] == bound["kernelAgreementId"]
    # A request that states a price of its own closes nothing, over HTTP and over MCP.
    own_price = {**rate, "tariff": {**tariff, "minorPerUnit": 1}}
    req(f"{commerce}/metering/rate", own_price, headers=auth, expected=422)
    req(f"{commerce}/metering/rate", {**rate, "currency": "EUR"}, headers=auth, expected=422)
    called = req("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "commerce.metering.rate", "arguments": own_price}}, headers=auth)
    assert called.get("error") or called["result"]["isError"], called
    assert not req(f"/api/merchant/orders/{subscription}/projection", headers=auth)["ledgerAccounts"]
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        bills = list(pool.map(lambda _: req(f"{commerce}/metering/rate", rate, headers=auth), range(4)))
    assert all(bill == bills[0] for bill in bills), bills
    bill = bills[0]
    assert bill["rated"]["totalMinor"] == bill["kernelTotalMinor"] == 3500 and bill["kernelPeriodQty"] == bill["totalUnits"] == 1300, bill
    found = req(f"/api/merchant/orders/{subscription}/projection", headers=auth)
    balances = {a["accountKind"]: a["balanceMinor"] for a in found["ledgerAccounts"]}
    assert balances == {"receivable": 3500, "revenue": -3500}, balances
    billed = [a for a in found["attestations"] if a["attestationType"] == "usage.period_billed"]
    assert len(billed) == 1 and billed[0]["evidence"]["ledgerTransactionId"] == bill["kernelLedgerTxId"], billed
    assert [node["state"] for _, node in found["obligations"]] == ["ready"], "the next period is still to come"
    assert bill["tariffVersion"] == f"{model}@1.0.0", bill
    req(f"{commerce}/metering/record", {"subscriptionId": subscription, "externalEventId": "m3", "source": "meter-1", "meterUnit": "reading", "quantity": 1, "periodKey": "2026-12"}, headers=auth, expected=409)
    check("K8 1300 metered units cost 3500 by the agreement's own tariff in the rating and in the kernel ledger; repeats return the same bill and a stated tariff is refused")


def verify_replay(tenant, auth, kernel, order):
    """Rebuild the shop's kernel rows from its history into empty tables and compare every row; then prove the check can fail."""
    report = rebuild(tenant)
    assert not differences(report), differences(report)
    for table in ("kernel_agreements", "kernel_obligations", "kernel_allocations", "kernel_ledger_accounts", "kernel_amendments", "kernel_meter_readings", "kernel_quotes"):
        assert report[table]["stored"] > 0, (table, report[table])
    rows = sum(row["stored"] for row in report.values())
    live = kernel.read("?verify=replay")["replay"]
    assert live["matches"] and live["differenceCount"] == 0 and live["tables"]["obligation"]["equal"] == len(kernel.states()), live
    assert "replay" in req(f"/api/merchant/commerce/agreements/{order}?verify=replay", headers=auth)

    account = f"acct:receivable:{order}:EUR"
    obligation = next(ob for ob, node in kernel.read()["obligations"] if node["nodeKey"] == "capture_payment")
    for table, tamper, restore, kind in [
        ("kernel_ledger_accounts", f"UPDATE kernel_ledger_accounts SET balance_minor=balance_minor+1 WHERE tenant=:'shop' AND id='{account}';",
         f"UPDATE kernel_ledger_accounts SET balance_minor=balance_minor-1 WHERE tenant=:'shop' AND id='{account}';", "ledger_account"),
        ("kernel_obligations", f"UPDATE kernel_obligations SET state='satisfied' WHERE tenant=:'shop' AND id='{obligation}';",
         f"UPDATE kernel_obligations SET state='ready' WHERE tenant=:'shop' AND id='{obligation}';", "obligation"),
    ]:
        database(tenant, tamper)
        assert differences(rebuild(tenant)).keys() == {table}
        broken = kernel.read("?verify=replay")["replay"]
        assert not broken["matches"] and [d["entityKind"] for d in broken["differences"]] == [kind], broken
        database(tenant, restore)
    assert not differences(rebuild(tenant)) and kernel.read("?verify=replay")["replay"]["matches"]
    check(f"K9 {rows} kernel rows of the shop rebuilt from history into empty tables equal the stored rows; a changed balance or state is found")


CLAIMED = {
    "kernelAgreementId": "kernel_agreements",
    "kernelAttestationId": "kernel_attestations",
    "kernelObligationId": "kernel_obligations",
    "kernelLedgerTxId": "kernel_ledger_transactions",
    "kernelLedgerTxIds": "kernel_ledger_transactions",
    "kernelAllocationId": "kernel_allocations",
    "kernelPoolId": "kernel_resource_pools",
}


def verify_authority(tenant):
    """Every write of this run that answered `kernel` names rows that exist; a write for an unknown order never says it."""
    claims, unbacked = set(), set()
    for path, body, answer in answers:
        operation = path.rpartition("/api/merchant/commerce/")[2]
        named = {(CLAIMED[field], row) for field, value in answer.items() if field in CLAIMED and value for row in (value if isinstance(value, list) else [value])}
        if answer["authority"] == "kernel":
            assert named, f"{operation} claims the kernel without naming a row: {answer}"
            claims |= named
        else:
            assert not any(table != "kernel_agreements" for table, _ in named), (operation, answer)
        if body.get("orderId") == "ord-mess-1":
            assert answer["authority"] == "projection_only_no_kernel_agreement", (operation, answer)
            unbacked.add(operation)
    assert {"entitlements", "rentals", "splits", "splits/release", "splits/refund", "reconcile"} == unbacked, unbacked
    for table in sorted(set(CLAIMED.values())):
        wanted = sorted(row for kind, row in claims if kind == table)
        found = json.loads(database(tenant, f"SELECT coalesce(json_agg(id ORDER BY id COLLATE \"C\"), '[]') FROM {table} WHERE tenant=:'shop' AND id = ANY(ARRAY(SELECT jsonb_array_elements_text($j${json.dumps(wanted)}$j$::jsonb)));"))
        assert wanted and wanted == found, (table, set(wanted) - set(found))
    check(f"K10 {len(claims)} kernel rows named by {len(answers)} answers exist; writes for an unknown order do not claim the kernel")


def publish_composition(auth, root, version, profiles):
    """Reviews and publishes one business model composed of built-in profiles, as Studio does."""
    body = {
        "rootId": root,
        "versionReq": "=" + version,
        "definitions": [],
        "composeProfiles": [{"id": p, "version": "1.0.0"} for p in profiles],
    }
    path = "/api/merchant/commerce/models/compile"
    preview = req(path, {**body, "previewOnly": True}, headers=auth)
    return req(path, {**body, "reviewedDigest": preview["reviewedDigest"]}, headers=auth)


def check_active_business_models(auth, tenant, other_auth, suffix):
    """The models a shop runs are revisioned settings that every member reads, whatever the member may change."""
    settings, active = "/api/merchant/commerce", "/api/merchant/commerce/models/active"

    def activate(models, current=None, expected=200, headers=auth):
        current = current or req(settings, headers=headers)
        data = {**current["data"], "activeBusinessModels": models}
        return req(settings, {**current, "data": data}, headers=headers, method="PUT", expected=expected)

    def commitments(headers):
        answer = req(active, headers=headers)
        assert answer["unresolved"] == [], answer
        return {
            f"{m['id']}@{m['version']}": sorted(line["commitment"] for line in m["offerPlan"]["lines"])
            for m in answer["models"]
        }

    role = "p03_catalogue"
    req(
        f"/api/workspace/roles/{role}",
        {"revision": 0, "data": {"name": {"en-GB": role}, "permissions": ["catalog.read"], "active": True}},
        headers=auth,
        method="PUT",
    )
    invitation = req(
        "/api/workspace/invitations", {"role": role, "email": f"p03-member-{suffix}@example.test"}, headers=auth
    )
    member = req(
        "/api/auth/accept",
        {
            "name": "P0.3 Member",
            "password": "Synthetic-p03-password-2026!",
            "invitationToken": invitation["token"],
        },
    )
    member_auth = {"x-tenant": tenant, "Authorization": "Bearer " + member["token"]}
    assert commitments(auth) == {} == commitments(member_auth)
    assert "activeBusinessModels" not in req(settings, headers=auth)["data"]

    root = f"fleet-{suffix}"
    publish_composition(auth, root, "1.0.0", ["rental", "usage-billing"])
    stale = req(settings, headers=auth)
    saved = activate([{"id": root, "version": "1.0.0"}, {"id": "physical-goods", "version": "1.0.0"}])
    assert saved["revision"] == stale["revision"] + 1
    expected = {f"{root}@1.0.0": ["loan_and_return", "meter_usage"], "physical-goods@1.0.0": ["deliver"]}
    # A second member with catalogue rights only reads the same models, in a session of its own.
    assert commitments(member_auth) == expected == commitments(auth)
    req(settings, headers=member_auth, expected=403)
    activate([], {"data": stale["data"], "revision": saved["revision"]}, expected=403, headers=member_auth)
    conflict = activate([], stale, expected=409)
    assert "Configuration changed" in conflict["errors"][0]["detail"], conflict
    assert commitments(member_auth) == expected

    # Only published versions activate; a later version changes nothing until the shop switches to it.
    for unknown in ({"id": "no-such-model", "version": "1.0.0"}, {"id": root, "version": "2.0.0"},
                    {"id": "rental", "version": "9.0.0"}):
        refused = activate([unknown], expected=409)
        assert "is not published in this shop" in refused["errors"][0]["detail"], refused
    activate([{"id": root, "version": "1.0.0"}, {"id": root, "version": "1.0.0"}], expected=400)
    publish_composition(auth, root, "2.0.0", ["rental", "marketplace"])
    assert commitments(auth) == expected
    activate([{"id": root, "version": "2.0.0"}])
    assert commitments(member_auth) == {f"{root}@2.0.0": ["deliver", "loan_and_return", "split_settlement"]}

    # Another shop neither sees nor activates this shop's model.
    assert commitments(other_auth) == {}
    activate([{"id": root, "version": "2.0.0"}], expected=409, headers=other_auth)
    activate([])
    assert commitments(member_auth) == {}
    assert "activeBusinessModels" not in req(settings, headers=auth)["data"]
    req(active, headers={"x-tenant": tenant}, expected=401)
    check("Active business models persist as revisioned settings, resolve pinned versions and reach every member")


def register_customer(shop, email, address):
    """A signed-in customer's request headers."""
    made = req(
        "/store-api/account/register",
        {"name": address["name"], "firstName": address["firstName"], "lastName": address["lastName"], "email": email,
         "password": "Synthetic-p03-password-2026!", "billingAddress": address, "shippingAddress": address},
        headers=shop,
    )
    return {**shop, "x-customer-token": made["customerToken"]}


def place_order(shopper, items, email, address, key):
    """Cart, consent, address and order of one shopper; returns the shopper's cart headers, the cart and the order."""
    cart = req("/store-api/checkout/cart", {}, headers=shopper)
    buyer = {**shopper, "sw-context-token": cart["token"]}
    policy = req("/store-api/legal", headers=buyer)
    req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=buyer, method="PUT")
    cart = req("/store-api/checkout/cart/line-item", {"items": items}, headers=buyer)
    chosen = {**cart["checkout"], "customerEmail": email, "address": address, "billingAddress": address}
    cart = req("/store-api/checkout/context", {"revision": cart["revision"], "checkout": chosen}, headers=buyer, method="PUT")
    order = req("/store-api/checkout/order", {}, headers={
        **buyer, "Idempotency-Key": key, "x-commerce-cart-revision": str(cart["revision"]),
        "x-commerce-total-minor": str(int(Decimal(str(cart["price"]["totalPrice"])) * 100)), "x-commerce-currency": "EUR"})
    return buyer, cart, order


def check_entitlement_access(public, other_shop, auth, guest, other_guest, cart, order, items, address, suffix):
    """Access rights are read by their owner, by the holder of the cart token and by the merchant; everyone else gets the answer for an unknown ID."""
    def read(holder, headers, expected=200):
        return req(f"/store-api/commerce/entitlements/{holder}", headers=headers, expected=expected)

    def ids(answer):
        return [e["id"] for e in answer["entitlements"]]

    unknown = uuid.uuid4().hex
    # A guest proves the cart, or the order placed from it, with the cart token
    owned = ids(read(cart["id"], guest))
    assert len(owned) == 1 and ids(read(order["id"], guest)) == owned
    for holder in (cart["id"], order["id"]):
        assert read(holder, other_guest, 404) == read(unknown, other_guest, 404)
        read(holder, public, 401)
        read(holder, {**guest, **other_shop}, 404)
    # A signed-in customer reads the own holder ID and own orders
    email = f"holder-{suffix}@example.test"
    customer = register_customer(public, email, address)
    bought, own_cart, own_order = place_order(customer, items, email, address, f"holder-{suffix}")
    rows = read(own_order["id"], customer)["entitlements"]
    account = rows[0]["holderId"]
    assert len(rows) == 1 and account != own_order["id"], rows
    assert read(account, customer)["entitlements"] == rows and read(own_cart["id"], bought)["entitlements"] == rows
    # Another customer, a guest and a customer of another shop learn nothing, not even that the ID exists
    stranger = register_customer(public, f"stranger-{suffix}@example.test", address)
    elsewhere = register_customer(other_shop, email, address)
    for holder in (account, own_order["id"], own_cart["id"], order["id"], cart["id"]):
        assert read(holder, stranger, 404) == read(unknown, stranger, 404)
        assert read(holder, other_guest, 404) == read(unknown, other_guest, 404)
        read(holder, elsewhere, 404)
        read(holder, {**elsewhere, **public}, 401)
        read(holder, public, 401)
    assert read(account, auth)["entitlements"] == rows
    check("Entitlements are read by the signed-in owner, the cart token holder and the merchant only")


def main():
    suffix = uuid.uuid4().hex[:10]
    ws = req(
        "/api/auth/register",
        {
            "workspaceId": f"p03-{suffix}",
            "workspaceName": "P0.3 Modular Test",
            "name": "P0.3 Owner",
            "email": f"p03-{suffix}@example.test",
            "password": "Synthetic-p03-password-2026!",
        },
    )
    tenant = ws["workspace"]
    auth = {"x-tenant": tenant, "Authorization": "Bearer " + ws["token"]}
    public = {"x-tenant": tenant}
    other_ws = req(
        "/api/auth/register",
        {
            "workspaceId": f"p03-other-{suffix}",
            "workspaceName": "Foreign Tenant",
            "name": "Foreign Owner",
            "email": f"foreign-{suffix}@example.test",
            "password": "Synthetic-p03-password-2026!",
        },
    )
    other_auth = {"x-tenant": other_ws["workspace"], "Authorization": "Bearer " + other_ws["token"]}

    # Unauthorized guard check
    req("/api/merchant/commerce/release/status", headers=public, expected=401)
    check("RBAC denies unauthenticated access to modular commerce admin endpoints")

    check_active_business_models(auth, tenant, other_auth, suffix)

    # 1. N05 & N06: Recursive Model Compilation & Agreement Version Pinning in PostgreSQL
    base_sub = {
        "id": "recurring-access",
        "version": "1.0.0",
        "parameters": {
            "period": {"valueType": "string", "unit": "calendar_period", "required": True}
        },
        "entries": [
            {
                "kind": "capability",
                "entryId": "entitlement",
                "capability": "orders.fulfilment",
                "version": "^1.0.0",
            }
        ],
        "exports": ["entitlement"],
    }
    bundle_a = {
        "id": "messdienst-bundle",
        "version": "1.0.0",
        "parameters": {},
        "entries": [
            {
                "kind": "sub_model",
                "instanceId": "monthly",
                "modelId": "recurring-access",
                "version": "^1.0.0",
                "bindings": {"period": "month"},
            },
            {
                "kind": "sub_model",
                "instanceId": "archive",
                "modelId": "recurring-access",
                "version": "^1.0.0",
                "bindings": {"period": "year"},
            },
        ],
        "exports": ["monthly::entitlement"],
    }
    bundle_b = {**bundle_a, "entries": list(reversed(bundle_a["entries"]))}
    comp_a = req(
        "/api/merchant/commerce/models/compile",
        {"rootId": "messdienst-bundle", "versionReq": "^1.0.0", "definitions": [base_sub, bundle_a]},
        headers=auth,
    )
    comp_b = req(
        "/api/merchant/commerce/models/compile",
        {"rootId": "messdienst-bundle", "versionReq": "^1.0.0", "definitions": [base_sub, bundle_b]},
        headers=auth,
    )
    assert comp_a["digest"] == comp_b["digest"]
    assert "monthly::entitlement" in comp_a["entries"] and "archive::entitlement" in comp_a["entries"]

    # Cyclic composition fails cleanly
    cyc_a = {
        "id": "cyc-a",
        "version": "1.0.0",
        "parameters": {},
        "entries": [{"kind": "sub_model", "instanceId": "b", "modelId": "cyc-b", "version": "^1.0.0", "bindings": {}}],
        "exports": [],
    }
    cyc_b = {
        "id": "cyc-b",
        "version": "1.0.0",
        "parameters": {},
        "entries": [{"kind": "sub_model", "instanceId": "a", "modelId": "cyc-a", "version": "^1.0.0", "bindings": {}}],
        "exports": [],
    }
    req(
        "/api/merchant/commerce/models/compile",
        {"rootId": "cyc-a", "definitions": [cyc_a, cyc_b]},
        headers=auth,
        expected=400,
    )

    # Bind open agreement on pricing@1.0.0, upgrade new agreement to pricing@2.0.0
    agr1 = req(
        "/api/merchant/commerce/agreements",
        {
            "agreementId": "agr-v1",
            "modelId": "messdienst-bundle",
            "modelVersion": "1.0.0",
            "compiledDigest": comp_a["digest"],
            "providers": {"pricing": "1.0.0"},
            "obligations": ["ob-1"],
            "openObligations": 1,
        },
        headers=auth,
    )
    # Negative control: cannot bind an uncompiled version (2.0.0) with 1.0.0 digest
    req(
        "/api/merchant/commerce/agreements",
        {
            "agreementId": "agr-uncompiled-v2",
            "modelId": "messdienst-bundle",
            "modelVersion": "2.0.0",
            "compiledDigest": comp_a["digest"],
            "providers": {"pricing": "2.0.0"},
            "obligations": ["ob-2"],
            "openObligations": 1,
        },
        headers=auth,
        expected=409,
    )
    # An agreement may carry the shop's own name, such as that of a meter; contact data is no name.
    named = {
        "modelId": "messdienst-bundle",
        "modelVersion": "1.0.0",
        "compiledDigest": comp_a["digest"],
        "obligations": ["ob-1"],
        "openObligations": 1,
    }
    own = req("/api/merchant/commerce/agreements", {**named, "agreementId": "Zähler 4711"}, headers=auth)
    assert own["authority"] == "kernel", own
    req("/api/merchant/commerce/agreements", {**named, "agreementId": "buyer@example.test"}, headers=auth, expected=400)
    # Compile version 2.0.0 explicitly before binding agr-v2
    bundle_v2 = {**bundle_a, "version": "2.0.0"}
    comp_v2 = req(
        "/api/merchant/commerce/models/compile",
        {"rootId": "messdienst-bundle", "versionReq": "=2.0.0", "definitions": [base_sub, bundle_v2]},
        headers=auth,
    )
    assert comp_v2["digest"] != comp_a["digest"]
    req(
        "/api/merchant/commerce/agreements",
        {
            "agreementId": "agr-v2",
            "modelId": "messdienst-bundle",
            "modelVersion": "2.0.0",
            "compiledDigest": comp_v2["digest"],
            "providers": {"pricing": "2.0.0"},
            "obligations": ["ob-2"],
            "openObligations": 1,
        },
        headers=auth,
    )
    req(
        "/api/merchant/commerce/agreements/retire-check",
        {"provider": "pricing", "version": "1.0.0"},
        headers=auth,
        expected=409,
    )
    # Cross-tenant isolation: other tenant cannot see agr-v1
    req("/api/merchant/commerce/agreements/agr-v1", headers=other_auth, expected=404)
    # Settle agr-v1 -> pricing@1.0.0 can retire while pricing@2.0.0 stays blocked
    req(
        "/api/merchant/commerce/agreements/settle",
        {"agreementId": "agr-v1", "revision": agr1["revision"]},
        headers=auth,
    )
    req(
        "/api/merchant/commerce/agreements/retire-check",
        {"provider": "pricing", "version": "1.0.0"},
        headers=auth,
    )
    req(
        "/api/merchant/commerce/agreements/retire-check",
        {"provider": "pricing", "version": "2.0.0"},
        headers=auth,
        expected=409,
    )
    check("N05/N06 recursive model compilation, cycle rejection, PostgreSQL version pinning and retirement gates")

    # 2. B03 Concurrency against real PostgreSQL: 6 parallel reservation threads for capacity=2
    req(
        "/api/merchant/commerce/capacity/pools",
        {"resourceKey": "sensor-kit", "totalCapacity": 2, "unit": "device"},
        headers=auth,
    )

    def try_reserve(i):
        r = urllib.request.Request(
            BASE + "/api/merchant/commerce/capacity/reserve",
            data=json.dumps(
                {
                    "id": f"alloc-{i}",
                    "resourceKey": "sensor-kit",
                    "orderId": "ord-conc",
                    "startsAt": 1000,
                    "endsAt": 2000,
                    "quantity": 1,
                }
            ).encode(),
            headers={"Content-Type": "application/json", **auth},
            method="POST",
        )
        try:
            with urllib.request.urlopen(r, timeout=30) as resp:
                return resp.status
        except urllib.error.HTTPError as e:
            return e.code

    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(try_reserve, range(6)))
    assert results.count(200) == 2 and results.count(409) == 4, results
    # Adjacent window [2000, 3000) has full capacity 2
    req(
        "/api/merchant/commerce/capacity/reserve",
        {
            "id": "alloc-adj",
            "resourceKey": "sensor-kit",
            "orderId": "ord-adj",
            "startsAt": 2000,
            "endsAt": 3000,
            "quantity": 2,
        },
        headers=auth,
    )
    check("B03 PostgreSQL FOR UPDATE prevents concurrent window overbooking (6 threads -> exact 2 admitted)")
    # A shopper books a window for the cart. Naming an order is the merchant's action and leaves no booking behind.
    window = {"resourceKey": "sensor-kit", "startsAt": 3000, "endsAt": 4000, "quantity": 1}
    req("/store-api/commerce/capacity/reserve", {**window, "id": "shopper-named", "orderId": "ord-adj"}, headers=public, expected=400)
    held = req("/store-api/commerce/capacity/reserve", {**window, "quantity": 2}, headers=public)
    assert held["orderId"] is None and "kernelAgreementId" not in held, held
    check("A shopper books windows for the cart only, never for an existing order")

    # 3. C01 & C03 Entitlements + Subscription Cycle Directives
    ent = req(
        "/api/merchant/commerce/entitlements",
        {
            "id": "ent-mess-1",
            "orderId": "ord-mess-1",
            "subjectId": "analytics-pro",
            "holderId": "ord-mess-1",
            "paid": False,
            "maxUses": 2,
        },
        headers=auth,
    )
    assert ent["state"] == "pending"
    # Cycle paid activates/renews
    cy1 = req(
        "/api/merchant/commerce/entitlements/cycle",
        {
            "entitlementId": "ent-mess-1",
            "revision": ent["revision"],
            "subscriptionStatus": "active",
            "cycleOutcome": "paid",
            "newValidUntil": 4102444800,
        },
        headers=auth,
    )
    ent = cy1["entitlement"]
    assert ent["state"] == "active"
    # Redeem twice succeeds, third hits quota (409)
    ent = req(
        "/api/merchant/commerce/entitlements/transition",
        {"id": "ent-mess-1", "action": "redeem", "revision": ent["revision"]},
        headers=auth,
    )
    ent = req(
        "/api/merchant/commerce/entitlements/transition",
        {"id": "ent-mess-1", "action": "redeem", "revision": ent["revision"]},
        headers=auth,
    )
    req(
        "/api/merchant/commerce/entitlements/transition",
        {"id": "ent-mess-1", "action": "redeem", "revision": ent["revision"]},
        headers=auth,
        expected=409,
    )
    # A merchant with orders.read reads any holder of the own shop; without a credential nobody reads one
    holder = "/store-api/commerce/entitlements/ord-mess-1"
    listed_own = req(holder, headers=auth)
    assert len(listed_own["entitlements"]) == 1 and listed_own["entitlements"][0]["usedCount"] == 2
    assert req(holder, headers=other_auth)["entitlements"] == []
    req(holder, headers={**other_auth, "x-tenant": tenant}, expected=(401, 403))
    key = req("/api/workspace/integrations", {"name": "catalog", "permissions": ["catalog.read"], "expiresInDays": 1}, headers=auth)["key"]
    req(holder, headers={"x-tenant": tenant, "Authorization": "Bearer " + key}, expected=403)
    req(holder, headers=public, expected=401)
    # Declined payment suspends; cancelled revokes
    cy2 = req(
        "/api/merchant/commerce/entitlements/cycle",
        {
            "entitlementId": "ent-mess-1",
            "revision": ent["revision"],
            "subscriptionStatus": "active",
            "cycleOutcome": "declined",
        },
        headers=auth,
    )
    ent = cy2["entitlement"]
    assert ent["state"] == "suspended"
    check("C01/C03 PostgreSQL entitlement quota, tenant-scoped read and subscription cycle directives")

    # 4. C02 Rental Handover, Return & Atomic Capacity Release
    # First get an allocated window id for sensor-kit [1000, 2000)
    allocs = req("/api/merchant/commerce/capacity/sensor-kit", headers=auth)["allocations"]
    held_id = next(a["id"] for a in allocs if a["startsAt"] == 1000 and a["state"] == "committed")
    rental = req(
        "/api/merchant/commerce/rentals",
        {
            "id": "rent-1",
            "orderId": "ord-mess-1",
            "resourceKey": "sensor-kit",
            "allocationId": held_id,
            "depositMinor": 5000,
        },
        headers=auth,
    )
    # Cannot return before handover
    req(
        "/api/merchant/commerce/rentals/transition",
        {"id": "rent-1", "action": "return_clean", "revision": rental["revision"]},
        headers=auth,
        expected=409,
    )
    rental = req(
        "/api/merchant/commerce/rentals/transition",
        {"id": "rent-1", "action": "handover", "revision": rental["revision"]},
        headers=auth,
    )["rental"]
    # Excessive damage claim rejected
    req(
        "/api/merchant/commerce/rentals/transition",
        {"id": "rent-1", "action": "claim_damage", "revision": rental["revision"], "damageMinor": 6000},
        headers=auth,
        expected=400,
    )
    ret = req(
        "/api/merchant/commerce/rentals/transition",
        {"id": "rent-1", "action": "return_clean", "revision": rental["revision"]},
        headers=auth,
    )
    assert ret["capacityReleased"] is True
    rental = req(
        "/api/merchant/commerce/rentals/transition",
        {"id": "rent-1", "action": "close", "revision": ret["rental"]["revision"]},
        headers=auth,
    )["rental"]
    assert rental["state"] == "closed"
    # Slot freed -> new reservation succeeds
    req(
        "/api/merchant/commerce/capacity/reserve",
        {
            "id": "alloc-rebooked",
            "resourceKey": "sensor-kit",
            "orderId": "ord-next",
            "startsAt": 1000,
            "endsAt": 2000,
            "quantity": 1,
        },
        headers=auth,
    )
    check("C02 rental handover, damage cap, clean return and atomic capacity release in PostgreSQL")

    # 5. C04 & C05 Metered Usage Idempotency & Tariff Rating (Messdienst)
    def send_dup(_):
        return req(
            "/api/merchant/commerce/metering/record",
            {
                "subscriptionId": "sub-mess-1",
                "externalEventId": "evt-m1",
                "source": "sensor-gw-01",
                "meterUnit": "reading",
                "quantity": 800,
                "periodKey": "2026-12",
            },
            headers=auth,
        )

    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        dup_res = list(pool.map(send_dup, range(4)))
    assert sum(1 for r in dup_res if r["acceptedAsNew"]) == 1
    assert dup_res[-1]["periodTotalUnits"] == 800

    r2 = req(
        "/api/merchant/commerce/metering/record",
        {
            "subscriptionId": "sub-mess-1",
            "externalEventId": "evt-m2",
            "source": "sensor-gw-01",
            "meterUnit": "reading",
            "quantity": 500,
            "periodKey": "2026-12",
        },
        headers=auth,
    )
    assert r2["periodTotalUnits"] == 1300
    rate = "/api/merchant/commerce/metering/rate"
    period = {"subscriptionId": "sub-mess-1", "periodKey": "2026-12"}
    # Nobody has agreed on a price for these readings yet.
    req(rate, period, headers=auth, expected=409)
    messdienst = {"unit": "reading", "baseMinor": 2900, "includedUnits": 1000, "minorPerUnit": 2}
    published = publish_tariff(req, auth, "messdienst-plan", messdienst)
    bind(req, auth, "sub-mess-1", "messdienst-plan", published)
    rated = req(rate, period, headers=auth)
    assert rated["totalUnits"] == 1300
    assert rated["rated"] == {
        "key": "usage-billing:usage-meter",
        "unit": "reading",
        "units": 1300,
        "baseMinor": 2900,
        "includedUnits": 1000,
        "billableUnits": 300,
        "overageMinor": 600,
        "taxMinor": 0,
        "totalMinor": 3500,
    }, rated
    # The tariff prices readings, so usage in another unit has no price.
    bind(req, auth, "sub-mess-2", "messdienst-plan", published)
    req("/api/merchant/commerce/metering/record", {"subscriptionId": "sub-mess-2", "externalEventId": "evt-k1", "source": "sensor-gw-02", "meterUnit": "kwh", "quantity": 5, "periodKey": "2026-12"}, headers=auth)
    req(rate, {**period, "subscriptionId": "sub-mess-2"}, headers=auth, expected=409)
    check("C04/C05 concurrent metered usage idempotency and exact Messdienst tariff rating in PostgreSQL")

    # 6. C08 & C09 Multi-Provider Settlement Splits, Verified Payout Gate & Cent-Exact Refund
    split = req(
        "/api/merchant/commerce/splits",
        {
            "orderId": "ord-mess-1",
            "split": {
                "currency": "EUR",
                "currencyScale": 2,
                "grossMinor": 10000,
                "shares": [
                    {
                        "partyId": "seller-a",
                        "role": "executor",
                        "obligationId": "ob-dev",
                        "shareMinor": 7500,
                        "providerVerified": True,
                    },
                    {
                        "partyId": "platform",
                        "role": "commission",
                        "obligationId": "ob-fee",
                        "shareMinor": 1500,
                        "providerVerified": True,
                    },
                    {
                        "partyId": "installer-b",
                        "role": "service",
                        "obligationId": "ob-svc",
                        "shareMinor": 1000,
                        "providerVerified": False,
                    },
                ],
            },
        },
        headers=auth,
    )
    # The server decides: without a connected payout provider no share is paid, whatever the caller said about it.
    assert [share["providerVerified"] for share in split["shares"]] == [False] * 3, split
    for party in ("installer-b", "seller-a"):
        req(
            "/api/merchant/commerce/splits/release",
            {"orderId": "ord-mess-1", "partyId": party, "revision": split["revision"]},
            headers=auth,
            expected=409,
        )
    business_records.connect_payout_provider(database, tenant)
    rel = req(
        "/api/merchant/commerce/splits/release",
        {"orderId": "ord-mess-1", "partyId": "seller-a", "revision": split["revision"]},
        headers=auth,
    )
    assert rel["releasedMinor"] == 7500
    # Duplicate release blocked
    req(
        "/api/merchant/commerce/splits/release",
        {"orderId": "ord-mess-1", "partyId": "seller-a", "revision": split["revision"] + 1},
        headers=auth,
        expected=409,
    )
    refund = req(
        "/api/merchant/commerce/splits/refund",
        {"orderId": "ord-mess-1", "refundMinor": 3333, "revision": split["revision"] + 1},
        headers=auth,
    )
    assert sum(p[1] for p in refund["parts"]) == 3333
    check("C08/C09 PostgreSQL multi-provider split, verified payout gate, double-release block and cent-exact refund")

    # 7. C10 Live Reconciliation across PostgreSQL state
    rec_open = req(
        "/api/merchant/commerce/reconcile",
        {"orderId": "ord-mess-1", "openBalanceMinor": 600},
        headers=auth,
    )
    assert rec_open["settled"] is False and rec_open["openObligations"] == 1
    assert any(a["action"] == "payments.capture_or_settle" for a in rec_open["nextActions"])
    # Revoke suspended entitlement -> 0 open obligations; balance 0 -> settled
    req(
        "/api/merchant/commerce/entitlements/transition",
        {"id": "ent-mess-1", "action": "revoke", "revision": ent["revision"]},
        headers=auth,
    )
    rec_closed = req(
        "/api/merchant/commerce/reconcile",
        {"orderId": "ord-mess-1", "openBalanceMinor": 0},
        headers=auth,
    )
    assert rec_closed["settled"] is True and rec_closed["nextActions"] == []
    check("C10 cross-model PostgreSQL reconciliation closes cleanly when obligations and money settle")

    # 8. Live server endpoints for profiles, TaskSpecs, tool discovery, design, handover and release status
    offers = Offers()
    for prof in ["physical-goods", "digital-access", "rental", "subscription", "usage-billing", "combined-messdienst"]:
        for ch in ["agent", "storefront", "admin"]:
            offers.check(req(f"/api/merchant/commerce/tasks/{prof}/{ch}", headers=auth), prof, ch)
        sf = req(f"/store-api/commerce/tasks/{prof}", headers=public)
        assert sf["requiresAiSession"] is False and sf["preservesHostChrome"] is True
    tools = req("/api/merchant/commerce/tools/discover?q=orders", headers=auth)
    assert len(tools["tools"]) > 0
    dp = req(
        "/api/merchant/commerce/design/plan",
        {"profileId": "combined-messdienst", "brandName": "NordMess"},
        headers=auth,
    )
    assert len(dp["directions"]) == 3
    status = req("/api/merchant/commerce/release/status", headers=auth, expected=(200, 409))
    assert status["templatesCount"] == 8 and status["operationsCount"] >= 246
    assert status["release"]["status"] in ("Verified", "Unverified", "Blocked"), status["release"]
    check("Live HTTP endpoints for profiles, TaskSpec channels, tool discovery, design plan and release status")

    # 9. Mixed-Model Checkout: Physical + Digital Entitlement + Capacity Booking + Rental in ONE Cart -> ONE Order
    phys_sku, ent_sku, cap_sku, rent_sku = (str(uuid.uuid4()) for _ in range(4))
    for sku, label in [
        (phys_sku, "Mixed Physical Sensor"),
        (ent_sku, "Mixed Digital Analytics Pass"),
        (cap_sku, "Mixed Capacity Booking Slot"),
        (rent_sku, "Mixed Rental Sensor Gear"),
    ]:
        req(
            "/api/merchant/products",
            {
                "id": sku,
                "revision": 0,
                "catalog": {"active": True, "parentId": None, "productNumber": f"MIX-{sku[:8]}", "options": {}, "categoryIds": []},
                "commerce": {"price": 25.0, "taxRate": 19, "stock": 5, "minPurchase": 1, "purchaseSteps": 1, "maxPurchase": None, "deliveryDays": 2, "listPrice": None, "advancedPrices": [], "media": [], "properties": {}},
                "extra": {},
                "translations": {"en": {"name": label, "description": "Mixed offer line SKU"}},
            },
            headers=auth,
        )
    cap_room_id = f"cap-room-{suffix}"
    req("/api/merchant/commerce/capacity/pools", {"resourceKey": cap_room_id, "totalCapacity": 1, "unit": "slot"}, headers=auth)

    cart = req("/store-api/checkout/cart", {}, headers=public)
    buyer = {**public, "sw-context-token": cart["token"]}
    policy = req("/store-api/legal", headers=buyer)
    req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=buyer, method="PUT")

    mixed_items = [
        {
            "referencedId": phys_sku,
            "quantity": 1,
            "offer": {
                "lineId": "line-phys",
                "offerId": "mix-offer",
                "offerVersion": 1,
                "subject": {"tenant": tenant, "source": "catalog", "resourceType": "product", "id": phys_sku, "version": "1"},
                "commitment": {"kind": "deliver"},
                "charge": {"kind": "once"},
            },
        },
        {
            "referencedId": ent_sku,
            "quantity": 1,
            "offer": {
                "lineId": "line-ent",
                "offerId": "mix-offer",
                "offerVersion": 1,
                "subject": {"tenant": tenant, "source": "app:course", "resourceType": "access", "id": f"pass-{suffix}", "version": "1"},
                "commitment": {"kind": "grant_access"},
                "charge": {"kind": "once"},
            },
        },
        {
            "referencedId": cap_sku,
            "quantity": 1,
            "offer": {
                "lineId": "line-cap",
                "offerId": "mix-offer",
                "offerVersion": 1,
                "subject": {"tenant": tenant, "source": "inventory", "resourceType": "room", "id": cap_room_id, "version": "1"},
                "commitment": {"kind": "reserve_window"},
                "charge": {"kind": "once"},
                "term": {"startEpochSecs": 5000, "endEpochSecs": 6000},
            },
        },
        {
            "referencedId": rent_sku,
            "quantity": 1,
            "offer": {
                "lineId": "line-rent",
                "offerId": "mix-offer",
                "offerVersion": 1,
                "subject": {"tenant": tenant, "source": "inventory", "resourceType": "gear", "id": f"gear-{suffix}", "version": "1"},
                "commitment": {"kind": "loan_and_return"},
                "charge": {"kind": "once"},
                "term": {"startEpochSecs": 5000, "endEpochSecs": 6000},
            },
        },
    ]
    cart = req("/store-api/checkout/cart/line-item", {"items": mixed_items}, headers=buyer)
    addr = {"name": "Mixed Buyer", "firstName": "Mixed", "lastName": "Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    sel = {**cart["checkout"], "customerEmail": f"mixed-{suffix}@example.test", "address": addr, "billingAddress": addr}
    cart = req("/store-api/checkout/context", {"revision": cart["revision"], "checkout": sel}, headers=buyer, method="PUT")
    total_minor = str(int(Decimal(str(cart["price"]["totalPrice"])) * 100))
    order = req(
        "/store-api/checkout/order",
        {},
        headers={
            **buyer,
            "Idempotency-Key": f"mixed-order-{suffix}",
            "x-commerce-cart-revision": str(cart["revision"]),
            "x-commerce-total-minor": total_minor,
            "x-commerce-currency": "EUR",
        },
    )
    assert order.get("modularCommerce", {}).get("agreementId") == f"agr_{order['id']}", order
    kinds = {r["kind"] for r in order["modularCommerce"]["records"]}
    assert kinds == {"entitlement", "capacity_allocation", "rental"}, kinds
    # Capacity reservation inside PostgreSQL prevents a second overlapping checkout
    cart2 = req("/store-api/checkout/cart", {}, headers=public)
    b2 = {**public, "sw-context-token": cart2["token"]}
    req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=b2, method="PUT")
    cart2 = req("/store-api/checkout/cart/line-item", {"items": [mixed_items[2]]}, headers=b2)
    cart2 = req("/store-api/checkout/context", {"revision": cart2["revision"], "checkout": {**cart2["checkout"], "customerEmail": f"b2-{suffix}@example.test", "address": addr, "billingAddress": addr}}, headers=b2, method="PUT")
    req(
        "/store-api/checkout/order",
        {},
        headers={
            **b2,
            "Idempotency-Key": f"mixed-overlap-{suffix}",
            "x-commerce-cart-revision": str(cart2["revision"]),
            "x-commerce-total-minor": str(int(Decimal(str(cart2["price"]["totalPrice"])) * 100)),
            "x-commerce-currency": "EUR",
        },
        expected=409,
    )
    check_entitlement_access(public, {"x-tenant": other_ws["workspace"]}, auth, buyer, b2, cart, order, [mixed_items[1]], addr, suffix)
    # Reconcile mixed order reads PostgreSQL rental + entitlement obligations
    rec_mixed = req("/api/merchant/commerce/reconcile", {"orderId": order["id"], "openBalanceMinor": 0}, headers=auth)
    assert rec_mixed["openObligations"] == 2 and rec_mixed["settled"] is False, rec_mixed
    check("Mixed-model /store-api/checkout/order persists entitlement + rental + capacity allocation + agreement in one ACID transaction")

    # Shoppers read exactly the pool they name: no other pool's numbers, no order and no reservation IDs
    seen = req(f"/store-api/commerce/capacity/{cap_room_id}", headers=public)
    assert seen["pool"] == {"resourceKey": cap_room_id, "totalCapacity": 1, "unit": "slot"}, seen
    assert len(seen["allocations"]) == 1 and set(seen["allocations"][0]) == {"startsAt", "endsAt", "quantity"}, seen
    booked = next(a for a in req(f"/api/merchant/commerce/capacity/{cap_room_id}", headers=auth)["allocations"] if a["orderId"] == order["id"])
    assert (booked["startsAt"], booked["endsAt"]) == (seen["allocations"][0]["startsAt"], seen["allocations"][0]["endsAt"])
    assert req("/store-api/commerce/capacity/no-such-pool", headers=public) == {"resourceKey": "no-such-pool", "pool": None, "allocations": []}
    foreign_public = {"x-tenant": other_ws["workspace"]}
    assert req(f"/store-api/commerce/capacity/{cap_room_id}", headers=foreign_public)["pool"] is None
    check("Storefront capacity answers only for the named pool and never substitutes another or exposes orders")

    # A signed-in customer reads its own entitlements and usage; another customer, a guest and another shop see none of it
    def register(email, headers):
        reg = req("/store-api/account/register", {"name": "Own Reader", "email": email, "password": "Synthetic-p03-password-2026!"}, headers=headers)
        return {**headers, "x-customer-token": reg["customerToken"]}

    plan = f"course-plan-{suffix}"
    publish_tariff(
        req, auth, plan, {"unit": "kWh", "baseMinor": 500, "includedUnits": 100, "minorPerUnit": 3},
        others=[{"id": "digital-access", "version": "1.0.0", "products": {"digital-unlock": ent_sku}}], product=phys_sku,
    )
    composed = {"offerId": f"offer:{plan}@1.0.0", "offerVersion": 1}
    metered_line = {"referencedId": phys_sku, "quantity": 1, "offer": {
        **composed, "lineId": "usage-billing:usage-meter",
        "subject": {"tenant": tenant, "source": "orders", "resourceType": "meter", "id": "power", "version": "1"},
        "commitment": {"kind": "process_usage"},
        "charge": {"kind": "metered", "unit": "kWh", "included": 100, "timing": "arrears"}}}

    def buy_access(headers, session, email, key, subject):
        made = req("/store-api/checkout/cart", {"session": session}, headers=headers)
        own = {**headers, "sw-context-token": made["token"]}
        req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=own, method="PUT")
        offer = {**mixed_items[1]["offer"], "subject": {**mixed_items[1]["offer"]["subject"], "id": subject}}
        # The offer combines access with metered usage, and the shopper agrees to its published tariff.
        offer.update(composed, lineId="digital-access:digital-unlock")
        made = req("/store-api/checkout/cart/line-item", {"items": [{**mixed_items[1], "offer": offer}, metered_line]}, headers=own)
        made = req("/store-api/checkout/context", {"revision": made["revision"], "checkout": {**made["checkout"], "customerEmail": email, "address": addr, "billingAddress": addr}}, headers=own, method="PUT")
        return req(
            "/store-api/checkout/order",
            {},
            headers={
                **own,
                "Idempotency-Key": f"{key}-{suffix}",
                "x-commerce-cart-revision": str(made["revision"]),
                "x-commerce-total-minor": str(int(Decimal(str(made["price"]["totalPrice"])) * 100)),
                "x-commerce-currency": "EUR",
            },
        )

    first, second = (register(f"{who}-{suffix}@example.test", public) for who in ("first", "second"))
    first_order = buy_access(first, "first", f"first-{suffix}@example.test", "first", "first-course")
    second_order = buy_access(second, "second", f"second-{suffix}@example.test", "second", "second-course")
    first_id = first_order["orderCustomer"]["customerId"]
    assert first_id and first_id != second_order["orderCustomer"]["customerId"]
    # A guest names its own cart session and contact address; neither makes it another customer.
    guest_order = buy_access(public, first_id, f"first-{suffix}@example.test", "spoof", "guest-course")
    assert not guest_order["orderCustomer"].get("customerId"), guest_order["orderCustomer"]
    req("/api/merchant/commerce/entitlements", {"id": f"gift-{suffix}", "orderId": f"gift-{suffix}", "subjectId": "gift-course", "holderId": first_id, "paid": True, "maxUses": 3}, headers=auth)
    for meter, quantity, headers in [
        (first_order["id"], 120, auth),
        (f"checkout:order:{first_order['id']}", 7, auth),
        (second_order["id"], 999, auth),
        (first_order["id"], 555, other_auth),
    ]:
        req("/api/merchant/commerce/metering/record", {"subscriptionId": meter, "externalEventId": "own-1", "source": "meter", "meterUnit": "kWh", "quantity": quantity, "periodKey": "2026-12"}, headers=headers)
    req("/api/merchant/commerce/metering/rate", {"subscriptionId": first_order["id"], "periodKey": "2026-12"}, headers=auth)
    mine = req("/store-api/account/commerce", headers=first)
    assert {e["subjectId"] for e in mine["entitlements"]} == {"app:course:access:first-course", "gift-course"}, mine
    assert all("holderId" not in e for e in mine["entitlements"]), mine
    gift = next(e for e in mine["entitlements"] if e["subjectId"] == "gift-course")
    assert (gift["state"], gift["maxUses"], gift["usedCount"]) == ("active", 3, 0), gift
    assert {(u["reference"], u["periodKey"], u["unit"], u["consumed"], u["totalMinor"], u["currency"]) for u in mine["usage"]} == {
        (first_order["id"], "2026-12", "kWh", 7, None, None),
        (first_order["id"], "2026-12", "kWh", 120, 560, "EUR"),
    }, mine
    assert next(u for u in mine["usage"] if u["consumed"] == 120)["included"] == 100, mine
    theirs = req("/store-api/account/commerce", headers=second)
    assert [e["subjectId"] for e in theirs["entitlements"]] == ["app:course:access:second-course"], theirs
    assert [(u["reference"], u["consumed"]) for u in theirs["usage"]] == [(second_order["id"], 999)], theirs
    req("/store-api/account/commerce", headers=public, expected=401)
    req("/store-api/account/commerce", headers=auth, expected=401)
    req("/store-api/account/commerce", headers={**first, "x-tenant": other_ws["workspace"]}, expected=401)
    abroad = register(f"first-{suffix}@example.test", foreign_public)
    assert req("/store-api/account/commerce", headers=abroad) == {"entitlements": [], "usage": []}
    check("Signed-in customers read only their own entitlements and usage across customers, guests and shops")

    # 10. Live /mcp tools/list and tools/call for native modular commerce capabilities
    mcp_list = req("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}, headers=auth)["result"]["tools"]
    names = {t["name"] for t in mcp_list}
    for expected_op in ["commerce.tools.discover", "commerce.models.compile", "commerce.capacity.pool.save", "commerce.reconcile", "commerce.tasks.plan"]:
        assert expected_op in names, f"missing MCP tool {expected_op}"
    disc_res = req("/mcp", {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "commerce.tools.discover", "arguments": {"q": "entitlement"}}}, headers=auth)["result"]
    assert not disc_res.get("isError") and any("commerce.entitlements" in t["name"] for t in disc_res["structuredContent"]["tools"]), disc_res
    pool_res = req("/mcp", {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "commerce.capacity.pool.save", "arguments": {"resourceKey": f"mcp-pool-{suffix}", "totalCapacity": 4, "unit": "seat"}}}, headers=auth)["result"]
    assert not pool_res.get("isError") and pool_res["structuredContent"]["totalCapacity"] == 4, pool_res
    rec_res = req("/mcp", {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "commerce.reconcile", "arguments": {"orderId": order["id"], "openBalanceMinor": 0}}}, headers=auth)["result"]
    assert not rec_res.get("isError") and rec_res["structuredContent"]["openObligations"] == 2, rec_res
    check("Native MCP tools/list & tools/call execute modular commerce operations against PostgreSQL")

    # 11. The kernel as the authority: a real order, every modular write on its order id, and the replay of its history
    kernel, kernel_order = verify_kernel_order(tenant, auth, public, suffix)
    verify_untyped_order(tenant, auth, public, suffix)
    verify_last_window(tenant, auth, public, suffix)
    verify_metered_billing(auth, suffix)
    verify_replay(tenant, auth, kernel, kernel_order)
    verify_authority(tenant)

    # The merchant's lists, steps and payouts in shops of their own
    business_records.verify(req, database, check)

    # 12. Cancelling any instance of a composed offer has exactly one outcome for every other instance.
    def effect(source, target, policy):
        return {"kind": "compensates_with", "from": source, "to": target, "compensationPolicy": policy}

    instances = ["archive", "device", "plan", "purchase"]
    # The purchase reverses device and plan; the plan alone would only end the device.
    relations = [
        effect("purchase", "device", "cascade"),
        effect("purchase", "plan", "cascade"),
        effect("plan", "device", "terminate"),
        effect("plan", "archive", "terminate"),
    ]
    graph = {"instances": instances, "relations": relations}
    validate = "/api/merchant/commerce/models/relations/validate"
    outcomes = {}
    for root in instances:
        plan = req(validate, {"graph": graph, "cancelled": root}, headers=auth)["reversal"]
        groups = [plan["cascadeReverse"], plan["terminate"], plan["keepActive"]]
        assert sorted(sum(groups, [])) == instances, plan
        outcomes[root] = groups
    assert outcomes == {
        "archive": [["archive"], [], ["device", "plan", "purchase"]],
        "device": [["device"], [], ["archive", "plan", "purchase"]],
        "plan": [["plan"], ["archive", "device"], ["purchase"]],
        "purchase": [["device", "plan", "purchase"], ["archive"], []],
    }, outcomes
    assert req(validate, {"graph": graph}, headers=auth)["reversal"] is None
    req(validate, {"graph": graph, "cancelled": "unknown"}, headers=auth, expected=400)
    contradiction = {**graph, "relations": [*relations, effect("purchase", "device", "keep")]}
    refused = req(validate, {"graph": contradiction}, headers=auth, expected=400)
    assert "contradictory relations" in refused["errors"][0]["detail"], refused
    check("Every instance of an offer can be cancelled over HTTP with one outcome per other instance; contradictory effects are refused")

    print(f"ALL {len(checks)} P0.3 REAL POSTGRESQL & HTTP CHECKS PASSED", flush=True)


if __name__ == "__main__":
    main()
