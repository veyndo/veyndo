#!/usr/bin/env python3
"""Category tree acceptance at 50,000 categories on the real HTTP/PostgreSQL path: every Studio tree
action (top level, a 1,000-child level and its next page, search, chosen IDs, a breadcrumb, moving a
leaf and moving a 1,000-node subtree) answers in under 200 ms (median of five), and the tree
projection follows the moves. One synthetic shop; the categories are inserted with SQL under the
shop's tenant scope so the projection triggers run exactly as for every writer."""
import json
import os
import statistics
import subprocess
import time
import urllib.error
import urllib.request
import uuid

from testing.database import psql

BASE = os.getenv("BASE_URL", "http://127.0.0.1:8787")
BUDGET_MS = 200
suffix = uuid.uuid4().hex[:10]
shop = "tree-" + suffix


def sql(text):
    return subprocess.run(
        psql(os.getenv("TEST_DB_CONTAINER", os.getenv("DB_CONTAINER", "veyndo-postgres-1")), "commerce",
             os.getenv("TEST_DATABASE", "commerce"), "-XqAt", "-v", "ON_ERROR_STOP=1"),
        input=text, capture_output=True, text=True, check=True).stdout.strip()


def req(path, body=None, headers=None, method=None, expected=200):
    r = urllib.request.Request(
        BASE + path,
        data=None if body is None else json.dumps(body).encode(),
        # Reads follow writes in this suite: never accept a cached representation.
        headers={"Content-Type": "application/json", "Cache-Control": "no-cache", **(headers or {})},
        method=method or ("GET" if body is None else "POST"))
    try:
        with urllib.request.urlopen(r, timeout=60) as response:
            status, data = response.status, json.load(response)
    except urllib.error.HTTPError as e:
        status, data = e.code, json.load(e)
    assert status == expected, (path, status, data)
    return data


owner = req("/api/auth/register", {
    "workspaceId": shop, "workspaceName": "Tree scale", "name": "Synthetic Owner",
    "email": shop + "@example.test", "password": "Synthetic-tree-2026!"})
h = {"Authorization": "Bearer " + owner["token"], "x-tenant": shop}

# 50 top categories under the root, 1,000 children each: 50,050 categories on top of the new shop's own.
started = time.monotonic()
before = int(sql(f"SELECT count(*) FROM category_tree WHERE tenant='{shop}'"))
data = """jsonb_build_object('active',true,'visible',true,'type','page','translations',
  jsonb_build_object('en',jsonb_build_object('name',%s,'description',null,'slug',null)))"""
sql(f"""BEGIN;
SELECT set_config('rac.tenant','{shop}',true), set_config('rac.system','off',true),
       set_config('veyndo.source','import',true), set_config('veyndo.reason','category tree scale suite',true);
INSERT INTO categories(tenant,id,parent_id,position,data)
  SELECT '{shop}','t'||t,'catalog-root',t,{data % "'Top '||t"} FROM generate_series(0,49) t;
INSERT INTO categories(tenant,id,parent_id,position,data)
  SELECT '{shop}','t'||t||'-'||i,'t'||t,i,{data % "'Leaf '||t||'-'||i"}
  FROM generate_series(0,49) t, generate_series(0,999) i;
COMMIT;
ANALYZE categories; ANALYZE category_tree;""")
count = int(sql(f"SELECT count(*) FROM category_tree WHERE tenant='{shop}'"))
assert count == before + 50_050, (before, count)
print(f"seeded {count} categories in {time.monotonic() - started:.1f} s")


def timed(label, action, runs=5):
    samples = []
    for _ in range(runs):
        t = time.perf_counter()
        value = action()
        samples.append((time.perf_counter() - t) * 1000)
    median = statistics.median(samples)
    print(f"  {label}: median {median:.1f} ms, max {max(samples):.1f} ms")
    assert median < BUDGET_MS, (label, samples)
    return value, median


cats = lambda q: req("/api/merchant/categories?" + q, headers=h)
results = {}
top, results["top level"] = timed("top level", lambda: cats("parentId="))
assert [c["id"] for c in top["elements"]] == ["catalog-root"]
roots, results["root level (50)"] = timed("root level (50 children)", lambda: cats("parentId=catalog-root&limit=100"))
scale_tops = [c for c in roots["elements"] if c["id"].startswith("t") and c["id"][1:].isdigit()]
assert len(scale_tops) == 50 and all(c["childCount"] == 1000 for c in scale_tops)
wide, results["1,000-child level"] = timed("1,000-child level, first page", lambda: cats("parentId=t7&limit=100"))
assert len(wide["elements"]) == 100 and wide["nextCursor"]
page, results["next page"] = timed("1,000-child level, next page",
                                   lambda: cats("parentId=t7&limit=100&after=" + wide["nextCursor"]))
assert page["elements"][0]["id"] not in {c["id"] for c in wide["elements"]}
hits, results["search"] = timed("name search", lambda: cats("search=Leaf%2012-34&limit=50"))
assert "t12-34" in [c["id"] for c in hits["elements"]]
ids = ",".join(f"t3-{i}" for i in range(200))
chosen, results["200 IDs"] = timed("200 chosen IDs", lambda: cats("ids=" + ids))
assert len(chosen["elements"]) == 200
crumb, results["breadcrumb"] = timed("breadcrumb", lambda: cats("pathOf=t9-999"))
assert [c["id"] for c in crumb["elements"]] == ["catalog-root", "t9", "t9-999"]


def move(cid, parent, position):
    current = cats("ids=" + cid)["elements"][0]
    t = time.perf_counter()
    req("/api/merchant/categories/" + cid,
        {"revision": current["revision"], "parentId": parent, "position": position, "data": current["data"]},
        h, "PUT")
    return (time.perf_counter() - t) * 1000


def moves(label, cid, a, b):
    samples = [move(cid, a if i % 2 == 0 else b, i) for i in range(6)]
    median = statistics.median(samples)
    print(f"  {label}: median {median:.1f} ms, max {max(samples):.1f} ms")
    assert median < BUDGET_MS, (label, samples)
    return median


results["move a leaf"] = moves("move a leaf between parents", "t1-5", "t2", "t1")
assert cats("ids=t1-5")["elements"][0]["path"] == ["catalog-root", "t1", "t1-5"]
results["move a 1,000-node subtree"] = moves("move a 1,000-node subtree", "t4", "t5", "catalog-root")
assert cats("ids=t4-999")["elements"][0]["path"] == ["catalog-root", "t4", "t4-999"]
assert cats("ids=t5")["elements"][0]["childCount"] == 1000
# A move into the own subtree is refused by the API, not only by the Studio drop rule.
current = cats("ids=t6")["elements"][0]
req("/api/merchant/categories/t6", {"revision": current["revision"], "parentId": "t6-1", "position": 0,
                                     "data": current["data"]}, h, "PUT", 400)
print(f"PASS category tree with {count:,} nodes: every Studio tree action under 200 ms (median of five or six); "
      "moves re-path the subtree and a cycle is refused")
print(json.dumps({"budgetMs": BUDGET_MS, "medianMs": {k: round(v, 1) for k, v in results.items()}}))
