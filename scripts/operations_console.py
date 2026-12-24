#!/usr/bin/env python3
"""Operator operations views and controls and the merchant shop health on the real HTTP/PostgreSQL
path: access rules (anonymous 401, merchant 403, operator 200), measured numbers without invented
sources, confirmed and audited cache purge, quarantine replay and expiring rate-limit overrides, and
the per-shop import row limit. Synthetic accounts only; reads after writes send Cache-Control: no-cache."""
import json
import os
import pathlib
import subprocess
import urllib.error
import urllib.request
import uuid
from datetime import datetime, timedelta, timezone

from testing.database import psql

BASE = os.getenv("BASE_URL", "http://127.0.0.1:8787")
suffix = uuid.uuid4().hex[:10]
password = "Synthetic-operations-2026!"
container = os.getenv("TEST_DB_CONTAINER", os.getenv("DB_CONTAINER", "veyndo-postgres-1"))
database = os.getenv("TEST_DATABASE", "commerce")


def req(path, body=None, headers=None, expected=200, method=None):
    r = urllib.request.Request(
        BASE + path,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json", "Cache-Control": "no-cache", **(headers or {})},
        method=method or ("GET" if body is None else "POST"))
    try:
        with urllib.request.urlopen(r, timeout=60) as response:
            status, data = response.status, json.load(response)
    except urllib.error.HTTPError as e:
        status, data = e.code, json.load(e)
    assert status == expected, (path, status, expected, data)
    return data


def sql(text):
    return subprocess.run(psql(container, "commerce", database, "-XqAt", "-v", "ON_ERROR_STOP=1"),
                          input=text, capture_output=True, text=True, check=True).stdout.strip()


def check(message):
    print("PASS", message)


def register(label):
    return req("/api/auth/register", {
        "name": label, "email": f"{label}-{suffix}@example.test", "password": password,
        "workspaceId": f"{label}-{suffix}", "workspaceName": label})


operator = register("ops-operator")
merchant = register("ops-merchant")
shop = merchant["workspace"]
oh = {"Authorization": "Bearer " + operator["token"]}
mh = {"Authorization": "Bearer " + merchant["token"], "x-tenant": shop}

reads = ["/api/platform/operations", "/api/platform/capacity", "/api/platform/statements",
         "/api/platform/quality", "/api/platform/backlogs", "/api/platform/audit?action=cache."]
writes = [(f"/api/platform/shops/{shop}/cache/purge", {"scope": "shop", "reason": "x", "confirmShopId": shop}),
          (f"/api/platform/outbox/{shop}/replay", {"reason": "x", "confirmShopId": shop})]
for path in reads:
    req(path, expected=401)
    req(path, headers=mh, expected=403)
for path, body in writes:
    req(path, body, expected=401)
    req(path, body, mh, 403)
check("operations views and controls: anonymous 401, a shop owner 403")

subprocess.run(["python3", str(pathlib.Path(__file__).resolve().parent / "platform_admin.py"), "grant",
                "--email", operator["user"]["email"], "--container", container, "--database", database],
               check=True)

overview = req("/api/platform/operations?hours=24&sort=categories&limit=200", headers=oh)
row = next((r for r in overview["elements"] if r["id"] == shop), None)
assert row is not None or overview["cut"], "the new shop is listed"
if row:
    assert row["categories"] >= 1 and row["health"]["light"] in ("idle", "healthy", "degraded", "breach")
    assert row["health"]["calls"] < overview["objectives"]["minCalls"] or row["health"]["light"] != "idle"
assert overview["summary"]["shops"] >= 2 and "not a percentile" in overview["scope"]
req("/api/platform/operations?sort=revenue", headers=oh, expected=400)
req("/api/platform/operations?hours=0", headers=oh, expected=400)
req("/api/platform/operations?light=green", headers=oh, expected=400)
check("platform overview lists live shops by size with a status light from measured traffic and refuses unknown sorts")

