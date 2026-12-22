#!/usr/bin/env python3
"""Real PostgreSQL/HTTP verification for P0.3 modular commerce primitives, concurrency, idempotency, splits and extensions."""
import concurrent.futures
import json
import os
import urllib.error
import urllib.request
import uuid

BASE = os.environ.get("BASE_URL", "http://127.0.0.1:8787")
checks = []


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
    return payload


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
            "newValidUntil": 9999999,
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
    # Public holder read respects tenant isolation
    listed_own = req("/store-api/commerce/entitlements/ord-mess-1", headers=public)
    assert len(listed_own["entitlements"]) == 1 and listed_own["entitlements"][0]["usedCount"] == 2
    listed_foreign = req("/store-api/commerce/entitlements/ord-mess-1", headers={"x-tenant": other_ws["workspace"]})
    assert listed_foreign["entitlements"] == []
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
    rated = req(
        "/api/merchant/commerce/metering/rate",
        {
            "subscriptionId": "sub-mess-1",
            "periodKey": "2026-12",
            "tariffVersion": "v3",
            "currency": "EUR",
            "meterUnit": "reading",
            "tariff": {"baseMinor": 2900, "includedUnits": 1000, "minorPerUnit": 2},
        },
        headers=auth,
    )
    assert rated["totalUnits"] == 1300
    assert rated["rated"] == {
        "baseMinor": 2900,
        "billableUnits": 300,
        "overageMinor": 600,
        "totalMinor": 3500,
    }, rated
    # Unit mismatch rejected
    req(
        "/api/merchant/commerce/metering/rate",
        {
            "subscriptionId": "sub-mess-1",
            "periodKey": "2026-12",
            "tariffVersion": "v3",
            "currency": "EUR",
            "meterUnit": "kwh",
            "tariff": {"baseMinor": 2900, "includedUnits": 1000, "minorPerUnit": 2},
        },
        headers=auth,
        expected=400,
    )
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
    # Unverified provider payout blocked
    req(
        "/api/merchant/commerce/splits/release",
        {"orderId": "ord-mess-1", "partyId": "installer-b", "revision": split["revision"]},
        headers=auth,
        expected=409,
    )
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
    for prof in ["physical-goods", "digital-access", "rental", "subscription", "usage-billing", "combined-messdienst"]:
        for ch in ["agent", "storefront", "admin"]:
            tp = req(f"/api/merchant/commerce/tasks/{prof}/{ch}", headers=auth)
            assert tp["profileId"] == prof and len(tp["tasks"]) >= 3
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
    from decimal import Decimal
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

    def buy_access(headers, session, email, key, subject):
        made = req("/store-api/checkout/cart", {"session": session}, headers=headers)
        own = {**headers, "sw-context-token": made["token"]}
        req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=own, method="PUT")
        offer = {**mixed_items[1]["offer"], "subject": {**mixed_items[1]["offer"]["subject"], "id": subject}}
        made = req("/store-api/checkout/cart/line-item", {"items": [{**mixed_items[1], "offer": offer}]}, headers=own)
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
    req("/api/merchant/commerce/metering/rate", {"subscriptionId": first_order["id"], "periodKey": "2026-12", "tariffVersion": "v1", "currency": "EUR", "meterUnit": "kWh", "tariff": {"baseMinor": 500, "includedUnits": 100, "minorPerUnit": 3}}, headers=auth)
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

    print(f"ALL {len(checks)} P0.3 REAL POSTGRESQL & HTTP CHECKS PASSED", flush=True)


if __name__ == "__main__":
    main()
