# What the Lean proofs cover

The current numbers are on the generated page
[What is proved, what is reviewed and what is neither](proof-coverage.md): every
proved rule with its properties and callers, the share of unproved source files
and the state of the money path. That page is rebuilt from the manifest by the
handbook build; per-change CI validates its rules and totals without requiring
the committed copy to match, because its repository-wide shares change with
every merge. Run `python3 scripts/regenerate.py` before pushing a change to Rust
sources, routes or contracts so the other generated files are current. The
figures in this guide that carry a date describe that date only. This is **not a certificate that the entire commerce core is correct or
bug-free**. Binding review is not proof of the surrounding modules.
The [manifest](../proof/manifest.json) and per-revision CI artifact are authoritative.
The operational-record exclusion remains part of the generic app release policy.
The earlier published CI evidence below retains its own date and counts.
The 23 October local and Linux CI verification compare **156,741 compiled Rust/Lean cases
without mismatches** and reject 183 deliberately broken policy variants.
[Exact local results and module audit](evidence/formal-modularity-2026-10-23.md).
Local verification and the clean-checkout CI evidence are recorded separately.
The later [discount arithmetic repair](evidence/formal-modularity-2026-10-23.md#discount-arithmetic-follow-up)
adds one Rust regression module. It retains the same extracted policies and
properties; it does not turn the allocation loop into a Lean proof.
The complete required Linux CI passed before both PR #206 and the later arithmetic
repair in PR #209 merged. [Latest CI and public rollout](evidence/formal-modularity-2026-10-23.md#discount-repair-complete-ci-and-public-rollout).

The [published verification report](evidence/discount-formal-verification-2026-10-23.json) is copied unchanged
from the successful complete [Linux CI run 39953688161](https://github.com/sthamann/veyndo/actions/runs/39953688161),
recording clean source `429cdf040e3a26eaf0613cbfc0325b0a746ce08d`. Its complete source
tree matches PR #209 commit `467fc5fd` and merged main `363181dd`. The [mutation results](evidence/discount-formal-mutations-2026-10-23.json)
come from the same CI artifact. The reports include compiled conformance, axiom
audit and exact inventory; later documentation or stylesheet edits do not extend
their proof scope. [Current product and public acceptance](status.md).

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

## Domain modules and sequential guarantees

The Rust facade explicitly reexports seven small policy modules: **access, agents,
apps, automation, commerce, fulfillment and intelligence**. The corresponding
seven Lean modules independently import the extracted model. Each theorem must
appear in the manifest and the stable `Claims.lean` entry must import every domain.
The extractor rejects extra code, conditional registrations, path overrides and
wildcard reexports in the facade. Handwritten proof modules have no length limit; there is one per domain. The 61 policies that preceded this split retain
identical typed expressions, argument types and results.

The 18 added properties cover two kinds of real guarantees:

- **Repeated commerce decisions:** two admitted reservations conserve stock;
  successive refunds remain within the captured amount; successive allocations
  remain within the budget, including after lowering its limit. The shared budget
  predicate is used by B2B spending and central agent token/cost allocation.
  Discounts remain monotone and applying the same cap twice changes nothing.
- **Saved agent work:** planning credentials admit only requests classified as
  reads or explicit planning operations. A private continuation requires an active
  shop, personal session, matching owner and current preview. These are the actual
  predicates called by `agent_runs/controls.rs` and `agent_runs/authority.rs`.

Sequential arithmetic assumes each operation observes the latest serialized state.
SQL locks, route classification, authentication and the clock remain adapter facts,
verified separately by native integration tests rather than proved by Lean.

## Exactly what is proved

| Production policy | Lean guarantee | Actual consumer |
|---|---|---|
| `discount_cap` | Discount is bounded by both requested amount and goods total; remainder plus discount conserves the total | `components/pricing/src/domain/discount.rs` |
| `stock_admissible` | Admitted quantities are positive, within stock and conserve stock under subtraction | `src/order_checkout.rs`, `src/commerce/external_orders.rs` |
| `reservation_admissible` | An order holds at most what it ordered; over any reserve/release sequence stock plus held is conserved and release restores stock | `components/inventory/src/domain/lines.rs` |
| `refund_admissible` | Prior/reserved plus requested refund cannot exceed captured amount; zero refunds fail | `src/payments/operations.rs` |
| `revision_admissible` | Admission requires an exact positive revision | `src/commerce/fulfillment.rs` |
| `replay_admissible` | A replay belongs to the same cart; an open cart requires the same fingerprint | `src/order_checkout.rs` |
| `scope_admissible` | Admission requires authentication and a known scope; explicit denial cannot inherit role defaults | `src/auth/permissions.rs` |
| `order_edit_admissible` | Terminal orders cannot admit operational edits | `components/orders/src/domain/order_workflow.rs` |
| `order_transition_admissible` | Over any request sequence and any configured machine, every reachable state is listed and a terminal order never changes again | `components/orders/src/domain/order_workflow.rs` |
| `completion_admissible` | Completion requires payment ready, deliveries complete and a nonterminal order | `components/orders/src/domain/order_workflow.rs` |
| `cancellation_admissible` | Cancellation requires open deliveries and no external payment/refund constraint | `components/orders/src/domain/order_workflow.rs` |
| `manual_payment_admissible` | Manual payment cannot confirm an external provider; it requires a pending payment and nonterminal order | `src/commerce/fulfillment.rs` |
| `download_admissible` | Blocked orders grant no download; admitted downloads require payment or explicit simulated authorization | `components/orders/src/http/downloads.rs` |
| `checkout_review_admissible` | Exact revision and amount equality plus confirmed methods are required when a client supplies the review headers | `src/order_checkout.rs` |
| `admin_payment_admissible` | Admin orders admit only manual or simulated payment; ordinary buyer checkout retains its provider path | `components/checkout/src/domain/admin_order.rs`, `src/order_checkout.rs` |
| `checkout_contact_admissible` | Financial checkout requires email and billing data; simulated checkout has an explicit exception | `src/order_checkout.rs` |
| `receipt_admissible` | Accepted provider receipts match amount and currency and confirm the outcome | `components/payments/src/domain/receipt_guard.rs` |
| `platform_admissible` | Operator access requires a personal identity, active grant and account | `src/platform/auth.rs` |
| `app_read_admissible` | Read aliases admit declared read-only, non-mutating handlers | `src/apps/surfaces.rs` |
| `rule_authenticated` | A guest cannot satisfy the authenticated-customer condition; both Boolean branches match exactly | `components/marketing/src/domain/rule_match.rs` |
| `rule_boolean_comparison` | Equality, inequality and emptiness select the exact Boolean result | `crates/automation/src/rule_comparison.rs` |
| `app_flow_admissible` | Only explicitly eligible private mutation actions can be flow targets | `components/apps/src/service/flow_apps.rs` |
| `rule_xor_count` | XOR matches exactly one child; no matches cannot satisfy it | `crates/automation/src/rules/evaluation.rs` |
| `flow_delay_admissible` | Durable delays are positive and at most thirty days | `components/marketing/src/domain/pipeline.rs` |
| `destination_tax_admissible` | Condition, country, state, postcode and date guards must all match | `components/shop/src/domain/tax_rules.rs` |
| `customer_group_net` | Net basis requires a configured business group; unknown groups cannot claim it | `src/commerce/customer_groups.rs` |
| `app_tool_admissible` | Tool admission requires explicit enablement and current authorization | `src/apps/gateway.rs` |
| `app_core_reference_admissible` | Product references may be public; customer/order references require private data | `components/apps/src/domain/entity_access.rs` |
| `planning_request_admissible` | Admission is exactly a read classification or an explicitly allowed planning operation | `src/agent_runs/controls.rs` |
| `decision_admissible` | Frozen decisions require matching context, versions and observations, complete evaluation and satisfied goals. Capture and readback are reviewed adapters. | `components/studio/src/service/staging/comparison.rs` |
| `agent_preview_admissible` | Private continuation requires an active shop, personal session, matching owner and current preview | `src/agent_runs/authority.rs` |
| `shop_request_admissible` | Active shops admit requests; paused shops require an admitted read; archived shops deny ordinary operations while settlement callbacks remain available | `components/shop/src/service/availability.rs` |
| `external_amount_admissible` | Gross and tax are bounded, tax cannot exceed gross, rates are bounded and zero rate cannot carry nonzero tax | `components/pricing/src/domain/external_order.rs` |
| `external_paid_total_admissible` | A source order is paid with a positive, exactly reconciled total | `components/pricing/src/domain/external_order.rs` |

These last two properties constrain source snapshots. They do not verify tax law
or authenticate a marketplace's payment assertion. The import adapter rejects
negative signed amounts before calling the guards; checked addition and provider
review remain tested boundaries. See [marketplace integration](marketplaces.md).

Every policy also has an exact acceptance theorem. This proves that valid
inputs are accepted as well as unsafe inputs rejected; replacing a policy with
`false` (or a discount cap with zero) fails. These are contracts on supplied
facts, not proofs that database/network adapters obtain those facts correctly.

The [proof statements](../proof/Commerce/Claims.lean) and
[source inventory](../proof/manifest.json) are the precise scope. For example,
the discount cap theorem does **not** prove the complete tax/rounding/distribution
algorithm, and stock admission does **not** prove transaction isolation.
Authentication is supplied by the middleware; the theorem does not prove that
middleware or the older aggregate `read` permission path. Provider receipt
identity/signature checks and their parsers remain outside the pure theorem.

## Phase 8: per-order stock, order runs and the domain inventory (25 November 2026)

**Per-order stock bound.** `reservation_admissible(ordered, held, requested)` admits
a positive reservation only when the order then holds at most what it ordered.
Lean models one order's reserve/release events (a refused reservation changes
nothing, release returns exactly what is held) and proves for every sequence:
held never exceeds ordered, stock plus held is conserved, releasing twice equals
releasing once, and a final release restores the stock. Production reserves once,
when the order is created (`InventoryLines::new` with nothing held, used by checkout
and external orders); release is the idempotent `release` in `components/inventory/src/store/reservations.rs`. The sequence
theorems therefore also cover any later re-reservation path, provided it passes
the persisted held quantity to the same rule. The SQL lock order and the
`released_at` fence are reviewed adapters.

**Order state machine.** `order_transition_admissible(edge_listed, target_listed,
source_terminal)` is the move rule; `order_workflow::admitted_edge` feeds it for the
transition endpoint, and the terminal predicate is shared with the business guard
(machine terminal states plus `expired` and `payment_review`). Lean models any
machine (listed states, terminal states, listed edges) and any sequence of moves
and fulfilment requests (payment or delivery changes, gated by
`order_edit_admissible`). Proved: every state reachable from a listed start is
listed; a terminal order is unchanged by every sequence, so a completed or
cancelled order accepts no fulfilment; once a prefix reaches a terminal state the
rest has no effect. The binding also rechecks a stored machine snapshot, so a
snapshot that bypassed validation can no longer move an order into an unlisted
state. Ledger-driven order writes (`cancelled`, `expired`, `payment_review` from
`order_ledger::update_order`) are outside this model; they need a pre-capture
ledger state, and the ledger runs below show captured money never returns to one.

**Single steps lifted to sequences.** Payment ledger runs stay within the listed
codes, captured money never returns to pending, authorized, cancelled or expired,
and refunded is final. Refund and capture totals stay within captured and
authorized over any request list. Revisions never decrease, and a stale revision
or checkout review is refused after any later writes. The replay rule stays
single-step: at most one order per idempotency key comes from the key lookup in
SQL, not from the rule.

**Comparison driver.** The registered tooling suite `formal_differential` runs the
extracted rules (72 when the suite was registered), compiled Rust from the fresh build against the executable built from the
extracted Lean model, on 228,195 generated inputs (all Boolean assignments crossed
with numeric edges up to `u64::MAX`, plus seeded random cases). Its negative
control alters five rules in a temporary Lean model and must catch each.

**Domain inventory.** Every function in `domain/` of core, pricing, inventory,
checkout, payments and orders is either bound to proved rules or listed as
unproved with one of nine reasons in `proof/domain-inventory.json`: 206 functions,
20 bound, 186 unproved (26 Nov); `core` has no `domain/` module yet. `scripts/formal.py
--check` fails on any third state; the generated page is
[formal-coverage.md](formal-coverage.md). "Bound" means the decision is a proved
rule; the input mapping around it stays reviewed Rust.

**Money in whole minor units (26 Nov).** The calculation path carries amounts as
`Minor` (whole minor units with the currency's exponent) and exact `Decimal`/`Ratio`
values; JSON numbers cross one boundary conversion, `Decimal::from_wire` (the
shortest decimal that reads back as the number) and `Decimal::to_wire` (the nearest
number) in `components/pricing/src/domain/decimal.rs`. Two rules were added: `line_total` (unit
price times quantity, bound in `Minor::times`, which the calculator's line totals
use) and `rounded_quotient` (a quotient rounded to the nearest minor unit, halves
up, bound in `Ratio::rounded`, through which every exact amount is rounded into minor
units). Proved: exact products, splitting a quantity splits the total, rounding to
the nearest unit with halves up, scaling up and rounding back is the identity, the
tax contained in a gross amount never exceeds it so net plus tax is the gross, and
over any list of lines the quote total is the lines plus net shipping plus all tax
for net and gross quotes, never below the goods total and independent of line
order (`net_quote_total`, `gross_quote_total`, `lines_total_order_free`). The cart
quote, the delivery totals and the quote totals compute exactly these sums with
`amount_sum` and `net_amount`.

**Exact calculator (26 Nov).** Shopware compatibility is no longer a goal, so the
quantity calculator no longer reproduces Shopware's binary64 steps (the integer
emulation `Binary` and its float-reference oracle are deleted). It computes on exact
`Ratio` values and rounds each amount once, half away from zero, per currency
exponent: plain rounding goes through `Ratio::rounded` (proved `rounded_quotient`),
the cash interval of gross prices is `rounded_quotient` of the minor units by the
interval's, times the interval by `line_total` (bound directly in
`Rounding::price`; theorem `cash_round_nearest_multiple`: an exact multiple within
half an interval), and the line total is the proved `line_total`. The rule mix
(shares, gross/net, list, regulation and reference prices) is not extracted; property
tests check it against an independent integer model (`components/pricing/tests/properties.rs`).
Results differ from the binary64 port only at decimal ties, by one minor unit:
130.4835 × 670 = 87423.945 now rounds to 87423.95 (binary64: 87423.94). Of 40,344
generated inputs of the former differential population 481 outputs changed, 280 on
clean inputs, each an exact decimal tie, and 201 on inputs carrying binary noise
(such as `price * 1.3`) that the original's fourteen-digit step had snapped onto a
tie; `components/pricing/tests/decimal_ties.rs` pins representative cases.