capacity = req("/api/platform/capacity?days=7", headers=oh)
assert capacity["processes"]["processes"] >= 1 and capacity["database"]["bytes"] > 0
assert capacity["autoscaling"]["reported"] is False
if not os.getenv("PLATFORM_MONTHLY_COST"):
    assert capacity["cost"] is None and capacity["costPerMillionRequests"] is None
statements = req("/api/platform/statements?order=mean&limit=5", headers=oh)
assert isinstance(statements["collecting"], bool) and "installed" in statements["availability"]
req("/api/platform/statements?order=random", headers=oh, expected=400)
quality = req("/api/platform/quality", headers=oh)
assert "deployedCommit" in quality
if not os.getenv("QUALITY_GITHUB_REPO"):
    assert quality["configured"] is False and "nightly" not in quality
backlogs = req("/api/platform/backlogs", headers=oh)
assert isinstance(backlogs["outbox"]["lanes"], list) and "oldestDueSeconds" in backlogs["flows"]
check("capacity, statements, quality and backlogs report measured values and say when a source is missing")

purge = f"/api/platform/shops/{shop}/cache/purge"
req(purge, {"scope": "shop", "confirmShopId": shop}, oh, 400)
req(purge, {"scope": "shop", "reason": "stale", "confirmShopId": "someone-else"}, oh, 400)
req(purge, {"scope": "product", "reason": "stale", "confirmShopId": shop}, oh, 400)
req(purge, {"scope": "everything", "reason": "stale", "confirmShopId": shop}, oh, 400)
req(f"/api/platform/shops/missing-{suffix}/cache/purge",
    {"scope": "shop", "reason": "stale", "confirmShopId": f"missing-{suffix}"}, oh, 404)
done = req(purge, {"scope": "product", "id": "chair-1", "reason": "stale price", "confirmShopId": shop}, oh)
assert done["tag"] == "product:chair-1", done
audit = req(f"/api/platform/audit?action=cache.&shop={shop}", headers=oh)["elements"]
assert audit and audit[0]["action"] == "cache.purged" and audit[0]["details"]["reason"] == "stale price"
assert audit[0]["actorName"], audit[0]
check("cache purge needs a reason and the typed shop ID, names one resource and is recorded with its reason")

limits = f"/api/platform/shops/{shop}/rate-limits"
current = req(limits, headers=oh)
now = datetime.now(timezone.utc)
body = lambda at: {"plan": current["plan"], "revision": current["revision"], "reason": "incident",
                   "overrides": {"store": {"rate": 2, "burst": 4}}, "overridesExpireAt": at}
req(limits, body((now - timedelta(minutes=1)).isoformat()), oh, 400, "PUT")
req(limits, body((now + timedelta(days=91)).isoformat()), oh, 400, "PUT")
req(limits, body("tomorrow"), oh, 400, "PUT")
req(limits, body((now + timedelta(hours=1)).isoformat()), oh, method="PUT")
saved = req(limits, headers=oh)
assert saved["overrides"]["store"]["rate"] == 2 and saved["overridesExpireAt"] and not saved["overridesExpired"]
health = req("/api/merchant/health", headers=mh)
assert health["rateLimits"]["overridesExpireAt"] == saved["overridesExpireAt"]
sql(f"BEGIN; SELECT set_config('rac.system','on',true); UPDATE tenant_rate_limits SET overrides_expire_at=now()-interval '1 second' WHERE tenant='{shop}'; COMMIT;")
expired = req(limits, headers=oh)
assert expired["overrides"] == {} and expired["savedOverrides"]["store"]["rate"] == 2 and expired["overridesExpired"]
assert expired["effective"]["store"]["rate"] == expired["plans"][expired["plan"]]["store"]["rate"]
entry = req(f"/api/platform/audit?action=shop.rate_limits_changed&shop={shop}", headers=oh)["elements"][0]
assert entry["details"]["reason"] == "incident" and entry["details"]["overridesExpireAt"]
check("expiring rate-limit overrides: only future expiries within 90 days, applied until they lapse, then the plan applies again; audited with the reason")

