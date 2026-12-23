"""Access rules of the EIS routes and MCP tools: who acts as which kernel principal and on which quotes, allocations and agreements. Refused calls leave every kernel row of the shop unchanged."""
import concurrent.futures
import hashlib
import json
import time
import uuid

EXECUTE = "/store-api/commerce/eis/execute"
SPACE = "/store-api/commerce/eis/action-space"
MERCHANT = "/api/merchant/commerce/eis"
PASSWORD = "Synthetic-access-buyer-2026!"
TABLES = (
    "kernel_principals", "kernel_mandates", "kernel_mandate_spend", "kernel_mandate_approvals", "kernel_allocations", "kernel_quotes", "kernel_agreements", "kernel_amendments",
    "kernel_obligations", "kernel_ledger_accounts", "kernel_ledger_transactions", "kernel_ledger_entries",
    "kernel_outbox_effects", "kernel_attestations", "kernel_meter_readings", "kernel_agreement_acts", "api_idempotency_keys",
)


class Shop:
    """One synthetic shop with two signed-in customers, a published offer and one agreement per customer."""

    def __init__(self, base, sql, http, register):
        self.base, self.sql, self.http = base, sql, http
        self.results, self.wrong = 0, []
        self.tenant, self.owner, _, self.admin = register(base, "access")
        self.other, _, _, self.other_admin = register(base, "access-other")
        self.public = {"x-tenant": self.tenant}

    def key(self, permissions):
        _, made = self.http(
            self.base, "/api/workspace/integrations", {"name": "access-" + uuid.uuid4().hex[:6], "permissions": permissions, "expiresInDays": 1},
            headers={"Authorization": f"Bearer {self.owner}", **self.public}, expected=200)
        return {"Authorization": f"Bearer {made['key']}", **self.public}

    def customer(self, name, tenant=None):
        """A registered customer: its session headers, stable account ID and kernel principal."""
        tenant = tenant or self.tenant
        email = f"{name}-{uuid.uuid4().hex[:8]}@example.test"
        address = {"firstName": "Access", "lastName": "Buyer", "name": "Access Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
        _, made = self.http(
            self.base, "/store-api/account/register",
            {"name": "Access Buyer", "firstName": "Access", "lastName": "Buyer", "email": email, "password": PASSWORD, "billingAddress": address, "shippingAddress": address},
            headers={"x-tenant": tenant}, expected=200)
        account = self.sql(f"SELECT id FROM customers WHERE tenant='{tenant}' AND email='{email}'")
        assert account, "registered customer has no account ID"
        return {"headers": {"x-tenant": tenant, "x-customer-token": made["customerToken"]}, "id": account, "principal": f"principal:{account}", "email": email, "address": address}

    def rows(self):
        parts = " UNION ALL ".join(f"SELECT '{t}:'||to_jsonb(r)::text AS x FROM public.{t} r WHERE tenant='{self.tenant}'" for t in TABLES)
        return self.sql(f"SELECT count(*)||':'||md5(coalesce(string_agg(x,'|' ORDER BY x),'')) FROM ({parts}) s")

    def execute(self, headers, verb, args, key=None, principal=None, path=EXECUTE, **extra):
        body = {"verb": verb, "args": args, **extra, **({"principalId": principal} if principal else {})}
        status, payload = self.http(self.base, path, body, headers={**headers, "Idempotency-Key": key or uuid.uuid4().hex})
        return status, payload

    def space(self, headers, query="", path=SPACE):
        return self.http(self.base, path + query, headers=headers)

    def mcp(self, headers, verb, args, key=None):
        """A tool call; the status of its answer is the problem's status or 200."""
        _, payload = self.http(
            self.base, "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": f"eis.{verb}", "arguments": args}},
            headers={**headers, "Idempotency-Key": key or uuid.uuid4().hex})
        if "error" in payload:
            return payload["error"]["code"], payload
        result = payload["result"]
        if result["isError"]:
            return int(result["structuredContent"]["errors"][0]["status"]), result["structuredContent"]
        return 200, result["structuredContent"]

    def refused(self, name, expected, call):
        """The call is refused with this status and changes no kernel row."""
        before = self.rows()
        status, payload = call()
        self.results += 1
        if status != expected:
            self.wrong.append(f"{name}: expected {expected}, got {status} {json.dumps(payload)[:160]}")
        elif self.rows() != before:
            self.wrong.append(f"{name}: refused with {status}, but kernel rows changed")
        return status, detail(payload)

    def alike(self, name, expected, foreign, unknown):
        """A foreign and an unknown ID get the same answer."""
        one, two = self.refused(f"{name} (foreign)", expected, foreign), self.refused(f"{name} (unknown)", expected, unknown)
        if one != two:
            self.wrong.append(f"{name}: a foreign ID is answered {one}, an unknown one {two}")

    def allowed(self, name, call):
        status, payload = call()
        self.results += 1
        if status != 200:
            self.wrong.append(f"{name}: expected 200, got {status} {json.dumps(payload)[:200]}")
            return None
        return payload

    def holds(self, name, condition, shown=""):
        self.results += 1
        if not condition:
            self.wrong.append(f"{name} {json.dumps(shown)[:240]}")


def detail(payload):
    errors = payload.get("errors") if isinstance(payload, dict) else None
    return errors[0].get("detail") if errors else None


def quote_args(offer="offer-access", **price):
    return {"offerId": offer, "offerVersion": 1, "valuationInput": {"selectionKey": offer, "quantity": 1, **price}}


PUBLISHED = {"unitMinor": 1500, "taxBps": 1000, "currency": "USD"}


# Obligations of the buyer side that the shop's records settle: by trigger and type, by type alone, by trigger alone
RECORDED = {"receivable": ("veyndo:ledger:receivable", "auto"), "deposit": ("veyndo:ledger:deposit", "manual"), "renewal": ("veyndo:access:renewal", "auto")}


def obligation(key, debtor, creditor, type_uri=None, trigger="manual"):
    return {"nodeKey": key, "debtorParty": debtor, "creditorParty": creditor, "typeUri": type_uri or f"veyndo:access:{key}", "payload": {}, "state": "ready", "triggerKind": trigger}


def blueprint(name, pinned=None):
    return {
        "modelId": name, "version": "1.0.0", "requiredCapabilities": ["orders.manage"], "pinnedPorts": pinned or {}, "parameters": {}, "values": {},
        "obligations": [obligation("accept", "buyer", "merchant"), obligation("deliver", "merchant", "buyer")]
        + [obligation(key, "buyer", "merchant", type_uri, trigger) for key, (type_uri, trigger) in RECORDED.items()],
        "edges": [], "submodels": [], "crossEdges": [], "exports": ["accept", "deliver"]}


def provision(shop, one, two, wat):
    """Offers, a pool, an evaluator and a mandate for the merchant, both customers and the shared guest principal."""
    _, made = shop.http(
        shop.base, f"{MERCHANT}/evaluators", {"portId": "access.flat", "version": "1.0.0", "sourceWat": wat, "unitSchema": {}}, headers=shop.admin, expected=200)
    pin = {"portId": "access.flat", "version": "1.0.0", "runtimeKind": "wasmComponent", "digest": made["evaluator"]["artifactDigest"]}
    people = [(one["principal"], one["id"]), (two["principal"], two["id"]), ("buyer", "guest")]
    verbs = ["reserve_allocation", "request_quote", "commit_agreement", "propose_amendment", "accept_amendment", "submit_attestation"]
    own = {"id": "m-self", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}
    shop.refused("a key without the right to manage the team gives its person a mandate", 403, lambda: shop.http(shop.base, f"{MERCHANT}/setup", {"mandates": [own]}, headers=shop.admin))
    _, setup = shop.http(shop.base, f"{MERCHANT}/setup", {
        "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}]
        + [{"id": pid, "partyRef": party, "displayKind": "customer", "active": True} for pid, party in people],
        "mandates": [own]
        + [{"id": f"m-{party}", "principalId": pid, "role": "buyer", "allowedActions": verbs, "active": True} for pid, party in people],
        "pools": [{"id": "pool-access", "owner": "access", "kind": "unit", "resourceId": "seat", "rev": 1, "capacity": 100, "unit": "unit"}],
        "blueprints": [blueprint("access-plan"), blueprint("access-pinned", {"valuation": pin})],
        "offers": [
            {"id": "offer-access", "modelLockId": "access-plan@1.0.0", "offerVersion": 1, "parameters": {"priceMinor": 1500, "taxBps": 1000, "currency": "USD"}, "active": True},
            {"id": "offer-pinned", "modelLockId": "access-pinned@1.0.0", "offerVersion": 1, "parameters": {"priceMinor": 1500, "currency": "USD"}, "active": True},
            {"id": "offer-unpriced", "modelLockId": "access-plan@1.0.0", "offerVersion": 1, "parameters": {}, "active": True},
            {"id": "offer-draft", "modelLockId": "access-plan@1.0.0", "offerVersion": 1, "parameters": {"priceMinor": 1700, "currency": "USD"}, "active": False}],
    }, headers={"Authorization": f"Bearer {shop.owner}", **shop.public}, expected=200)
    return setup["callerPrincipalId"]


def agreement_for(shop, person):
    """A merchant server acts for the customer on the storefront route: hold, quote and commit."""
    def act(verb, args):
        status, receipt = shop.execute(shop.admin, verb, args, principal=person["principal"])
        assert status == 200, (verb, status, receipt)
        assert receipt["actor"] == person["principal"], receipt["actor"]
        return receipt["result"]
    held = act("reserve_allocation", {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 900})["allocation"]["id"]
    priced = {**quote_args(**PUBLISHED), "valuationPortId": "eval.linear@1.0.0"}
    quote = act("request_quote", priced)["quote"]
    assert quote["totalMinor"] == 1650, quote
    made = act("commit_agreement", {"quoteId": quote["id"], "allocationIds": [held]})["agreement"]["id"]
    due = dict(line.split("=") for line in shop.sql(
        f"SELECT node_key||'='||id FROM kernel_obligations WHERE tenant='{shop.tenant}' AND agreement_id='{made}'").splitlines())
    spare = act("request_quote", priced)["quote"]["id"]
    hold = act("reserve_allocation", {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 900})["allocation"]["id"]
    return {"agreement": made, **due, "quote": spare, "allocation": hold}


