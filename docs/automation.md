# Rules and flows

Rules and Flows are Veyndo's own automation, evaluated by the vendored `crates/automation` crate and orchestrated by the `marketing` component. The catalogue of condition types was originally derived from shopware/core 6.7.14.2; Shopware compatibility is not a goal, and no PHP code runs or is compared.

## What is connected

The Studio rule editor exposes source-named conditions with localized labels and typed parameters. The Flow workspace has a connected diagram and editable conditions, true/false branches, consecutive actions, persistent delays and stop nodes. Installed app actions use the same schema/permission gateway as HTTP and MCP. AI nodes create reviewable proposals through the existing inference provider selection; they do not apply a model response automatically.

Rules consume server-owned cart, product, selected-address, customer-history and order facts. Product rule metadata is edited by an authorized merchant and is inherited by variants. Purchase prices and all internal rule metadata are excluded from public product serialization. Rule preview returns a Boolean and no side effects, rather than the private facts. Missing required scope is an error, including underneath NOT.

Saved rules can be referenced with `{"type":"ruleReference","ruleId":"eligible"}`. Only referenced IDs are fetched using tenant-bound indexed batch reads, with 100 referenced rules and depth eight as bounds. Reference limits apply independently to each matching flow; unrelated events and inactive flows are not loaded. Event jobs freeze their definitions and revisions. Missing/disabled references fail explicitly; recursive references cannot run indefinitely. Current actor membership and granular permissions are still checked when each delayed action executes.

![Current native Flow canvas draft; this graph was not saved or enabled](assets/product-tour-20261102/flow-canvas.jpg)

## What an order still owes

