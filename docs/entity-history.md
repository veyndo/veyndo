# Connected CRM, customer groups and entity history

## Merchant workflow

Customer address cards have independent **Use as default billing address** and
**Use as default delivery address** actions. Existing defaults remain visible;
selecting one does not implicitly replace the other. Address deletion uses the
shared confirmation dialog. Save/discard profile edits before editing addresses.
Checkout and the storefront account use the same validated address API.

Customer orders open native order details. Registered order customers and product
line items open their native editors when the reader holds the corresponding
permissions. Back navigation retains the entity path; `studio` and `entity` query
parameters support direct links and refresh. Switching shops/environments clears
that path. Pending customer profile edits require an explicit discard decision.

**Settings → Customer groups** owns translated names/descriptions and an explicit
gross/consumer or net/business price basis. Exact group IDs remain available to
rules, promotions, flows and quantity prices; exact group tiers take priority over
basis tiers. Public registration cannot assign privileged groups. Group changes
revoke customer sessions and open privileged cart contexts. Removal is rejected
while customers, product quantity prices or saved rules/flows reference a group.
Consumer and business basis groups are required. Group definitions are shared
across sales channels; channel-specific checkout configuration still inherits its
own independent settings.

## Recorded entities

The shared history panel is present in products, categories, customers, orders,
company details, checkout settings, roles, rules, flows, promotions, sales channels,
knowledge sources and B2B companies and units. Named inputs and B2B quotes, lists and
approvals are recorded as well and read through the API. Settings and company profiles keep separate base/channel
histories. Entries show timestamp, current known author, request origin and
reason; exact before/after differences are loaded only on demand. Historical
values are displayed as text, never executed as HTML.

History triggers in the schema baseline capture the first prior aggregate and one final aggregate per
committed PostgreSQL transaction, including product translations/associations and
customer addresses. Failed transactions leave no committed history. Deferred
finalization avoids a full snapshot for every translated row. Cursor pages are
limited to 30 entries. Client actor/reason headers are stripped at authentication;
internal actor attribution is transaction-local. Unattributed legacy/system
writers are explicitly displayed as system/unknown, not a fabricated person.

### Compact storage

A version stores only what cannot be derived:

- **Creation**: actor, source, reason and time only. Its after state is the before state of the
  entity's next version, or the live state for the newest version.
- **Change**: the before state as a reverse patch against the state at commit
  (`entity_history_diff`), or in full when the patch is not smaller, when the version deletes the
  entity, or every 16th consecutive version (a checkpoint, so reading one version applies at
  most 15 extra patches).
- **No change**: the empty patch; listings skip it as before.
- **Bulk import**: one history row per product as above, with `batch_id` set to the catalogue
  import job, which is the import's one batch entry (who started and approved it, file, counts).

`entity_history_states` rebuilds before/after documents newest first in one statement for the
listing, a single version, the payment timeline and restore. The derivation assumes every change
went through the triggers; a change made with triggers disabled shows up only in the after state
of the newest version. Measured on dataset L (250,000 products, 1,000,000 variants), see
[benchmark datasets](benchmark-datasets.md#history-and-storage-with-compact-rows).

App packages keep their separate immutable version/release system. Which business model,
offer, page or app a shop consisted of at a given time is recorded by the
[contents of a release](model-digests.md#release-manifests), not by this history.

History has no automatic retention period. When a [customer is erased](european-operation.md#erase-a-customer),
their versions are deleted, and versions of other records name them by account ID instead of email.
History is tenant-private and not a customer-facing export.

## Restoration boundary

Restoration needs the entity's read **and** write permission, explicit approval,
and its current revision. It reuses ordinary validated writes and creates a new
revision/event/history entry; it never rewinds the database transaction log.
Concurrent edits are rejected. Current dependencies, enabled languages/countries,
media ownership and channel inheritance remain authoritative.

- Products restore content, prices and associations while preserving **current
  stock**. This cannot replenish quantities sold after the selected version.
- Customers restore editable contact/company/group/active fields, owned address
  book/defaults and automation data. Account ID/number, credentials, channel and
  language provenance, login timestamps and last purchase/payment remain current.
  Sessions are revoked by the normal customer update. Order address/customer
  snapshots remain immutable.
- Knowledge sources re-enter private review. Past publication approval is never
  restored. Archived sources use their normal lifecycle restore first.
- Orders are inspection-only. Payment, delivery and order corrections use the
  existing state machine/provider actions; financial events are not replayed.
- A missing/deleted entity is not generically resurrected. Address-book rollback
  can recreate owned addresses, with current geography/ownership validation.

## HTTP and MCP

`GET /api/history/{entity}/{id}?before={cursor}` returns summaries and `canRestore`.
`GET /api/history/{entity}/{id}/{version}` returns exact snapshots.
`POST /api/history/{entity}/{id}/{version}/restore` accepts
`{ "approve": true, "revision": 7, "side": "before" }` (`after` also supported).
Entity names are `role`, `product`, `category`, `customer`, `order`, `settings`, `company`,
`companyChannel`, `checkoutChannel`, `rule`, `flow`, `promotion`, `input`, `channel`, `source`,
`b2bCompany`, `b2bUnit`, `b2bQuote`, `b2bList`, `b2bApproval`.
Shared settings/company IDs are `base`; customer IDs are URL-encoded emails.
A history version must match the exact entity and owning tenant.

A list of versions names the person behind each step (`actorLabel`; `actorName` for the
records of an app and the activity of an order). The names are those of the members of
the shop, and a sandbox has the members of its live shop. Studio shows a customer by
email, an erased one as "Erased customer", a payment provider by its name and everything
else as "System / unknown author", never the number of an account.

MCP tools `merchant.history`, `merchant.history.version`,
`merchant.history.restore` and `merchant.customer.groups` share these operations.
Group discovery is `GET /api/merchant/customer-groups`; group writes use the
revision-bound shared commerce settings API.

## Verification

`scripts/crm_history.py` uses isolated synthetic shops, actual customer sessions,
checkout, PostgreSQL writes, all twelve editable entity restore types, independent
address defaults/deletion restoration, custom net/tier pricing, immutable orders,
source review, group dependency refusal, stale revisions, role/tenant/MCP controls
and bounded pagination. It is part of the integration registry/CI.
`frontend/tests/unit/crm-history.test.tsx` tests actual controls, unsaved changes,
entity navigation/scope clearing, inherited group editing and confirmed restore
requests/failures. Existing CRM, checkout, automation, staging and international
integration suites remain required. The extracted group-basis policy has a Lean
exactness/unknown-group contract and negative mutations; SQL, UI, snapshot and
async adapters remain unproved.

## B2B history

Company/unit configuration restores delegate to native B2B writes, with current
revision, hierarchy and active spending guards. Current employees, catalog
selection and financial decisions are not rewound. Quotes/lists/approvals are
inspection-only here; use their own current commands for legitimate changes.
Studio guards unsaved unit/catalog changes before restore. HTTP and MCP use the
same B2B/PII rights; a foreign history version never grants authority.
