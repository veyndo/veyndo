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
        with urllib.request.urlopen(r, timeout=180) as resp:
            status = resp.status
            payload = json.load(resp)
    except urllib.error.HTTPError as e:
        status = e.code
        try:
            payload = json.load(e)
        except Exception:
            payload = {"raw": e.read().decode("utf-8", errors="replace")}
    assert status == expected, (path, status, expected, str(payload)[:300])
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
        "parameters": {"supportHint": {"valueType": "string", "required": False, "default": "internal-test-marker"}},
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

    for invalid in [{"exports": ["unbound"]}, {"entries": [{**base_sub["entries"][0], "unit": "unknown-unit"}]}]:
        req("/api/merchant/commerce/models/compile", {"rootId": base_sub["id"], "definitions": [{**base_sub, **invalid}]}, headers=auth, expected=400)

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

    # A model is immutable and the child's own digest is not the parent's.
    wrong_binding = {**bundle_a, "entries": [{**bundle_a["entries"][0], "bindings": {"period": "year"}}, bundle_a["entries"][1]]}
    req("/api/merchant/commerce/models/compile", {"rootId": bundle_a["id"], "definitions": [base_sub, wrong_binding]}, headers=auth, expected=409)
    observed = req("/api/merchant/commerce/overview", headers=auth)["models"]
    assert next(m["compiledDigest"] for m in observed if m["modelId"] == base_sub["id"]) != comp_a["digest"]
    assert comp_a["entries"]["monthly::entitlement"]["provider"] == "orders"
    assert comp_a["entries"]["monthly::entitlement"]["version"] == "1.0.0"
    manual = {"agreementId": "agr-v1", "modelId": bundle_a["id"], "modelVersion": "1.0.0",
              "compiledDigest": comp_a["digest"], "providers": {"orders": "1.0.0"}, "obligations": ["ob-1"], "openObligations": 1}
    for mismatch in [{"modelId": base_sub["id"]}, {"modelVersion": "2.0.0"}, {"providers": {"orders": "9.0.0"}}]:
        req("/api/merchant/commerce/agreements", {**manual, **mismatch}, headers=auth, expected=409)
    agr1 = req("/api/merchant/commerce/agreements", manual, headers=auth)
    req("/api/merchant/commerce/agreements/agr-v1", headers=other_auth, expected=404)
    retirement = {"provider": "orders", "version": "1.0.0"}
    req("/api/merchant/commerce/agreements/retire-check", retirement, headers=auth, expected=409)
    req("/api/merchant/commerce/agreements/settle", {"agreementId": "agr-v1", "revision": agr1["revision"]}, headers=auth)
    req("/api/merchant/commerce/agreements/retire-check", retirement, headers=auth)
    check("N05/N06 independent child digests, exact providers, immutable releases and retirement gates")

    publish = "/api/merchant/commerce/offers/publish"
    quote = "/api/merchant/commerce/offers/quote"
    accept = "/api/merchant/commerce/quotes/accept"
    digital = {"entry": "monthly::entitlement", "subject": {"tenant": tenant, "source": "app:course",
               "resourceType": "access", "id": "analytics-pass", "version": "1"},
               "commitment": {"kind": "grant_access"}, "charge": {"kind": "recurring", "period": "month", "timing": "advance"},
               "grossMinor": 119, "taxRateBasisPoints": 1900}
    offer = {"offerId": "course", "offerVersion": 1, "modelId": bundle_a["id"], "modelVersion": "1.0.0",
             "compiledDigest": comp_a["digest"], "currency": "EUR", "ttlSeconds": 120, "lines": [digital]}
    release = req(publish, offer, headers=auth)
    bad_subject = {**digital, "subject": {**digital["subject"], "tenant": other_ws["workspace"]}}
    req(publish, {**offer, "offerVersion": 6, "lines": [bad_subject]}, headers=auth, expected=400)
    assert req(publish, offer, headers=auth) == release
    req(publish, {**offer, "lines": [{**digital, "grossMinor": 1}]}, headers=auth, expected=409)
    req(publish, {**offer, "offerVersion": 3, "lines": [{**digital, "entry": "archive::entitlement"}]}, headers=auth, expected=409)
    hidden = {**digital, "entry": "archive::entitlement", "charge": {**digital["charge"], "period": "year"}}
    req(publish, {**offer, "offerVersion": 4, "lines": [hidden]}, headers=auth, expected=409)
    selection = {"offerId": "course", "offerVersion": 1, "quantity": 2}
    req(quote, selection, headers=other_auth, expected=404)
    req(quote, {**selection, "grossMinor": 1}, headers=auth, expected=422)
    q = req(quote, selection, headers=auth)
    assert q["terms"]["dueNowMinor"] == 238 and q["terms"]["charges"][0]["taxMinor"] == 38
    assert q["terms"]["modelLock"] == {"digest": comp_a["digest"]}
    assert "internal-test-marker" not in json.dumps(q) and "actor" not in q["terms"]
    key = {"quoteId": q["quoteId"], "idempotencyKey": "agreement-once"}
    req(accept, key, headers=other_auth, expected=409)
    receipt = req(accept, key, headers=auth)
    assert receipt["quoteDigest"] == q["digest"] and receipt["terms"] == q["terms"]
    req(accept, {**key, "idempotencyKey": "another-key"}, headers=auth, expected=409)
    bundle_v2 = {**wrong_binding, "version": "2.0.0"}
    comp_v2 = req("/api/merchant/commerce/models/compile", {"rootId": bundle_a["id"], "versionReq": "=2.0.0", "definitions": [base_sub, bundle_v2]}, headers=auth)
    annual = {**digital, "charge": {**digital["charge"], "period": "year"}}
    upgrade = {**offer, "modelVersion": "2.0.0", "compiledDigest": comp_v2["digest"], "offerVersion": 2}
    req(publish, upgrade, headers=auth, expected=409)
    req(publish, {**upgrade, "lines": [annual]}, headers=auth)
    # An ancestor's required calendar period constrains an exported leaf without its own binding.
    child = {**base_sub, "id": "access-leaf", "parameters": {}}
    parent = {**bundle_a, "id": "annual-access", "parameters": base_sub["parameters"], "values": {"period": "year"},
              "entries": [{**bundle_a["entries"][0], "modelId": child["id"], "bindings": {}}]}
    root = req("/api/merchant/commerce/models/compile", {"rootId": parent["id"], "definitions": [child, parent]}, headers=auth)
    constrained = {**offer, "offerId": "annual-only", "modelId": parent["id"], "compiledDigest": root["digest"]}
    req(publish, constrained, headers=auth, expected=409)
    req(publish, {**constrained, "lines": [annual]}, headers=auth)
    assert req(accept, key, headers=auth) == receipt
    persisted = req("/api/merchant/commerce/agreements/" + receipt["agreementId"], headers=auth)
    assert persisted["compiledDigest"] == comp_a["digest"] and persisted["acceptance"] == receipt
    req("/api/merchant/commerce/agreements/settle",
        {"agreementId": receipt["agreementId"], "revision": persisted["revision"]}, headers=auth, expected=409)
    assert req("/api/merchant/commerce/agreements/" + receipt["agreementId"], headers=auth) == persisted
    req("/api/merchant/commerce/agreements/retire-check", retirement, headers=auth, expected=409)
    import time
    req(publish, {**offer, "offerVersion": 4, "ttlSeconds": 1}, headers=auth)
    expired = req(quote, {**selection, "offerVersion": 4}, headers=auth)
    time.sleep(1.05)
    req(accept, {"quoteId": expired["quoteId"], "idempotencyKey": "expired-test"}, headers=auth, expected=409)
    latest = req("/store-api/commerce/offers?profileId=messdienst-bundle", headers=public)["offers"]
    assert [(o["offerVersion"], o["modelVersion"], o["compiledDigest"]) for o in latest] == [(2, "2.0.0", comp_v2["digest"])]
    for version in ("1.10.0", "1.9.9"):
        backfill = {**child, "id": "version-order", "version": version}
        req("/api/merchant/commerce/models/compile", {"rootId": backfill["id"], "definitions": [backfill]}, headers=auth)
    assert req("/store-api/commerce/tasks/version-order", headers=public)["surface"]["profileVersion"] == "1.10.0"
    check("Immutable offers, server tax, actor scope, expiry, annual mismatch, replay and historical terms")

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
            with urllib.request.urlopen(r, timeout=180) as resp:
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
    # Holder ids are not authority, even within the same tenant.
    req("/store-api/commerce/entitlements/ord-mess-1", headers=public, expected=404)
    req("/store-api/commerce/entitlements/me", headers=public, expected=400)
    listed_own = req("/api/merchant/commerce/overview", headers=auth)
    assert [row["usedCount"] for row in listed_own["entitlements"] if row["id"] == ent["id"]] == [2]
    listed_foreign = req("/api/merchant/commerce/overview", headers=other_auth)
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
    status = req("/api/merchant/commerce/release/status", headers=auth)
    assert status["templatesCount"] == 8 and status["operationsCount"] >= 246
    check("Live HTTP endpoints for profiles, TaskSpec channels, tool discovery, design plan and release status")

    # 9. Mixed-Model Checkout: Physical + Digital Entitlement + Capacity Booking + Rental in ONE Cart -> ONE Order
    from decimal import Decimal
    phys_sku = str(uuid.uuid4())
    for sku, label in [(phys_sku, "Mixed Physical Sensor")]:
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

    room = {"kind": "capability", "entryId": "booking", "capability": "inventory.reservations", "version": "^1", "unit": "slot"}
    rental = {"kind": "capability", "entryId": "loan", "capability": "orders.fulfilment", "version": "^1"}
    model = {**bundle_a, "id": "mixed", "entries": [*bundle_a["entries"], room, rental], "exports": ["monthly::entitlement", "booking", "loan"]}
    mixed_lock = req("/api/merchant/commerce/models/compile", {"rootId": model["id"], "definitions": [base_sub, model]}, headers=auth)
    window = {"startEpochSecs": int(time.time()) + 3600, "endEpochSecs": int(time.time()) + 7200}
    slot = {"entry": "booking", "subject": {"tenant": tenant, "source": "inventory", "resourceType": "room",
            "id": cap_room_id, "version": "1"}, "term": window, "commitment": {"kind": "reserve_window"},
            "charge": {"kind": "once"}, "grossMinor": 0, "taxRateBasisPoints": 1900}
    gear = {**slot, "entry": "loan", "subject": {**slot["subject"], "source": "app:garage", "id": "gear"},
            "commitment": {"kind": "loan_and_return"}}
    future = {**digital, "charge": {**digital["charge"], "timing": "arrears"}}
    mix = {**offer, "modelId": "mixed", "offerId": "mixed", "compiledDigest": mixed_lock["digest"], "lines": [future, slot, gear]}
    req(publish, mix, headers=auth)
    chosen = {"offerId": "mixed", "offerVersion": 1, "quantity": 1}
    store_quote = "/store-api/commerce/offers/quote"
    store_accept = "/store-api/commerce/quotes/accept"
    guest = {**public, "x-commerce-buyer-token": uuid.uuid4().hex}
    available = req("/store-api/commerce/offers?profileId=mixed", headers=guest)["offers"]
    assert [o["offerId"] for o in available] == ["mixed"]
    req("/store-api/commerce/capacity/never-listed", headers=public, expected=404)
    held_window = {k: v + 20000 for k, v in window.items()}
    hold = req("/store-api/commerce/capacity/reserve", {"resourceKey": cap_room_id, "quantity": 1,
               "startsAt": held_window["startEpochSecs"], "endsAt": held_window["endEpochSecs"]}, headers=guest)
    listing = req("/store-api/commerce/capacity/" + cap_room_id, headers=public)
    assert hold["id"] not in json.dumps(listing)
    req(store_quote, {**chosen, "holds": {"booking": hold["id"]}}, headers=guest, expected=409)
    req(publish, {**mix, "offerVersion": 3, "lines": [{**slot, "term": held_window}]}, headers=auth)
    held_selection = {**chosen, "offerVersion": 3, "holds": {"booking": hold["id"]}}
    req(store_quote, {**held_selection, "quantity": 2}, headers=guest, expected=409)
    another = {**slot, "subject": {**slot["subject"], "id": "sensor-kit"}, "term": held_window}
    req(publish, {**mix, "offerVersion": 5, "lines": [another]}, headers=auth)
    req(store_quote, {**held_selection, "offerVersion": 5}, headers=guest, expected=409)
    req(store_quote, {**chosen, "offerVersion": 5}, headers=guest, expected=409)  # devices cannot substitute for slots
    shadow = req("/api/merchant/commerce/models/compile", {"rootId": model["id"], "definitions": [base_sub, model]}, headers=other_auth)
    foreign = {**slot, "subject": {**slot["subject"], "tenant": other_ws["workspace"]}, "term": held_window}
    req(publish, {**mix, "offerVersion": 3, "compiledDigest": shadow["digest"], "lines": [foreign]}, headers=other_auth)
    req(store_quote, held_selection, headers={**guest, "x-tenant": other_ws["workspace"]}, expected=409)
    req(store_quote, held_selection, headers={**guest, "x-commerce-buyer-token": uuid.uuid4().hex}, expected=409)
    hold_quote = req(store_quote, held_selection, headers=guest)
    hold_receipt = req(store_accept, {"quoteId": hold_quote["quoteId"], "idempotencyKey": "held-once"}, headers=guest)
    assert hold_receipt["records"][0]["id"] == hold["id"]
    req(store_quote, held_selection, headers=guest, expected=409)
    check("Capacity claims bind the exact window, resource and quantity, with private single-use hold ids")
    # Inventory identifiers are not interchangeable with external references.
    impostor = {**slot, "subject": {**slot["subject"], "source": "app:garage"}}
    req(publish, {**mix, "offerVersion": 6, "lines": [impostor]}, headers=auth, expected=400)
    unknown_rental = {**gear, "subject": {**gear["subject"], "source": "inventory", "id": "missing-pool"}}
    req(publish, {**mix, "offerVersion": 7, "lines": [unknown_rental]}, headers=auth)
    req(store_quote, {**chosen, "offerVersion": 7}, headers=guest, expected=400)
    # A provider using the same resource ID as a full native pool still owns its own resource.
    external_rental = {**gear, "subject": {**gear["subject"], "id": cap_room_id}, "term": held_window}
    req(publish, {**mix, "offerVersion": 8, "lines": [external_rental]}, headers=auth)
    req(store_quote, {**chosen, "offerVersion": 8}, headers=guest)
    check("Unknown inventory rentals and forged sources rejected, external provider resources isolated")
    existing = req(store_quote, chosen, headers=guest)
    claim = {"quoteId": existing["quoteId"], "idempotencyKey": "guest-claim"}
    req(store_accept, claim, headers={**public, "x-commerce-buyer-token": uuid.uuid4().hex}, expected=409)
    assert existing["terms"]["futureMinor"] == 119
    assert "internal-test-marker" not in json.dumps(existing) and "actor" not in existing["terms"]
    cart = req("/store-api/checkout/cart", {}, headers=public)
    buyer = {**public, "sw-context-token": cart["token"]}
    policy = req("/store-api/legal", headers=buyer)
    req("/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=buyer, method="PUT")

    my_grants = "/store-api/commerce/entitlements/me"
    assert req(my_grants, headers=buyer)["entitlements"] == []
    course_quote = req(store_quote, {**selection, "offerVersion": 2, "quantity": 1}, headers=buyer)
    course_receipt = req(store_accept, {"quoteId": course_quote["quoteId"], "idempotencyKey": "cart-course"}, headers=buyer)
    course_grant = course_receipt["records"][0]["id"]
    assert [row["id"] for row in req(my_grants, headers=buyer)["entitlements"]] == [course_grant]
    stale = req(store_quote, chosen, headers=buyer)
    mixed_items = [{"referencedId": phys_sku, "quantity": 1}]
    forged = {"lineId": "forged", "offerId": "mixed", "offerVersion": 1,
              **{k: digital[k] for k in ("subject", "commitment", "charge")}}
    req("/store-api/checkout/cart/line-item", {"items": [{**mixed_items[0], "offer": forged}]}, headers=buyer, expected=400)
    cart = req("/store-api/checkout/cart/line-item", {"items": mixed_items}, headers=buyer)
    addr = {"name": "Mixed Buyer", "firstName": "Mixed", "lastName": "Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    sel = {**cart["checkout"], "customerEmail": f"mixed-{suffix}@example.test", "address": addr, "billingAddress": addr}
    cart = req("/store-api/checkout/context", {"revision": cart["revision"], "checkout": sel}, headers=buyer, method="PUT")
    total_minor = str(int(Decimal(str(cart["price"]["totalPrice"])) * 100))
    req(store_accept, {"quoteId": stale["quoteId"], "idempotencyKey": "stale-cart"}, headers=buyer, expected=409)
    assert [row["id"] for row in req(my_grants, headers=buyer)["entitlements"]] == [course_grant]
    accepted = req(store_quote, chosen, headers=buyer)
    buyer = {**buyer, "x-commerce-quote-id": accepted["quoteId"]}
    purchase_headers = {
        **buyer,
        "Idempotency-Key": f"mixed-order-{suffix}",
        "x-commerce-cart-revision": str(cart["revision"]),
        "x-commerce-total-minor": total_minor,
        "x-commerce-currency": "EUR",
    }
    order = req("/store-api/checkout/order", {}, headers=purchase_headers)
    assert req("/store-api/checkout/order", {}, headers=purchase_headers)["id"] == order["id"]
    req("/store-api/checkout/order", {}, headers={**purchase_headers, "x-commerce-quote-id": stale["quoteId"]}, expected=409)
    req("/store-api/checkout/order", {}, headers={k: v for k,v in purchase_headers.items() if k != "x-commerce-quote-id"}, expected=409)
    assert order.get("modularCommerce", {}).get("agreementId") == f"agr_{order['id']}", order
    kinds = {r["kind"] for r in order["modularCommerce"]["records"]}
    assert kinds == {"entitlement", "capacity_allocation", "rental"}, kinds
    assert order["modularCommerce"]["quoteDigest"] == accepted["digest"]
    order_grant = next(r["id"] for r in order["modularCommerce"]["records"] if r["kind"] == "entitlement")
    closed_grants = req(my_grants, headers=buyer)["entitlements"]
    assert {row["id"] for row in closed_grants} == {course_grant, order_grant}
    assert all("holderId" not in row and "orderId" not in row for row in closed_grants)
    req(store_quote, chosen, headers=buyer, expected=409)
    req(store_accept, {"quoteId": stale["quoteId"], "idempotencyKey": "closed-cart"}, headers=buyer, expected=409)
    unrelated = req("/store-api/checkout/cart", {}, headers=public)
    assert req(my_grants, headers={**public, "sw-context-token": unrelated["token"]})["entitlements"] == []
    check("Cart grants survive revision and checkout, closed carts cannot quote or accept and other carts see no grants")
    assert order["modularCommerce"]["terms"]["modelLock"]["digest"] == mixed_lock["digest"]
    assert len(order["obligations"]) == 4 and len(order["cart"]["lineItems"]) == 1
    req(store_accept, claim, headers=guest, expected=409)
    req(store_quote, chosen, headers=guest, expected=409)
    # Race for a fresh last seat. Failed acceptance must roll back earlier grants.
    later = {**slot, "term": {k: v + 10000 for k, v in window.items()}}
    req(publish, {**mix, "offerVersion": 2, "lines": [future, later]}, headers=auth)
    guests = [{**public, "x-commerce-buyer-token": uuid.uuid4().hex} for _ in range(4)]
    claims = [{"quoteId": req(store_quote, {**chosen, "offerVersion": 2}, headers=g)["quoteId"],
               "idempotencyKey": str(uuid.uuid4())} for g in guests]
    before_race = req("/api/merchant/commerce/overview", headers=auth)
    def race(i):
        try:
            return req(store_accept, claims[i], headers=guests[i])
        except AssertionError as err:
            assert err.args[0][1] == 409, err
            return None
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(race, range(4)))
    assert sum(r is not None for r in results) == 1
    winner = next(i for i, r in enumerate(results) if r is not None)
    assert req("/store-api/commerce/quotes/receipt", claims[winner], headers=guests[winner]) == results[winner]
    assert req(store_accept, claims[winner], headers=guests[winner]) == results[winner]
    grant_id = next(r["id"] for r in results[winner]["records"] if r["kind"] == "entitlement")
    assert [row["id"] for row in req(my_grants, headers=guests[winner])["entitlements"]] == [grant_id]
    assert req(my_grants, headers=guests[(winner+1) % len(guests)])["entitlements"] == []
    after_race = req("/api/merchant/commerce/overview", headers=auth)
    for relation in ("agreements", "entitlements"):
        assert len(after_race[relation]) == len(before_race[relation]) + 1
    check("Atomic acceptance of last seat, rollback of competing grants and actor-bound receipt recovery")
    # Reconcile mixed order reads PostgreSQL rental + entitlement obligations
    rec_mixed = req("/api/merchant/commerce/reconcile", {"orderId": order["id"], "openBalanceMinor": 0}, headers=auth)
    assert rec_mixed["openObligations"] == 2 and rec_mixed["settled"] is False, rec_mixed
    check("Mixed-model /store-api/checkout/order persists entitlement + rental + capacity allocation + agreement in one ACID transaction")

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
