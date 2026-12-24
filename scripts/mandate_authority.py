#!/usr/bin/env python3
"""Real PostgreSQL/HTTP verification of mandates: one limit under parallel actions, approvals of one action by another person, accepted proposals of the other party, and their history."""
import concurrent.futures
import json
import time
import uuid

from modular_commerce_p03 import check, checks, database, register_customer, req
from testing.kernel_replay import differences, rebuild
from testing.usage_agreement import usage_agreement

EIS = "/api/merchant/commerce/eis"
MANDATES = "/api/merchant/commerce/mandates"
SHOP = "/store-api/commerce/eis"
PASSWORD = "Synthetic-mandate-password-2026!"
ROLE = "mandate_agent"
RIGHTS = ["settings.read", "orders.read", "orders.write", "b2b.manage"]
BUYER_VERBS = ["reserve_allocation", "request_quote", "commit_agreement", "propose_amendment", "accept_amendment", "submit_attestation"]


class Shop:
    """One synthetic shop: the owner, two employees with their own logins and one signed-in customer."""

    def __init__(self, suffix):
        made = req("/api/auth/register", {
            "workspaceId": f"mandates-{suffix}", "workspaceName": "Mandate shop", "name": "Mandate Owner",
            "email": f"mandates-{suffix}@example.test", "password": PASSWORD})
        self.tenant, self.suffix = made["workspace"], suffix
        self.owner = {"x-tenant": self.tenant, "Authorization": "Bearer " + made["token"]}
        req(f"/api/workspace/roles/{ROLE}", {"revision": 0, "data": {"name": {"en-GB": ROLE}, "permissions": RIGHTS, "active": True}},
            headers=self.owner, method="PUT")
        self.agent, self.chief = self.member("agent"), self.member("chief")
        address = {"firstName": "Mandate", "lastName": "Buyer", "name": "Mandate Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
        self.customer = register_customer({"x-tenant": self.tenant}, f"mandate-buyer-{suffix}@example.test", address)
        self.id = {name: self.space(who)["actor"] for name, who in (("agent", self.agent), ("chief", self.chief))}
        self.id["buyer"] = self.space(self.customer, path=SHOP)["actor"]
        assert len(set(self.id.values())) == 3, self.id
        self.setup(
            principals=[{"id": pid, "partyRef": pid.removeprefix("principal:"), "displayKind": "person", "active": True} for pid in self.id.values()],
            mandates=[self.mandate("m-buyer", "buyer", allowedActions=BUYER_VERBS)],
            blueprints=[blueprint()],
            offers=[{"id": "offer-m", "modelLockId": "mandate-plan@1.0.0", "offerVersion": 1,
                     "parameters": {"priceMinor": 10000, "taxBps": 0, "currency": "EUR"}, "active": True}])

    def member(self, name, role=ROLE):
        invited = req("/api/workspace/invitations", {"role": role, "email": f"mandate-{name}-{self.suffix}@example.test"}, headers=self.owner)
        made = req("/api/auth/accept", {"name": f"Mandate {name.title()}", "password": PASSWORD, "invitationToken": invited["token"]})
        return {"x-tenant": self.tenant, "Authorization": "Bearer " + made["token"]}

    def mandate(self, mid, holder, **fields):
        return {"id": mid, "principalId": self.id[holder], "role": "operator", "allowedActions": ["*"], "active": True, **fields}

    def setup(self, **body):
        return req(f"{EIS}/setup", body, headers=self.owner)

    def space(self, who, query="", path=EIS):
        return req(f"{path}/action-space{query}", headers=who)

    def run(self, who, verb, args, key=None, expected=200):
        """One verb for whoever is signed in; a refusal returns its first problem."""
        path = SHOP if who is self.customer else EIS
        answer = req(f"{path}/execute", {"verb": verb, "args": args}, headers={**who, "Idempotency-Key": key or uuid.uuid4().hex},
                     expected=(200, 400, 401, 403, 404, 409))
        problem = answer.get("errors", [{}])[0]
        status = int(problem.get("status", 200))
        assert status in (expected if isinstance(expected, tuple) else (expected,)), (verb, args, status, expected, str(answer)[:400])
        return problem if status != 200 else answer["result"]

    def quote(self, who, quantity):
        """A quote of `quantity` times 100 EUR."""
        made = self.run(who, "request_quote", {"offerId": "offer-m", "offerVersion": 1, "valuationInput": {
            "selectionKey": "offer-m", "unitMinor": 10000, "quantity": quantity, "usageUnits": 0, "taxBps": 0, "currency": "EUR"}})["quote"]
        assert made["totalMinor"] == quantity * 10000, made
        return made["id"]

    def metered(self, name, minor_per_unit, currency):
        """A subscription whose agreement prices an hour, and that agreement's id in the kernel."""
        bound = usage_agreement(lambda path, body, auth: req(path, body, headers=auth), self.owner, name,
                                {"unit": "hour", "minorPerUnit": minor_per_unit, "currency": currency}, model=f"plan-{name}")
        return bound["kernelAgreementId"]

    def value(self, statement):
        return database(self.tenant, statement)

    def spent(self, mid):
        return int(self.value(f"SELECT spent_minor FROM kernel_mandates WHERE tenant=:'shop' AND id='{mid}';"))

    def rows(self, table, condition="true"):
        return int(self.value(f"SELECT count(*) FROM {table} WHERE tenant=:'shop' AND {condition};"))


def blueprint():
    def node(key, debtor, creditor):
        return {"nodeKey": key, "debtorParty": debtor, "creditorParty": creditor, "typeUri": f"veyndo:mandate:{key}", "payload": {}, "state": "ready", "triggerKind": "manual"}
    return {"modelId": "mandate-plan", "version": "1.0.0", "requiredCapabilities": ["orders.manage"], "pinnedPorts": {}, "parameters": {}, "values": {},
            "obligations": [node("deliver", "merchant", "buyer"), node("pay_out", "merchant", "buyer")],
            "edges": [], "submodels": [], "crossEdges": [], "exports": ["deliver", "pay_out"]}


def posting(agreement, minor):
    """A balanced posting between two accounts of the agreement."""
    side = lambda name, way: {"id": f"le-{uuid.uuid4().hex}", "accountId": f"acct:mandate:{name}:{agreement}", "unit": "EUR", "side": way, "amountMinor": minor}
    return {"tenant": "default", "id": f"ltx-{uuid.uuid4().hex}", "agreementId": agreement, "idempotencyKey": "proposed", "description": "Adjustment",
            "reversalsTxId": None, "entries": [side("given", "debit"), side("taken", "credit")]}


def verify_limit(shop):
    """Two parallel actions of 40,000 under a limit of 50,000; repeats and saved mandates change nothing."""
    limited = shop.mandate("m-agent", "agent", budgetCeilingMinor=50000, budgetUnit="EUR")
    shop.setup(mandates=[limited])
    quotes = [shop.quote(shop.agent, 4) for _ in range(2)]

    def commit(i):
        return shop.run(shop.agent, "commit_agreement", {"quoteId": quotes[i]}, key=f"limit-{i}", expected=(200, 403))

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(commit, range(2)))
    passed = [i for i, answer in enumerate(answers) if "agreement" in answer]
    assert len(passed) == 1, answers
    won, lost = passed[0], 1 - passed[0]
    assert "budget ceiling exceeded" in answers[lost]["detail"] and "approval" not in answers[lost], answers[lost]
    assert shop.spent("m-agent") == 40000 and shop.rows("kernel_agreements") == 1
    assert shop.rows("kernel_ledger_transactions") == 1, "the refused action posted nothing"
    check("M1 of two parallel actions of 40,000 under a limit of 50,000 exactly one succeeds and only it leaves rows")

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        again = list(pool.map(lambda _: commit(won), range(4)))
    assert {a["agreement"]["id"] for a in again} == {answers[won]["agreement"]["id"]}, again
    assert shop.spent("m-agent") == 40000 and shop.rows("kernel_mandate_spend") == 1
    check("M2 a repeat with the same key returns the same agreement and reserves once")

    shop.setup(mandates=[{**limited, "spentMinor": 0}])
    assert shop.spent("m-agent") == 40000
    commit_lost = shop.run(shop.agent, "commit_agreement", {"quoteId": quotes[lost]}, expected=403)
    assert "40000 of 50000 already bound" in commit_lost["detail"], commit_lost
    check("M3 saving a mandate keeps what it has bound")
    return answers[won]["agreement"]["id"]


