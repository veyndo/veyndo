# What the Lean proofs cover

Small pure decisions of the Rust code, such as "is this refund still within the captured
amount", are translated to Lean and proved there for every possible input. This guide says how
the proofs connect to the running application, what they state and where they end. It is
**not a certificate that the commerce core is correct or free of errors**: most source files
are unproved.

Two generated pages carry the numbers:

- [What is proved, what is reviewed and what is neither](proof-coverage.md) lists every proved
  rule with its properties and the files that call it, the share of unproved files and the state
  of the money path.
- [Proof coverage of the commerce domain functions](formal-coverage.md) lists every function in
  the `domain/` folders of core, pricing, inventory, checkout, payments and orders.

The [manifest](../proof/manifest.json) and the report of a verification run are authoritative.
A dated run with its raw reports is kept in the
[evidence](evidence/formal-modularity-2026-10-23.md)
([report](evidence/discount-formal-verification-2026-10-23.json),
[mutations](evidence/discount-formal-mutations-2026-10-23.json)).

## Connection to the real application

```text
HTTP / MCP / storefront
        ↓
Production Rust operations → crates/kernel/src/verified_kernel.rs → seven policy domains
                                      ↓ closed typed extraction
                              Commerce/Generated.lean
                                      ↓
                       Claims/<Domain>.lean → Claims.lean → Lean kernel
                                      ↓
                            compiled-environment recheck
                                      ↓
                                transitive axiom audit
```

The application calls the Rust functions directly. There is no separate
handwritten Lean implementation of their behavior. `scripts/formal/extract.py`
loads the exact reviewed module registration, then accepts only `bool`/`u64` arguments/results, literals, comparisons, Boolean
operators, `min`, `max`, `saturating_sub`, `saturating_add`, `saturating_mul` and
division by a divisor the parser can see is positive (a positive literal or
`x.max(k)` with a positive literal `k`). It rejects unsupported syntax instead of
silently approximating it. Lean `Nat` subtraction saturates at zero, matching
`u64::saturating_sub`; the saturating sum and product become `min (a + b) u64::MAX`
and `min (a * b) u64::MAX`, and `Nat` floor division equals `u64` division because
the divisor is never zero. Plain `+`, `-`, `*` and `%` stay excluded, so the subset
cannot overflow. Claims quantify over all natural inputs, including all
representable `u64` values.

**The extractor is a trusted, tested translator, not a verified Rust compiler.**
Correct production input conversion and surrounding state handling remain part
of the reviewed boundary. Finite conformance checks strengthen that connection;
they do not prove the translator correct for every program.

The Rust facade reexports seven small policy modules: **access, agents, apps, automation,
commerce, fulfillment and intelligence**. The seven Lean modules of the same names
independently import the extracted model. Each theorem must appear in the manifest, and the
stable `Claims.lean` entry must import every domain. The extractor rejects extra code,
conditional registrations, path overrides and wildcard reexports in the facade.

## Exactly what is proved