def attestation(owned, node="accept", **extra):
    return {"agreementId": owned["agreement"], "obligationId": owned[node], "attestationType": node, "proofDigest": hashlib.sha256(node.encode()).hexdigest(), **extra}


def personal_decisions(agreement):
    """The verbs with which one person speaks for one side of an agreement."""
    return (
        ("propose_amendment", {"agreementId": agreement, "reason": "in another name"}),
        ("accept_amendment", {"agreementId": agreement, "amendmentId": "am-none", "proposalDigest": "0" * 64}),
        ("approve_mandate_action", {"mandateId": "m-self", "approvalDigest": "0" * 64}))


EFFECT = {"adapterId": "effect.psp", "action": "refund", "payload": {"amountMinor": 1}, "dispatchOutsideTx": True}


def anonymous_rules(shop, one, mine):
    """Without a credential nobody names a principal, and only offers, quotes and holds are open."""
    named, hold = one["principal"], {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 60}
    by_header = {**shop.public, "x-principal-id": named}
    shop.refused("anonymous names a principal in the body", 401, lambda: shop.execute(shop.public, "request_quote", quote_args(**PUBLISHED), principal=named))
    shop.refused("anonymous names a principal in the header", 401, lambda: shop.execute(by_header, "reserve_allocation", hold))
    shop.refused("anonymous names a principal in the query", 401, lambda: shop.space(shop.public, f"?principalId={named}"))
    shop.refused("anonymous names the guest principal", 401, lambda: shop.execute(shop.public, "reserve_allocation", hold, principal="buyer"))
    closed = [
        ("commit_agreement", {"quoteId": mine["quote"]}),
        ("submit_attestation", attestation(mine)),
        ("submit_attestation", attestation(mine, outboxEffect=EFFECT)),
        ("read_ledger_statement", {}),
        ("read_ledger_statement", {"agreementId": mine["agreement"]}),
        ("inspect_action_space", {"agreementId": mine["agreement"]}),
        ("inspect_action_space", {"agreement_id": mine["agreement"]}),
    ]
    for verb, args in closed:
        label = f"{verb} {sorted(args)}"
        shop.refused(f"anonymous {label}", 401, lambda v=verb, a=args: shop.execute(shop.public, v, a))
        shop.refused(f"anonymous MCP naming a principal, {label}", 401, lambda v=verb, a=args: shop.mcp(by_header, v, a))
        shop.refused(f"anonymous MCP {label}", 401 if verb == "inspect_action_space" else -32602, lambda v=verb, a=args: shop.mcp(shop.public, v, a))
    shop.refused("anonymous action space of an agreement", 401, lambda: shop.space(shop.public, f"?agreementId={mine['agreement']}"))
    shop.refused("an expired customer session is no guest", 401, lambda: shop.execute({**shop.public, "x-customer-token": "unknown"}, "reserve_allocation", hold))
    guest = shop.allowed("a guest quotes the published price", lambda: shop.execute(shop.public, "request_quote", quote_args()))
    shop.holds("the guest quote belongs to the shared guest principal", guest and guest["result"]["quote"]["principalId"] == "buyer" and guest["result"]["quote"]["totalMinor"] == 1650, guest)
    shop.allowed("a guest holds capacity", lambda: shop.execute(shop.public, "reserve_allocation", hold))
    shop.allowed("a guest discovers offers", lambda: shop.execute(shop.public, "discover_offers", {}))
    shop.allowed("a guest inspects the action space", lambda: shop.space(shop.public))
    shop.allowed("a guest discovers offers over MCP", lambda: shop.mcp(shop.public, "discover_offers", {}))


def foreign_rules(shop, one, two, mine, theirs):
    """A signed-in customer acts as their own principal on their own agreements; foreign and unknown IDs look alike."""
    me, hold = one["headers"], {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 60}
    other = two["principal"]
    shop.refused("a customer names another principal in the body", 403, lambda: shop.execute(me, "reserve_allocation", hold, principal=other))
    shop.refused("a customer names another principal in the header", 403, lambda: shop.execute({**me, "x-principal-id": other}, "reserve_allocation", hold))
    shop.refused("a customer names another principal in the query", 403, lambda: shop.space(me, f"?principalId={other}"))
    shop.refused("a customer names another principal over MCP", 403, lambda: shop.mcp({**me, "x-principal-id": other}, "reserve_allocation", hold))
    shop.refused("a customer names a role as principal", 403, lambda: shop.execute(me, "reserve_allocation", hold, principal="buyer"))
    unknown = {k: str(uuid.uuid4()) for k in theirs}
    for channel, call in (("HTTP", shop.execute), ("MCP", shop.mcp)):
        def pair(name, verb, args, call=call, channel=channel):
            shop.alike(f"{channel} {name}", 404, lambda: call(me, verb, args(theirs)), lambda: call(me, verb, args(unknown)))
        pair("ledger of an agreement", "read_ledger_statement", lambda o: {"agreementId": o["agreement"]})
        pair("action space of an agreement", "inspect_action_space", lambda o: {"agreementId": o["agreement"]})
        pair("attestation on an agreement", "submit_attestation", attestation)
        pair("obligation of another agreement", "submit_attestation", lambda o: attestation({**mine, "accept": o["accept"]}))
        pair("quote", "commit_agreement", lambda o: {"quoteId": o["quote"]})
        pair("proposal for an agreement", "propose_amendment", lambda o: {"agreementId": o["agreement"], "reason": "change"})
        pair("acceptance on an agreement", "accept_amendment", lambda o: {"agreementId": o["agreement"], "amendmentId": "am-none", "proposalDigest": "0" * 64})
        for field, value in (("deltaLedger", dict(reserved_fields(shop))["ledgerTransaction"]), ("amendmentId", "am-own")):
            shop.refused(f"{channel} proposal with {field}", 403, lambda call=call, f=field, v=value: call(me, "propose_amendment", {"agreementId": mine["agreement"], "reason": "change", f: v}))
        pair("allocation", "commit_agreement", lambda o: {"quoteId": mine["quote"], "allocationIds": [mine["allocation"], o["allocation"]]})
        shop.refused(f"{channel} ledger of the whole shop", 400, lambda call=call: call(me, "read_ledger_statement", {}))
        shop.refused(f"{channel} ledger with a blank agreement", 400, lambda call=call: call(me, "read_ledger_statement", {"agreementId": " "}))
        shop.refused(f"{channel} effect of a buyer's attestation", 403, lambda call=call: call(me, "submit_attestation", attestation(mine, outboxEffect=EFFECT)))
        shop.refused(f"{channel} attestation of the merchant's obligation", 403, lambda call=call: call(me, "submit_attestation", attestation(mine, "deliver")))
        for node in RECORDED:
            shop.refused(f"{channel} attestation of what the shop's records settle ({node})", 403, lambda call=call, n=node: call(me, "submit_attestation", attestation(mine, n)))
        for field, value in reserved_fields(shop):
            shop.refused(f"{channel} commit with {field}", 403, lambda call=call, f=field, v=value: call(me, "commit_agreement", {"quoteId": mine["quote"], f: v}))
        for name, args in price_changes():
            shop.refused(f"{channel} quote with {name}", 400, lambda call=call, a=args: call(me, "request_quote", a))
    shop.alike("GET action space of an agreement", 404, lambda: shop.space(me, f"?agreementId={theirs['agreement']}"), lambda: shop.space(me, f"?agreementId={unknown['agreement']}"))
    shop.refused("a guest quote with another price", 400, lambda: shop.execute(shop.public, "request_quote", quote_args(**{**PUBLISHED, "unitMinor": 1})))
    shop.refused("a merchant verb", 403, lambda: shop.execute(me, "close_billing_period", {"agreementId": mine["agreement"], "periodKey": "p"}))
    shop.refused("an approval by a customer", 403, lambda: shop.execute(me, *personal_decisions(mine["agreement"])[2]))
    foreign_shop = shop.customer("elsewhere", shop.other)
    shop.refused("a customer session of another shop", 401, lambda: shop.execute({**foreign_shop["headers"], **shop.public}, "read_ledger_statement", {"agreementId": mine["agreement"]}))
    shop.refused("a merchant credential of another shop names a principal", 403, lambda: shop.execute({**shop.other_admin, **shop.public}, "reserve_allocation", hold, principal=other))


def reserved_fields(shop):
    entries = [{"id": f"le-{side}", "accountId": f"acct:access:{side}", "unit": "USD", "side": side, "amountMinor": 1} for side in ("debit", "credit")]
    posting = {"tenant": shop.tenant, "id": "ltx-access", "agreementId": None, "idempotencyKey": "ltx-access", "description": "own posting", "reversalsTxId": None, "entries": entries}
    return (("ledgerTransaction", posting), ("skipInitialLedger", True), ("buyerAccountId", "acct:mine"), ("sellerAccountId", "acct:mine"), ("partyIds", ["someone"]))


def price_changes():
    return (
        ("another price", quote_args(**{**PUBLISHED, "unitMinor": 1})),
        ("another tax rate", quote_args(**{**PUBLISHED, "taxBps": 0})),
        ("another currency", quote_args(**{**PUBLISHED, "currency": "JPY"})),
        ("no quantity", quote_args(**{**PUBLISHED, "quantity": 0, "usageUnits": 1})),
        ("an evaluator the offer does not pin", {**quote_args(**PUBLISHED), "valuationPortId": "access.flat@1.0.0"}),
        ("another evaluator of the host", {**quote_args(**PUBLISHED), "valuationPortId": "veyndo.order.valuation@1.0.0"}),
        ("a tax basis of its own", quote_args(**{**PUBLISHED, "context": {"taxBasis": "gross"}})),
        ("a tax split of its own", quote_args(**{**PUBLISHED, "context": {"taxes": "[]"}})),
        ("an evaluator other than the pinned one", {**quote_args("offer-pinned", unitMinor=1500, currency="USD"), "valuationPortId": "eval.linear@1.0.0"}),
        ("an offer without a published price", quote_args("offer-unpriced", unitMinor=1, currency="USD")),
    )


