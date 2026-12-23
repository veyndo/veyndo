# Visitor behavior and shop knowledge

Veyndo can record **consented first-party observations** for guests and signed-in
customers, then connect them to current products, native orders and the
semantic product graph. Open **Studio → Shop intelligence → Visitor insights**.
Choose a sales channel and a one-, seven- or thirty-day window. HTTP and MCP check the
same permissions as Studio.

![Visitor insights with carts, observations and orders, the shopping steps and the activity over time](assets/screens/visitor-insights.jpg)

*Fictional visitors who allowed analytics: 20 carts, 76 observations and four orders with
simulated payments. In 14 carts a product was added, in ten the checkout was opened.*

## Follow the real path

```mermaid
flowchart LR
  V[Guest or signed-in customer] --> C[Current native analytics consent]
  C --> S[Storefront route / product / cart signals]
  S --> G[Rust validation and cart lock]
  G --> E[(PostgreSQL event ledger)]
  A[Authenticated customer session] --> G
  H[Optional trusted country ingress] --> G
  E --> R[Bounded channel report]
  O[Native committed orders] --> R
  K[Current confirmed product knowledge] --> R
  R --> U[Studio charts and semantic graph]
  R --> M[Authorized HTTP / MCP / agent read tool]
```

The graph shows browser groups → observed products → confirmed product intents.
For example, several consented mobile contexts may view the same shirt. Its
knowledge relationship may connect it to “everyday wear”. That is an
inspectable connection between observations and product knowledge, **not evidence
that the browser caused a purchase or that a model learned a new fact**. Behavioral
edges are derived at read time; private visitor histories are not permanently
copied into `knowledge_relations` or an embedding index.

Solid edges represent consented observations; dashed edges come from existing
confirmed product knowledge. Select a product to open the native product view.

## What is recorded

| Observation | Stored dimensions and meaning |
| --- | --- |
| Page/product view | Named surface and optional admitted product ID; no complete URL/query string |
| Cart increase | Product ID only after the native cart actually contains that product |
| Checkout opened | Observed checkout opening; not payment confirmation |
| Search used | Event only; no search text |
| Product question answered | Product ID only; no question or answer text |
| Browser/device | Coarse browser family and viewport class; no raw user-agent |
| Language | Native enabled content locale |
| Referrer | Optional external hostname only; no path/query |
| Cart destination | Current checkout country, explicitly separate from visitor geography |
| Visitor country | Only an authenticated, operator-configured ingress country; otherwise unknown |
| Customer association | Native authenticated customer ID, never a client-supplied identity |
| Purchase | Joined from a real committed native order; clients cannot post purchase events |

