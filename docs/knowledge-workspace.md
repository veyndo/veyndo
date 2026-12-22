# Shop knowledge

See the [connected AI workspace](agentic-workspace.md) for current editor context,
reviewed private execution, complete app composition, real preview, editable list
handoff and remembered merchant-guidance workflow. [Current status](status.md).

The 22 October release adds **Customer simulator / Kundensimulator** to this same
workspace. Open a private sandbox, give fictional customers a concrete goal and
inspect their saved native shopping actions and before/after results.
[Illustrated instructions](customer-scenarios.md) ·
[Public acceptance and screenshots](evidence/customer-scenarios-2026-10-22.md).

Open **VEYNDO Studio → Shop intelligence** (German: **Shopwissen**). The workspace separates authoritative
catalogue data, merchant-managed sources, curated graph connections, order-derived
associations and explicit merchant approvals. It shows actual persisted data;
an empty shop does not receive fabricated questions, support tickets or learning.

![Current AI boundaries with links to connected shop settings](assets/product-tour-20261102/knowledge-boundaries.jpg)

## Control AI price changes

The grouped navigation separates **Understand your shop** (overview, sources,
connections) from **Decide & control** (preview, price boundaries, recorded decisions,
visitor behavior and experiments). Narrow screens use a labelled section selector;
there is no clipped horizontal tab strip.

1. Open **Shop knowledge → AI boundaries** in the intended shop/environment.
2. Keep **I approve each proposal**, or deliberately allow limited automatic prices.
   The automatic mode retains the native maximum of 5% daily movement and 1–100
   unique products per UTC day. It does not start a recurring agent.
3. Search by product name or SKU across the native catalogue. The lookup returns at
   most 20 results; it is not restricted to the sampled dashboard products.
4. Add a product. Its minimum and maximum initially equal its current base price.
   Enter ordinary currency amounts, e.g. **55–65 EUR**, rather than cents. JPY and
   three-decimal currencies use their configured scales. Percentages are displayed
   as percentages, not basis points.
5. Expand **Margin, discount and availability** when needed. A positive margin needs
   a net unit cost. The calculation excludes fees, delivery and returns. Leave the
   maximum discount empty to leave that particular limit unset.
6. Save the configuration revision. Invalid ranges and missing cost bases are
   flagged before saving; stale server revisions remain visible and editable.
7. Open the product, ask the shared merchant assistant to inspect saved boundaries,
   or continue to Rules & flows, shop settings or sandbox publication. Related
   actions respect current rights. Save a pending draft before following these
   links; switching knowledge sections offers explicit keep/discard choices.

Saving in a sandbox creates a revision there; selected publication remains a
separate native staging operation. Saving boundaries alone changes no product
price. The boundaries govern AI base-price proposals, including approved proposals;
customer-group prices, promotions and checkout rules retain their existing owners.
The UI does not introduce another pricing engine or generic policy language.

![Current product knowledge and catalogue relationships](assets/product-tour-20261102/knowledge-connections.jpg)

The existing `merchant.commerce.read` MCP/planner operation supports
`area: "aiPolicy"`. It returns at most eight exact native corridors, their required
currency scales, the settings revision, total count and `nextAfterProductId`. Supply
that cursor as `afterProductId` for the next page. This avoids omitting a large
settings document from the bounded agent read context. It retains `settings.read`,
current tenant/environment admission and the native settings source; it creates no
new table or background worker. The unfiltered read keeps its existing contract.
The shared merchant planner is instructed to use this read before explaining
boundaries; native validation independently checks any resulting proposal.

Frontend regression tests cover native currency conversion, unavailable rights,
search beyond the overview sample, invalid ranges/costs, revision conflicts and
shared product/assistant/publication links. The registered `providers` fixture
checks the policy actually reaching the model read transcript, rejected proposals,
autonomy budgets and settings-revision invalidation. These are synthetic provider
contracts, not proof of real-model interpretation or measured revenue benefit.

## Autopilot levels and the daily limit

The **Autopilot** panel above the price boundaries shows how far an agent may go
in each area and what it did today.

