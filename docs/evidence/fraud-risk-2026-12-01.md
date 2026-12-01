# Fraud and risk: local record, 1 December 2026

**Scope:** local source build on a development machine, PostgreSQL 17 in Docker, the
synthetic demo shops `workshop` and `atelier`, the merchant contract-fixture payment
provider and a contract-fixture risk provider (`scripts/testing/risk_fixture.py`). No fraud
service, no PSP and no real money were involved. Nothing here is deployed to the hosted pilot.

## What was observed

`python3 scripts/verify_integration.py --container veyndo-roadmap-postgres-1 --only risk`
on a fresh build printed:

```text
PASS risk policy: safe default never approve, only installed risk apps, only risk Rule Builder conditions, revisions, own shop only
PASS approve: the capture waits for the assessment, the provider guarantee is stored, fulfillment is released
PASS review: the capture and shipping wait, merchant capture is refused, the merchant approves once, then capture and shipping proceed
PASS decline before capture: no capture, the payment is cancelled and the reserved stock released
PASS merchant decline of an authorization: exactly one void, nothing captured or refunded
PASS a failed or malformed risk provider never approves: review by default, decline when configured
PASS payment provider receipt signals (Radar-style score and fingerprint) take part in the decision
PASS agent rules through Rule Builder: an unverified agent over the limit is reviewed; a credential without mandate is declined and refunded exactly once, in full
PASS velocity per customer: the third purchase of one buyer inside the window is reviewed
PASS tenant isolation: another shop cannot list, read or decide this shop's assessments
PASS chargeback loop: the dispute outcome reaches the risk history and the providers, the guarantee is claimed once, and a rule on prior chargebacks declines the next purchase
```

The same build passed `payments`, `payment_merchant`, `agent_payments`, `checkout_review`,
`sql_prepare`, `tenant_isolation`, `schema_baseline`, `schema_upgrade` and the structure
check. `payments` was run with its fixed port 8794 temporarily changed because an unrelated
local process held that port; the change was not committed.

## Automated checks

- Unit tests with negative controls: `cargo test -p veyndo-payments --lib risk` (rule
  evaluation through the native Rule Builder evaluator, strictest-wins, safe default,
  guarantee bounds, currency scale, decline actions), `cargo test -p veyndo-orders --lib
  order_workflow` (shipping hold), `cargo test -p veyndo-provider-stripe --lib radar`
  (a recorded Stripe test-mode charge outcome mapped to bounded signals without cardholder
  data), the operator gauge exposition in `src/platform/risk.rs`.
- Frontend: `frontend/tests/unit/merchant-risk.test.tsx` (queue, confirmed decision with
  revision, rule saved in the Rule Builder grammar, four languages).

## Not covered

- No real fraud service (Signifyd, Riskified, Forter) and no Stripe Radar account were
  called; the Radar mapping is checked against a recorded response shape.
- No hosted deployment, no load test of the risk gate, no browser journey of the Studio area.
- The decision logic is unit tested, not part of the Lean proof; the refund amount uses the
  proved refund bound.
- Digital downloads are not held by the risk hold.
