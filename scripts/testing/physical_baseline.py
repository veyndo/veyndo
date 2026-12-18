"""Common order path across revisions for architecture_baseline.py. Time only the first commit."""
import os
import uuid

from architecture_counterexamples import physical_order
from module_isolation import request

BASE = os.environ.get("BASE_URL", "http://127.0.0.1:8787")


def req(path, *args, **kwargs):
    return request(BASE, path, *args, **kwargs)


def main():
    shop = "bench-" + uuid.uuid4().hex[:12]
    user = req("/api/auth/register", dict(workspaceId=shop, workspaceName="Proof", name="Operator",
                                         email=f"{shop}@example.test", password="Example-2030-only!"))
    merchant = {"x-tenant": shop, "Authorization": "Bearer " + user["token"]}
    cart = req("/store-api/checkout/cart", {}, {"x-tenant": shop})
    physical_order(BASE, merchant, shop, cart, submit=req)
    print("PASS first order and untimed replay", flush=True)