The theorems state what a rule admits, not only what it refuses: replacing a rule with `false`, or a cap with zero,
fails. The files that call each rule are listed in [proof coverage](proof-coverage.md#every-proved-rule).

### Amounts and prices

| Rule | Guarantee |
|---|---|
| `discount_cap` | A discount is bounded by the requested amount and by the goods total, grows only with the request, and applying it twice changes nothing |
| `line_total`, `amount_sum`, `net_amount` | Products and sums are exact below the largest `u64` and never wrap around; net plus tax is the gross; the total of a quote is its lines plus shipping plus tax, for net and gross quotes and in any order of the lines |
| `rounded_quotient` | A quotient is rounded to the nearest minor unit, halves up; scaling up and rounding back gives the same amount; cash rounding gives a multiple within half an interval |
| `currency_scale_admissible`, `currency_context_admissible` | A currency has at most six decimals; only a configured, enabled currency with an admitted rate can be quoted |
| `customer_group_net`, `destination_tax_admissible` | Net prices need a configured business group; a tax rule applies only when condition, country, state, postcode and date all match |
| `external_amount_admissible`, `external_paid_total_admissible` | An imported order has bounded amounts, no tax above gross and no tax at a zero rate; a paid one has a positive total that adds up exactly |

### Stock, checkout and payments

| Rule | Guarantee |
|---|---|
| `stock_admissible`, `reservation_admissible` | A quantity is positive and within stock; an order never holds more than it ordered; over any sequence of reservations and releases stock plus holds stays the same |
| `replay_admissible`, `revision_admissible` | A replay belongs to the same cart, and an open cart needs the same fingerprint; a write needs the exact current revision |
| `checkout_review_admissible`, `offer_honoured` | A checkout and a signed offer hold only for the reviewed revision and total; an expired offer is refused |
| `checkout_contact_admissible`, `legal_checkout_admissible` | A financial checkout needs an email and billing data; strict checkout needs the current documents and a separate consent to immediate digital delivery |
| `admin_payment_admissible` | An order created in the Studio admits only manual or simulated payment |
| `capture_admissible`, `refund_admissible` | Captures with those in flight stay within the authorization, refunds within the capture, over any list of requests |
| `payment_transition_admissible`, `receipt_admissible` | The payment ledger moves only along listed steps, captured money never returns to an earlier state and refunded is final; a provider receipt must match amount and currency |
| `reservation_release_admissible` | Stock comes back only when nothing was captured or the provider confirmed the void |
| `pos_cash_admissible`, `pos_discount_admissible` | Cash change is never negative; a register discount needs a cashier, a reason and the currency of the sale, and stays within the goods |

### Orders and delivery

| Rule | Guarantee |
|---|---|
| `order_transition_admissible`, `order_edit_admissible` | In any configured machine an order only reaches listed states, and a finished order never changes again |
| `completion_admissible`, `cancellation_admissible` | Completion needs payment and delivery; cancellation needs open deliveries and no external payment or refund in the way |
| `manual_payment_admissible` | A manual payment never confirms the payment of an external provider |
| `download_admissible` | A blocked order grants no download; an admitted one is paid or explicitly simulated |
| `delivery_split_admissible`, `carrier_booking_admissible` | A split moves some but not all of an open parcel; an occupied parcel accepts only its identical booking |

### Mandates, companies and people

| Rule | Guarantee |
|---|---|
| `mandate_budget_admissible` | An action binds a positive amount that a limited mandate still has left; over any sequence the sum stays within the limit |
| `mandate_approval_admissible` | An approval counts once: another person granted it for exactly this action, in time |
| `b2b_budget_admissible`, `b2b_approval_admissible` | Spending of a company and the token budget of an agent stay within their limits, also after a limit is lowered; nobody approves their own request |
| `scope_admissible`, `merchant_scope_admissible` | A right needs a signed-in person and a known scope; except for the owner, an explicit setting wins over the default of the role; a credential acts only for its own shop |
| `platform_admissible`, `persistent_key_admissible`, `auth_factor_admissible` | Operator access needs a personal session and an active grant; permanent keys need a personal administrator; a required second factor cannot be skipped |
| `shop_request_admissible`, `channel_access_admissible`, `native_asset_bypass` | A paused shop answers reads and payment callbacks, an archived shop only the callbacks; a preview changes nothing; a hosted address never skips the channel check |
| `consent_admissible` | Optional processing needs an enabled purpose and a fresh, affirmative receipt for the current policy |

### Agents, AI and flows

| Rule | Guarantee |
|---|---|
| `planning_request_admissible`, `agent_preview_admissible` | A planning credential reads or plans, nothing else; a private run continues only for its owner in a current preview |
| `ai_price_admissible`, `ai_autonomy_admissible` | An automatic price stays in its corridor and passes margin, discount, brand and availability checks; acting alone is limited to prices and needs an explicit policy, authority and both budgets |
| `claim_render_admissible`, `experiment_result_admissible` | Only confirmed, public, current claims are shown; an experiment reports an uplift only at its final look, with enough units and a positive lower bound |
| `sovereign_request_admissible` | In sovereign mode no model request leaves for a foreign provider or endpoint |
| `rule_authenticated`, `rule_boolean_comparison`, `rule_xor_count` | A guest never meets the condition for signed-in customers; comparisons and exclusive-or give the exact result |
| `flow_delay_admissible`, `notification_retry_admissible` | A flow waits at most thirty days; a notification is sent again only after an explicit rate limit and before the eighth attempt |

### Apps

| Rule | Guarantee |
|---|---|
| `app_package_authorized`, `app_surface_admissible`, `app_callback_admissible` | Only a pinned or bundled package uses operator credentials; a surface cannot outlive its package; a callback needs the consent and the current role |
| `app_tool_admissible`, `app_flow_admissible`, `app_read_admissible` | A disabled tool is never offered; a flow runs only eligible private actions; a read route admits only actions declared as reads |
| `app_core_reference_admissible`, `app_submission_admissible`, `app_configuration_release_admissible` | References to customers and orders stay private; public intake only appends to a private inbox; operational records never leave with a release |
| `native_lifecycle_admissible`, `job_completion_admissible`, `source_activation_admissible` | An app can only narrow a native transition; a cancelled job never ends as successful; an imported promotion needs a review before it is active |
| `app_service_transport_admissible`, `wasm_resources_admissible` | Plain HTTP needs a loopback or approved private origin; a sandboxed program has bounded tables, memories and elements |

The limits of a tenant (`resource_quota_admissible`) and the length of a workspace ID
(`workspace_length_admissible`) are bounded the same way.

These are contracts on supplied facts, not proofs that database or network adapters obtain
those facts correctly. The external order rules do not verify tax law or the payment claim of a
marketplace. The consent rules say nothing about the legal adequacy of a text. The app rules do
not show that an external service is free of side effects.

### Single steps lifted to sequences

Some rules are also proved over any sequence of requests: reservations and releases of one
order, moves and fulfilment requests of an order, payment ledger steps, captures, refunds,
budgets, mandate spending and revisions. A sequence theorem assumes that each step sees the
latest state. SQL locks, route classification, authentication and the clock provide that; the
integration suites test them, Lean does not.

- **Reservations.** Production reserves once, when the order is created, and `release` in
  `components/inventory/src/store/reservations.rs` is idempotent. The theorems cover a later second
  reservation only when it passes the persisted held quantity to the same rule.
- **Order machine.** `order_workflow::admitted_edge` feeds the rule for the transition endpoint and
  checks a stored machine again, so a snapshot that bypassed validation cannot move an order into
  an unlisted state. Order writes that come from the payment ledger (`cancelled`, `expired`,
  `payment_review`) are outside this model.
- **Replays.** At most one order per idempotency key comes from the key lookup in SQL, not from
  `replay_admissible`.

### Money in whole minor units

The calculation path carries amounts as `Minor` (whole minor units with the currency's exponent)
and exact `Decimal`/`Ratio` values. JSON numbers cross one conversion in
`components/pricing/src/domain/decimal.rs`: `Decimal::from_wire` reads the shortest decimal that
names the number, `Decimal::to_wire` writes the nearest one. The calculator rounds each amount
once, half away from zero. Line totals use the proved `line_total`, every rounding the proved
`rounded_quotient`, the cart, delivery and quote totals `amount_sum` and `net_amount`.

The mix of several tax rates, list, regulation and reference prices, and the allocation of a
discount to the lines are not extracted.
[Property tests](testing.md#property-tests) check them against an independent integer model;
`components/pricing/tests/decimal_ties.rs` pins the decimal ties.

## Which checks run when

Every push and pull request checks the generated numbers (`scripts/formal/coverage_page.py
--validate`) and the review registry: every Rust module has to be classified and its hash
reviewed. Cargo and frontend build files, the Dockerfile, proof claims, extraction scripts and the
verification workflow need the same explicit review after a change.

The complete run, daily or started by hand, adds in its `core` partition:

1. Generated artifacts match the production Rust source exactly.
2. The proofs build with the pinned Lean toolchain, and `leanchecker` rechecks the compiled declarations.
3. The transitive axioms of all required theorems are audited. Only Lean's standard
   `propext`, `Quot.sound` and `Classical.choice` are allowed. `sorry`, `admit`, custom axioms,
   `native_decide` and missing audits fail.
4. Compiled Rust and Lean functions answer the same inputs: exhaustive Boolean assignments
   plus numeric boundaries and random cases, including `u64::MAX`. The suite `formal_differential`
   repeats this against the executable built from the Lean model and must catch altered rules.
5. `scripts/formal/mutations.py` breaks every rule in at least one way and requires Lean to refuse
   it. It also has to refuse unsupported syntax, stale or disconnected bindings, proof shortcuts
   and layout bypasses.
6. Each function in a commerce `domain/` folder is bound to proved rules or listed as unproved
   with a reason in `proof/domain-inventory.json`. "Bound" means the decision is a proved
   rule; the input mapping around it stays reviewed Rust.

CI never regenerates the policy model or refreshes review hashes. It uploads the reports as
`formal-verification-<commit>`, including an explicit `entireCoreProved: false`. A green check
represents these checks on that commit, not a whole-system certificate.

## Local verification and intentional changes

Requirements: the Rust and Python toolchains plus [elan](https://github.com/leanprover/elan).
The pinned version is in `proof/lean-toolchain`; no Mathlib dependency is needed.
Install the Lean toolchain once, then run from the repository root:

```sh
elan toolchain install "$(cat proof/lean-toolchain)"
python3 scripts/formal.py
python3 scripts/formal/mutations.py
```

When deliberately changing a policy, update its contract and actual consumer,
review the generated diff and run the relevant HTTP regression. New pure
critical decisions should enter this subset or use a documented stronger
extraction approach; do not mark async/SQL/provider code as proved.

```sh
python3 scripts/formal.py --generate --record-review 'Explain the reviewed behavior, affected contracts and regression evidence'
python3 scripts/formal/mutations.py
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python3 scripts/testing/workspace_boundaries.py
```

`--record-review` records changed file hashes; **it cannot turn unproved code
into proved code**. Review the manifest diff. Do not refresh hashes to suppress a
failure whose cause you have not investigated. Proof changes must not weaken an
existing business guarantee merely to accept a broken implementation.

Run `python3 scripts/regenerate.py` before pushing a change to Rust sources, routes or contracts, so
the other generated files are current.

## What remains open for the entire core

Unproved are database concurrency and isolation, tenant ownership in SQL, the double-entry ledger and the
obligations of the kernel, discount allocation, full workflows and flows, provider signatures and
network behavior, the parsing of URLs and dates, extension execution, frontend code, operating system
dependencies and AI model outputs. They keep their behavioral tests and review locks.

The next meaningful expansion is extracting complete state-transition modules, specifying their
overflow bounds and proving the actual update operations. For a larger safe Rust subset,
[Aeneas](https://github.com/AeneasVerif/aeneas) is a possible extraction layer;
its Rust coverage and concurrency limits must be assessed against the real code.
It is not installed or used by this proof pipeline. Full-system correctness
requires substantially more specification and proof work, and depends on what
properties have actually been specified.

For Lean's trust model and axiom limitations, see the primary documentation:
[proof validation](https://lean-lang.org/doc/reference/latest/ValidatingProofs/)
and [axioms](https://lean-lang.org/doc/reference/latest/Axioms/).