Flows start with committed changes of agreements: `agreement.committed`, `obligation.satisfied`,
`obligation.overdue`, `usage.period_closed`, `rental.handed_over`, `rental.returned`, `entitlement.changed` and
`payout.released`. The database publishes each one in the transaction that makes the change, whoever makes it:
checkout, Studio, an agent or the [worker](modular-business-models.md#billing-periods-and-late-obligations). An event
names the agreement and its order, never a person. `entitlement.changed` also tells
[access that started by itself](modular-business-models.md#what-a-shop-sells) (`change`: `activate`) and access that ended
with its order (`revoke`).

The condition **Shop / customer field** (`contextField`) asks about the agreement behind the event or its order:

| Field | Answer | Operators |
|---|---|---|
| `agreement.exists` | yes or no | `=`, `!=` |
| `model.id`, `model.version` | text | `=`, `!=`, `contains` |
| `obligation.openCount`, `obligation.overdueCount` | number | `=`, `!=`, `>`, `>=`, `<`, `<=` |
| `obligation.openSteps`, `obligation.overdueSteps` | obligation types, such as `veyndo:obligation:shipment` | `contains`, `empty` |
| `rental.openCount`, `meter.openUnits`, `meter.closedPeriods` | number | as above |
| `rental.states` | states of the rentals | `contains`, `empty` |

Like every other fact of a flow, the answers are read when the worker takes up the event, shortly after the change, and
then frozen: a delayed step decides by them, whatever has happened since. Without an agreement every
question except `agreement.exists` is a missing fact: the job fails and names the field, also when the question stands
under NOT. Before an order there is no agreement, so promotions, taxes, shipping and payment rules refuse these fields.

A flow never fulfils or skips an obligation. **Set order state** uses the transition every other interface uses: an
order with open obligations is not completed, the step fails and names them.

## Values of one shop: named inputs

A customer group, a product, an email address or a web address belongs to one shop. Rules and flows therefore write a
name in its place, `input:<kind>:<name>`, and every shop keeps its own value under that name.

- **Saving names the values.** `automation.save` and `PUT /api/automation/{rules,flows}/{id}` replace the literal
  values, add the new names to the shop and return the stored definition in `data` and the new names in `inputs`. A
  value the shop already has a name for gets that name. A definition nobody saves stays as it is written and keeps
  running.
- **Moving a flow.** Save the stored definition in another shop. Names unknown there are added without a value. To offer
  a flow to the other shops of an installation, [share it](shared-capabilities.md).
- **Without a value it does not run.** The job of an event the flow asks for fails before its first step with
  `Input without a value in this shop: <names>`. This includes inputs of rules the flow refers to.
- **Values** are listed in `inputs` of `GET /api/automation` and written with `PUT /api/automation/inputs/{id}`
  (`{"revision": 1, "data": {"kind": "mail", "value": "orders@example.test"}}`). Studio shows them below the rule or
  flow. The value has to fit its kind, and the kind of a saved input stays. An input in use cannot be deleted. One that
  a promotion or a setting needs through a rule cannot be emptied.
- **Rights.** Whoever changes, restores or releases the value of an input needs `automation.manage` and the rights of
  every flow that names it, the same as for saving that flow.
- **Kinds:** `customerGroup`, `salesChannel`, `product`, `category`, `manufacturer`, `productStream`, `propertyGroup`,
  `propertyOption`, `shippingMethod`, `paymentMethod`, `taxRate`, `knowledgeSource`, `mail`, `webhook` and `text`. The
  catalog routes list them in `inputKinds`.

A customer number and the ID of a record in a compared event field (`productId`, `customerId`) become inputs as well,
of the kind `text` where no other fits.

What means the same in every shop stays literal: countries, currencies, languages, states, tags and the main channel
`default`. So does text with a placeholder, and text with an address inside a sentence. In the arguments of an app
action only complete email and web addresses are recognized, because an app does not say what its other arguments mean;
write `input:text:<name>` yourself where one of them belongs to the shop. The task a repeated work flow refers to is not
an input: it belongs to one person's private workspace.

A release from a sandbox carries inputs as units of their own (`input:<name>`). A rule or flow whose names the live
shop does not know is refused with the names that are missing. Erasing a customer takes their address out of every
input and its history; a text or web address that holds it loses its value.

## Starting configuration and lifecycle

Every newly provisioned merchant/operator shop has a persisted `default` storefront,
three editable rules (`default_all_orders`, `default_business_customers`,
`default_cart_100`) and two editable note flows: `default_order_received` on
`order.placed`, and `default_payment_received` on `payment.captured`. These flows
write real order activity after committed events. They do not send emails, charge
customers, call a model, or enable a discount. Connect the relevant app before
adding email, Slack or AI actions. Built-in names/instructions ship in EN/DE/ES/FR;
content editing uses one selected language with the shop-main-language fallback.

To create an invoice and send one order confirmation after a payment capture,
review and enable the separate [paid order Flow](email-delivery.md#invoice-and-confirmation-after-payment).

Signup provisioning runs the shared database function `seed_shop_automation`
(core foundation baseline) before customer creation. Deleted starter rules/flows stay deleted on later server starts.
Sandbox creation copies the current merchant definitions rather than reseeding them.

The main channel can be renamed, translated and assigned catalog/navigation content.
It inherits the shop languages (including existing regional-language fallback) and shared company/checkout basis; additional
channels can choose their own languages and sparse settings overrides. The main
channel cannot be deleted, but can be paused or made private with a personal
merchant preview. See [channel admission and domains](channel-management.md).
Storefront reads now use its persisted
catalog configuration instead of bypassing it as an invisible code special case.

Commerce invariants remain in Rust: stock reservations, price/tax calculations,
payment authority and admissible order transitions. Flows orchestrate merchant
processes through those guarded APIs. The starter business/cart rules are reusable
conditions, not a claim that all legacy price/availability rules were converted into
configurable flows. Campaign start/end, priority, exclusivity and stable saved-rule
references are editable in Studio. No automatic commercial offer is seeded.

Rules, campaigns, flows and additional channels expose the same revision-bound
lifecycle in HTTP and MCP. Studio shows searchable definitions, active state,
explicit editing and one shared confirmation dialog. Deletion is blocked by saved
rule/channel references (including inactive definitions), settings references,
redeemed promotions, unfinished/uncertain jobs, channel customers/carts/orders,
product visibility and channel overrides. Deactivate historical definitions rather
than destroy these links. The server rechecks dependencies and revisions inside
the delete transaction; tenant-scoped foreign keys also prevent checkout/customer
writes from racing a channel deletion. Flow projection takes shared definition
locks so already queued work cannot be lost in that race. Completed flow jobs and
existing orders survive deletion of an otherwise unused definition. History records
the deletion; the current history UI does not restore a deleted definition.

`automation_lifecycle` follows a real checkout into the starter flow and tests own/
foreign tenants, stale deletes, rule references, main-channel protection and the
same MCP deletion handler. Frontend lifecycle tests cover persisted main-channel
editing, granular permissions, selection/search, confirmation, blocked dependency
lists and failures that remain visible. These checks are not whole-core coverage.

## Source inventory and limits

The vendored catalogue was reflected from **114 concrete production Rule subclasses and 16 Core FlowAction names** of the original source. The reflection and comparison scripts are gone; the catalogue is now maintained as Veyndo's own.

`reference/automation-native.json` explicitly binds **108 of the 114** classes to native scope implementations. `crates/automation/reference/automation-registry.json` combines those bindings with the original configuration metadata. Registered scope support is not complete behavioral equivalence: every catalog row keeps `behavioralParity:false`, and the complete-catalog flag stays false.

These six source names remain disabled, with a visible explanation in the editor:

| Source condition | Missing connection |
|---|---|
| `cartLineItemInGroup` | Original package builders, product provider, sorters and promotion group allocation |
| `promotionCodeOfType` | Original promotion line scopes and individual/global/fixed code processing |
| `promotionLineItem` | Original promotion line entities and their scope selection |
| `scriptRule` | A bounded script runtime; arbitrary PHP/Twig is never evaluated |
| `simple` | Internal source helper, not an end-user Rule Builder feature |
| `unknown_condition` | Unknown source conditions are rejected instead of silently granted |

Further limits: native IDs need an explicit UUID migration map; arbitrary source constraints have not all been ported; original nested promotion/group scopes and every non-product line subtype are not yet proven equivalent; supplier/date/list-price/other imported product fields need correct native data. Source-named order rules require a real order event and fail during cart-only preview. Calendar behavior is compared for the included fixtures; the entire source time-zone/date matrix is not certified.

## Native action contract

Saved rules can also be compared with an unsaved visual draft on existing frozen
`order.placed` Flow inputs. This read-only comparison uses the original interpreter,
current compound read permissions and bounded tenant-owned snapshots. It reports
unavailable inputs separately and never runs actions or recalculates checkout.
See [compare a rule with recorded order inputs](rule-history-comparison.md).

The sixteen original Core action names are registered, plus `note`, `ai_proposal` and `app_action`. They dispatch actual domain operations rather than descriptive placeholders. A direct Flow can also use `work_proposal` to prepare a fresh review from completed native work; this action is not a graphical pipeline node.

### Repeat completed work

Choose **Reuse as a Flow** on a completed task in your personal workspace. The
new Flow is initially inactive. Choose its event, map individual text/number fields
to event values or stable generated references, and set its daily preparation
limit. [Step-by-step usage](personal-workspace-and-shop-design.md#repeat-completed-work-as-a-flow).

The Flow stores a source task reference, not a copy of private operation inputs.
The original actor, permissions and private workspace are checked when saving and
again when an event prepares the next task. Preparation makes no model call and
never reuses the old approval. The new task follows the same personal review,
native execution, revision checks and continuation path. Source tasks are not
published or copied into another workspace. Per-Flow limits and the shared daily
workspace cap are enforced transactionally across workers.

| Original action family | Native behavior and specific boundary |
|---|---|
| Add/remove customer or order tags | Transactional metadata update; duplicate tags removed; original `tagIds` is accepted as an alias for `tags` |
| Set customer/order/customer-group custom field | `field` and typed JSON `value`; tenant-owned JSONB storage; configured group identities retain their explicit price basis |
| Set affiliate/campaign codes | Customer or order attribution metadata; immutable original customer identity remains intact |
| Change customer group/status | `groupId`/`customerGroupId` must match a configured tenant group, or Boolean `active`; sessions and open-cart authority revoked |
| Set order state | `kind: order/payment/delivery`, `state`; uses the existing revision/state machine and emits its real transition events; provider/payment/terminal guards stay active |
| Generate document | `kind: invoice/delivery_note`; real immutable numbered PDF, centrally configured seller details; arbitrary source document-type UUIDs need mapping |
| Grant download access | Boolean `value`: grant or revoke entitlements for ordered download assets; existing download/payment guards still apply |
| Send email | Installed Email Delivery app with `templateId: order_confirmation`; SMTP/Resend/SendGrid delivery gateway; arbitrary original mail templates/recipient/attachment configuration is not yet implemented |
| Stop flow | Stops the current graph without visiting subsequent nodes |

Source `force_transition`, original multi-state arrays, arbitrary customer-group UUIDs, custom document renderers, paid extension action sets and the complete Shopware FlowSequence import/export format are not claimed compatible. Native graph JSON is the current interchange format. Preserve the source original and use explicit identity/configuration mappings rather than guess them.

## Durable execution

The event outbox projects matching flows to `flow_jobs`. A malformed stored flow, oversized reference set or missing rule scope becomes its own failed job and does not poison other flows or the commerce event. Each action gets a stable `flow:<job>:<node>` key and a `flow_steps` receipt before execution. Local tag/field effects and the local activity receipt commit together. Replaying a confirmed step uses its stored result.

A delay stores the next cursor, trace and `available_at` in PostgreSQL and releases its worker. Another worker can continue when it is due. Membership is rechecked at continuation. The worker renews its lease between nodes. An interrupted unconfirmed action is reported as uncertain; external effects are not blindly repeated. This is not an exactly-once guarantee over arbitrary third-party systems. Existing native transition events may start other flows; arbitrary cycles between separate flow definitions still need a global recursion policy.

The native event catalog includes product create/update, order/payment/delivery,
package/document, POS, B2B, source/claim/experiment, consent and consumer-request
events, what agreements owe, plus namespaced app events. The built-in names come from
`veyndo_flow_graph::catalog`. Core validates installed apps and their
permissions. Customer/tag actions emit the events supported by Core.
[Built-in catalog contract](automation-component.md#built-in-flow-catalog).

## HTTP and MCP

| Operation | HTTP | MCP |
|---|---|---|
| Catalog | `GET /api/automation/catalog` | `automation.catalog` |
| Definitions and latest jobs | `GET /api/automation` (configuration), `GET /api/automation/executions` (bounded refreshed jobs) | `automation.list` (optional `kind` and `id` for one kind or one definition) |
| Revision-bound configuration write | `PUT /api/automation/{rules,flows,promotions,channels,inputs}/{id}` | `automation.save` (`kind`, `id`, `revision`, `data`) |
| Check a Flow draft without saving | `POST /api/automation/flows/{id}/validate` with `revision` and `data` | `automation.validate_flow` (`id`, `revision`, `data`) |
| Dependencies | `GET /api/automation/{kind}/{id}/dependencies` | `automation.dependencies` (`kind`, `id`) |
| Delete unused configuration | `DELETE /api/automation/{kind}/{id}` with `revision` | `automation.delete` (`kind`, `id`, `revision`) |
| Side-effect-free cart rule preview | `POST /api/automation/rules/preview` | `automation.preview` (`condition`) |
| Original condition normalization | `POST /api/automation/import-condition` | `automation.import` (`condition`) |
| Rule entity metadata | `PUT /api/automation/entities/{products,customers,orders}/{id}` | Use the authenticated HTTP route; no separate metadata MCP tool yet |

### Definitions an AI proposes

A work plan of the Studio assistant may contain `automation.save` steps. Each step keeps
the version of the definition the assistant read. If somebody saved the definition since,
the server merges both when the plan is approved: conditions and flow steps are recognised
by their identity, separate changes stay beside each other, and a place both sides changed
waits for a person, who sees both values (`POST /api/agent/tasks/{id}/merge`, then
`/apply` with `merge`). Several open definitions of one plan are shown together.

The value, limits and codes of a promotion are one agreement. When both sides changed any
part of it, a person decides about the whole, even if the values mean the same in another
notation. A direct save (`PUT` or `automation.save`) with an old `revision` is refused
with `409`, as is a proposal whose starting version is unknown.

The two catalog routes expose the fields about agreements with their kind and operators in `fieldKinds`, and `flowCatalogVersion` alongside the existing
`events` and `actions` arrays. The version describes the built-in identifiers.

Rules/flows/promotions reads and previews require `automation.read`; writes,
deletes and condition import require `automation.manage`. Channel reads/writes use
`channels.read` / `channels.manage`. Shared tools admit the applicable domain and
recheck the actual kind in native handlers. Legacy settings grants still imply
these rights. Each Flow action checks its specific domain permissions. Preview
uses the ordinary cart context. HTTP/MCP discovery and invocation are covered by
narrow-grant regressions in the [test suites](testing.md).

Example native graph (`data.pipeline`, together with a translated flow name, instruction, locale, trigger and top-level condition):

```json
{
  "entry": "check",
  "nodes": [
    {"id":"check","kind":"condition","condition":{"type":"ruleReference","ruleId":"eligible"},"on_true":"tag","on_false":"stop"},
    {"id":"tag","kind":"action","action":"action.add.order.tag","config":{"tags":["priority"]},"next":"wait"},
    {"id":"wait","kind":"delay","seconds":60,"next":"stop"},
    {"id":"stop","kind":"stop"}
  ]
}
```

Graphs are acyclic, contain 1..100 reachable nodes and allow delays up to thirty days. An edge to an absent node, duplicate node ID, cyclic graph or unreachable node is rejected before saving.

## Files and verification

- `crates/automation/src/rules/`: pure source comparison, field, calendar and container evaluation.
- `components/marketing/src/{store/facts,domain/line_facts,store/customer_facts,store/rule_snapshot}.rs`: authoritative tenant context and frozen references.
- `components/marketing/src/{domain/pipeline,service/pipeline_runtime,domain/flow_actions,store/flow_mutations,store/flow_access}.rs`: graph admission, receipts/delays, action dispatch, transactions and current rights.
- `components/marketing/ui/admin/automation/`: localized rule/action editors, graph overview and typed graph helpers.
- The customers and marketing baselines (`components/{customers,marketing}/migrations/`): customer metadata, customer groups, delayed jobs and per-node receipts.

`python3 scripts/verify_integration.py --only automation` creates a disposable PostgreSQL database and checks the real checkout-to-flow path without provider traffic, including actual tag addition/removal, typed customer fields, attribution codes, customer/group status changes and session revocation. The Studio refreshes execution summaries every three seconds while the automation workspace is open, showing persisted branch decisions and scheduled continuation without reloading all configurations. Tenant/recent-job, ready-time, expired-lease and customer-history indexes bound the common database access paths. Frontend tests exercise graph connections/deletion, incomplete JSON editing, four languages and source payload round-trips.

Two production guards, exact XOR hit count and the thirty-day delay boundary, are extracted to Lean with precise properties and rejected negative mutations. SQL, async jobs, time parsing, third-party actions and the whole rule interpreter remain outside that proof boundary. Neither the tests nor these partial proofs establish bug-free whole-core behavior or 100% source coverage.