A **context is an existing cart context**, not a unique human. Anonymous users may
have several carts; login may rotate a cart. Reports count those contexts honestly.
The shopping-step cards are independent counts, not an ordered attribution funnel.
There is no bot detection, no visit duration, no abandoned-cart prediction, no marketing
attribution and no session replay, and the report proves no cause. For a measured effect
use an [experiment](knowledge-workspace.md#goals-and-experiments).

## Consent, permissions and retention

The native frontend records after affirmative `analytics` consent and suppresses
channel preview and staging UI. The Rust endpoint rechecks current policy version,
receipt expiry, channel, cart and product admission. Consent withdrawal and writes
serialize on the same cart lock. Withdrawal deletes that context's analytics;
withdrawal of personalization remains independent. Completed carts cannot accept
new events. Records expire after the configured retention (default thirty days,
range one to thirty), are immediately excluded from read models, and are removed in batches of at most 1,000 by a worker that runs every minute.

**Settings → Legal & privacy → Privacy choices** controls native observation
activation, retention days and events per cart/hour. These fields belong to
`legal.behaviorAnalytics` in the revisioned commerce settings; sales
channel overrides inherit independently. Reports clamp their requested window to
current retention, and disabled analytics yields no eligible observations. The
consent response exposes `behaviorAnalyticsEnabled`; the native frontend obeys it,
and the server enforces it again. Changing legal configuration changes its policy
fingerprint, so an old optional consent cannot silently authorize a new policy.
Direct staging/preview capture returns 403, including custom API clients. Settings
can be reviewed/published from staging; observations cannot. A policy change does not
purge stored rows at once; expiration removes them in batches.

There is no tracking cookie, no fingerprint and no stable identity across shops.
Raw IP addresses, raw user-agents, search/question text and arbitrary custom event
payloads are not stored. Identical event IDs are idempotent; conflicting replay
returns 409. A cart context admits at most its configured hourly limit (default
500, range one to 500). Reports and drilldowns
are bounded rather than returning entire histories.

`knowledge.read` permits aggregate reports. **`customers.pii` is additionally
required for individual timelines**; `customers.read`/`orders.read` govern native
CRM/order links. Customer references in these private responses may contain email
because the CRM route uses email as its key. They never enter the general
agent read-tool list. Deleting otherwise unreferenced products/customers clears only the corresponding
nullable analytics reference; removing a cart/channel removes its observations.
Tenant RLS and composite foreign keys protect cart, channel,
product and customer ownership independently of API object predicates.

A visitor can export or erase the current context through the same cart token.
This does not erase financial orders. Recording visitors this way does not certify
legal compliance.

## Native API and MCP

| Interface | Scope |
| --- | --- |
| `POST /store-api/behavior/events` | Consented open cart, minimal typed event |
| `GET /store-api/behavior/events` | Current cart's unexpired observations, at most 100 plus truncation flag |
| `DELETE /store-api/behavior/events` | Current cart's analytics, personalization untouched |
| `POST /api/knowledge/behavior` | `knowledge.read`; days 1–30 and `salesChannelId`, default channel |
| `POST /api/knowledge/behavior/journey` | `customers.pii`; native hashed context reference |
| MCP `knowledge.behavior` | Same report, current permissions and channel/window |
| MCP `knowledge.behavior.journey` | Same private drilldown; hidden without PII permission |

Example event (send normal native shop/channel/context headers):

```json
{
  "eventId": "b3ade20709b64b7b943926ef58ac36a5",
  "kind": "product_view",
  "productId": "tee",
  "surface": "product",
  "viewport": "mobile"
}
```

The merchant agent can read the same report as one of its bounded read tools. No model
is trained on it. Storefront capture
is installed in the **native Veyndo frontend**. Storyfront, POS and other headless
frontends can use this contract, but require explicit consent-aware adapters; their
installation alone does not mean these observations are being recorded. This feature
is independent of the Google Analytics app and its opt-in tag/provider service.

## Trusted geography setup

Optional `BEHAVIOR_GEO_SHARED_SECRET` is server-only, 32–256 bytes. A trusted proxy
must strip client-supplied geography headers, authenticate its own requests with
`x-veyndo-geo-token`, and supply a validated ISO country as `x-veyndo-geo-country`.
It must resolve geography before proxying; Veyndo does not install a GeoIP provider
or infer visitor location from the shipping address. Never expose this secret in a
browser bundle. Invalid tokens or unassigned country codes remain unknown. Tests cover
this ingress with synthetic requests only.

## Signals for experiments

`knowledge.experiment.suggest` counts six observations of the last 30 days: contexts that viewed
a product and put nothing in a cart, contexts with a cart and no checkout, contexts that asked
a product question, closed payments, refunds and withdrawals, and failed runs with synthetic
customers. The first three come from the observations of this page and are empty without consent
or with statistics turned off; the suggestion says which. See
[goals and experiments](knowledge-workspace.md#goals-and-experiments).

## Owners and verification

- `components/intelligence/src/{domain/behavior_input,http/behavior_capture,service/behavior,store/behavior,store/behavior_policies}.rs` and the host adapter `src/cognition/behavior/` own native admission, minimal observations, reports, private drilldown and retention.
- `components/intelligence/migrations/0001-baseline.sql` holds the ledger and its indexes.
- `frontend/src/storefront/shell/BehaviorAnalytics.tsx` owns consent-aware capture; `components/catalog/ui/storefront/catalog/ProductQuestion.tsx` emits only a successful product ID observation.
- `components/intelligence/ui/admin/intelligence/behavior/` owns the charts, semantic graph and linked private timeline; `behavior-i18n.ts` provides EN/DE/FR/ES vocabulary.
- Registered `behavior_intelligence` exercises actual PostgreSQL, consent, replay, native order/customer association, MCP, permissions, foreign tenants, expiration and bounded intake. `tenant_isolation` checks the composite references. UI regressions verify capture, navigation, translations and failure recovery.

Only the extracted consent predicates are formally proven. SQL, browser, proxy, worker
and reporting are outside the [proof boundary](formal-verification.md).