quotas = f"/api/platform/shops/{shop}/quotas"
q = req(quotas, headers=oh)
assert q["importRows"] is None and q["effectiveImportRows"] == q["defaultImportRows"]
req(quotas, {"dailyAi": 100, "importRows": 0, "revision": q["revision"], "reason": "trial shop"}, oh, 400, "PUT")
for unexplained in ({}, {"reason": "  "}, {"reason": "x" * 501}):
    refused = req(quotas, {"dailyAi": 100, "importRows": 5, "revision": q["revision"], **unexplained}, oh, 400, "PUT")
    assert "reason" in json.dumps(refused), refused
req(quotas, {"dailyAi": 100, "importRows": 5, "revision": q["revision"], "reason": "trial shop"}, oh, method="PUT")
entry = req(f"/api/platform/audit?action=shop.quota_changed&shop={shop}", headers=oh)["elements"][0]
assert (entry["details"]["reason"], entry["details"]["dailyAi"], entry["details"]["importRows"]) == ("trial shop", 100, 5), entry
assert req(quotas, headers=oh)["effectiveImportRows"] == 5
imports = req("/api/merchant/catalog-imports", headers=mh)
assert imports["rowLimit"] == 5 and imports["uploadChunk"] == 1000
job = req("/api/merchant/catalog-imports", {"source": "limit.ndjson"}, mh)
req(f"/api/merchant/catalog-imports/{job['id']}/rows", {"offset": 4, "rows": [{}, {}]}, mh, 413)
staged = req(f"/api/merchant/catalog-imports/{job['id']}/rows", {"offset": 0, "rows": [{"id": "a"}, {"id": "b"}]}, mh)
assert staged["rows"]["total"] == 2
req(f"/api/merchant/catalog-imports/{job['id']}/cancel", {}, mh)
check("per-shop import row limit: the operator sets it with a reason the audit keeps, the import centre reads it and uploads beyond it are refused with 413")

replay = f"/api/platform/outbox/{shop}/replay"
req(replay, {"confirmShopId": shop}, oh, 400)
req(replay, {"reason": "fixed provider", "confirmShopId": "other"}, oh, 400)
released = req(replay, {"reason": "fixed provider", "confirmShopId": shop}, oh)
assert released["released"] == 0 and released["more"] is False
assert req(f"/api/platform/audit?action=outbox.&shop={shop}", headers=oh)["elements"][0]["action"] == "outbox.replayed_shop"
listed = req(f"/api/platform/outbox?shop={shop}&limit=5", headers=oh)
assert all(e["tenant"] == shop for e in listed["quarantined"])
req("/api/platform/outbox?shop=" + urllib.request.quote("bad shop!"), headers=oh, expected=400)
check("shop-wide quarantine replay is confirmed, bounded and audited; the quarantine list filters by shop")

page = req("/api/platform/audit?limit=1", headers=oh)
assert len(page["elements"]) == 1 and page["nextBefore"]
older = req(f"/api/platform/audit?limit=1&before={page['nextBefore']}", headers=oh)["elements"]
assert older and older[0]["id"] < page["elements"][0]["id"]
req("/api/platform/audit?limit=500", headers=oh, expected=400)
check("the protocol pages by ID and filters by action prefix and shop")

health = req("/api/merchant/health?hours=168", headers=mh)
for key in ["health", "usage", "timeline", "rateLimits", "ai", "imports", "background", "warnings", "objectives"]:
    assert key in health, key
assert health["ai"]["dailyLimit"] == 100 and health["imports"]["rowLimit"] == 5
req("/api/merchant/health?hours=999", headers=mh, expected=400)
req("/api/merchant/health", expected=401)
other = register("ops-other")
req("/api/merchant/health", headers={"Authorization": "Bearer " + other["token"], "x-tenant": shop}, expected=403)
key = req("/api/workspace/integrations", {"name": "No overview", "permissions": ["catalog.read"], "expiresInDays": 1}, mh)
req("/api/merchant/health", headers={"Authorization": "Bearer " + key["key"], "x-tenant": shop}, expected=403)
check("merchant shop health: own shop only, needs overview.read, reports the operator's quotas and limits")
