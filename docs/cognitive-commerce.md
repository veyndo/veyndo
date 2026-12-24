# How the intelligence layer works

**Merchant catalogue setup:** [CSV upload, URL extraction, described demo products, private image jobs and native staged review](merchant-catalogue-setup.md).

**Visitor behavior intelligence:** one channel report joins consent-bound guest/customer
observations, native orders and the current semantic product graph.
Studio charts and private timelines use the same HTTP/MCP permissions.
[Data flow, native owners, setup and verification](behavior-intelligence.md).

The cognition layer reads current commerce data, retrieves relevant evidence and
proposes changes. PostgreSQL remains authoritative for products, prices, stock,
orders, permissions, consent, evidence and jobs. Qdrant is a rebuildable index.
Model output is untrusted input; saved knowledge does not update model weights.

The [table of limits](#what-is-built-and-what-is-not) says what the layer does not do.

```mermaid
flowchart LR
    SOURCE[Products and document chunks] --> QUEUE[Transactional embedding intake]
    MODEL[Embedding model change] --> CURSOR[Durable bounded generation cursors]
    CURSOR --> QUEUE
    QUEUE --> WORK[Admitted Rust worker]
    WORK --> PG[(Current PostgreSQL vectors and evidence)]
    PG --> PUB[Independent fenced publication queue]
    PUB --> Q[(Private Qdrant text index)]
    PG --> SEARCH[Lexical retrieval and exact native hydration]
    Q --> SEARCH
    SEARCH --> RANK[Optional admitted reranker]
    RANK --> AGENT[Bounded read-tool rounds]
    REG[Canonical capability registry and current rights] --> AGENT
    AGENT --> PROPOSE[Revision-bound proposal]
    PROPOSE --> GUARD[Native price and autonomy predicates]
    GUARD --> APPROVE[Merchant approval or explicitly enabled budget]
    APPROVE --> NATIVE[Transactional commerce owner]
```

## Retrieval and model serving

Products and document chunks enter `embedding_jobs` in their source transaction.
The memory worker claims one tenant and at most 32 jobs, reads current content,
releases its database transaction, then calls the embedding provider. Publication
checks the source text and job revision/lease before writing. Provider failures
have bounded retries and classified diagnostics; admission saturation does not
consume the provider retry budget. A manual reindex resets failed intake jobs.

Model-generation cursors are kept per tenant. A configured model change
re-enqueues all sources in 256-record keyset batches without a request-sized
catalog scan. Cursor progress and queue intake commit together and survive a
restart. Source triggers cover concurrent inserts/edits. Configure **one consistent
embedding model across all replicas**; mixed models are not a supported rollout.
A model's name identifies its semantic space: changing weights behind the same name
requires a new versioned name or an explicit reindex. Retired Qdrant collections
are not automatically garbage-collected.

Embedding dimensions are validated per response, 1–8192, with consistent batch
geometry and finite, nonzero vectors. Qdrant collection names bind kind, model and
dimension; they contain a named `text` vector and an indexed tenant payload.
Candidates are rehydrated against current PostgreSQL tenant/model/content state.
Pending source changes cannot use their old dense product vector. Publication claims
are ordered by next due attempt, so old retries do not repeatedly displace new
work; ready batches drain without a two-second delay between every packet. This is dense
plus PostgreSQL full-text reciprocal-rank fusion, **not BM25 or image search**.
The optional TEI reranker validates every candidate index; failures retain fused
ordering. Whole records/quotes are omitted when agent context budgets are exceeded;
truncated quotations are not presented as complete evidence.

| Configuration | Contract |
| --- | --- |
| `EMBEDDING_MODEL` | Versioned model identifier, default `qwen3-embedding:0.6b` |
| `EMBEDDING_PROTOCOL=openai` | OpenAI-compatible `/embeddings`; otherwise Ollama `/api/embed` |
| `EMBEDDING_BASE_URL`, `EMBEDDING_API_KEY` | Operator-configured server-only endpoint/key; base URL includes `/v1` where required |
| `QDRANT_URL`, `QDRANT_API_KEY` | Private index; pooled HTTP client, bounded responses, no redirects |
| `QDRANT_QUANTIZATION=int8` | Scalar quantization when a collection is created; a collection keeps the configuration it was created with |
| `RERANKER_URL`, `RERANKER_API_KEY` | Optional TEI `/rerank` endpoint, 24 candidates, three-second ceiling |
| `OPENAI_PROTOCOL=chat` | Self-hosted OpenAI-compatible chat-completions, suitable for configured vLLM/SGLang servers |
| `INFERENCE_MODEL_<TASK>_<PROVIDER>` | Model for one task (`PLANNER`, `EXTRACTION`, `CONCIERGE`) on one provider (`OPENAI`, `ANTHROPIC`, `OLLAMA`), for example `INFERENCE_MODEL_PLANNER_OPENAI`; the Platform choice keeps its central configuration |
| `INFERENCE_PROMPT_CACHE=true` | Provider-native system-prefix caching; no cache of private commerce answers |
| `INFERENCE_CONCURRENCY` | Shared per-process inference admission, default four; tenant fleet leases additionally bound model, embedding and reranker concurrency |

Running a compatible adapter does not prove a server's batching throughput.
Interactive embeddings and background indexing share admission. Reranker requests
are admitted before provider invocation. Saturation falls back to lexical/fused
retrieval instead of creating an unbounded inference queue. Interactive chat (including SSE), buyer-facing Concierge, MCP merchant planning, document extraction via HTTP/MCP and Flow AI
actions consume the same atomic UTC-day tenant attempt quota. Staging shares its
live tenant budget; failed provider attempts count. This is not token/spend accounting.

Per-error-code counters are maintained in the source-job transaction. Status reads
inspect this small per-tenant projection, not every failed job.

## Knowledge domains and projections of the shop's own records

Every source belongs to one stored domain. The domain is a column of
`knowledge_documents`, a payload field of each Qdrant point and a filter of both
searches, applied before the candidate limit.

| Domain | Comes from | Right besides `knowledge.read` |
| --- | --- | --- |
| `enterprise` | Sources that merchants write and publish | none |
| `business_model` | Compiled commerce models | `settings.read` |
| `software_architecture` | Active installed apps | `apps.read` |
| `experience` | Finished or stopped experiments, customer scenario results, agent runs that failed, stayed uncertain, were cancelled or refused, or needed a proposal repair, and rejected builds | none |

The last three are **projections**. The cognition lane of the outbox writes them
from `commerce.model.compiled`, `app.installed`, `app.activated`,
`app.deactivated`, `intelligence.experiment.*`, `intelligence.run.changed`,
`intelligence.build.failed` and `projection.knowledge.requested`, in the same
transaction as its acknowledgement.
The origin record stays the owner; a projection is a private text about it.

- **Idempotent.** Each projection keeps the digest of its origin (`origin_digest`). An
  unchanged digest writes nothing, so a repeated event queues no embedding.
- **Current.** A new version replaces its projection. A switched-off app archives its
  projection and removes its relations. An experiment that was stopped or lost units to
  withdrawn consent says that nothing was proven.
- **Self-healing.** The indexing worker asks for one shop per tick: at once if a shop
  was never projected, after ten minutes if the renderer version changed, daily
  otherwise. That run also retires projections whose origin is gone.
- **No personal data.** `components/intelligence/src/domain/knowledge_projection.rs`
  writes only fields from an allow-list: identifiers, versions, value types, numbers,
  states, digests and short names of models and apps. Instructions, experiment titles,
  app descriptions and free parameter text never enter a projection. A name that
  contains an address is dropped.
- **Relations.** `MODEL_USES_CAPABILITY`, `MODEL_CONTAINS_MODEL`,
  `APP_PROVIDES_CAPABILITY` and `APP_DEPENDS_ON_APP` are stored in
  `knowledge_relations` and returned with the passages.

`POST /api/knowledge/domains/search` (`domain`, `query`) and the MCP operation
`knowledge.domain.search` search one domain. The answer names the state of the
vector half in `semantic`: `used`, `not_requested`, `not_indexed` or `unavailable`
with a reason. An unreachable embedding provider or index is therefore never shown
as an empty domain; a PostgreSQL failure is an error. The planner reads the same
envelopes with one query embedding, and its saved evidence lists in
`knowledgeDomains` only the domains whose passages reached the model, in the prompt
or by its own read.
`GET /api/knowledge/status` returns sources, passages, searchable and waiting
passages and the last change per domain; Studio shows them under
**Shop intelligence → Overview**.

A shop keeps the 100 most recent such runs and the 100 most recent failed builds. The
latest attempts also reach the next plan [as `recentAttempts`](durable-agent-runs.md#one-entrance-for-every-need).
`knowledge_domains` runs the whole path with real PostgreSQL and Qdrant and
synthetic embeddings; it proves the contracts, not the quality of an answer.

## Lexical candidates under forced row security

There are two rebuildable word projections, `knowledge_product_lexemes`
and `knowledge_chunk_lexemes`. Source text is tokenized once in its native write
transaction. The tables store only tenant, source identity and distinct `simple`
lexemes, with composite source foreign keys and forced tenant RLS. Source deletion
cascades; name/description/chunk edits replace their tokens atomically. Price or
stock-only updates do not rewrite words. Source content, publication, association,
locale, rank and commerce state are still read from the native owners.

This choice addresses a PostgreSQL security/performance interaction: the native
FTS operator is not leakproof, so a GIN index can work under a database owner but
fail to narrow candidates under the ordinary forced-RLS runtime. B-tree equality
on tenant/lexeme narrows candidates without relaxing RLS or reclassifying a
PostgreSQL function. Products require every query term, documents any term.
Both paths recheck the native text predicate and
current source admission before returning results. A forged/stale candidate is
not sufficient to admit a product or quote.

Storage grows with distinct
source words, and writes maintain two B-tree indexes per projection. Large/common
term posting lists still require candidate ranking. This is lexical filtering,
not BM25, language stemming, semantic quality or a universal sub-millisecond API.
Rebuilding these projections is an operator migration task, not a public endpoint.

`lexical_search` executes the actual product/document SQL under a non-owner
NOSUPERUSER/NOBYPASSRLS role, with 5,000 products and 5,000 document chunks. It
checks the actual indexed plans without disabling sequential scans, AND/OR semantics, absent/foreign contexts, composite references,
scoped edits, private/archive withdrawals, native rechecks and cascade deletion.
Document hydration is fenced to lexical/semantic candidate IDs before checking
current locale, publication and product associations. Parameterized lateral lookups
prevent a broad document scan under forced RLS; unexecuted alternative plans are
not counted as actual scans. Semantic IDs are split on their final position suffix,
so document IDs containing colons remain valid. Native hash/model checks still
reject stale semantic candidates.
A [dated database micro-test](evidence/lexical-rls.json) with 20,000 products records the
effect of the word tables under the scoped runtime role. It does not measure HTTP,
inference, mixed tenant load or the entire platform.

## Agent reads, writes and progress

Planner/Concierge separate read decisions from the final response. At most three
read-decision calls allow three tools per round, followed by one tool-free final
response call (at most four model calls). Exhausting these rounds preserves the
authorized evidence and App views for the final answer. Missing evidence must be
identified rather than presented as a completed request. The read-decision
schema cannot contain proposed changes. Malformed decisions stop without an
executable proposal; durable merchant runs retain their stopped task for inspection.
Core tools are explicitly classified; current actor permissions and input schemas
are checked at dispatch. Installed app tools require a current authorized read-only
contract. Storefront agents can read only public catalog tools. Tools cannot execute
writes. Provider output may propose price, stock, layout and managed-app changes and
[a fixed set of reviewed operations](agentic-workspace.md#2-approve-a-real-sequence-of-work);
the server binds actual revisions, validates and persists the proposal. Other
mutations of the registry cannot be proposed.

Proposal review holds a permission-filtered, bounded `appContext`
projection (up to 32 KiB). `modelAppContext` records the separate 4 KiB prompt
projection, including explicit whole-record omissions. Inspecting a proposal's
review data does not establish that the model read those omitted records.

Studio submits `POST /api/agent/chat` with `background: true`, stores acceptance
and polls the native run. [Saved agent work](durable-agent-runs.md) describes the private
checkpoints, lease fencing, current evidence and explicit continuation. There is no
provider token streaming and no unrestricted durable app-write execution. Reloading
restores progress and the same proposal.
Reviewed claims, experiments, proposals and minimized run progress reach the outbox and Flows. App subscribers receive IDs/states, never private quotes or actor
identities. Context omits oversized records rather than dumping a whole catalog.

### Buyer context admission and response freshness

Concierge shares one retrieval between its localized catalog and relevant graph.
It admits the initially supplied products through current sales-channel visibility
and stock before model calls. Search hits, relation endpoints and approved pair
observations outside that admitted catalog are omitted from both model input and
the returned knowledge context. Public read tools still use their native Store
API admission; the model cannot widen merchant permissions.

After inference, the advisor rehydrates only its original at-most-24 IDs, checks
current locale/channel admission, compares the exact catalog projection and
rebuilds its admitted native evidence neighborhood. Changed price, stock,
description/translation, visibility, confirmed evidence or channel state rejects
the response with a localized 409. This adds bounded native reads rather than
another embedding/search request or a catalog scan. It does not freeze commerce
state across inference, certify free prose, or revision-fence every additional
model-selected read-tool result.

`scripts/testing/advisor_sources.py` runs within the suite `providers`.
It checks the actual provider input and response against an isolated lamp-only
channel, then pauses final inference while native product/channel/document APIs
change each source. No private shop data or paid provider is used.

## Typed evidence and public statements

The `knowledge_relations` ledger holds typed source/target nodes,
proposed/evidenced/confirmed/rejected states, confidence, business-valid time and
recorded-time history. Confidence is not a probability that an assertion is true.
An omitted candidate confidence uses 0.5; supplied values must be finite JSON
numbers in 0–1. Nulls, strings and out-of-range values are rejected before a claim
is stored.
Node types include product, variant, material, property, intent, problem,
occasion, audience, claim, return reason, supplier, policy, document and support.

`knowledge.extract` performs document extraction through HTTP/MCP and the native
graphical Flow Builder. An explicitly configured pipeline can subscribe to
`knowledge.document.ingested` or `knowledge.document.updated` and extract its
event document. Leave `sourceId`/`productId` empty to use the current source and
its owning product; extraction uses the source language. The durable Flow
worker checks the creator's current catalog/knowledge permissions before each
step, shares the daily AI quota, records the result and marks interrupted effects
uncertain rather than automatically repeating a provider call. No extraction
flow is enabled by default. Each candidate
must quote an exact current source chunk; it remains proposed. Merchant review
requires current catalog permissions, explicit approval and the exact claim
revision. Confirmation does not turn an arbitrary model paraphrase into a
mathematical entailment. Changing/archiving/private-marking the source removes
public admission. Reviews, returns, support cases and products have node types but are
not extracted continuously.

Document retrieval carries native product/family/shop association separately from
untrusted titles. The shared Planner/Concierge/product-question instruction prioritizes native structured
properties and requires conflicting source values to be reported. These instructions
do not establish semantic entailment or guarantee that a model follows them.

Two-hop retrieval limits branch width and total evidence. The public compiler
accepts only exact current confirmed statements backed by public documents.
Batch intake/compilation handles 24 products and at most 20 statements per product,
without a per-product network loop. It does not certify surrounding generated prose.
The private Storyfront bridge adds these statements to the **original** native
manifest and checks bound source statements again before publish/public delivery;
it is not part of this repository.

Signed facts bind native product data, public evidence, tenant, channel and a
five-minute validity window. Configure `FACT_SIGNING_SEED` as 32-byte hexadecimal
or use the domain-separated platform secret. Verify the exact decoded
`payloadBase64` bytes with the public JWK, not a separately reserialized payload.
Stock is not reserved and estimated delivery is not guaranteed by a signature.
The UCP facts route is a Veyndo extension, not complete UCP certification.

## Saved fact navigation

Studio **Products → Categories** can augment a listing with a saved fact query.
Choose an intent, problem, occasion, audience, material or property node type,
minimum recorded confidence and a localized literal phrase. Category
CAS, history, staging clone/release and the enabled-language editor own this data.
Missing/null phrases inherit the shop's
main language and search claims in that source language. An explicit empty phrase
adds no fact matches for that locale. Manual product assignments remain independent.

The ordinary Store API/MCP category listing selects current confirmed public
claims, checks their document hash/revision, product scope and validity window,
then applies current channel visibility, active products and cursor pagination.
Archiving or making a source private withdraws only its graph-based membership.
Browsing runs no model and stores no duplicated category-product projection. This is a bounded
one-hop typed fact predicate with literal substring matching, **not arbitrary
Cypher, inferred semantic entailment or a full intent-planning language**.

## Merchant guardrails and optional autonomy

The [merchant price-boundary workflow](knowledge-workspace.md#control-ai-price-changes)
describes the editor and the bounded read for agents.

Studio **Shop intelligence → AI boundaries** edits `commerce.settings.aiPolicy` with the
native settings revision and currency scales. Product corridors can require
minimum/maximum prices, net unit cost/margin, maximum discount relative to the
current base price, brand price lock and available stock. Tax conversion uses the
native product tax basis. The margin excludes payment fees, shipping and returns;
it is not contribution margin.

An optional daily exposure ceiling (price reduction times current stock, summed over today's autonomous rows) joins the unique-product quota; see [the guide](knowledge-workspace.md#autopilot-levels-and-the-daily-limit). Autonomy is disabled by default. When explicitly enabled, it is price-only,
requires current catalog/settings rights, an explicit product corridor and a daily
unique-SKU quota. Default limits are ±5% and 20 products per UTC day. The original
daily price and currency prevent repeatedly compounding a permitted adjustment.
Native transactional apply rechecks settings/product revisions, guardrails and
budgets; preview is not execution. Goals of the merchant with their own budget and
limits belong to [experiments](knowledge-workspace.md#goals-and-experiments); no goal
changes prices.

## Controlled experiments and private preferences

A goal (`intelligence_goals`) holds a measure, limits, a budget and a deadline; its budget is one kernel mandate, and every start and publication reserves the amount per step in the transaction that changes the experiment. The agent worker lane completes an approved experiment at the horizon (`automation.finish`), stops it when a limit of its goal breaks, saves the final readout after settlement, may publish a proved treatment (`automation.apply`, goal required) and restores the layout before when a limit breaks during the watch. See [the guide](knowledge-workspace.md#goals-and-experiments).

Studio **Shop intelligence → Experiments** creates immutable preregistrations for two
native layouts or two arms of a published page, one channel/currency, horizon, settlement delay, minimum arm size,
outcome cap and fixed CUPED coefficient. Explicit start/stop/finish operations use
current settings rights and revisions. Consent-bound cart units receive a persisted
50/50 assignment that the actual native experience consumer uses.

The report reads **live confirmed payment captures minus completed refunds** from
the payment ledger. Demo purchases do not count for the experiment. The
conservative fixed-final-look Hoeffding interval requires a mature horizon/delay,
sufficient units, matching currency, no early stop and no privacy withdrawals.
A mature report is saved once and written as an evidenced graph result/outbox event.
Erasure invalidates inference and the published graph result rather than hiding
attrition. Repeated reports cannot manufacture additional final looks. This assumes
independent cart units; repeated buyers/interference and unrecorded late returns
are limitations. No actual commerce uplift has been established by synthetic
transport tests. A goal can limit the margin after unit costs, but the margin is not
a measure an experiment can prove. Switchbacks, prices as arms and automatic goal
selection are not implemented.

Customer profile controls save a typed private graph only with personalization
consent. AI advice uses it only with a separate explicit sharing choice and for
30 days after update. Export and deletion use the same native cart context;
revocation deletes it. This is **cart/browser-context memory**, not authenticated
cross-device customer memory. Customer preferences are never public product facts.
The advisor captures a request-only fingerprint of its admitted private graph
(tenant/cart identity, revision, update time and exact content). After all model
rounds, it rechecks current consent/sharing and that fingerprint before returning
an answer. Withdrawal, erasure, edits, unsharing or erase/recreate invalidate the
in-flight response with a localized 409 asking the customer to retry. No private
answer is cached, and no database transaction is held during inference. This is
validation at the response boundary, not a guarantee that consent cannot change
after validation or an authenticated cross-device memory implementation.

## Ownership and verification

| Owner | Responsibility |
| --- | --- |
| `components/intelligence/src/service/indexing.rs`, `components/intelligence/src/store/embedding_generations.rs` | Source-trigger intake, model-change cursors, leased embeddings and status counters (including diagnostic deltas) |
| `components/intelligence/src/knowledge/{search,vectors,vector_cache,rerank,embeddings}.rs`, `components/intelligence/src/store/source_search.sql` | Retrieval, current native hydration, forced-RLS word candidates, index transport/geometry and provider validation |
| `components/intelligence/src/{domain/prompt_context,service/read_rounds}.rs`, `src/cognition/stream.rs`; `crates/cognition/src/inference/protocol.rs` | Bounded context, authorized read rounds, existing-chat SSE and model protocols |
| `components/intelligence/src/service/{claims,extraction,fact_compiler,fact_signing,signed_offer}.rs` | Source-bound evidence lifecycle, current public statements and signatures |
| `components/shop/src/types/guardrails.rs`, `components/intelligence/src/{service,store}/autonomy.rs` | Native policy, current revisions, daily price budget and transactional consumer |
| `components/intelligence/src/{service,store}/experiments.rs`, `service/{goals,experiment_watch,experiment_report}.rs` | Native assignment, preregistration, goals, the worker and the payment-ledger readout |
| `components/intelligence/src/http/preferences.rs` | Private graph, current consent, advice admission and erasure |
| `components/catalog/src/{domain/graph_query,store/categories}.rs`, `store/category_listing.sql` | Saved fact-category predicates and source admission |
| `components/intelligence/ui/admin/intelligence/`, storefront account and shared i18n/API | Multilingual editors and native request transport |

Registered verification includes `users`, `providers`, `knowledge_workspace`,
`knowledge_domains`, `cognitive_experiments`, `managed_search` and `tenant_isolation`. Providers use local
synthetic HTTP fixtures; managed search uses actual PostgreSQL/Qdrant with synthetic
embeddings, 150 automatic product inserts and model-change restarts. `lexical_search` adds
actual non-owner indexed plans and transactional lexical-source regression cases. These tests
establish contracts and state effects, not semantic model quality or throughput.
The `providers` suite also pauses actual concierge HTTP inference and changes
native consent/preferences at the same time.
Frontend tests cover SSE parsing, permission/revision failures, preregistration
controls and consent/sharing. Rust/Lean comparison and negative mutations cover
the **exact extracted predicates** for price admission, autonomy, claim rendering
and experiment-result admission. SQL, statistical assumptions, signatures, provider
protocols and browser code remain outside those proofs. How well a real model answers is
measured by the [agent evaluation](agent-evaluation.md), not by these suites.

## What is built and what is not

| Topic | Built | Not built |
| --- | --- | --- |
| Retrieval | Lexical and dense search with rank fusion, optional reranker, named text vector, optional INT8 | BM25/sparse scoring; image embeddings and image search; measurements at scale with mixed load |
| Model serving and tools | Configurable self-hosted protocol, routing, admission, read rounds, progress over SSE | Token streaming; proposals for every registry mutation |
| Provenance | Typed nodes, time and history; extraction on demand and on document events, with review; bounded public graph retrieval | Continuous extraction from products, reviews, returns and support cases |
| Autonomy | Price corridors, margin and budget checks with extracted predicates | Automatic changes of anything but prices |
| Learning from results | Layout and page experiments with holdout, CUPED, delayed net-cash and paid-order readout | Switchbacks, margin as a measure, an evaluation with real shoppers |
| Intent navigation | Saved predicates on public facts in categories, Store API and MCP listing, localized editor and staging | Multi-hop intent resolution and a richer query language |
| Statements | Exact confirmed statements with their source; the private Storyfront bridge | Binding of every generated or edited sentence to its source |
| Offers to agents | Signed facts and [signed offers](agentic-commerce.md#signed-offers); [B2B negotiation](b2b-ucp-negotiation.md) for company purchasing | Free negotiation of bundles, quantities and delivery outside B2B |
| Simulation | [Shop twin](shop-twin.md) for proposals; [simulated customers, business and year](customer-scenarios.md) | A forecast of real demand |
| Feedback from returns and reviews | Node types; refunds and withdrawals counted as a signal for experiments | Intake, size advice and a return-rate experiment |
| Customer memory | Consent-bound cart graph with explicit AI sharing, export and deletion | Memory of a signed-in customer across devices |
| Apps in the graph | Optional node/edge mappings over selected app fields; one manifest for Studio, API, MCP and planner | Extraction from free app text; semantic traversal across apps |
| Merchant goals | Limits, kernel budget and deadline; signal, experiment, publication and watch, kept as experience | Goals beyond layouts and page variants |

## Public answers and concurrent source changes

Product questions re-admit the native product snapshot after inference and fence
**every source supplied to the model**, including uncited inputs, against current
PostgreSQL tenant, publication, archive, association, revision, hash, chunk text and
locale. Withdrawal, re-publication, reassignment or a changed product returns a
localized conflict asking the customer to retry; no answer/excerpt is returned.
Provider work holds no commerce transaction. This admission check does not undo
previously authorized input already sent to a provider and does not prove prose
semantically correct. Delayed-provider HTTP tests change sources and products
through their real merchant APIs while the question is in flight.

## App-owned ontology extensions

Apps map selected native models/fields and real core/app reference edges through
`intelligence.ontology`, edited in App Studio or by the coding agent. The
native list projects a bounded current graph view after permission/RLS checks;
merchant planner, API and MCP consume it. Public app list actions deliberately expose selected graph fields;
private mappings retain current action rights. [Contract and limits](app-platform.md#graph-native-app-views),
[example](../extensions/apps/ontology-care/README.md). App records cannot bypass
source admission and merchant confirmation in the product claim compiler.