## Consent and legal checkout additions

`consent_admissible` admits exactly an enabled purpose with a current, fresh,
affirmative receipt; production consumers check it while holding the actual
receipt/settings locks. `legal_checkout_admissible` admits non-strict demo mode,
or current accepted documents and, when immediate consumer digital supply is
requested, separate approval. Their exact Boolean equivalences cover every
assignment, with mutations that remove current/fresh/affirmative/waiver checks.
These statements do not prove the legal adequacy of texts, identity verification,
retention, product claims, SQL isolation or email delivery. The real HTTP tests
verify selected adapter behavior. See [European operation](european-operation.md).

## Verification that runs on every push and pull request

The existing **Verify prototype / verify** job now also:

1. Checks generated artifacts match the production Rust policy source exactly.
2. Requires every Rust module to be classified and checks full-file review hashes.
   Schema migrations, embedded source SQL, Cargo/frontend build files, Dockerfile,
   proof claims, extraction/audit scripts and the verification workflow require an explicit recorded review after changes.
3. Builds proofs with the pinned Lean toolchain and rechecks compiled declarations
   using bundled `leanchecker`.
4. Audits all required theorems' transitive axioms. Only Lean's standard
   `propext`, `Quot.sound` and `Classical.choice` foundations are allowed. `sorry`,
   `admit`, custom axioms, `native_decide` and missing theorem audits fail.