def merchant_rules(shop, operator, one, mine):
    """A merchant acts as the signed-in user; acting for someone else needs the right that sets up mandates."""
    writer, reader = shop.key(["orders.read", "orders.write"]), shop.key(["orders.read"])
    named, hold = one["principal"], {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 60}
    execute = f"{MERCHANT}/execute"
    shop.refused("an order key names a principal in the body", 403, lambda: shop.execute(writer, "reserve_allocation", hold, principal=named, path=execute))
    shop.refused("an order key names a principal in the header", 403, lambda: shop.execute({**writer, "x-principal-id": named}, "reserve_allocation", hold, path=execute))
    shop.refused("an order key declares a role", 403, lambda: shop.execute(writer, "reserve_allocation", hold, path=execute, role="approver"))
    shop.refused("an order key names a principal on the verb route", 403, lambda: shop.http(
        shop.base, f"{MERCHANT}/verbs/reserve_allocation", {"args": hold, "principalId": named}, headers={**writer, "Idempotency-Key": uuid.uuid4().hex}))
    shop.refused("an order key names a principal over MCP", 403, lambda: shop.mcp({**writer, "x-principal-id": named}, "reserve_allocation", hold))
    shop.refused("an order key names a principal on the storefront", 403, lambda: shop.execute(writer, "reserve_allocation", hold, principal=named))
    beside = shop.allowed("a customer session beside a key acts as the customer", lambda: shop.execute({**writer, **one["headers"]}, "reserve_allocation", hold))
    shop.holds("the session decides the principal", beside and beside["actor"] == named, beside)
    shop.refused("a read key cannot write on the storefront for a customer", 403, lambda: shop.execute(reader, "reserve_allocation", hold, principal=named))
    shop.allowed("an order key acts as itself", lambda: shop.execute(writer, "reserve_allocation", hold, principal=operator, path=execute))
    shop.allowed("a read key reads as a named principal", lambda: shop.http(
        shop.base, f"{MERCHANT}/query", {"verb": "read_ledger_statement", "principalId": named, "args": {"agreementId": mine["agreement"]}}, headers=reader))
    shop.allowed("a read key inspects a named principal", lambda: shop.space(reader, f"?principalId={named}&role=buyer&agreementId={mine['agreement']}", f"{MERCHANT}/action-space"))
    for verb, args in personal_decisions(mine["agreement"]):
        shop.refused(f"a settings key uses {verb} in another name", 403, lambda v=verb, a=args: shop.execute(shop.admin, v, a, principal=named, path=execute))
        shop.refused(f"a settings key uses {verb} on the storefront", 403, lambda v=verb, a=args: shop.execute(shop.admin, v, a, principal=named))
        shop.refused(f"a settings key uses {verb} in another name over MCP", 403, lambda v=verb, a=args: shop.mcp({**shop.admin, "x-principal-id": named}, v, a))
    shop.allowed("a settings key acts for a named principal", lambda: shop.execute(shop.admin, "reserve_allocation", hold, principal=named, path=execute))
    whole = shop.allowed("a merchant reads the ledger of the shop", lambda: shop.execute(reader, "read_ledger_statement", {}, path=f"{MERCHANT}/query"))
    shop.holds("the merchant ledger keeps the shared revenue account", whole and any(a["id"].startswith("acct:rev:") for a in whole["result"]["accounts"]), whole)


def attestations(space):
    """The attestations an action space names, executable or blocked."""
    return [a for a in space["actions"] + space["blockedActions"] if a["verb"] == "submit_attestation"]


def customer_journey(shop, person, channel, call):
    """Quote at the published price, hold, commit, attest the own acceptance and read the own ledger."""
    me = person["headers"]
    quoted = shop.allowed(f"{channel} customer quotes", lambda: call(me, "request_quote", quote_args(), "journey-quote-" + channel))
    held = shop.allowed(f"{channel} customer holds", lambda: call(me, "reserve_allocation", {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 60}, "journey-hold-" + channel))
    if not quoted or not held:
        return
    quote = quoted["result"]["quote"]
    shop.holds(f"{channel} quote belongs to the customer at the published price", quote["principalId"] == person["principal"] and quote["totalMinor"] == 1650, quote)
    made = shop.allowed(f"{channel} customer commits", lambda: call(me, "commit_agreement", {"quoteId": quote["id"], "allocationIds": [held["result"]["allocation"]["id"]]}, "journey-commit-" + channel))
    if not made:
        return
    agreement = made["result"]["agreement"]["id"]
    shop.holds(f"{channel} customer is a party", person["principal"] in made["result"]["agreement"]["parties"], made)
    again = shop.allowed(f"{channel} commit is replayed", lambda: call(me, "commit_agreement", {"quoteId": quote["id"]}, "journey-commit-" + channel))
    shop.holds(f"{channel} replay returns the same agreement", again and again["result"]["agreement"]["id"] == agreement, again)
    ledger = shop.allowed(f"{channel} customer reads the own ledger", lambda: call(me, "read_ledger_statement", {"agreementId": agreement}))
    if ledger:
        accounts = ledger["result"]["accounts"]
        shop.holds(f"{channel} ledger shows only the customer's account", [a["balanceMinor"] for a in accounts] == [1650] and ledger["result"]["conservedNetByUnit"] == {"USD": 0}, ledger["result"])
    space = shop.allowed(f"{channel} customer inspects the own agreement", lambda: call(me, "inspect_action_space", {"agreementId": agreement}))
    if not space:
        return
    offered = attestations(space["result"])
    shop.holds(f"{channel} action space offers only the customer's acceptance", [a["obligationNodeKey"] for a in offered] == ["accept"], offered)
    if offered:
        proof = hashlib.sha256(b"accepted").hexdigest()
        attested = shop.allowed(f"{channel} customer attests the own obligation", lambda: call(me, "submit_attestation", {**offered[0]["defaults"], "proofDigest": proof}))
        shop.holds(f"{channel} attestation settles the obligation", attested and attested["result"]["newlySatisfied"] is True, attested)


def keys_are_private(shop, one, two):
    """The same idempotency key of two customers is two requests."""
    key = "shared-key-" + uuid.uuid4().hex
    for verb, args, kind in (("request_quote", quote_args(), "quote"), ("reserve_allocation", {"poolId": "pool-access", "quantity": 1, "ttlSeconds": 60}, "allocation")):
        first = shop.allowed(f"{verb} of one customer", lambda v=verb, a=args: shop.execute(one["headers"], v, a, key))
        second = shop.allowed(f"{verb} of another customer with the same key", lambda v=verb, a=args: shop.execute(two["headers"], v, a, key))
        shop.holds(f"{verb} is not replayed across customers", first and second and first["result"][kind]["id"] != second["result"][kind]["id"], second)


def pinned_evaluator(shop, person):
    """An offer whose model pins an evaluator is charged by that evaluator without the buyer naming it."""
    quoted = shop.allowed("a pinned evaluator prices the quote", lambda: shop.execute(person["headers"], "request_quote", quote_args("offer-pinned")))
    shop.holds("the pinned evaluator's formula applies", quoted and quoted["result"]["valuationPort"]["portId"] == "access.flat" and quoted["result"]["quote"]["totalMinor"] == 2000, quoted)
    space = shop.allowed("a customer sees the action space", lambda: shop.space(person["headers"]))
    for action in [a for a in (space or {}).get("actions", []) if a["verb"] == "request_quote"]:
        shop.allowed(f"advertised {action['actionId']} executes", lambda a=action: shop.execute(person["headers"], a["verb"], a["defaults"]))


def visitor(shop):
    """Someone without an account: a contact address for the order and no session."""
    email = f"visitor-{uuid.uuid4().hex[:8]}@example.test"
    address = {"firstName": "Vera", "lastName": "Visitor", "name": "Vera Visitor", "street": "Hauptstr 2", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    return {"headers": dict(shop.public), "email": email, "address": address}


def place_order(shop, person, session="", unit=None):
    """Someone buys a new product; the answer holds status, order response, total, cart token and cart ID."""
    http, base, auth = shop.http, shop.base, {"Authorization": f"Bearer {shop.owner}", **shop.public}
    sku = str(uuid.uuid4())
    http(base, "/api/merchant/products", {
        "id": sku, "revision": 0,
        "catalog": {"active": True, "parentId": None, "productNumber": f"ACC-{sku[:8]}", "options": {}, "categoryIds": []},
        "commerce": {"price": 19.99, "taxRate": 19, "stock": 10, "minPurchase": 1, "purchaseSteps": 1, "maxPurchase": None, "deliveryDays": 2, "listPrice": None, "advancedPrices": [], "media": [], "properties": {}},
        "extra": {}, "translations": {"en": {"name": "Access sensor", "description": "Reference SKU"}}}, headers=auth, expected=200)
    _, cart = http(base, "/store-api/checkout/cart", {"session": session}, headers=person["headers"], expected=200)
    buyer = {**person["headers"], "sw-context-token": cart["token"]}
    _, policy = http(base, "/store-api/legal", headers=buyer, expected=200)
    http(base, "/store-api/privacy/consent", {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}}, headers=buyer, method="PUT", expected=200)
    if unit:
        _, cart = http(base, "/store-api/b2b/select", {"unitId": unit, "revision": cart["revision"]}, headers=buyer, expected=200)
    _, cart = http(base, "/store-api/checkout/cart/line-item", {"items": [{"referencedId": sku, "quantity": 1}]}, headers=buyer, expected=200)
    chosen = {**cart["checkout"], "customerEmail": person["email"], "address": person["address"], "billingAddress": person["address"]}
    _, cart = http(base, "/store-api/checkout/context", {"revision": cart["revision"], "checkout": chosen}, headers=buyer, method="PUT", expected=200)
    total = str(cart["price"]["totalMinor"])
    status, order = http(base, "/store-api/checkout/order", {}, headers={
        **buyer, "Idempotency-Key": "access-" + sku, "x-commerce-cart-revision": str(cart["revision"]), "x-commerce-total-minor": total, "x-commerce-currency": "EUR"})
    return status, order, total, cart["token"], shop.sql(f"SELECT id FROM carts WHERE tenant='{shop.tenant}' AND token='{cart['token']}'")