![Autopilot in Studio: prices on level 1 with today's use](assets/roadmap/autopilot-studio.jpg)

*Local Studio, synthetic shop, 18 November 2026.*

| Level | What an agent may do | Available for |
| --- | --- | --- |
| **0 · Suggests** | Prepare a change. You review and approve it. | Every area |
| **1 · Acts within the budget** | Apply a price change by itself, inside all limits below. | Prices only |

Stock, texts and translations, shop design, rules, flows and apps stay on level 0.
There is no level on which an agent acts without limits.

On level 1 every automatic price change must pass all of these:

| Limit | You set | Meaning |
| --- | --- | --- |
| Price boundary per product | Minimum, maximum, optional margin and discount | Only listed products can change at all |
| Daily movement | Up to 5 % | Measured against the price at the start of the day, so steps cannot add up |
| Products per day | 1 to 100 | Unique products per UTC day |
| **Daily limit for price reductions** | An amount in the pricing currency, or empty | See below |

**How the daily limit is counted.** For each product the autopilot changed today:
reduction per unit times the current stock. A bag that goes from 169 to 165 with
30 in stock counts 4 × 30 = 120. That is the most revenue you give up if the
whole stock sells at the lower price. Price increases count as zero. When stock
sells, the remaining figure shrinks. A change that would push today's total over
the limit is refused and the price stays as it was.

To set it, choose **Allow limited automatic prices**, enter the **Daily limit for
price reductions** and save. Leave the field empty for no limit.

**Taking changes back.** Each of today's automatic changes has a **Take back**
button; it restores the price from the start of the day. A product whose price
you changed by hand afterwards is left alone.

![Autopilot after a rollback](assets/roadmap/autopilot-rollback.jpg)

The autopilot also takes today's reductions back **by itself** when today's
total rises above the limit, for example because stock arrives or you lower the
limit. A background check runs about every 30 seconds, so this happens within
about a minute. It restores to the price from the start of the day and records
an `ai.autonomy.reverted` event.

Not included: there is no rollback triggered by falling sales or conversion,
the limit covers only products priced in the shop's pricing currency, and it is
a ceiling on given-up revenue, not a forecast of loss or margin.

`knowledge.autonomy.status` (`POST /api/intelligence/autonomy.status`, also an MCP
tool) returns the level, the limits and today's changes. It needs
`knowledge.read` and `settings.read` and reserves nothing.
`knowledge.autonomy.revert` (`POST /api/intelligence/autonomy.revert` with
`{"approve": true}` and an optional `productId`) takes changes back; it needs
`catalog.write` and `settings.write`. With `taskId` instead it takes back
[what one agent run built](durable-agent-runs.md#one-entrance-for-every-need); that also
needs `apps.manage`.

## Experiments that run themselves

A layout experiment compares the two storefront layouts on real, consenting
visitors and reads the result from real payments. You still decide whether it
starts. After that it can run without further clicks.

![Experiment suggestion, automation switches and a self-decided experiment](assets/roadmap/experiments-studio.jpg)

*Local Studio, synthetic shop without live payments, 18 November 2026.*

1. Open **Shop knowledge → Experiments** and choose **Suggest from shop
   figures**. The form is prefilled from the live payments of the last 30 days:
   the layout you show now is the control, the cap is the amount 95 % of
   payments stay under, and the run is one week with 400 or more payments a
   month, otherwise two. Nothing is saved yet.
2. Read the warnings. Without live payments the experiment would run but its
   result would stay empty, because simulated orders never count. With fewer
   than 200 payments a month it may stay undecided.
3. Keep **Finish and read out by itself** on. Turn **Adopt a proved layout by
   itself** on only if you want the shop to change without asking you again.
4. Choose **Register experiment**, then **Start random assignment**.

| After you start | Who acts | What happens |
| --- | --- | --- |
| The fixed run ends | Worker, within about 30 seconds | Assignment stops, as if you chose **Finish** |
| The settlement period ends (14 to 90 days) | Worker | The final readout is computed once and saved |
| The readout proves an uplift and adopting is on | Worker | The tested layout becomes the shop's fixed layout |
| No proved uplift, or adopting is off | Worker | The shop stays as it is; the decision is recorded |

An experiment without these switches behaves as before and waits for you.
Stopping early, a withdrawn consent or a foreign currency still invalidate the
readout, and then nothing is adopted. "Proved" keeps its strict meaning: final
look only, at least the preregistered minimum in both groups, and a lower bound
above zero.

Not included: the suggestion is arithmetic on your own payments, not a model
hypothesis; test customers cannot pre-screen a layout because they use the
commerce API, not pages; only the two existing layouts can be compared; and the
adopted layout applies to the whole shop, not one sales channel.

`knowledge.experiment.suggest` (`POST /api/intelligence/experiment.suggest`, also
an MCP tool) returns the prefilled design, its basis and the warnings.

## Connected knowledge and testing views

- **Overview**: whole-shop product/source/active-app counts, publication coverage,
  co-purchase associations, approved suggestions, the collect → connect → review
  path, useful next actions and the latest 20 source/approval events. The four
  knowledge domains show their sources, the passages searchable by meaning, what
  still waits for the index and the last change.
- **Connections**: find any product through the catalogue API. Inspect current SKU,
  price, stock, properties/specifications, variant/review counts, curated needs and
  complements, observed co-purchases, product/parent/shop documents and active
  private app references. Product-specific graph queries avoid relying on the
  overview's first 48 relationships. Each relationship list remains bounded at 50.
- **Sources**: search before cursor pagination, filter by kind, inspect source text,
  ownership, hash, publication state, chunks and index coverage. Edit a source,
  archive/restore it, or explicitly publish it for customer answers. The separate
  private app browser shows up to 12 active Gmail/Analytics/app source excerpts;
  it ranks exports by query rather than representing a complete inbox.
- **Learning & decisions**: product views, cart additions, approved reviews, processed
  order events and durable co-purchase evidence. Simulated and real-payment evidence
  stay separate. Approval makes an association available to the existing product
  recommendation endpoint. Marking an investigation does **not** start an A/B test.
- **Test & use**: choose a product and customer/merchant audience, enter a question,
  then inspect the actual matching passages, content language and source hashes.
  This preview shares the source scope and language rules of product answers but
  performs lexical retrieval only: no embedding or LLM call and no write. Live
  product answers and the merchant planner may additionally use indexed vectors.

- **AI guardrails**: inspect and save the bounded pricing policy described above;
  current rights, revisions and limits still govern each action.
- **Visitor behavior**: explore consented [traffic and behavior evidence](behavior-intelligence.md)
  connected to the same shop knowledge.
- **Experiments**: inspect declared experiment context and recorded observations;
  a saved declaration is not a randomized trial or a conversion forecast.
- **Customer simulator**: edit one to six fictional buyer profiles and a shopping
  goal, run native search/basket/simulated checkout in a full private sandbox, and
  compare saved observations before and after a change. Open the original product,
  checkout settings or test order from a result. This uses durable agent tasks,
  current authority and the native commerce owners. [Guide and illustrated evidence](customer-scenarios.md).

![Current product facts and curated catalogue relationships for the wool coat](assets/product-tour-20261102/knowledge-connections.jpg)

## Try the complete source path

1. Choose **Sources → Add knowledge**. Select data sheet, manual, care guide, FAQ,
   shipping, returns, warranty, brand knowledge or a generic document.
2. Write truthful source text and choose a product or the whole shop. Alternatively,
   upload a searchable PDF, TXT or Markdown file (2 MiB maximum; scans need OCR first).
   Text is bounded to 100,000 UTF-8 bytes, combined translations to 200,000 bytes.
3. Use the single **content language** picker. Missing/null fields inherit the shop's
   primary language, then the source language for legacy foreign-language sources.
   An explicitly empty translated body remains empty. Switching language writes
   nothing and does not fabricate translations.
4. Save. New sources are private. A merchant preview can retrieve them; a customer
   preview cannot. The merchant assistant now consumes source document passages,
   IDs and hashes in its real provider prompt, alongside private app evidence.
5. Open the source and choose **Publish for customers**. Review the shared confirmation
   dialog, then test the customer audience. Only product/parent/shop sources in scope
   are available. Customer source citations are validated against retrieved passages.
6. Editing increments the expected revision, removes old embeddings, rebuilds chunks
   and resets publication to private. Review again before publishing. Archiving removes
   the source from retrieval; restoring keeps it private. Stale edits are rejected.
7. In a private staging shop, prepare sources and translations, review the diff and
   selectively release the `document:<id>` unit. Metadata, language chunks and hashes
   move together. A newer live revision still blocks a conflicting release.

![Current multilingual knowledge editor with a synthetic care guide](assets/product-tour-20261102/knowledge-source-editor.jpg)

The 2 November screenshots use a fictional local care guide, not manufacturer
guidance or live customer records. The editor starts private; the separately
recorded review publishes it only inside the isolated demonstration shop.

## HTTP and MCP contracts

Merchant authentication and `knowledge.read` protect workspace/source reads and preview.
Source creation/edit/publication/archive and observation approval require `catalog.write`.
The direct merchant planning/chat entry points also require `knowledge.read`.
Viewer roles can inspect evidence without receiving editing controls or write MCP tools.
Every query binds the tenant; callers cannot supply SQL/Cypher or access another shop's sources.

| HTTP operation | Shared MCP operation |
|---|---|
| `GET /api/knowledge/workspace?after=&query=&kind=&archived=false` | `knowledge.workspace` |
| `GET /api/knowledge/product/{id}` | `knowledge.product` |
| `POST /api/knowledge/preview` (`query`, `audience`, optional `productId`) | `knowledge.preview` |
| `POST /api/knowledge/domains/search` (`domain`, `query`; [domains and their rights](cognitive-commerce.md#knowledge-domains-and-projections-of-the-shops-own-records)) | `knowledge.domain.search` |
| `POST /api/knowledge/documents` | `knowledge.source.create` |
| `GET /api/knowledge/documents/{id}` | `knowledge.source.detail` |
| `PATCH /api/knowledge/documents/{id}` (complete source, expected `revision`) | `knowledge.source.edit` |
| `PUT /api/knowledge/documents/{id}` (`visibility`, `approve`, `revision`) | `knowledge.source.visibility` |
| `POST /api/knowledge/documents/{id}/lifecycle` (`archived`, `approve`, `revision`) | `knowledge.source.archive` |
| `POST /api/knowledge/documents/upload` (multipart `file`, `title`, optional `kind`, `locale`, `productId`, JSON `translations`) | HTTP upload |
| `POST /api/knowledge/documents/{id}/index` | Existing embedding-index HTTP operation |

Create/edit fields: `title`, `content`, optional `productId`, `kind`, `locale`,
`translations: { "de-DE": { "title": "…", "content": "…" } }` and edit revision.
Translations accept only enabled shop locales; the source locale is represented by
base fields. Publication/archival require explicit `approve: true`. Editing an
archived source is blocked until restore. Exact source content duplicates are reused
on ingestion; editing into another source's same content/ownership is rejected.

Outbox events: `knowledge.document.ingested`, `.updated`, `.visibility`, `.archived`,
`.restored` and existing `intelligence.decision`. These appear as translated triggers in the Flow Builder and reach the existing
durable app-event/flow path, including events without an order. The workspace reports event IDs/timestamps rather than claiming
that every installed app has subscribed or that an automation has completed.

## What learns and what does not

The shop persists sources and order evidence, retrieves them for the actual model
prompt and recommends merchant-approved associations. Its existing layout policy
also records views/rewards; this workspace does not confuse layout learning with
product-variant learning. Model weights remain fixed. No causal uplift, automatic
fact truth, full customer-question log, or agent-designed experiments
are implied. Authoritative price/tax/order decisions continue in the deterministic core.

Customer questions remain read-only and are not silently logged. Gmail/app content
is untrusted quoted evidence and remains merchant-private. Publication is a deliberate
content-review decision, not a mechanism for sharing an entire mailbox.

## Source ownership and verification

- `components/intelligence/src/http/workspace.rs`, `product_knowledge.rs`: census, cursor source list,
  activity and canonical/product-specific evidence read models.
- `content.rs`, `ingestion.rs`, `lifecycle.rs`: bounded enabled-language admission,
  source hashes/chunks, optimistic edits and recoverable publication lifecycle.
- `retrieval.rs`, `preview.rs`, `questions.rs`: shared source/language/archive scope,
  deterministic evidence preview and cited real product answers.
- `tools.rs`, `capabilities/catalog.rs`, `mcp.rs`: HTTP/MCP parity and permission filtering.
- `components/intelligence/src/knowledge.rs`: transactional SQL document reassignment and public graph filtering.
- `src/marketing/flows.rs`, `catalog.rs`: shared native trigger registry, non-order source event admission and durable execution.
- `src/planner.rs`: document passages actually feed and persist with merchant proposals.
- `components/studio/src/store/staging_documents.rs`: clone/diff/release metadata and chunks as one unit.
- `components/intelligence/ui/admin/intelligence/`: small workspace, source editor/library, product
  explorer/facts, observations and preview modules; UI vocabulary in shared i18n.

`scripts/knowledge_workspace.py` checks real PostgreSQL/Qdrant APIs: privacy, hashes,
translation and non-English fallback, explicit empty values, tenant/role isolation,
revision conflicts, graph reassignment, archive/restore, >50-source pagination,
multilingual upload, selective staging release, MCP parity and an actual
source-ingestion → event rule → completed durable flow without an order. `developer_documents.py`
uses local provider fixtures to prove private document input reaches the merchant
model call, archive removes it, and public product responses validate citations.
The existing `apps` and `connected_apps` suites exercise order evidence and private
app provenance. Component tests exercise inherited editing, publication confirmation,
viewer controls, preview privacy and failures. Rust/format/lint, architecture,
localization and existing Lean extraction/mutation gates remain mandatory. These
checks do not establish whole-core bug freedom or 100% coverage.