def verify_delegation(shop):
    """A mandate that comes from another one spends that one's limit as well and ends with it."""
    origin = shop.mandate("m-chief", "chief", budgetCeilingMinor=50000, budgetUnit="EUR")
    shop.setup(mandates=[origin, shop.mandate("m-agent", "agent", delegatedFrom="m-chief")])
    shop.run(shop.agent, "commit_agreement", {"quoteId": shop.quote(shop.agent, 4)})
    assert shop.spent("m-chief") == 40000
    shop.run(shop.chief, "commit_agreement", {"quoteId": shop.quote(shop.chief, 4)}, expected=403)
    shop.setup(revokeMandates=["m-chief"])
    shop.run(shop.agent, "request_quote", {"offerId": "offer-m", "offerVersion": 1, "valuationInput": {
        "selectionKey": "offer-m", "unitMinor": 10000, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "EUR"}}, expected=403)
    assert not [a for a in shop.space(shop.agent)["actions"] if a["verb"] == "request_quote"], "a revoked origin offers nothing"
    shop.setup(mandates=[shop.mandate("m-agent", "agent", delegatedFrom="unknown")])
    shop.run(shop.agent, "record_meter_reading", {"agreementId": "none", "periodKey": "p", "meterKey": "m", "quantity": 1, "unit": "u"}, expected=403)
    check("M4 a delegated mandate counts against its origin and is worth nothing without a valid origin")


def verify_approval(shop, agreement):
    """A refusal names one action; another person approves it once, for a time."""
    shop.setup(mandates=[
        shop.mandate("m-agent", "agent", approvalThresholdMinor=10000),
        shop.mandate("m-chief", "chief")])
    args = {"quoteId": shop.quote(shop.agent, 4)}
    agreements = shop.rows("kernel_agreements")
    refused = shop.run(shop.agent, "commit_agreement", args, key="above", expected=403)
    wanted = refused["approval"]
    digest = wanted["approvalDigest"]
    assert (wanted["verb"], wanted["amountMinor"], wanted["unit"], wanted["mandateId"], wanted["holderPrincipalId"], wanted["state"]) == (
        "commit_agreement", 40000, "EUR", "m-agent", shop.id["agent"], "requested"), wanted
    assert wanted["subject"] == f"quote:{args['quoteId']}" and digest in refused["detail"], refused
    assert shop.rows("kernel_agreements") == agreements, "a refused action leaves no agreement"
    tool = req("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "eis.commit_agreement", "arguments": args}},
               headers={**shop.agent, "Idempotency-Key": "above-mcp"})["result"]
    assert tool["isError"] and tool["structuredContent"]["errors"][0]["approval"]["approvalDigest"] == digest, tool

    # The action space shows the request to its holder and lets the other person approve it.
    waits, offers = (shop.space(who) for who in (shop.agent, shop.chief))
    assert [(a["approvalDigest"], a["canApprove"]) for a in waits["approvals"]] == [(digest, False)], waits["approvals"]
    assert not [a for a in waits["actions"] if a["verb"] == "approve_mandate_action"]
    offered = [a["defaults"] for a in offers["actions"] if a["verb"] == "approve_mandate_action"]
    approve = {"mandateId": "m-agent", "approvalDigest": digest}
    assert offered == [approve], offered
    check("M5 a refused action names what has to be approved over HTTP, MCP and the action space")

    own = shop.run(shop.agent, "approve_mandate_action", approve, expected=403)
    assert "approval" not in own, own
    # Neither does a mandate that comes from the holder, nor a merchant acting in another name.
    shop.setup(mandates=[shop.mandate("m-chief", "chief", delegatedFrom="m-agent")])
    shop.run(shop.chief, "approve_mandate_action", approve, expected=403)
    req(f"{EIS}/execute", {"verb": "approve_mandate_action", "args": approve, "principalId": shop.id["chief"]},
        headers={**shop.owner, "Idempotency-Key": "other-name"}, expected=403)
    shop.setup(mandates=[shop.mandate("m-chief", "chief")])
    shop.run(shop.chief, "approve_mandate_action", {**approve, "approvalDigest": "0" * 64}, expected=404)
    shop.run(shop.agent, "commit_agreement", {**args, "approvalDigest": digest}, key="above", expected=403)
    check("M6 the holder, a mandate derived from the holder and an invented digest approve nothing")

    granted = shop.run(shop.chief, "approve_mandate_action", approve)["approval"]
    assert granted["state"] == "approved" and granted["approverPrincipalId"] == shop.id["chief"], granted
    other = {"quoteId": shop.quote(shop.agent, 4), "approvalDigest": digest}
    assert shop.run(shop.agent, "commit_agreement", other, expected=403)["approval"]["approvalDigest"] != digest
    made = shop.run(shop.agent, "commit_agreement", {**args, "approvalDigest": digest}, key="above")["agreement"]["id"]
    again = shop.run(shop.agent, "commit_agreement", {**args, "approvalDigest": digest}, key="above")["agreement"]["id"]
    assert made == again and shop.rows("kernel_mandate_spend", "approval_id IS NOT NULL") == 1
    check("M7 the approval lets exactly the named action through, and its repeat returns the same agreement")

    # The same change under a second key is a second action with the same digest.
    change = {"agreementId": agreement, "reason": "goodwill", "deltaLedger": posting(agreement, 20000)}
    digest = shop.run(shop.agent, "propose_amendment", change, expected=403)["approval"]["approvalDigest"]
    shop.run(shop.chief, "approve_mandate_action", {"mandateId": "m-agent", "approvalDigest": digest})
    named = {**change, "approvalDigest": digest}

    def propose(key):
        return shop.run(shop.agent, "propose_amendment", named, key=key, expected=(200, 403))

    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        answers = list(pool.map(propose, ("use-1", "use-2", "use-3")))
    assert len([a for a in answers if "amendment" in a]) == 1, answers
    used = [a for a in answers if "amendment" not in a]
    assert all(a["approval"]["approvalDigest"] == digest and a["approval"]["state"] == "requested" for a in used), used
    assert any("the earlier approval is used" in a["detail"] for a in used), used
    shop.run(shop.agent, "propose_amendment", named, key="use-4", expected=403)
    assert shop.rows("kernel_amendments") == 1
    check("M8 one approval carries one action, also when three try at once")

    shop.run(shop.chief, "approve_mandate_action", {"mandateId": "m-agent", "approvalDigest": digest, "ttlSeconds": 1})
    time.sleep(1.5)
    shop.run(shop.agent, "propose_amendment", named, key="use-5", expected=403)
    shop.run(shop.chief, "approve_mandate_action", {"mandateId": "m-agent", "approvalDigest": digest, "ttlSeconds": 10**9}, expected=400)
    check("M9 an approval ends with its time")