def ordered(shop, person, **how):
    """The kernel agreement of a new order with its buyer's principal, the total, the order, the cart token and the cart ID."""
    status, order, total, token, cart = place_order(shop, person, **how)
    assert status == 200, (status, order)
    made, principal, parties = shop.sql(
        f"SELECT a.id, q.principal_id, a.parties FROM kernel_agreements a JOIN kernel_quotes q ON q.tenant=a.tenant AND q.id=a.quote_id "
        f"WHERE a.tenant='{shop.tenant}' AND a.idempotency_key='checkout:order:{order['id']}'").split("|")
    assert principal in parties, (principal, parties)
    return {"agreement": made, "principal": principal, "total": total, "order": order["id"], "token": token, "cart": cart}


def ask_buyer(shop, agreement):
    """An obligation of the agreement that is the buyer's word to give, as its model could have stated it; the answer is its ID."""
    return shop.sql(f"INSERT INTO kernel_obligations(tenant,id,agreement_id,node_key,debtor_party,creditor_party,type_uri,state,trigger_kind) "
                    f"VALUES('{shop.tenant}','{uuid.uuid4()}','{agreement}','inspect','buyer','merchant','veyndo:access:inspect','ready','manual') RETURNING id").splitlines()[0]


def checkout_agreement(shop, person, stranger):
    """The agreement of a signed-in checkout belongs to the customer's principal, without any mandate."""
    made = ordered(shop, person)
    agreement, total = made["agreement"], made["total"]
    shop.holds("the checkout names the account's principal", made["principal"] == person["principal"], made)
    ledger = shop.allowed("a customer reads the ledger of their checkout", lambda: shop.execute(person["headers"], "read_ledger_statement", {"agreementId": agreement}))
    shop.holds("the checkout ledger shows the customer's receivable", ledger and [str(a["balanceMinor"]) for a in ledger["result"]["accounts"]] == [total], ledger)
    space = shop.allowed("a customer inspects their checkout", lambda: shop.space(person["headers"], f"?agreementId={agreement}"))
    shop.holds("a checkout leaves nothing to the customer's attestation", space and attestations(space) == [], space and attestations(space))
    due = [line.split("|") for line in shop.sql(f"SELECT id, node_key FROM kernel_obligations WHERE tenant='{shop.tenant}' AND agreement_id='{agreement}' ORDER BY node_key").splitlines()]
    shop.holds("a checkout has obligations", len(due) > 0, due)
    for obligation_id, node in due:
        shop.refused(f"a customer attests {node} of their checkout", 403, lambda o=obligation_id: shop.execute(
            person["headers"], "submit_attestation", {"agreementId": agreement, "obligationId": o, "attestationType": "manual", "proofDigest": "0" * 64}))
    shop.refused("another customer reads that ledger", 404, lambda: shop.execute(stranger["headers"], "read_ledger_statement", {"agreementId": agreement}))
    shop.refused("the cart token alone is no kernel identity", 401, lambda: shop.execute({**shop.public, "sw-context-token": made["token"]}, "read_ledger_statement", {"agreementId": agreement}))
    shop.refused("the cart token of an account's order finds no agreement", 401, lambda: shop.space({**shop.public, "sw-context-token": made["token"]}, f"?orderId={made['order']}"))
    found = shop.allowed("a customer finds the agreement by the order", lambda: shop.space(person["headers"], f"?orderId={made['order']}"))
    shop.holds("the order's agreement is named", found and found["agreementId"] == agreement, found)


def calls_the_buyer(shop, agreement, principal):
    """An agreement as an earlier release wrote it, with another principal as its buyer."""
    shop.sql(f"UPDATE kernel_quotes SET principal_id='{principal}' WHERE tenant='{shop.tenant}' AND id=(SELECT quote_id FROM kernel_agreements WHERE tenant='{shop.tenant}' AND id='{agreement}')")
    shop.sql(f"UPDATE kernel_agreements SET parties=jsonb_build_array('{principal}','merchant') WHERE tenant='{shop.tenant}' AND id='{agreement}'")


def buyer_is_proven(shop, person, stranger):
    """The buyer of an order is the account or the cart the server knows; text sent with the cart names nobody, and an order stays with its owner whatever its agreement calls the buyer."""
    named = ordered(shop, visitor(shop), session=person["id"])
    shop.holds("a visitor's order names the cart, not the text sent with it", named["principal"] == f"principal:cart:{named['cart']}", named)
    shop.refused("the account that text names does not reach the visitor's agreement", 404, lambda: shop.execute(person["headers"], "read_ledger_statement", {"agreementId": named["agreement"]}))
    signed_in = ordered(shop, person, session="someone-else")
    shop.holds("a signed-in order names the account", signed_in["principal"] == person["principal"], signed_in)
    # An agreement of an earlier order names its buyer by the text of that cart session.
    session = "session-" + uuid.uuid4().hex[:8]
    shop.sql(f"INSERT INTO kernel_principals(tenant,id,party_ref,display_kind) SELECT tenant,'principal:{session}','{session}',display_kind FROM kernel_principals WHERE tenant='{shop.tenant}' AND id='{person['principal']}'")
    calls_the_buyer(shop, signed_in["agreement"], f"principal:{session}")
    shop.sql(f"UPDATE kernel_ledger_accounts a SET holder_ref='{session}' FROM kernel_ledger_entries e JOIN kernel_ledger_transactions t ON t.tenant=e.tenant AND t.id=e.transaction_id "
             f"WHERE a.tenant=e.tenant AND a.id=e.account_id AND a.holder_ref='{person['id']}' AND t.tenant='{shop.tenant}' AND t.agreement_id='{signed_in['agreement']}'")
    ledger = shop.allowed("a customer reads the agreement of an earlier order", lambda: shop.execute(person["headers"], "read_ledger_statement", {"agreementId": signed_in["agreement"]}))
    shop.holds("the earlier agreement shows its receivable", ledger and [str(a["balanceMinor"]) for a in ledger["result"]["accounts"]] == [signed_in["total"]], ledger)
    shop.refused("another customer does not read that agreement", 404, lambda: shop.execute(stranger["headers"], "read_ledger_statement", {"agreementId": signed_in["agreement"]}))
    # That text may even have been the ID of an account: the order still is the visitor's.
    calls_the_buyer(shop, named["agreement"], person["principal"])
    unknown = str(uuid.uuid4())
    for channel, call in (("HTTP", shop.execute), ("MCP", shop.mcp)):
        for verb in ("read_ledger_statement", "inspect_action_space"):
            shop.alike(f"{channel} an account an earlier visitor's agreement names: {verb}", 404, lambda c=call, v=verb: c(person["headers"], v, {"agreementId": named["agreement"]}), lambda c=call, v=verb: c(person["headers"], v, {"agreementId": unknown}))
    shop.allowed("the visitor keeps that agreement", lambda: shop.execute({**shop.public, "sw-context-token": named["token"]}, "read_ledger_statement", {"agreementId": named["agreement"]}))


def visitor_agreement(shop, one, mine):
    """The cart token opens the agreement of the visitor's own order, for reading and for their own word, and nothing else."""
    made, other = ordered(shop, visitor(shop)), ordered(shop, visitor(shop))
    me, agreement = {**shop.public, "sw-context-token": made["token"]}, made["agreement"]
    space = shop.allowed("a visitor finds the agreement of their order", lambda: shop.space(me, f"?orderId={made['order']}"))
    shop.holds("the action space names the agreement", space and space["agreementId"] == agreement, space)
    verbs = {a["verb"] for a in space["actions"] + space["blockedActions"]} if space else set()
    shop.holds("the visitor is offered no purchase and no merchant verb", "commit_agreement" not in verbs and verbs <= {
        "discover_offers", "inspect_action_space", "reserve_allocation", "request_quote", "read_ledger_statement", "submit_attestation"}, sorted(verbs))
    due = ask_buyer(shop, agreement)
    foreign_due = ask_buyer(shop, other["agreement"])
    accept = {"agreementId": agreement, "obligationId": due, "attestationType": "manual", "proofDigest": "1" * 64}
    for channel, call in (("HTTP", shop.execute), ("MCP", shop.mcp)):
        ledger = shop.allowed(f"{channel} a visitor reads the ledger of their order", lambda c=call: c(me, "read_ledger_statement", {"agreementId": agreement}))
        shop.holds(f"{channel} the statement shows the visitor's receivable only", ledger and [str(a["balanceMinor"]) for a in ledger["result"]["accounts"]] == [made["total"]], ledger)
        inspected = shop.allowed(f"{channel} a visitor inspects their agreement", lambda c=call: c(me, "inspect_action_space", {"agreementId": agreement}))
        shop.holds(f"{channel} only the visitor's own word is offered", inspected and [a["obligationNodeKey"] for a in attestations(inspected["result"])] == ["inspect"], inspected and attestations(inspected["result"]))
        for name, verb, args in (
            ("the ledger of another visitor's order", "read_ledger_statement", {"agreementId": other["agreement"]}),
            ("the ledger of a customer's agreement", "read_ledger_statement", {"agreementId": mine["agreement"]}),
            ("the ledger of an unknown agreement", "read_ledger_statement", {"agreementId": str(uuid.uuid4())}),
            ("the ledger of the whole shop", "read_ledger_statement", {}),
            ("the action space of another visitor's order", "inspect_action_space", {"agreementId": other["agreement"]}),
            ("an attestation on another visitor's order", "submit_attestation", {**accept, "agreementId": other["agreement"], "obligationId": foreign_due}),
        ):
            shop.refused(f"{channel} a visitor asks for {name}", 401, lambda c=call, v=verb, a=args: c(me, v, a))
        shop.refused(f"{channel} a visitor attests another order's obligation on their own", 404, lambda c=call: c(me, "submit_attestation", {**accept, "obligationId": foreign_due}))
        shop.refused(f"{channel} a visitor asks for an external effect", 403, lambda c=call: c(me, "submit_attestation", {**accept, "outboxEffect": EFFECT}))
    shop.refused("a visitor commits", 401, lambda: shop.execute(me, "commit_agreement", {"quoteId": mine["quote"]}))
    shop.refused("a visitor commits over MCP", -32602, lambda: shop.mcp(me, "commit_agreement", {"quoteId": mine["quote"]}))
    recorded = [line.split("|") for line in shop.sql(f"SELECT id, node_key FROM kernel_obligations WHERE tenant='{shop.tenant}' AND agreement_id='{agreement}' AND node_key<>'inspect' ORDER BY node_key").splitlines()]
    for obligation_id, node in recorded:
        shop.refused(f"a visitor attests {node}, which the shop settles", 403, lambda o=obligation_id: shop.execute(me, "submit_attestation", {**accept, "obligationId": o}))
    shop.refused("a visitor finds another visitor's order", 401, lambda: shop.space(me, f"?orderId={other['order']}"))
    shop.refused("a visitor finds an unknown order", 401, lambda: shop.space(me, f"?orderId={uuid.uuid4()}"))
    shop.refused("without the cart token the order stays closed", 401, lambda: shop.space(shop.public, f"?orderId={made['order']}"))
    shop.refused("a customer finds a visitor's order", 404, lambda: shop.space(one["headers"], f"?orderId={made['order']}"))
    shop.refused("a request names an order and an agreement", 400, lambda: shop.space(me, f"?orderId={made['order']}&agreementId={agreement}"))
    shop.allowed("a customer who holds the token of a visitor's order reads it", lambda: shop.execute({**one["headers"], "sw-context-token": made["token"]}, "read_ledger_statement", {"agreementId": agreement}))
    attested = shop.allowed("a visitor gives their word on their own order", lambda: shop.execute(me, "submit_attestation", accept))
    shop.holds("the word is the order's buyer's and settles the obligation", attested and attested["result"]["newlySatisfied"] and attested["result"]["attestation"]["attesterPrincipalId"] == made["principal"], attested)


