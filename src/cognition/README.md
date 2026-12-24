# src/cognition

Shop memory, evidence and AI prices at the server. The intelligence component owns the rules, the storage and the goals.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`knowledge_origins.rs`](knowledge_origins.rs): Keeps the shop's system-owned knowledge in step with its origins: business models (orders), app packages (apps), experiments and agent runs (intelligence).
- [`mod.rs`](mod.rs): Evidence-based shop memory: event receipts, observed pairs, reviewable hypotheses and bounded context.
- [`recommendations.rs`](recommendations.rs): Merchant-approved associations are consumed by the public shop without exposing order counts or identities.
- [`routes.rs`](routes.rs): Merchant memory endpoints and revision-bound experiment/dismissal decisions.
- [`signed_offer.rs`](signed_offer.rs): Signed cart offer transport; the intelligence component signs and checks offers through the cart port.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

## Connected cognition owners

The [cognitive commerce guide](../../docs/cognitive-commerce.md) explains the path from
source to index, agent, proposal and native consumer, and its limits. The rules live
in `components/intelligence/src/`:

- `service/indexing.rs` and `store/embedding_generations.rs`: bounded intake of source and model changes into the
  embedding queue; provider work happens outside SQL transactions.
- `service/claims.rs`, `service/extraction.rs`, `service/fact_compiler.rs`, `service/fact_signing.rs`:
  document-bound candidates, merchant review, public compilation and short-lived signed native facts.
- `domain/price_guardrails.rs` and `service/autonomy.rs`: price limits in the shop's currency and atomic daily
  budgets, used in the transaction that applies a proposal.
- `service/read_rounds.rs`: authorized read-tool rounds; [`stream.rs`](stream.rs) reports the progress of a chat.
  A read round never executes a write.
- `service/advisor.rs`: one bounded retrieval, localized products, admitted buyer evidence and a comparison of the
  initial catalog and graph sources after the model answered. It does not certify later read-tool results or free prose.
- `service/goals.rs`: a goal gets a budget in the kernel; closing it stops its runs and ends the budget.
- `service/experiments.rs`: a layout fixed before the start, assignment only with consent, and a readout from live
  payments and refunds.
- `store/preferences.rs`: a private graph per cart, shared with the advisor only on request, with consent, export and
  erasure; it is not stored for a signed-in customer across devices.

Integration verification uses `providers`, `knowledge_workspace`, `knowledge_domains`,
`cognitive_experiments`, `managed_search`, `users` and `tenant_isolation`; fixtures
prove native state effects, not semantic model quality or commerce uplift.

Document extraction can also run from a configured flow
when a document is added or updated. It uses the same extraction function,
source-language quotes, current permissions and daily tenant AI attempt quota
as HTTP/MCP; it does not publish or confirm generated statements.