def verify_amendments(shop):
    """Only the other party accepts, and exactly the stored change applies."""
    shop.setup(mandates=[shop.mandate("m-agent", "agent"), shop.mandate("m-chief", "chief")])
    agreement = shop.run(shop.customer, "commit_agreement", {"quoteId": shop.quote(shop.customer, 1)})["agreement"]["id"]

    def propose(who, **more):
        return shop.run(who, "propose_amendment", {"agreementId": agreement, "reason": "change", **more})["amendment"]

    def accept(who, proposal, expected=200, **more):
        return shop.run(who, "accept_amendment", {"agreementId": agreement, "amendmentId": proposal["id"], "proposalDigest": proposal["digest"], **more}, expected=expected)

    def posted():
        return shop.rows("kernel_ledger_transactions", "idempotency_key LIKE 'amendment:%'")

    before = posted()
    seller = propose(shop.agent, deltaLedger=posting(agreement, 700))
    assert seller["proposerParty"] == "merchant" and seller["state"] == "proposed", seller
    for who in (shop.agent, shop.chief):
        assert "other party" in accept(who, seller, 403)["detail"]
    blocked = [a["verb"] for a in shop.space(shop.chief, f"?agreementId={agreement}")["blockedActions"]]
    assert "accept_amendment" in blocked, blocked
    accept(shop.customer, {**seller, "digest": "0" * 64}, 409)
    shop.run(shop.customer, "accept_amendment", {"agreementId": agreement, "amendmentId": seller["id"]}, expected=400)
    shop.run(shop.customer, "accept_amendment", {"agreementId": agreement, "amendmentId": seller["id"], "proposalDigest": seller["digest"], "deltaLedger": posting(agreement, 1)}, expected=400)
    assert posted() == before
    offered = [a["defaults"] for a in shop.space(shop.customer, f"?agreementId={agreement}", SHOP)["actions"] if a["verb"] == "accept_amendment"]
    assert [o["proposalDigest"] for o in offered] == [seller["digest"]], offered
    done = accept(shop.customer, seller)["amendment"]
    assert done["state"] == "accepted" and done["approvedByPrincipalId"] == shop.id["buyer"], done
    accept(shop.customer, seller)
    assert posted() == before + 1
    amounts = shop.value(f"SELECT DISTINCT e.debit_minor + e.credit_minor FROM kernel_ledger_entries e JOIN kernel_ledger_transactions t ON t.tenant=e.tenant AND t.id=e.transaction_id WHERE t.tenant=:'shop' AND t.idempotency_key='amendment:{seller['id']}';")
    assert amounts == "700", amounts
    check("M10 the customer accepts the seller's stored change by its digest; the seller cannot accept its own")

    extra = {"nodeKey": "extra", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:mandate:extra", "payload": {}, "state": "ready", "triggerKind": "manual"}
    buyer = propose(shop.customer, deltaDag={"addNodes": [extra]})
    assert buyer["proposerParty"] == shop.id["buyer"], buyer
    accept(shop.customer, buyer, 403)
    accept(shop.agent, buyer)
    assert shop.rows("kernel_obligations", f"agreement_id='{agreement}' AND node_key='extra'") == 1
    check("M11 a customer's proposal is accepted by the seller only")

    for unreadable in ({"deltaDag": {"add_nodes": "all"}}, {"deltaDag": {"surprise": 1}}, {"deltaDag": {"add_nodes": [{**extra, "discount": 5}]}}):
        shop.run(shop.agent, "propose_amendment", {"agreementId": agreement, "reason": "unreadable", **unreadable}, expected=400)
    # A stored proposal that nobody can read, as an older release could have left it.
    shop.value(f"""INSERT INTO kernel_amendments (tenant, id, agreement_id, amendment_seq, delta_dag, delta_ledger, state, proposer_principal_id, proposer_party, digest, idempotency_key)
        SELECT tenant, 'am-unreadable', agreement_id, 99, '{{"surprise": 1}}', '{{}}', 'proposed', proposer_principal_id, 'merchant', 'stored-digest', 'am-unreadable'
        FROM kernel_amendments WHERE tenant=:'shop' AND id='{seller['id']}';""")
    accept(shop.customer, {"id": "am-unreadable", "digest": "stored-digest"}, (400, 409))
    assert shop.value("SELECT state FROM kernel_amendments WHERE tenant=:'shop' AND id='am-unreadable';") == "proposed"
    shop.value("DELETE FROM kernel_amendments WHERE tenant=:'shop' AND id='am-unreadable';")
    check("M12 an unreadable change is neither proposed nor accepted")

    shop.setup(mandates=[shop.mandate("m-buyer", "buyer", allowedActions=BUYER_VERBS, budgetCeilingMinor=1000, budgetUnit="EUR")])
    dear = propose(shop.agent, deltaLedger=posting(agreement, 700))
    dearer = propose(shop.agent, deltaLedger=posting(agreement, 700))
    accept(shop.customer, dear, 403)
    assert shop.spent("m-buyer") == 10700, "what the first commitment and acceptance bound counts since then"
    shop.setup(mandates=[shop.mandate("m-buyer", "buyer", allowedActions=BUYER_VERBS, budgetCeilingMinor=12000, budgetUnit="EUR")])
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(lambda p: accept(shop.customer, p, (200, 403)), (dear, dearer)))
    assert len([a for a in answers if "amendment" in a]) == 1 and shop.spent("m-buyer") == 11400, answers
    check("M13 accepting a change that carries money counts against the acceptor's mandate")
    return agreement