def while_the_shop(shop, statement, act):
    """What `act` answers while a transaction of the shop with this statement is still open."""
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        decided = pool.submit(shop.sql, statement)
        time.sleep(.3)
        answer = act()
        decided.result()
    return answer


def shop_named_principal(shop, person, mapped):
    """A customer keeps the principal the shop gave their account, in the state the shop gave it."""
    own = "cust-" + uuid.uuid4().hex[:8]
    def name(principal, party, active=True):
        shop.http(shop.base, f"{MERCHANT}/setup", {
            "principals": [{"id": principal, "partyRef": party, "displayKind": "customer", "active": active}], "mandates": [], "pools": [], "blueprints": [], "offers": []}, headers=shop.admin, expected=200)
    name(own, person["id"])
    made = ordered(shop, person)
    shop.holds("the order names the principal the shop gave the customer", made["principal"] == own, made)
    shop.allowed("that customer reads the ledger of the order", lambda: shop.execute(person["headers"], "read_ledger_statement", {"agreementId": made["agreement"]}))
    name(own, person["id"], active=False)
    status, refused, *_ = place_order(shop, person)
    state = shop.sql(f"SELECT active FROM kernel_principals WHERE tenant='{shop.tenant}' AND id='{own}'")
    shop.holds("a deactivated customer cannot order and is told why", status == 403 and "deactivated" in (detail(refused) or ""), [status, refused])
    shop.holds("a refused order leaves the principal deactivated", state == "f", state)
    shop.holds("a refused order leaves no order", shop.sql(f"SELECT count(*) FROM orders WHERE tenant='{shop.tenant}' AND data->'orderCustomer'->>'customerId'='{person['id']}'") == "1")
    name(own, person["id"])
    shop.holds("a customer the shop admits again can order", place_order(shop, person)[0] == 200)
    first = shop.customer("first")
    decision = (f"BEGIN; INSERT INTO kernel_principals(tenant,id,party_ref,display_kind,active,revision) "
                f"VALUES('{shop.tenant}','{first['principal']}','{first['id']}','customer',false,1); SELECT pg_sleep(3); COMMIT;")
    status, state = while_the_shop(shop, decision, lambda: place_order(shop, first)[0]), f"SELECT active FROM kernel_principals WHERE tenant='{shop.tenant}' AND id='{first['principal']}'"
    shop.holds("a customer the shop deactivates during their first order cannot place it", status == 403 and shop.sql(state) == "f", [status, shop.sql(state)])
    name(mapped["principal"], "crm-" + uuid.uuid4().hex[:8])
    _, listed = shop.http(shop.base, "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}, headers=mapped["headers"])
    tools = [tool["name"] for tool in listed.get("result", {}).get("tools", [])]
    shop.holds("a customer whose principal belongs to another party keeps every other tool", len(tools) > 0 and not any(t.startswith("eis.") for t in tools), tools or listed)


def further_parties(shop, one, two):
    """A further party reads the agreement, but neither answers for its buyer nor sees totals that span agreements."""
    def agreement(person, parties=()):
        def act(verb, args, key=None):
            status, receipt = shop.execute(shop.admin, verb, args, key, principal=person["principal"], path=f"{MERCHANT}/execute")
            assert status == 200, (verb, status, receipt)
            return receipt["result"]
        quote = act("request_quote", {**quote_args(**PUBLISHED), "valuationPortId": "eval.linear@1.0.0"})["quote"]["id"]
        order = "order-" + uuid.uuid4().hex
        return order, act("commit_agreement", {"quoteId": quote, "partyIds": list(parties)}, order)["agreement"]["id"]
    _, shared = agreement(one, [two["principal"]])
    due = shop.sql(f"SELECT id FROM kernel_obligations WHERE tenant='{shop.tenant}' AND agreement_id='{shared}' AND node_key='accept'")
    accept = attestation({"agreement": shared, "accept": due})
    shop.refused("a further party attests what the buyer owes", 403, lambda: shop.execute(two["headers"], "submit_attestation", accept))
    space = shop.allowed("a further party inspects the agreement", lambda: shop.space(two["headers"], f"?agreementId={shared}"))
    shop.holds("the action space offers a further party no attestation of the buyer", space and attestations(space) == [], space and attestations(space))
    shop.allowed("the buyer attests it", lambda: shop.execute(one["headers"], "submit_attestation", accept))
    supplier = "supplier-" + uuid.uuid4().hex[:8]
    sold = [(person, *agreement(person)) for person in (one, two)]
    for (_, order, _), gross in zip(sold, (1000, 90000)):
        shares = [{"partyId": party, "role": role, "obligationId": f"ob-{role}", "shareMinor": minor, "providerVerified": True}
                  for party, role, minor in ((supplier, "executor", gross - 100), ("platform", "commission", 100))]
        shop.http(shop.base, "/api/merchant/commerce/splits", {"orderId": order, "split": {"currency": "USD", "currencyScale": 2, "grossMinor": gross, "shares": shares}}, headers=shop.admin, expected=200)
    posted = shop.sql(f"SELECT count(*) FROM kernel_ledger_accounts WHERE tenant='{shop.tenant}' AND holder_ref='{supplier}' AND agreement_id='{sold[0][2]}'")
    shop.holds("the supplier's account collects both splits", posted == "1", posted)
    for person, _, made in sold:
        ledger = shop.allowed("a customer reads the ledger of an agreement with a split", lambda p=person, m=made: shop.execute(p["headers"], "read_ledger_statement", {"agreementId": m}))
        shown = ledger["result"] if ledger else {"accounts": [], "transactions": []}
        ids = {account["id"] for account in shown["accounts"]}
        shop.holds("the statement shows the customer's receivable only", [a["balanceMinor"] for a in shown["accounts"]] == [1650], shown["accounts"])
        shop.holds("its postings touch no other account", {e["accountId"] for t in shown["transactions"] for e in t["entries"]} == ids, shown["transactions"])
        asked = shop.allowed("a customer asks for the supplier's account", lambda p=person, m=made: shop.execute(p["headers"], "read_ledger_statement", {"agreementId": m, "accountId": f"acct:party:{supplier}:USD"}))
        shop.holds("the supplier's account stays with the shop", asked and asked["result"]["accounts"] == [], asked)
    partner_money(shop, supplier, *sold[0][1:])


def partner_money(shop, supplier, order, agreement):
    """What the shop owes a partner needs the right to read payments, on every view of the books; the order's own accounts do not."""
    def views(headers):
        statement = lambda args: shop.execute(headers, "read_ledger_statement", args, path=f"{MERCHANT}/query")
        return {
            "the statement of the agreement": lambda: statement({"agreementId": agreement}),
            "the statement of the whole shop": lambda: statement({}),
            "the statement of the supplier's account": lambda: statement({"agreementId": agreement, "accountId": f"acct:party:{supplier}:USD"}),
            "the order's projection": lambda: shop.http(shop.base, f"/api/merchant/orders/{order}/projection", headers=headers),
            "the agreement": lambda: shop.http(shop.base, f"/api/merchant/commerce/agreements/{agreement}", headers=headers),
            "its replay": lambda: shop.http(shop.base, f"/api/merchant/commerce/agreements/{agreement}?verify=replay", headers=headers),
        }
    def parts(payload):
        found = payload.get("result", payload)
        projection = found.get("kernelProjection", found)
        return found.get("withheld"), {account["accountKind"] for account in projection.get("accounts", projection.get("ledgerAccounts"))}
    partners = {"escrow", "payable"}
    for name, call in views(shop.key(["orders.read"])).items():
        seen = shop.allowed(f"an order key reads {name}", call)
        withheld, kinds = parts(seen) if seen else (None, set())
        shop.holds(f"{name} names what an order key does not see", withheld == ["escrow", "payable", "settled"], withheld)
        shop.holds(f"{name} shows an order key no partner money", seen and supplier not in json.dumps(seen) and not kinds & {*partners, "settled"}, seen)
        shop.holds(f"{name} keeps the order's own accounts", "receivable" in kinds or "supplier's" in name, sorted(kinds))
    for name, call in views(shop.key(["orders.read", "payments.read"])).items():
        seen = shop.allowed(f"a finance key reads {name}", call)
        withheld, kinds = parts(seen) if seen else (None, set())
        shop.holds(f"{name} is complete for a finance key", withheld == [] and supplier in json.dumps(seen) and "payable" in kinds, seen)


def public_doors(shop, mine):
    """Public routes beside the EIS dispatcher show free capacity, published offers and storefront deployments, nothing of an order, a draft or the admin."""
    http, base, pool = shop.http, shop.base, "access-room"
    http(base, "/api/merchant/commerce/capacity/pools", {"resourceKey": pool, "totalCapacity": 5}, headers=shop.admin, expected=200)
    window = {"resourceKey": pool, "startsAt": 1_900_000_000, "endsAt": 1_900_003_600, "quantity": 1}
    http(base, "/api/merchant/commerce/capacity/reserve", {**window, "orderId": mine["agreement"]}, headers=shop.admin, expected=200)
    reserve = "/store-api/commerce/capacity/reserve"
    _, cart = http(base, "/store-api/checkout/cart", {}, headers=shop.public, expected=200)
    visitor = {**shop.public, "sw-context-token": cart["token"]}
    for field in ("orderId", "id"):
        shop.refused(f"a storefront hold with {field}", 400, lambda f=field: http(base, reserve, {**window, f: "someone"}, headers=visitor))
    shop.refused("a storefront hold without a cart", 400, lambda: http(base, reserve, window, headers=shop.public))
    shop.allowed("a visitor books a window for the cart", lambda: http(base, reserve, window, headers=visitor))
    seen = shop.allowed("a visitor sees the taken windows", lambda: http(base, f"/store-api/commerce/capacity/{pool}", headers=shop.public))
    taken = seen["allocations"] if seen else []
    shop.holds("a taken window names time and quantity only", len(taken) == 2 and all(set(row) == {"startsAt", "endsAt", "quantity"} for row in taken), taken)
    active = "/store-api/commerce/glass/active?surface="
    shop.refused("a visitor reads the admin deployment", 403, lambda: http(base, active + "admin", headers=shop.public))
    shop.allowed("a visitor reads the storefront deployment", lambda: http(base, active + "storefront", headers=shop.public))
    channels = shop.key(["channels.read", "channels.manage"])
    shop.refused("a channels key builds an experience for an agreement", 403, lambda: http(
        base, "/api/merchant/commerce/glass/runs", {"modelLockId": "access-plan@1.0.0", "surface": "admin", "agreementId": mine["agreement"]}, headers=channels))


def offers_on_sale(shop, one):
    """The storefront lists what can be bought; a merchant also sees drafts and offers without a price."""
    for name, headers, all_offers in (("a visitor", shop.public, False), ("a customer", one["headers"], False), ("a merchant", shop.admin, True)):
        found = shop.allowed(f"{name} discovers offers", lambda h=headers, m=all_offers: shop.execute(h, "discover_offers", {}, path=f"{MERCHANT}/query" if m else EXECUTE))
        ids = {row["offer"]["id"] for row in found["result"]["offers"]} if found else set()
        shop.holds(f"{name} sees the offers on sale", {"offer-access", "offer-pinned"} <= ids, sorted(ids))
        hidden = {"offer-draft", "offer-unpriced"}
        shop.holds(f"{name} sees drafts and unpriced offers: {all_offers}", ids & hidden == (hidden if all_offers else set()), sorted(ids))
        if not all_offers:
            shop.holds(f"{name} sees no offer a checkout pinned for its own order", not any(i.startswith("offer:") for i in ids), sorted(ids))
            space = shop.allowed(f"{name} inspects the actions", lambda h=headers: shop.space(h))
            named = {a["defaults"].get("offerId") for a in space["actions"] + space["blockedActions"] if a["verb"] == "request_quote"} if space else set()
            shop.holds(f"{name} is offered quotes on those offers only", named <= {"offer-access", "offer-pinned"} and named, sorted(map(str, named)))


def durations_are_limited(shop, one):
    """Capacity is held for a day and a price for thirty days at most, whoever asks."""
    merchant = f"{MERCHANT}/execute"
    for name, headers, path in (("a visitor", shop.public, EXECUTE), ("a customer", one["headers"], EXECUTE), ("a merchant", shop.admin, merchant)):
        def hold(seconds, h=headers, p=path):
            return shop.execute(h, "reserve_allocation", {"poolId": "pool-access", "quantity": 1, "ttlSeconds": seconds}, path=p)
        def quote(seconds, h=headers, p=path):
            port = {"valuationPortId": "eval.linear@1.0.0"} if p == merchant else {}
            return shop.execute(h, "request_quote", {**quote_args(**PUBLISHED), **port, "ttlSeconds": seconds}, path=p)
        for what, ask, most in (("holds capacity", hold, 86_400), ("fixes a price", quote, 2_592_000)):
            shop.allowed(f"{name} {what} for the longest time", lambda a=ask, m=most: a(m))
            for seconds in (most + 1, 10 ** 12, 0, -60):
                shop.refused(f"{name} {what} for {seconds} seconds", 400, lambda a=ask, s=seconds: a(s))


def triggers_are_known(shop, mine):
    """A model or an amendment with a trigger nothing in the kernel acts on is refused."""
    model = blueprint("access-trigger")
    model["obligations"][0]["triggerKind"] = "whenever"
    before = shop.sql(f"SELECT count(*) FROM kernel_model_locks WHERE tenant='{shop.tenant}'")
    _, refused = shop.refused("a model with an unknown trigger", 400, lambda: shop.http(shop.base, f"{MERCHANT}/setup", {"blueprints": [model]}, headers=shop.admin))
    shop.holds("the refusal names obligation and trigger", "accept" in (refused or "") and "whenever" in (refused or ""), refused)
    unknown = {"agreementId": mine["agreement"], "reason": "inspection", "deltaDag": {"add_nodes": [obligation("inspect", "buyer", "merchant", trigger="whenever")]}}
    _, refused = shop.refused("a proposal with an unknown trigger", 400, lambda: shop.execute(shop.admin, "propose_amendment", unknown, path=f"{MERCHANT}/execute"))
    shop.holds("the refused proposal names the trigger", "whenever" in (refused or ""), refused)
    shop.holds("no lock is published", shop.sql(f"SELECT count(*) FROM kernel_model_locks WHERE tenant='{shop.tenant}'") == before)


def linked_agent(shop, person):
    """Headers of an agent the customer allowed to read their orders."""
    key, link, tenant = "val_" + uuid.uuid4().hex * 2, uuid.uuid4().hex, shop.tenant
    shop.sql(f"""INSERT INTO agent_gateway_settings(tenant,linking,updated_by) VALUES('{tenant}',true,'access') ON CONFLICT DO NOTHING;
      INSERT INTO personal_agents(tenant,id,name,client_id,redirect_uris,active,created_by)
        VALUES('{tenant}','agent-access','Agent','https://agent.example.test',jsonb_build_array('https://agent.example.test/cb'),true,'access') ON CONFLICT DO NOTHING;
      INSERT INTO customer_sessions(digest,tenant,email,expires_at) VALUES('{link}','{tenant}','{person["email"]}',now()+interval '1 hour');
      INSERT INTO agent_links(tenant,id,agent_id,customer_id,status,requested_scopes,scopes,redirect_uri,code_challenge,access_digest,access_expires_at,session_digest,request_expires_at)
        VALUES('{tenant}','{link}','agent-access','{person["id"]}','active','{{orders}}','{{orders}}','https://agent.example.test/cb','{"c" * 43}',
          '{hashlib.sha256(key.encode()).hexdigest()}',now()+interval '1 hour','{link}',now()+interval '1 hour')""")
    return {**shop.public, "Authorization": "Bearer " + key}


def company_rules(shop, stranger):
    """An employee acts as the company's principal within the rights of their purchasing unit; whoever left the company does not."""
    auth = {"Authorization": f"Bearer {shop.owner}", **shop.public}
    buyer, colleague, reader, former = (shop.customer(name) for name in ("company-buyer", "company-colleague", "company-reader", "company-former"))
    def b2b(operation, data):
        return shop.http(shop.base, f"/api/b2b/{operation}", data, headers=auth, expected=200)[1]
    names = {"en-GB": "Acme", "en": "Acme"}
    b2b("company.save", {"id": "acme", "revision": 0, "data": {"name": names, "active": True}})
    unit = {"name": names, "active": True, "currency": "EUR", "restrictedCatalog": False, "requirePurchaseOrder": False}
    units = {name: b2b("unit.save", {"id": name, "companyId": "acme", "revision": 0, "data": unit})["revision"] for name in ("it", "sales")}
    def member(person, permissions, name="it", active=True, revision=0):
        return b2b("member.save", {"unitId": name, "customerId": person["id"], "revision": revision, "data": {"active": active, "permissions": permissions}})["revision"]
    member(buyer, ["buy"]); member(reader, ["companyOrders"]); member(colleague, ["buy"], "sales")
    left = member(former, ["buy", "companyOrders"])
    company = "principal:company:acme"
    made = ordered(shop, buyer, unit="it")
    shop.holds("a company purchase names the company's principal", made["principal"] == company, made)
    theirs = ordered(shop, former, unit="it")
    read = ("read_ledger_statement", {"agreementId": made["agreement"]})
    for name, person in (("the employee who ordered", buyer), ("a colleague who sees the unit's orders", reader)):
        ledger = shop.allowed(f"{name} reads the company's agreement", lambda p=person: shop.execute(p["headers"], *read))
        shop.holds(f"{name} acts as the company", ledger and ledger["actor"] == company and [str(a["balanceMinor"]) for a in ledger["result"]["accounts"]] == [made["total"]], ledger)
        shop.allowed(f"{name} finds it by the order", lambda p=person: shop.space(p["headers"], f"?orderId={made['order']}"))
        shop.allowed(f"{name} names the company", lambda p=person: shop.execute(p["headers"], *read, principal=company))
    # An agent acts for the shopper who linked it: their own orders, not those a colleague placed for the employer.
    private = ordered(shop, reader)
    agent = linked_agent(shop, reader)
    shop.allowed("an employee's agent reads the employee's own order", lambda: shop.mcp(agent, "read_ledger_statement", {"agreementId": private["agreement"]}))
    shop.refused("an employee's agent reads a colleague's company order", 404, lambda: shop.mcp(agent, *read))
    for name, person in (("a colleague of another unit", colleague), ("someone outside the company", stranger)):
        shop.refused(f"{name} reads the company's agreement", 404, lambda p=person: shop.execute(p["headers"], *read))
    shop.refused("a colleague of another unit names the company", 404, lambda: shop.execute(colleague["headers"], *read, principal=company))
    shop.refused("someone outside the company names it", 403, lambda: shop.execute(stranger["headers"], *read, principal=company))
    shop.refused("an employee names a company they do not belong to", 403, lambda: shop.execute(buyer["headers"], *read, principal="principal:company:other"))
    shop.refused("the token of a company's cart is no kernel identity", 401, lambda: shop.execute({**shop.public, "sw-context-token": made["token"]}, *read))
    shop.allowed("an employee reads their own company order", lambda: shop.execute(former["headers"], "read_ledger_statement", {"agreementId": theirs["agreement"]}))
    member(former, ["buy", "companyOrders"], active=False, revision=left)
    shop.refused("whoever left the company loses its agreements", 404, lambda: shop.execute(former["headers"], "read_ledger_statement", {"agreementId": theirs["agreement"]}))
    earlier = ordered(shop, former)["principal"]
    calls_the_buyer(shop, theirs["agreement"], earlier)
    shop.refused("whoever left the company loses its earlier agreements that name them", 404, lambda: shop.execute(former["headers"], "read_ledger_statement", {"agreementId": theirs["agreement"]}))
    shop.refused("whoever left the company cannot name it", 403, lambda: shop.execute(former["headers"], *read, principal=company))
    # Beyond reading, the company needs a mandate of the shop like any other buyer, and the employee the right to buy.
    verbs = ["reserve_allocation", "request_quote", "commit_agreement", "submit_attestation", "propose_amendment", "accept_amendment"]
    offer = {"id": "offer-company", "modelLockId": "access-plan@1.0.0", "offerVersion": 1, "parameters": {"priceMinor": 1500, "taxBps": 1000, "currency": "EUR"}, "active": True}
    shop.http(shop.base, f"{MERCHANT}/setup", {
        "mandates": [{"id": "m-acme", "principalId": company, "role": "buyer", "allowedActions": verbs, "active": True}], "offers": [offer]}, headers=shop.admin, expected=200)
    ask = quote_args("offer-company")
    shop.refused("a reader requests a quote for the company", 403, lambda: shop.execute(reader["headers"], "request_quote", ask, principal=company))
    def quoted(wanted=ask):
        found = shop.allowed("an employee requests a quote for the company", lambda: shop.execute(buyer["headers"], "request_quote", wanted, principal=company))
        shop.holds("the quote is the company's", found and found["result"]["quote"]["principalId"] == company, found)
        return {"quoteId": found["result"]["quote"]["id"]}
    bound = shop.allowed("an employee binds an agreement for the company", lambda: shop.execute(buyer["headers"], "commit_agreement", quoted(), principal=company))
    direct = bound["result"]["agreement"]["id"] if bound else "missing"
    shop.holds("the company is its party, not the employee", bound and company in bound["result"]["agreement"]["parties"] and buyer["principal"] not in bound["result"]["agreement"]["parties"], bound)
    shop.allowed("a colleague who buys for the company sees it", lambda: shop.execute(colleague["headers"], "read_ledger_statement", {"agreementId": direct}, principal=company))
    accept = shop.sql(f"SELECT id FROM kernel_obligations WHERE tenant='{shop.tenant}' AND agreement_id='{direct}' AND node_key='accept'")
    word = {"agreementId": direct, "obligationId": accept, "attestationType": "accept", "proofDigest": "2" * 64}
    shop.refused("a reader gives the company's word", 403, lambda: shop.execute(reader["headers"], "submit_attestation", word, principal=company))
    given = shop.allowed("a buyer gives the company's word", lambda: shop.execute(buyer["headers"], "submit_attestation", word, principal=company))
    shop.holds("the attester is the company", given and given["result"]["attestation"]["attesterPrincipalId"] == company, given)
    people_of_a_company(shop, company, direct, buyer, colleague, quoted)
    def asked(change):
        proposed = shop.allowed("the shop proposes a change to the company", lambda: shop.execute(shop.admin, "propose_amendment", {"agreementId": direct, "reason": "inspection", **change}, path=f"{MERCHANT}/execute"))
        amendment = proposed["result"]["amendment"] if proposed else {"id": "missing", "digest": "0" * 64}
        return {"agreementId": direct, "amendmentId": amendment["id"], "proposalDigest": amendment["digest"]}
    added = asked({"deltaDag": {"add_nodes": [{**obligation("clean", "buyer", "merchant"), "payload": {"amountMinor": 900, "currency": "EUR"}}]}})
    shop.refused("a reader accepts a change for the company", 403, lambda: shop.execute(reader["headers"], "accept_amendment", added, principal=company))
    limited = {**unit, "approvalAboveMinor": 500}
    units["it"] = b2b("unit.save", {"id": "it", "companyId": "acme", "revision": units["it"], "data": limited})["revision"]
    shop.refused("a unit's limit covers what a change adds", 403, lambda: shop.execute(buyer["headers"], "accept_amendment", added, principal=company))
    shop.refused("an employee under a limit proposes no change of their own", 403, lambda: shop.execute(buyer["headers"], "propose_amendment", {"agreementId": direct, "reason": "later"}, principal=company))
    units["it"] = b2b("unit.save", {"id": "it", "companyId": "acme", "revision": units["it"], "data": unit})["revision"]
    changed = shop.allowed("an employee accepts a change for the company", lambda: shop.execute(buyer["headers"], "accept_amendment", added, principal=company))
    shop.holds("the company approved it", changed and changed["result"]["amendment"]["approvedByPrincipalId"] == company, changed)
    abroad = quoted(quote_args(**PUBLISHED))
    shop.refused("a unit does not commit in a currency other than its own", 403, lambda: shop.execute(buyer["headers"], "commit_agreement", abroad, principal=company))
    for rule in ({"budgetMinor": 100_000}, {"approvalAboveMinor": 1_000}, {"requirePurchaseOrder": True}, {"restrictedCatalog": True}):
        waiting = quoted()
        units["it"] = b2b("unit.save", {"id": "it", "companyId": "acme", "revision": units["it"], "data": {**unit, **rule}})["revision"]
        shop.refused(f"a unit with {sorted(rule)[0]} leaves the purchase to the company cart", 403, lambda w=waiting: shop.execute(buyer["headers"], "commit_agreement", w, principal=company))
    units["it"] = b2b("unit.save", {"id": "it", "companyId": "acme", "revision": units["it"], "data": unit})["revision"]
    shop.http(shop.base, f"{MERCHANT}/setup", {"principals": [{"id": company, "partyRef": "company:acme", "displayKind": "company", "active": False}]}, headers=shop.admin, expected=200)
    status, refused, *_ = place_order(shop, buyer, unit="it")
    shop.holds("a deactivated company cannot order through its employee", status == 403 and "deactivated" in (detail(refused) or ""), [status, refused])
    shop.holds("the employee's own purchases go on", place_order(shop, buyer)[0] == 200)


def people_of_a_company(shop, company, direct, buyer, colleague, quoted):
    """Who bound the company stays known by reference, two of its people never share a request, and a policy that changes meanwhile counts."""
    def acts(agreement):
        seen = shop.allowed("the shop reads who acted", lambda: shop.http(shop.base, f"/api/merchant/commerce/agreements/{agreement}", headers=shop.key(["orders.read"])))
        return [(act["verb"], act["principalId"], act["personRef"]) for act in seen["acts"]] if seen else []
    def commit(person, quote, key):
        return shop.execute(person["headers"], "commit_agreement", quote, key, principal=company)
    shop.holds("the agreement names the employee who bound it and who gave the company's word", acts(direct) == [("commit_agreement", company, buyer["id"]), ("submit_attestation", company, buyer["id"])], acts(direct))
    key, quotes = uuid.uuid4().hex, [quoted(), quoted()]
    made = [shop.allowed(f"an employee binds with a shared key ({name})", lambda p=person, q=quote: commit(p, q, key)) for name, person, quote in zip(("first", "second"), (buyer, colleague), quotes)]
    ids = [found["result"]["agreement"]["id"] if found else None for found in made]
    shop.holds("two employees with one key bind two agreements", None not in ids and ids[0] != ids[1], ids)
    again = shop.allowed("an employee repeats their request", lambda: commit(buyer, quotes[0], key))
    shop.holds("the repeated request is the same agreement", again and again["result"]["agreement"]["id"] == ids[0], again)
    for agreement, person in zip(ids, (buyer, colleague)):
        shop.holds("each of them is named once on their own", acts(agreement) == [("commit_agreement", company, person["id"])], acts(agreement))
    asks = [shop.allowed("an employee requests a quote with a shared key", lambda p=person: shop.execute(p["headers"], "request_quote", quote_args("offer-company"), key, principal=company)) for person in (buyer, colleague)]
    shop.holds("two employees with one key get two quotes", None not in asks and asks[0]["result"]["quote"]["id"] != asks[1]["result"]["quote"]["id"], asks)
    # The unit lowers its limit in a transaction that is still open when the employee binds.
    where = f"WHERE tenant='{shop.tenant}' AND company_id='acme'"
    late = quoted()
    before = shop.sql(f"SELECT count(*) FROM kernel_agreements WHERE tenant='{shop.tenant}'")
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        change = pool.submit(shop.sql, f"BEGIN; UPDATE b2b_units SET data=data||'{{\"approvalAboveMinor\":1}}' {where}; SELECT pg_sleep(1.5); COMMIT;")
        time.sleep(0.5)
        status, answer = commit(buyer, late, uuid.uuid4().hex)
        change.result()
    shop.holds("a limit that takes effect while an employee binds refuses it", status == 403 and "company cart" in (detail(answer) or ""), [status, answer])
    shop.holds("and leaves no agreement", shop.sql(f"SELECT count(*) FROM kernel_agreements WHERE tenant='{shop.tenant}'") == before)
    shop.sql(f"UPDATE b2b_units SET data=data-'approvalAboveMinor' {where}")
    shop.allowed("the same quote binds once the unit leaves it to the employee", lambda: commit(buyer, late, uuid.uuid4().hex))


def kernel_rows(shop, pattern):
    """How many rows of the shop hold text that matches the pattern, for every kernel table that has any."""
    tables = shop.sql("SELECT c.table_name FROM information_schema.columns c WHERE c.table_schema='public' AND c.table_name LIKE 'kernel\\_%' AND c.column_name='tenant' ORDER BY 1").splitlines()
    assert "kernel_state_events" in tables and len(tables) > 15, tables
    found = shop.sql(" UNION ALL ".join(f"SELECT '{table}' || ':' || count(*) FROM {table} t WHERE tenant='{shop.tenant}' AND t::text ~* '{pattern}' HAVING count(*)>0" for table in tables))
    return found.splitlines()


def kernel_names_nobody(shop, one):
    """The kernel keeps references to people: it refuses names and contact data, and after every journey above it holds none."""
    made = ordered(shop, one)
    due = ask_buyer(shop, made["agreement"])
    word = {"agreementId": made["agreement"], "obligationId": due, "attestationType": "manual", "proofDigest": "3" * 64}
    for what, evidence in (("an address", {"contact": "vera@example.test"}), ("a telephone number", {"contact": "+4915123456789"}), ("a name", {"firstName": "Vera"}), ("words", {"receiver": "Vera Visitor"})):
        for name, headers, path in (("a customer", one["headers"], EXECUTE), ("a merchant", shop.admin, f"{MERCHANT}/execute")):
            shop.refused(f"{name} proves a fact with {what}", 400, lambda h=headers, p=path, e=evidence: shop.execute(h, "submit_attestation", {**word, "evidence": e}, path=p))
    shop.allowed("a proof that refers to a record", lambda: shop.execute(one["headers"], "submit_attestation", {**word, "evidence": {"deliveryId": "delivery-1", "parcels": 2}}))
    for party in ("vera@example.test", "Vera Visitor"):
        shop.refused(f"a principal stands for {party!r}", 400, lambda p=party: shop.http(shop.base, f"{MERCHANT}/setup", {"principals": [{"id": "principal:crm", "partyRef": p, "displayKind": "customer", "active": True}]}, headers=shop.admin))
        shop.refused(f"a principal is called {party!r}", 400, lambda p=party: shop.http(shop.base, f"{MERCHANT}/setup", {"principals": [{"id": p, "partyRef": "crm-1", "displayKind": "customer", "active": True}]}, headers=shop.admin))
        split = {"currency": "USD", "currencyScale": 2, "grossMinor": 100, "shares": [{"partyId": party, "role": "executor", "obligationId": "ob-executor", "shareMinor": 100, "providerVerified": True}]}
        shop.refused(f"a share belongs to {party!r}", 400, lambda s=split: shop.http(shop.base, "/api/merchant/commerce/splits", {"orderId": made["order"], "split": s}, headers=shop.admin))
    model = blueprint("access-contact")
    model["obligations"][0]["payload"] = {"notify": "vera@example.test"}
    shop.refused("a model carries contact data in an obligation", 400, lambda: shop.http(shop.base, f"{MERCHANT}/setup", {"blueprints": [model]}, headers=shop.admin))
    shop.refused("an amendment carries contact data", 400, lambda: shop.execute(shop.admin, "propose_amendment", {"agreementId": made["agreement"], "reason": "vera@example.test asked for it"}, path=f"{MERCHANT}/execute"))
    shop.refused("a merchant repeats under an address", 400, lambda: shop.execute(shop.admin, "request_quote", {**quote_args(**PUBLISHED), "valuationPortId": "eval.linear@1.0.0"}, "vera@example.test", path=f"{MERCHANT}/execute"))
    shop.allowed("a customer repeats under any key", lambda: shop.execute(one["headers"], "request_quote", quote_args(**PUBLISHED), "vera@example.test"))
    texts_are_references(shop, one, word)
    held = kernel_rows(shop, "@example[.]test|Vera|Visitor|Access Buyer|Hauptstr|firstName|lastName|postalCode")
    shop.holds("no kernel table names a person", held == [], held)


def texts_are_references(shop, one, word):
    """Every text a caller chooses and the kernel keeps: a verb's argument, an effect, a model, an offer, a pool and a mandate."""
    merchant, address = f"{MERCHANT}/execute", "vera@example.test"
    port = {"valuationPortId": "eval.linear@1.0.0"}
    for text in (address, "Vera Visitor"):
        chosen = quote_args(**PUBLISHED, selectionKey=text)
        shop.refused(f"a visitor's quote is for {text!r}", 400, lambda a=chosen: shop.execute(shop.public, "request_quote", a))
        shop.refused(f"a merchant's quote is for {text!r}", 400, lambda a=chosen: shop.execute(shop.admin, "request_quote", {**a, **port}, path=merchant))
        for field in ("attestationType", "proofDigest"):
            for name, headers, path in (("a customer", one["headers"], EXECUTE), ("a merchant", shop.admin, merchant)):
                shop.refused(f"{name} attests with {field} {text!r}", 400, lambda h=headers, p=path, f=field, t=text: shop.execute(h, "submit_attestation", {**word, f: t}, path=p))
    shop.http(shop.base, "/api/merchant/commerce/capacity/pools", {"resourceKey": "Room 7", "totalCapacity": 9, "unit": "seat"}, headers=shop.admin, expected=200)
    for name, headers, area in (("a visitor", shop.public, "/store-api"), ("a merchant", shop.admin, "/api/merchant")):
        for text in (address, "Vera Visitor"):
            booking = {"id": text, "resourceKey": "Room 7", "startsAt": 2_000_000_000, "endsAt": 2_000_003_600, "quantity": 1}
            shop.refused(f"{name} books a window under {text!r}", 400, lambda h=headers, a=area, b=booking: shop.http(shop.base, f"{a}/commerce/capacity/reserve", b, headers=h))
    delivery = attestation(agreement_for(shop, one), "deliver")
    for field, value in (("adapterId", address), ("action", address), ("payload", {"notify": address})):
        shop.refused(f"an effect has {field} {value!r}, and the fact it belongs to is not attested", 400, lambda f=field, v=value: shop.execute(
            shop.admin, "submit_attestation", {**delivery, "outboxEffect": {**EFFECT, f: v}}, path=merchant))
    reading = {"agreementId": word["agreementId"], "periodKey": "p1", "meterKey": "hours", "quantity": 1, "unit": address}
    shop.refused("a meter counts in an address", 400, lambda: shop.execute(shop.admin, "record_meter_reading", reading, path=merchant))
    added = {"agreementId": word["agreementId"], "reason": "inspection", "amendmentId": address, "deltaDag": {"add_nodes": [obligation("again", "buyer", "merchant")]}}
    shop.refused("an amendment is called by an address", 400, lambda: shop.execute(shop.admin, "propose_amendment", added, path=merchant))
    mandate = {"id": "m-reference", "principalId": one["principal"], "role": "buyer", "allowedActions": ["request_quote"], "active": True}
    pool = {"id": "pool-reference", "owner": "access", "kind": "unit", "resourceId": "reference", "rev": 1, "capacity": 1, "unit": "unit"}
    offer = {"id": "offer-reference", "modelLockId": "access-plan@1.0.0", "offerVersion": 1, "parameters": {"priceMinor": 1, "currency": "USD"}, "active": True}
    owed = blueprint("access")["obligations"]
    kept = [("mandates", {**mandate, field: value}) for field, value in (("id", address), ("role", address), ("allowedActions", [address]))]
    kept += [("pools", {**pool, field: address}) for field in ("id", "owner", "kind", "resourceId", "unit")]
    kept += [("offers", {**offer, "id": address}), ("offers", {**offer, "parameters": {**offer["parameters"], "note": address}})]
    kept += [("blueprints", blueprint(address)), ("blueprints", {**blueprint("access-default"), "parameters": {"desk": {"unit": "resource_ref", "default": f"access:unit:{address}"}}})]
    kept += [("blueprints", {**blueprint("access-" + field), "obligations": [{**owed[0], field: address}, *owed[1:]]}) for field in ("creditorParty", "typeUri")]
    for part, entry in kept:
        shop.refused(f"a setup with {address!r} in {part} {json.dumps(entry)[:60]}", 400, lambda p=part, e=entry: shop.http(shop.base, f"{MERCHANT}/setup", {p: [e]}, headers=shop.admin))


def check(base, sql, http, register, flat_wat):
    """Run every rule and report all deviations together."""
    shop = Shop(base, sql, http, register)
    one, two, buyer = shop.customer("one"), shop.customer("two"), shop.customer("checkout")
    named, mapped = shop.customer("named"), shop.customer("mapped")
    operator = provision(shop, one, two, flat_wat)
    mine, theirs = agreement_for(shop, one), agreement_for(shop, two)
    anonymous_rules(shop, one, mine)
    foreign_rules(shop, one, two, mine, theirs)
    merchant_rules(shop, operator, one, mine)
    customer_journey(shop, one, "HTTP", shop.execute)
    customer_journey(shop, two, "MCP", shop.mcp)
    keys_are_private(shop, one, two)
    pinned_evaluator(shop, one)
    checkout_agreement(shop, buyer, one)
    buyer_is_proven(shop, buyer, one)
    visitor_agreement(shop, one, mine)
    shop_named_principal(shop, named, mapped)
    further_parties(shop, one, two)
    public_doors(shop, mine)
    offers_on_sale(shop, one)
    durations_are_limited(shop, one)
    triggers_are_known(shop, mine)
    company_rules(shop, one)
    kernel_names_nobody(shop, one)
    assert not shop.wrong, f"{len(shop.wrong)} of {shop.results} EIS access rules do not hold:\n" + "\n".join(shop.wrong)
    return {"rules": shop.results}