5. Executes compiled Rust and Lean functions on the per-revision population of identical inputs:
   exhaustive Boolean assignments plus numeric boundaries/random cases, including
   `u64::MAX`. Their output types and values must match.
6. Requires Lean to reject the registered deliberately broken policy variants. Also
   rejects 14 unsupported grammar examples, three stale/unclassified/disconnected
   inventory cases, nine proof-shortcut/axiom/missing-audit examples and ten
   proof/module-layout bypasses. The Cargo boundary check additionally rejects
   17 dependency/owner bypasses, including aliases, optional dependencies, build
   scripts and targets placed in another domain's directory.
7. Runs the Rust tests and the real PostgreSQL HTTP regressions.

CI never regenerates the policy model or refreshes review hashes automatically.
It uploads `formal-verification-<commit>` JSON evidence, including explicit
`entireCoreProved: false`. A green check represents these checks on that commit,
not a whole-system certificate. Required branch checks prevent ordinary merges
before verification succeeds; changing the checks or their contracts remains a
review responsibility.

## Local verification and intentional changes

Requirements: existing Rust/Python toolchains plus [elan](https://github.com/leanprover/elan).
The pinned version is in `proof/lean-toolchain`; no Mathlib dependency is needed.
Install the Lean toolchain once, then run from the repository root:

```sh
elan toolchain install leanprover/lean4:v4.29.1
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

## What remains open for the entire core

Database concurrency/isolation, tenant ownership in SQL, allocations and
rounding, full configurable workflows and flows, network/provider behavior,
extension execution, frontend code, operating system dependencies and AI model
outputs are unproved. They keep their existing behavioral tests and review locks.
The terminal-state integration already closed a real gap: direct HTTP payment
and delivery edits now fail for completed orders and app-defined terminal states;
regressions verify the persisted revision remains unchanged.

The next meaningful expansion is extracting complete integer money/tax and
reservation state-transition modules, specifying their overflow bounds and
proving the actual update operations. For a larger safe Rust subset,
[Aeneas](https://github.com/AeneasVerif/aeneas) is a possible next extraction layer;
its Rust coverage and concurrency limits must be assessed against the real code.
It is not installed or used by this proof pipeline. Full-system correctness
requires substantially more specification and proof work, and depends on what
properties have actually been specified.

For Lean's trust model and axiom limitations, see the primary documentation:
[proof validation](https://lean-lang.org/doc/reference/latest/ValidatingProofs/)
and [axioms](https://lean-lang.org/doc/reference/latest/Axioms/).

## Connected-app rule contracts

Three additional extracted policies have production consumers: `rule_authenticated`
uses actual authenticated customer presence, `app_flow_admissible` admits only explicitly eligible private mutation actions, and `rule_boolean_comparison` selects
supported equality/inequality/empty semantics. Five Lean properties state exact
behavior and reject granting the logged-in branch to a guest. The original string,
Unicode conversion, wildcard matching, UUID comparison input construction and the
surrounding rule AST evaluation remain reviewed/tested Rust, not fully proved modules.
Provider OAuth, encrypted storage, Gmail/GA4 imports, Slack delivery and private graph
projection remain unproved integration code with real local HTTP/database regression
coverage. No whole-core or bug-free certification is claimed.

The platform operator grant is also production-bound: personal credential, current
grant and active status must all hold. The surrounding session lookup, SQL, offline
bootstrap and provisioning are reviewed/tested adapters, not Lean-proved database
or deployment correctness.

The app GET policy proves admission from declared metadata; it does not prove an external service is actually side-effect-free. See [the full app boundary](app-platform.md).

The automation increment additionally extracts exact XOR hit-count admission and the thirty-day durable delay bound. Three new properties and negative mutations protect those production decisions. The rule interpreter, calendar parsing and SQL/async flow runtime remain unproved; [automation](automation.md) defines their actual test and migration boundaries.

## Destination tax guard and translation apply (2026-10-05)

The production `destination_tax_admissible` function requires all five condition,
country, state, postcode and date guards. Its exact Lean theorem accepts precisely
that conjunction; all 32 Boolean assignments are compared and each individual
guard bypass is rejected as a mutation. The native tax resolver consumes it.
This proves the combined Boolean admission, not fact extraction, tax priority,
rounding, current tax law or correctness of database configuration. Translation
apply consumes the existing exact `revision_admissible` policy; stale product
edits conflict. SQL row locks and provider output validation remain reviewed,
unproved adapters with real PostgreSQL regression tests.

Channel settings, method dependency guards and image drafts (2026-10-05) add reviewed JSON/SQL/provider/MCP adapters around the existing validated checkout and revision policies. Sparse transport patching and deletion reference queries are not new extracted Lean decision policies. Provider output decoding, publication transactions, queue processing and UI behavior remain unproved; real isolated regressions and the exact source-review inventory document their scope. See [settings/media](settings-media.md).

## Connected CRM and history (2026-10-05)

`customer_group_net` is extracted from production and consumed by
`commerce/customer_groups.rs`. Its exactness property admits net presentation
iff a group exists and explicitly selects the business basis; an unknown group
cannot self-claim business presentation. Both Boolean input guards have negative
mutations and exhaustive compiled Rust/Lean comparisons.

Entity snapshot triggers, actor attribution, restoration transactions, group
dependency queries and frontend controls are reviewed **unproved adapters**.
Their real HTTP/PostgreSQL and component regressions are documented in
[entity history](entity-history.md). This does not certify whole-core correctness.

## App assistant access policies (2026-10-05)

Two production-bound decisions add four theorems: MCP tool exposure requires both explicit enablement and current action authorization; customer/order core references must be private, while product references may be public. The real MCP ingress and manifest validator consume these functions. The async scheduler, HMAC parser, SQL receipt transactions, native renderer and provider integrations are not proved. Real disposable PostgreSQL/HTTP tests cover owned references, team scopes, MCP opt-out, webhook-to-flow effects and cold-restored cron/replay receipts.

The checkout review theorem covers the exact pure admission predicate. Header parsing, SQL/cart pricing, provider jobs and the browser remain unproved adapters. Real HTTP tests reject stale/partial/malformed reviews without orders or stock writes and preserve committed-order replay. See [checkout](checkout.md).

The provider extension adds `reservation_release_admissible`: only uncaptured attempts or a provider-confirmed voided authorization may restore stock. Exact and negative properties are extracted from the live Rust consumer. Provider receipt authentication, ownership SQL and async jobs remain outside Lean.

## Production boundary increment

Three further extracted decisions add seven properties: `currency_scale_admissible`
limits decimal precision, `resource_quota_admissible` admits positive bounded operator
limits, and `payment_transition_admissible` defines the monotonic ledger graph,
including late capture. `components/pricing/src/domain/money.rs`, `src/platform/quotas.rs` and
`components/payments/src/domain/state.rs` are their real consumers. This increment brought the then-reviewed
manifest to 34 policies and 72 named theorems; compiled Rust/Lean comparisons and negative
mutations remain required. These proofs do not cover signed integer parsing,
floating-point conversion, SQL hooks/transactions, provider evidence, or the whole
server. [Architecture and executable checks](production-architecture.md).

## Rust notification runtime

`notification_retry_admissible` is extracted from the actual delivery worker: only
an explicit HTTP 429 rejection before attempt eight permits a provider retry. Exact
and ambiguous-result properties plus mutations protect this rule. Configuration locks,
SQL claims/leases, SMTP/TLS, OAuth and external provider evidence remain unproved
adapters with real integration regressions; the runtime is not wholly Lean-certified.

## Private app transport admission (2026-10-07)

The production app gateway consumes `app_service_transport_admissible`. Three
named properties establish the exact decision, rejection of an unapproved private
HTTP origin and rejection of URLs with unsafe components. The URL adapter compares
scheme, host and port against an operator-owned allowlist; real URL cases reject
lookalikes, alternate ports, credentials, queries and fragments. HTTP redirects
remain disabled in the shared client. Mutation checks reject dropping the clean-URL
guard or admitting every private destination.

These properties prove the extracted Boolean decision. URL parsing, DNS, hosting
network isolation, HTTP/TLS execution and service authentication remain reviewed
and tested adapter boundaries, not Lean proofs. See [Rust services](rust-services.md)
for the private hosting configuration.

## Multi-currency admission (2026-10-07)

`currency_context_admissible` is consumed by `components/pricing/src/types/currency.rs`: only a
configured, channel-enabled currency with an admitted saved rate may be selected.
Exact Boolean equivalence and stale-rate rejection brought the then-reviewed manifest to
35 policies and 74 named properties. Explicit mutations bypassing availability
or freshness must fail. Rate retrieval/date parsing, rational FX, float taxation,
job transactions, currency ledgers, UI and provider behavior remain outside these
Lean proofs and are covered by separate unit/real integration checks.
[Currency architecture and verification scope](currencies.md).

## Channel admission (2026-10-08)

`channel_access_admissible` is consumed by `components/marketing/src/service/channel_access.rs`.
Four named properties cover exact admission, private-channel identity, paused-channel
preview requirements and preview mutation denial. The manifest at this increment contained
**36 extracted policies and 78 properties**. Core HTTP/MCP/UCP and hosted request
paths share this admission adapter. One-use preview grants, cookies, membership
queries, hostname resolution, proxy transport and native rendering remain unproved
adapters exercised by isolated integration regressions.
[Channel management and security limits](channel-management.md).

## Native public asset admission (2026-10-08)

`native_asset_bypass(native_asset, hosted)` is called by the actual authentication
middleware. Two added theorems prove exact acceptance and unconditional denial
when hosted; negative mutations remove each required fact or reject all inputs.
That increment brought the manifest to 37 policies and 80 properties. This proves the Boolean
rule, not native-path classification, layer ordering, domain resolution, SQL MVCC,
proxying, compression or browser behavior. Real hosted/private-asset and two-replica
regressions cover those adapters, including gzip/Brotli negotiation, ranges and
uncompressed credential-bearing responses. Embedded `.sql` and build inputs are
now explicitly review-hash locked to prevent silent adapter drift.

## Cognitive decision contracts (2026-10-09)

Four new extracted policies are consumed by the native cognition owners:
`ai_price_admissible` checks the supplied corridor, margin, discount, brand and
availability guards; `ai_autonomy_admissible` requires explicit enablement,
current authority, price-only scope and both budgets; `claim_render_admissible`
requires confirmed, public, current, valid-time exact statements; and
`experiment_result_admissible` requires an admissible final look, enough units
and a positive lower bound. Nine named properties include exact acceptance and
negative cases. This proves those predicates, not price cost/tax input correctness,
source entailment, signature implementation, SQL locking or statistical assumptions.
[Connected implementation and open audit scope](cognitive-commerce.md).

## Partial packages and carrier intent admission — 14 October 2026

The app-independent fulfillment leaf contains strict positive-subset allocation
and open/nonterminal/unlabelled package intent admission. An occupied parcel admits
only its identical current intent. Native reserve/release, split and dispatch checks
keep unknown carrier effects fenced; an original document acknowledges that intent.
Explicit boolean properties, compiled conformance and mutants exercise these pure
bindings. Transaction locks, allocation-digest construction, app/provider honesty,
PDF storage, OAuth, cancellation and external charges remain tested or open
boundaries, never whole-system mathematical claims. [Shipping workflow](shipping-workflows.md).

## Reviewed Admin order payment admission — 14 October 2026

The final native checkout quote is checked by `admin_payment_admissible` before
entering any external payment-provider branch. Two extracted properties establish
exact acceptance and denial of external payment modes for an Admin order. The
actor-private cart adapter, current compound permissions, settings/channel/customer
lock order and immutable purchase bindings remain reviewed/tested Rust/SQL boundaries.
They are not mathematical consequences of this Boolean policy. The real isolated
HTTP regressions and browser walkthrough are described in [Admin workflows](admin-workflows.md).