def verify_effects_and_periods(shop, agreement):
    """An effect and a billing period count in the transaction that queues or posts them."""
    shop.setup(mandates=[shop.mandate("m-agent", "agent", budgetCeilingMinor=100, budgetUnit="CHF")])
    # The sum of the new unit starts at zero.
    assert shop.spent("m-agent") == 0
    due = shop.value(f"SELECT id FROM kernel_obligations WHERE tenant=:'shop' AND agreement_id='{agreement}' AND node_key='pay_out';")

    def attest(minor, expected=200, **payload):
        return shop.run(shop.agent, "submit_attestation", {
            "agreementId": agreement, "obligationId": due, "attestationType": "payout", "proofDigest": "1" * 64,
            "outboxEffect": {"adapterId": "payout.none", "action": "payout", "payload": payload or {"amountMinor": minor, "currency": "CHF"}, "dispatchOutsideTx": False}}, expected=expected)

    attest(101, 403)
    attest(0, 400, note="no amount")
    attest(0, 400, amount=1.5)
    assert shop.rows("kernel_outbox_effects") == 0
    assert shop.value(f"SELECT state FROM kernel_obligations WHERE tenant=:'shop' AND id='{due}';") == "ready"
    attest(60)
    assert shop.rows("kernel_outbox_effects") == 1 and shop.spent("m-agent") == 60
    check("M14 an effect names its amount; above the limit neither the effect nor its attestation is stored")

    # An effect answers a repeat with its state; the key of one person starts nothing for another one. Here nobody pays
    # out, so it waits; `payment_kernel_effects.py` repeats one that a provider confirmed.
    done = {"nodeKey": "done", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:mandate:done", "payload": {}, "state": "ready", "triggerKind": "manual"}
    added = shop.run(shop.customer, "propose_amendment", {"agreementId": agreement, "reason": "payout", "deltaDag": {"addNodes": [done]}})["amendment"]
    shop.run(shop.chief, "accept_amendment", {"agreementId": agreement, "amendmentId": added["id"], "proposalDigest": added["digest"]})
    node = shop.value(f"SELECT id FROM kernel_obligations WHERE tenant=:'shop' AND agreement_id='{agreement}' AND node_key='done';")
    pay = {"agreementId": agreement, "obligationId": node, "attestationType": "payout", "proofDigest": "2" * 64,
           "outboxEffect": {"adapterId": "payout.none", "action": "payout", "payload": {"amountMinor": 0, "currency": "CHF"}, "dispatchOutsideTx": True}}
    first, again = (shop.run(shop.agent, "submit_attestation", pay, key="paid-once")["outboxEffect"] for _ in range(2))
    assert first["state"] == "pending" and not first.get("externalRef") and again == first, (first, again)
    shop.run(shop.chief, "submit_attestation", pay, key="paid-once", expected=409)
    check("M25 a repeat of an effect returns it, and the same key of another person is refused")

    dear, fair = (shop.metered(name, price, "CHF") for name, price in (("hours-dear", 10), ("hours-fair", 8)))
    for metered in (dear, fair):
        shop.run(shop.agent, "record_meter_reading", {"agreementId": metered, "periodKey": "2026-12", "meterKey": "hours", "quantity": 5, "unit": "hour"})
    shop.run(shop.agent, "close_billing_period", {"agreementId": dear, "periodKey": "2026-12"}, expected=403)
    assert shop.rows("kernel_meter_readings", "period_closed") == 0
    for _ in range(2):
        shop.run(shop.agent, "close_billing_period", {"agreementId": fair, "periodKey": "2026-12"}, key="close")
    assert shop.rows("kernel_meter_readings", "period_closed") == 1 and shop.spent("m-agent") == 100
    check("M15 a closed billing period counts once and stays open above the limit")


def verify_approving_commands(shop, agreement):
    """One approving command grants once, an approval outlives no right, and a busy mandate hides nobody's request."""
    shop.setup(mandates=[
        shop.mandate("m-agent", "agent", approvalThresholdMinor=10000),
        shop.mandate("m-chief", "chief")])
    owner = shop.space(shop.owner)["actor"]
    change = {"agreementId": agreement, "reason": "command", "deltaLedger": posting(agreement, 20000)}
    digest = shop.run(shop.agent, "propose_amendment", change, expected=403)["approval"]["approvalDigest"]
    named, approve = {**change, "approvalDigest": digest}, {"mandateId": "m-agent", "approvalDigest": digest}
    granted = shop.run(shop.chief, "approve_mandate_action", approve, key="approve-once")["approval"]
    shop.run(shop.agent, "propose_amendment", named)
    shop.run(shop.agent, "propose_amendment", named, expected=403)
    again = shop.run(shop.chief, "approve_mandate_action", approve, key="approve-once")["approval"]
    assert again == granted, (granted, again)
    shop.run(shop.agent, "propose_amendment", named, expected=403)
    shop.run(shop.chief, "approve_mandate_action", {**approve, "approvalDigest": "0" * 64}, key="approve-once", expected=409)
    check("M18 a repeated approving command returns its approval and grants no second one")

    shop.run(shop.chief, "approve_mandate_action", approve)
    shop.setup(revokeMandates=["m-chief"],
               principals=[{"id": owner, "partyRef": owner, "displayKind": "person", "active": True}],
               mandates=[{"id": "m-owner", "principalId": owner, "role": "operator", "allowedActions": ["*"], "active": True}])
    refused = shop.run(shop.agent, "propose_amendment", named, expected=403)["approval"]
    assert refused["state"] == "requested" and "approverPrincipalId" not in refused, refused
    offered = [a["defaults"] for a in shop.space(shop.owner)["actions"] if a["verb"] == "approve_mandate_action"]
    assert approve in offered, offered
    taken = shop.run(shop.owner, "approve_mandate_action", approve)["approval"]
    assert taken["approverPrincipalId"] == owner, taken
    shop.setup(mandates=[shop.mandate("m-chief", "chief")])
    shop.run(shop.agent, "propose_amendment", named)
    shop.run(shop.agent, "propose_amendment", named, expected=403)
    check("M19 another person takes over an approval whose approver lost the right, still for one use")

    shop.setup(revokeMandates=["m-owner"], mandates=[shop.mandate("m-chief", "chief", approvalThresholdMinor=10000)])
    for n in range(110):
        shop.run(shop.chief, "propose_amendment", {**change, "reason": f"many {n}"}, expected=403)
    seen = shop.space(shop.chief)
    assert approve in [a["defaults"] for a in seen["actions"] if a["verb"] == "approve_mandate_action"], len(seen["approvals"])
    check("M20 many requests of one mandate hide no request of another")

    # A customer's mandate for every action opens no view of the staff's requests.
    shop.setup(mandates=[shop.mandate("m-buyer", "buyer")])
    assert shop.space(shop.customer, path=SHOP)["approvals"] == []
    shop.setup(mandates=[shop.mandate("m-buyer", "buyer", allowedActions=BUYER_VERBS)])
    check("M24 a customer sees no request of the shop's staff")


def verify_every_route(shop, agreement):
    """Money under another name and the shop's own metering route stay within the mandate as well."""
    node = {"nodeKey": "deposit", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:mandate:deposit", "state": "ready", "triggerKind": "manual"}
    for hidden in ({"depositMinor": 500000}, {"amountMinor": 0, "totalMinor": 500000}):
        shop.run(shop.agent, "propose_amendment", {"agreementId": agreement, "reason": "hidden", "deltaDag": {"addNodes": [{**node, "payload": hidden}]}}, expected=400)
    check("M21 an obligation that names money states all of it as its amount")

    before = shop.spent("m-agent")
    shop.setup(mandates=[shop.mandate("m-chief", "chief"), shop.mandate("m-agent", "agent", budgetCeilingMinor=before + 150, budgetUnit="EUR")])
    before = shop.spent("m-agent")
    shop.setup(mandates=[shop.mandate("m-agent", "agent", budgetCeilingMinor=before + 150, budgetUnit="EUR")])
    metering = "/api/merchant/commerce/metering"
    subscription = "hours-rated"
    metered = shop.metered(subscription, 10, "EUR")
    rates = {period: {"subscriptionId": subscription, "periodKey": period} for period in ("rate-1", "rate-2")}
    for period in rates:
        req(f"{metering}/record", {**rates[period], "externalEventId": period, "source": "meter", "meterUnit": "hour", "quantity": 10}, headers=shop.agent)

    def rate(period, **more):
        answer = req(f"{metering}/rate", {**rates[period], **more}, headers=shop.agent, expected=(200, 403))
        return answer.get("errors", [answer])[0]

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = dict(zip(rates, pool.map(rate, rates)))
    passed = [period for period, answer in answers.items() if "kernelLedgerTxId" in answer]
    assert len(passed) == 1 and shop.spent("m-agent") == before + 100, answers
    assert rate(passed[0]) == answers[passed[0]] and shop.spent("m-agent") == before + 100
    left = next(period for period in rates if period not in passed)
    # The kernel's name of a subscription's period.
    kernel_period = shop.value(f"SELECT period_key FROM kernel_meter_readings WHERE tenant=:'shop' AND agreement_id='{metered}' AND NOT period_closed;")
    assert kernel_period.endswith(left), kernel_period
    tool = req("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "commerce.metering.rate", "arguments": rates[left]}}, headers=shop.agent)["result"]
    assert tool["isError"], tool
    shop.setup(mandates=[shop.mandate("m-agent", "agent", approvalThresholdMinor=50)])
    digest = rate(left)["approval"]["approvalDigest"]
    # The same period over the EIS verb is the same action.
    by_verb = shop.run(shop.agent, "close_billing_period", {"agreementId": metered, "periodKey": kernel_period}, expected=403)
    assert by_verb["approval"]["approvalDigest"] == digest, by_verb
    shop.run(shop.chief, "approve_mandate_action", {"mandateId": "m-agent", "approvalDigest": digest})
    assert "kernelLedgerTxId" in rate(left, approvalDigest=digest)
    check("M22 the metering route closes a period within the mandate of the person who asks, over HTTP and MCP")

    shop.setup(mandates=[shop.mandate("m-agent", "agent", budgetCeilingMinor=10**9, budgetUnit="EUR")])
    for period in ("same-1", "same-2"):
        shop.run(shop.agent, "record_meter_reading", {"agreementId": metered, "periodKey": period, "meterKey": "hours", "quantity": 5, "unit": "hour"})
    shop.run(shop.agent, "close_billing_period", {"agreementId": metered, "periodKey": "same-1"}, key="one-key")
    shop.run(shop.agent, "close_billing_period", {"agreementId": metered, "periodKey": "same-2"}, key="one-key", expected=409)
    assert shop.rows("kernel_meter_readings", "period_key='same-2' AND period_closed") == 0
    check("M23 one key closes one period; another period stays open instead of closing without a posting")


def verify_editor(shop):
    """The mandate editor: how every mandate stands, changes from the revision a person read, and nobody widens what their own rights rest on."""
    req("/api/workspace/roles/mandate_editor", {"revision": 0, "data": {
        "name": {"en-GB": "Mandate editor"}, "permissions": ["settings.read", "settings.write", "orders.read", "orders.write"], "active": True}},
        headers=shop.owner, method="PUT")
    editor = shop.member("editor", "mandate_editor")
    shop.id["editor"] = shop.space(editor)["actor"]
    day = int(time.time()) + 86400

    def page(who):
        return req(MANDATES, headers=who)

    def standing(mid, who=editor):
        return next(one for one in page(who)["elements"] if one["id"] == mid)

    def save(who, mid, holder, revision, expected=200, **terms):
        answer = req(f"{MANDATES}/{mid}", {
            "revision": revision, "principalId": shop.id.get(holder, holder), "allowedActions": ["commit_agreement", "request_quote"], "active": True, **terms},
            headers=who, method="PUT", expected=(200, 400, 403, 404, 409))
        problem = answer.get("errors", [{}])[0]
        assert int(problem.get("status", 200)) == expected, (mid, expected, answer)
        return problem if problem else answer

    shop.setup(mandates=[shop.mandate("m-chief", "chief")])
    for refused in (shop.agent, shop.chief):
        req(MANDATES, headers=refused, expected=403)
        req(f"{MANDATES}/m-chief", headers=refused, expected=403)
        req(f"{MANDATES}/m-new", {"revision": 0, "principalId": shop.id["agent"], "allowedActions": ["*"], "active": True}, headers=refused, method="PUT", expected=403)
    req(MANDATES, headers=shop.customer, expected=(401, 403))
    seen = page(editor)
    people = {one["principalId"]: one.get("name") for one in seen["holders"]}
    assert people[shop.id["chief"]] == "Mandate Chief" and people["operator"] is None and seen["you"] == shop.id["editor"], seen["holders"]
    assert "@example.test" not in json.dumps(seen), "the list names people and no address"
    assert {a["verb"] for a in seen["actions"]} >= {"commit_agreement", "close_billing_period", "approve_mandate_action"}, seen["actions"]
    # The two steps of an experiment, which spend a goal's budget, can be named like every action on a record.
    experiments = ["publish_experiment", "start_experiment"]
    assert [a for a in seen["actions"] if a["verb"] in experiments] == [{"verb": verb, "bindsMoney": True} for verb in ["start_experiment", "publish_experiment"]], seen["actions"]
    check("M26 only settings.write opens the mandates; the people are named without their address")

    # The newcomer has no principal yet; the editor names them by the shop's member id.
    newcomer = shop.member("newcomer")
    shop.id["newcomer"] = shop.space(newcomer)["actor"]
    made = save(editor, "m-new", "newcomer", 0, budgetCeilingMinor=30000, budgetUnit="EUR", approvalThresholdMinor=15000, expiresAtEpochSecs=day)
    assert (made["revision"], made["spentMinor"], made["leftMinor"], made["approvalAboveMinor"], made.get("ended")) == (1, 0, 30000, 15000, None), made
    both = sorted([shop.id["agent"], shop.id["chief"]])
    assert made["approvers"] == both, made
    offer = {"offerId": "offer-m", "offerVersion": 1, "valuationInput": {"selectionKey": "offer-m", "unitMinor": 10000, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "EUR"}}
    quoted = shop.run(newcomer, "request_quote", offer)["quote"]["id"]
    shop.run(newcomer, "commit_agreement", {"quoteId": quoted})
    detail = req(f"{MANDATES}/m-new", headers=editor)
    assert detail["mandate"]["leftMinor"] == 20000 and [(u["verb"], u["amountMinor"], u["subject"]) for u in detail["uses"]] == [("commit_agreement", 10000, f"quote:{quoted}")], detail
    assert detail["uses"][0].get("approverPrincipalId") is None and detail["nextCursor"] is None, detail
    req(f"{MANDATES}/m-new?after=unknown", headers=editor, expected=400)
    req(f"{MANDATES}/m-none", headers=editor, expected=404)
    check("M27 a mandate given in the editor binds money at once and shows what is left and what it was used for")

    # Who approves needs the mandate and the right.
    shop.value(f"UPDATE memberships SET permissions='[\"orders.read\"]' WHERE tenant=:'shop' AND user_id='{shop.id['chief']}';")
    assert standing("m-new")["approvers"] == [shop.id["agent"]]
    shop.value(f"UPDATE memberships SET permissions='null' WHERE tenant=:'shop' AND user_id='{shop.id['chief']}';")
    assert standing("m-new")["approvers"] == both
    check("M28 the approvers of a mandate are the people whose mandate and right let them approve")

    revision = detail["mandate"]["revision"]
    raised = save(editor, "m-new", "newcomer", revision, budgetCeilingMinor=50000, budgetUnit="EUR")
    assert (raised["leftMinor"], raised["spentMinor"], raised["revision"]) == (40000, 10000, revision + 1), raised
    save(editor, "m-new", "newcomer", revision, 409, budgetCeilingMinor=1, budgetUnit="EUR")
    save(editor, "m-new", "newcomer", 0, 409, budgetCeilingMinor=1, budgetUnit="EUR")
    save(editor, "m-new", "chief", revision + 1, 409, budgetCeilingMinor=1, budgetUnit="EUR")
    assert standing("m-new")["budgetCeilingMinor"] == 50000
    for wrong in ({"allowedActions": []}, {"allowedActions": ["spend_everything"]}, {"budgetCeilingMinor": -1, "budgetUnit": "EUR"}, {"budgetCeilingMinor": 5},
                  {"budgetCeilingMinor": 5, "budgetUnit": "euro"}, {"delegatedFrom": "m-none"}, {"delegatedFrom": "m-new"}, {"spentMinor": 0}):
        req(f"{MANDATES}/m-new", {"revision": revision + 1, "principalId": shop.id["newcomer"], "allowedActions": ["*"], "active": True, **wrong}, headers=editor, method="PUT", expected=(400, 422))
    save(editor, "m-lost", "nobody", 0, 400)
    tried = save(editor, "m-tried", "newcomer", 0, allowedActions=experiments)
    assert tried["allowedActions"] == experiments, tried
    check("M29 a change names the revision it was made from, and terms the kernel cannot hold are refused")

    # The editor's own mandate comes from somebody else and rests on another person's.
    person = {"id": shop.id["editor"], "partyRef": f"party:{shop.id['editor']}", "displayKind": "person", "active": True}
    unnamed = req(f"{EIS}/setup", {"mandates": [shop.mandate("m-editor", "editor")]}, headers=shop.owner, expected=400)
    assert "does not exist" in unnamed["errors"][0]["detail"], unnamed
    shop.setup(principals=[person], mandates=[shop.mandate("m-origin", "chief", budgetCeilingMinor=90000, budgetUnit="EUR"),
                         shop.mandate("m-editor", "editor", allowedActions=["commit_agreement"], delegatedFrom="m-origin", budgetCeilingMinor=20000, budgetUnit="EUR", approvalThresholdMinor=5000)])
    own = {"allowedActions": ["commit_agreement"], "delegatedFrom": "m-origin", "budgetCeilingMinor": 20000, "budgetUnit": "EUR", "approvalThresholdMinor": 5000}
    mine = standing("m-editor")
    assert mine["own"] and standing("m-origin")["own"] and not standing("m-new")["own"], mine
    wider = {"budgetCeilingMinor": 20001}, {"approvalThresholdMinor": None}, {"allowedActions": ["*"]}, {"delegatedFrom": None}
    for more in wider:
        assert "nobody widens their own mandate" in save(editor, "m-editor", "editor", mine["revision"], 403, **{**own, **more})["detail"]
    save(editor, "m-origin", "chief", standing("m-origin")["revision"], 403, allowedActions=["*"], budgetCeilingMinor=90001, budgetUnit="EUR")
    save(editor, "m-second", "editor", 0, 403)
    unchanged = standing("m-editor")
    assert (unchanged["revision"], unchanged["budgetCeilingMinor"]) == (mine["revision"], 20000), unchanged
    # The setup route follows the same rule for everybody who does not run the team.
    for body in ({"mandates": [shop.mandate("m-editor", "editor", **{**own, "budgetCeilingMinor": 20001})]}, {"mandates": [shop.mandate("m-second", "editor")]}):
        req(f"{EIS}/setup", body, headers=editor, expected=403)
        # Also when the request names somebody else as the one who acts.
        req(f"{EIS}/setup", body, headers={**editor, "x-principal-id": shop.id["chief"]}, expected=403)
    shop.setup(principals=[{**person, "active": False}])
    assert standing("m-editor")["ended"] == "holder"
    req(f"{EIS}/setup", {"principals": [{"id": "@self", "partyRef": "@self", "displayKind": "person", "active": True}]}, headers=editor, expected=403)
    req(f"{EIS}/setup", {"principals": [person]}, headers={**editor, "x-principal-id": shop.id["chief"]}, expected=403)
    shop.setup(principals=[person])
    check("M30 nobody widens their own mandate or one it rests on, in the editor or through the setup")

    lower = save(editor, "m-editor", "editor", mine["revision"], **{**own, "budgetCeilingMinor": 10000})
    save(editor, "m-editor", "editor", lower["revision"], 403, **own)
    ended = save(editor, "m-editor", "editor", lower["revision"], **{**own, "budgetCeilingMinor": 10000, "active": False})
    assert ended["ended"] == "revoked", ended
    save(editor, "m-editor", "editor", ended["revision"], 403, **{**own, "budgetCeilingMinor": 10000})
    save(shop.owner, "m-editor", "editor", ended["revision"], **{**own, "budgetCeilingMinor": 40000})
    expired = save(editor, "m-new", "newcomer", standing("m-new")["revision"], expiresAtEpochSecs=1)
    assert expired["ended"] == "expired", expired
    save(editor, "m-origin", "chief", standing("m-origin")["revision"], allowedActions=["*"], budgetCeilingMinor=90000, budgetUnit="EUR", active=False)
    assert standing("m-editor")["ended"] == "origin"
    check("M31 a person may narrow and end their own mandate; another one widens it, and an ended one says why")


def amend_terms(shop):
    """An agreement whose tariff an accepted change replaced."""
    agreement = shop.run(shop.customer, "commit_agreement", {"quoteId": shop.quote(shop.customer, 1)})["agreement"]["id"]
    tariff = {"positions": [{"key": "usage", "taxBps": 1900, "tariff": {"unit": "call", "minorPerUnit": 7}}]}
    offered = shop.run(shop.agent, "propose_amendment", {"agreementId": agreement, "reason": "new price", "deltaDag": {"terms": tariff}})["amendment"]
    shop.run(shop.customer, "accept_amendment", {"agreementId": agreement, "amendmentId": offered["id"], "proposalDigest": offered["digest"]})
    return agreement, offered["id"]


def verify_history(shop, agreement):
    """The sums and the terms follow from the history alone, which names nobody."""
    termed, change = amend_terms(shop)
    report = rebuild(shop.tenant)
    assert not differences(report), differences(report)
    for table in ("kernel_mandate_spend", "kernel_mandate_approvals", "kernel_mandates", "kernel_amendments", "kernel_agreement_terms"):
        assert report[table]["stored"] > 0, (table, report[table])
    live = req(f"/api/merchant/commerce/agreements/{agreement}?verify=replay", headers=shop.owner)["replay"]
    assert live["matches"], live
    live = req(f"/api/merchant/commerce/agreements/{termed}?verify=replay", headers=shop.owner)["replay"]
    assert live["matches"] and live["tables"]["agreement_terms"] == {"stored": 1, "rebuilt": 1, "equal": 1}, live
    cheaper = "UPDATE kernel_agreement_terms SET terms=jsonb_set(terms, '{positions,0,tariff,minorPerUnit}', '%s') WHERE tenant=:'shop';"
    shop.value("SET session_replication_role=replica; " + cheaper % 1)
    assert differences(rebuild(shop.tenant))["kernel_agreement_terms"]["different"] == [change]
    live = req(f"/api/merchant/commerce/agreements/{termed}?verify=replay", headers=shop.owner)["replay"]
    assert [(one["entityKind"], one["entityId"], one["field"]) for one in live["differences"]] == [("agreement_terms", change, "terms")], live
    shop.value("SET session_replication_role=replica; " + cheaper % 7)
    check("M32 terms an accepted change put in force are rebuilt from the history, and terms edited past the kernel are named by their change")
    shop.value("UPDATE kernel_mandates SET spent_minor=spent_minor-1 WHERE tenant=:'shop' AND id='m-agent';")
    assert differences(rebuild(shop.tenant)).keys() == {"kernel_mandates"}
    shop.value("UPDATE kernel_mandates SET spent_minor=spent_minor+1 WHERE tenant=:'shop' AND id='m-agent';")
    history = shop.value("SELECT string_agg(payload::text, ' ') FROM kernel_state_events WHERE tenant=:'shop' AND entity_kind IN ('mandate','mandate_spend','mandate_approval','amendment');")
    assert "m-agent" in history and not [word for word in ("Mandate Agent", "Mandate Chief", "Mandate Buyer", "@example.test") if word in history]
    check("M16 sums, reservations and approvals are rebuilt from a history that holds references and no names")


def verify_places(shop):
    """A place an agent reserves in the kernel is taken for shoppers too, until the reservation ends."""
    public, room = {"x-tenant": shop.tenant}, f"room-{shop.suffix}"
    # A reserved place belongs to a cart.
    shopper, another = ({**public, "sw-context-token": req("/store-api/checkout/cart", {}, headers=public)["token"]} for _ in range(2))
    req("/api/merchant/commerce/capacity/pools", {"resourceKey": room, "totalCapacity": 3, "unit": "room"}, headers=shop.owner)
    shop.setup(mandates=[shop.mandate("m-chief", "chief")])
    window = {"slotStartSecs": 4_000_000_000, "slotEndSecs": 4_000_086_400}
    seen = lambda: req(f"/store-api/commerce/capacity/{room}", headers=public)["allocations"]
    assert seen() == []
    held = shop.run(shop.chief, "reserve_allocation", {"poolId": f"pool:{room}", "quantity": 2, "ttlSeconds": 300, **window})["allocation"]
    taken = {"startsAt": window["slotStartSecs"], "endsAt": window["slotEndSecs"], "quantity": 2}
    assert seen() == [taken], seen()
    booked = {"resourceKey": room, "startsAt": taken["startsAt"], "endsAt": taken["endsAt"], "quantity": 1}
    own = req("/store-api/commerce/capacity/reserve", booked, headers=shopper)
    assert sorted(seen(), key=lambda one: one["quantity"]) == [{**taken, "quantity": 1}, taken], (own, seen())
    req("/store-api/commerce/capacity/reserve", booked, headers=another, expected=409)
    assert shop.rows("kernel_allocations", f"id='{held['id']}' AND state='held'") == 1
    shop.value(f"UPDATE kernel_allocations SET expires_at=now()-interval '1 second' WHERE tenant=:'shop' AND id='{held['id']}';")
    assert seen() == [{**taken, "quantity": 1}], seen()
    check("M a place an agent reserves is taken in the shop's own answer to shoppers and free again when the reservation ends")
    # Two bookings that follow each other take one place, so a longer window over both still finds one.
    hour, whole = 3_600, {"startsAt": 4_200_000_000, "endsAt": 4_200_086_400}
    for start in (whole["startsAt"] + 8 * hour, whole["startsAt"] + 14 * hour):
        req("/store-api/commerce/capacity/reserve", {"resourceKey": room, "startsAt": start, "endsAt": start + hour, "quantity": 2}, headers=shopper)
    req("/store-api/commerce/capacity/reserve", {"resourceKey": room, "quantity": 2, **whole}, headers=another, expected=409)
    req("/store-api/commerce/capacity/reserve", {"resourceKey": room, "quantity": 1, **whole}, headers=another)
    check("M a window has as many free places as its busiest moment leaves")


def verify_agent_views(shop):
    """An agent's client gets the kit part of a kernel answer with the numbers PostgreSQL holds, next to the answer itself."""
    room, view = f"room-{shop.suffix}", "ui://veyndo/kit/storefront"
    ask = lambda method, params: req("/mcp", {"jsonrpc": "2.0", "id": 1, "method": method, "params": params},
                                     headers={**shop.chief, "Idempotency-Key": uuid.uuid4().hex})["result"]
    linked = {tool["name"] for tool in ask("tools/list", {})["tools"] if tool.get("_meta", {}).get("ui", {}).get("resourceUri") == view}
    assert {"eis.request_quote", "eis.reserve_allocation", "eis.discover_offers", "commerce.eis.request_quote", "commerce.records.list"} <= linked, linked
    assert "eis.submit_attestation" not in linked

    def part(name, arguments):
        answer = ask("tools/call", {"name": name, "arguments": arguments})
        assert not answer["isError"], answer
        return answer["_meta"]["ai.veyndo/part"]

    quoted = part("eis.request_quote", {"offerId": "offer-m", "offerVersion": 1, "valuationInput": {
        "selectionKey": "offer-m", "unitMinor": 10000, "quantity": 3, "usageUnits": 0, "taxBps": 0, "currency": "EUR", "timeEpochSecs": 0}})
    stored = shop.value("SELECT total_minor||' '||extract(epoch FROM expires_at)::bigint FROM kernel_quotes WHERE tenant=:'shop' ORDER BY created_at DESC LIMIT 1;").split()
    assert [quoted["props"]["totalPrice"], quoted["props"]["validUntil"]] == [int(stored[0]) / 100, int(stored[1])] == [300, int(stored[1])], (quoted, stored)
    assert (quoted["part"], quoted["props"]["stage"], quoted["props"]["currency"]) == ("offer-bundle", "quote", "EUR"), quoted
    window = {"slotStartSecs": 4_100_000_000, "slotEndSecs": 4_100_086_400}
    held = part("eis.reserve_allocation", {"poolId": f"pool:{room}", "quantity": 2, "ttlSeconds": 300, **window})["props"]
    slot = held["slots"][0]
    assert (held["resourceKey"], slot["startsAt"], slot["endsAt"], slot["held"]) == (room, window["slotStartSecs"], window["slotEndSecs"], 2), held
    assert shop.rows("kernel_allocations", f"id='{slot['id']}' AND state='held' AND quantity=2") == 1

    def free():
        """What the agent's client and the merchant's list say about the room at this moment."""
        pools = part("commerce.records.list", {"kind": "pools"})
        slot = next(one for one in pools.get("items", [pools.get("props")]) if one["resourceKey"] == room)["slots"][0]
        listed = next(one for one in req("/api/merchant/commerce/records/pools?limit=100", headers=shop.owner)["elements"] if one["resourceKey"] == room)
        assert slot["total"] == listed["totalCapacity"] == int(shop.value(f"SELECT total_capacity FROM capacity_pools WHERE tenant=:'shop' AND resource_key='{room}';")), (slot, listed)
        assert slot["remaining"] == slot["total"] - listed["taken"], (slot, listed)
        return slot["remaining"], listed["upcoming"]

    places, upcoming = free()
    # Every window so far lies in the future, so every place is free now.
    assert places == 3, places
    now = int(time.time())
    shop.run(shop.chief, "reserve_allocation", {"poolId": f"pool:{room}", "quantity": 2, "ttlSeconds": 300, "slotStartSecs": now - 60, "slotEndSecs": now + 3_600})
    assert free() == (1, upcoming + 1), (free(), upcoming)
    check("M an agent's client shows the quote, the held window and the free places PostgreSQL holds, those only the kernel holds included")


def verify_open_price(shop):
    """An offer whose model states no price starts a quote without one: the server never fills in an amount of its own."""
    shop.setup(offers=[{"id": "offer-open", "modelLockId": "mandate-plan@1.0.0", "offerVersion": 1, "parameters": {}, "active": True}])
    defaults = next(a["defaults"] for a in shop.space(shop.chief)["actions"] if a["actionId"].startswith("request_quote:offer-open"))
    assert "unitMinor" not in defaults["valuationInput"], defaults
    quotes = shop.rows("kernel_quotes", "offer_id='offer-open'")
    shop.run(shop.chief, "request_quote", defaults, expected=400)
    assert shop.rows("kernel_quotes", "offer_id='offer-open'") == quotes == 0
    priced = {**defaults, "valuationPortId": "veyndo.order.valuation@1.0.0", "valuationInput": {**defaults["valuationInput"], "unitMinor": 11_900, "taxBps": 1_900}}
    quote = shop.run(shop.chief, "request_quote", priced)["quote"]
    assert [quote["totalMinor"], quote["valuationOutput"]["taxBreakdown"][0]["taxMinor"]] == [11_900, 1_900], quote
    check("M an offer without a published price is quoted only with a price somebody names")


def verify_other_shop(shop):
    other = Shop(uuid.uuid4().hex[:10])
    other.setup(mandates=[other.mandate("m-chief", "chief")])
    waiting = shop.value("SELECT mandate_id||' '||action_digest FROM kernel_mandate_approvals WHERE tenant=:'shop' AND consumed_at IS NULL LIMIT 1;").split()
    assert len(waiting) == 2, waiting
    other.run(other.chief, "approve_mandate_action", {"mandateId": waiting[0], "approvalDigest": waiting[1]}, expected=(403, 404))
    assert other.space(other.chief)["approvals"] == []
    check("M17 another shop neither sees nor approves the request")


def main():
    shop = Shop(uuid.uuid4().hex[:10])
    agreement = verify_limit(shop)
    verify_delegation(shop)
    verify_approval(shop, agreement)
    amended = verify_amendments(shop)
    verify_effects_and_periods(shop, amended)
    verify_approving_commands(shop, amended)
    verify_every_route(shop, amended)
    verify_editor(shop)
    verify_history(shop, amended)
    verify_places(shop)
    verify_agent_views(shop)
    verify_open_price(shop)
    verify_other_shop(shop)
    print(json.dumps({"passed": len(checks), "checks": checks}, indent=2))


if __name__ == "__main__":
    main()
