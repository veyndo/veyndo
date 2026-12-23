# The AI workspace

The merchant agent carries the current editor into a conversation, discovers
installed apps by relevance and prepares bounded work that the merchant can
review. App Studio, graphical editors, native operations and private previews
own the actual data. [Status](status.md) says what the hosted pilot runs.

Describe a need in the chat. The answer states what fits: something the shop has, several
parts together, an app to install, an offer of another shop, a new build, or why it
does not work. It names the entries it rests on and the next step. See
[one entrance for every need](durable-agent-runs.md#one-entrance-for-every-need). The agent can also
prepare a [goal with a signal and a budget](knowledge-workspace.md#goals-and-experiments)
or a list you keep in your navigation as a [saved view](saved-views.md).

Prepare missing translations and images in the
[catalogue-preparation grid](product-management.md#preparing-a-catalogue-together),
check an app's connections in App Studio and try a saved private change with the
[customer simulator](customer-scenarios.md). These entry points use the same
native editors, current rights and selected publication path.

## A connected conversation surface

The merchant assistant keeps the welcome actions, working context, source tools
and message input in one aligned column. **Review stock** and **Understand visitor
behavior** start bounded prompts. The full instructions are in
the agent request, while the buttons use short labels in EN/DE/FR/ES.

Attach a CSV directly, enter a product/shop URL, describe sample products, add a
private document or save instructions beside the message input. These are the
permission-aware [intake operations](merchant-catalogue-setup.md). Preview and
approval precede catalogue changes.

A selected product uses the native context panel and its mobile dialog; without one
there is no context panel. On narrow screens the welcome and input
[scroll together](assets/screens/assistant-phone.jpg). **Ask Veyndo** opens a persistent
right sidebar beside native editors, using the same composer.

![Merchant assistant with catalogue intake and message input](assets/screens/assistant.jpg)

*The assistant before the first message: shortcuts, ways to add products or documents, and the message input.*

## Ask Veyndo beside your work

Open **Ask Veyndo** in the Studio header. The right sidebar stays open while you
move between products, orders, knowledge, apps and settings. **New conversation**,
conversation history and contextual task entry points open the same sidebar. In
the full Assistant view, the header focuses its composer so the same
conversation is rendered once. Collapse the sidebar at any time; the underlying
editor stays mounted with its unsaved draft. On phones the conversation uses the
screen width and has a visible Close control. Escape closes the sidebar when no
nested dialog is active.

The current native view, selected product/order/customer or installed app is sent
with each submitted turn as bounded presentation context. Shop, environment,
language, identity and current rights come from the authenticated
request and agent run. A change of context starts no model request. **Add sources**
reveals the shared CSV, product URL, demo catalogue and document tools.

![Ask Veyndo beside the product editor with the product as context](assets/screens/assistant-beside-product.jpg)

*The open product is the context of the question. The same sidebar opens [beside Shop intelligence](assets/screens/assistant-in-shop-knowledge.jpg).*

Ask **What colour and price does this product have?** The agent reads the stored
product through native tools. Ask **Show me a product list with details** to prepare
a working view. It can also offer **Open Products**, **Open Settings** or another
registered view. Opening requires a click. The server validates current domain and
PII rights and checks entity references in the owning shop; the client checks the
current visible rights again. Arbitrary URLs, scripts and foreign references are
rejected. A working view combined with product/order/customer navigation must
target the same native entity. Its actual entity is shown before opening; an
inconsistent saved proposal asks for a new view instead of opening the wrong list.
Navigating to another native route follows its normal editor lifecycle;
collapsing the sidebar itself does not navigate or save.

The model only chooses which registered components a view holds. Search, filters,
details, source review and writes stay in their native owners. The renderer receives
no model-supplied rows, permissions, arbitrary component names, HTML or SQL. Approval,
revisions, private drafts and selected publication apply to all resulting changes.

A [dated record](evidence/persistent-copilot-2026-11-03.md#corrected-public-acceptance)
shows a walkthrough with a real model on an earlier release.

## Open a working view

Ask, for example: **Show active products with low stock, their details and a CSV
import.** Review the proposal and choose **Open working view**. The agent selects
registered records, details and product-intake components. Studio loads the real
native directory, so search, filters, cursor pages and record editing work there.
**Open editable list** opens the same list as a full page.

Enable **Open details here** to use the existing product, order or customer
editor within the view. Unsaved editor changes require confirmation before Back,
Close or Escape can discard them. For a delivery question about orders the view can
add **Shipping policy**, the matching passages of the shop's knowledge. For products, **Add products** opens the same
CSV, source URL and described-demo workflow used elsewhere in Studio. Choose a
private sandbox, review the preview and create the selected products there;
publication stays a separate reviewed action.

Choose **Pin this view**, then reopen it from **My workspace → Pinned views**.
The saved private preference contains component IDs and general filters only.
Customer names, search text, app predicates, records and credentials are excluded.
Opening a pin always fetches current data with current shop/sandbox rights.
Conflicting saves fail without overwriting another window's layout.

The composition contract accepts `records`, `details`, `intake` for products only and
`shippingPolicy` for orders only; the last one needs `knowledge.read`. A view holds at
most three of them and always `records`. The contract rejects model-provided rows, tenant
identity, executable HTML and unknown components. Native API admission is authoritative.
The model never sets a confirmed completion label or executes a rendered button itself.
The server compiles the admitted component IDs into an A2UI document of native Studio
components, and the shared [component catalog](agentic-component-ui.md#the-studio-agents-working-view) renders it. Model text is
never treated as executable markup or a data query.

## 1. Start from the work you are doing

Open a product, order or customer and choose **Ask Veyndo / Frag Veyndo**. The
composer shows the originating view and selected ID. Shop, private environment,
language and channel come from the authenticated request. Selection is a hint,
not permission to read that object. Changing account or environment fences old
responses and retry keys include the selected context.

The conversation offers the CSV import, source-shop URL and AI demo
catalogue entry points. **Add a document / Dokument hinzufügen** opens the same
private source editor used in **Shop intelligence**, including its PDF/text upload.
Design screenshots and reference URLs use the agent in **Shop design** and its
image/reference intake. Product pictures use the catalogue's media intake; a
PDF upload is not silently treated as a design image.

![Dialog Build your catalogue, step 1: private sandbox chosen, Upload CSV selected and a CSV file attached](assets/screens/catalogue-source.jpg)

*The first step of the catalogue import: a private sandbox and the source, here the file wool-care-delivery.csv.*

The agent can search all admitted app packages with `merchant.apps.search`, follow its
cursor and read an explicitly discovered model with `merchant.apps.read`. Search returns
bounded metadata and schemas; data reads retain the app's current domain rights,
MCP opt-out and knowledge declarations. Managed save metadata is reviewable,
never executed by a read tool. App records use the shared storage.

## 2. Approve a real sequence of work

In a **private workspace**, ask for a small catalogue, category, Flow or managed
app-data change. For example:

> Create two categories, Care Instructions and Material Guide, in English and
> German in this private workspace. Prepare both for review; publish nothing. /
> Lege zwei Kategorien, Pflegehinweise und Materialwissen, auf Englisch und
> Deutsch in dieser privaten Umgebung an. Bereite beide zur Freigabe vor;
> veröffentliche nichts.

The saved proposal lists every operation and its exact arguments. Category plans use
the canonical native input contract and current configured language checks before
they can be reviewed; an invalid model object does not become approved work. One approval
by the original personal actor queues that exact sequence in the Rust
agent worker. Progress shows completed actions and survives reopening the conversation.
Current task identity fences delayed responses from an older run. There is no second queue or
model-controlled SQL/shell executor.

Supported operations are product and category creation, their revision-bound editing,
`automation.save`, translation drafts, admitted managed app saves and stating a goal.
A plan has at most 12 steps; creates require stable IDs and edits require native revisions.
All of them need a private workspace, except a goal: it belongs to the shop it is stated
in, also the live one. Work cannot publish a sandbox, configure live data, call arbitrary
services or make a payment through this path. Payment, order, import and release workflows
have their own explicit native admission. Dedicated budgeted planning keys keep their
read-only scope.

A plan can prepare translation drafts for exact selected product IDs, including products
created earlier in the same plan. The translation worker keeps the authority of the task
and returns a real job link. The parent waits for ready drafts, stops on child failure
and resumes only after explicit continuation. Reviewing and applying the drafts and
selected publication are separate steps.

```mermaid
flowchart TD
    Context[Editor and current shop] --> Plan[Saved exact proposal]
    Plan --> Review[Personal approval]
    Review --> Worker[Rust task worker]
    Worker --> Rights[Current rights and lease]
    Rights --> Domain[Native domain or managed app save]
    Domain --> Receipt[Durable step result]
    Receipt --> Worker
    Worker --> Done[Completed private work]
    Worker --> Uncertain[Interrupted effect: review continuation]
```

Managed app writes and their step receipts commit in one PostgreSQL transaction.
A killed worker cannot leave an app write without its completion receipt. Native
domain commands retain their own transaction and stable-ID/CAS checks; a crash
between that commit and its receipt is uncertain and is never blindly retried.
Explicit continuation reuses completed receipts. Cancellation and current authority
are checked before each next step; a cancelled task cannot start another one.
An already admitted native command may finish after cancellation; its matching
admission token records the completed step without reviving the task. A late
completion after lease expiry likewise records its outcome without renewing the
expired lease. Admission and domain calls do not hold nested connections, including
when PostgreSQL is reached through a one-backend transaction pool.
Partial completed work is visible; execution is not one all-or-nothing transaction.

## 3. Generate and test a complete native app

In App Studio's assistant choose:

- **Improve the current app / Bestehende App verbessern** for bounded edits.
- **Extend the complete app / Die ganze App erweitern** for a coherent proposal
  adding models, fields, settings, native controls and surfaces together.

A useful instruction is: “Add a private care-note library, a region setting, a
list and a form with validated saving. Preserve the existing product editor.”
The result is an immutable version, shown as a comparison before adoption.
Existing field kinds, core references, data visibility, handlers, settings and
accepted workflows remain protected. New setting declarations do not contain
credentials. The same canonical Manifest validation gates visual edits and
imported Codex/Claude Code results.

**Test this version privately / Diese Version privat ausprobieren** starts that
proposal in the actor-private native preview before adoption. Select a
surface, save a record, reload it and exercise validation. Installation diagnostics
can be returned to the same composer to prepare a repaired proposal.
Version comparison, staging and selected publication are separate controls.
An old proposal cannot replace a manually changed draft. If native validation
rejects a generated candidate, the server asks the same provider for one bounded
repair with that error and the original manifest. The repaired candidate must pass
the same checks; a conflict, denied permission or provider failure is not retried.
The versioned prompt and rendered context have provenance in inference evidence.

Selected publication moves only the package into the live shop; the private records
stay in the sandbox. Installed settings belong to the live shop and are not copied
from sandboxes.

![The working sandbox preview of the Product advisor with three saved care notes for the Harbor Wool Coat](assets/screens/app-preview-record.jpg)

*The private preview runs the app with saved records, here three care notes for one product.*

![App settings with the two settings Responsible team and Reply within days](assets/screens/app-studio-settings.jpg)

*The settings a merchant fills in after installation. Only the responsible team is required.*

Immediate preview runs declarative native apps. Event-driven services, schedules
and payments use reviewed staging and their service owners. Export/import
for coding agents is a real reviewed artifact workflow; it does not execute arbitrary
Rust/TypeScript source or start an external coding agent automatically. For the path
from a description to a release, see [App Studio](app-studio.md#start-from-a-description).

## 4. Move between language and real editors

“Show open orders for Synthetic Alex” can produce a reviewed native grid view.
**Open editable list / Bearbeitbare Liste öffnen** applies those criteria to the
usual server-backed order grid. Filters remain editable by hand. Product and
customer views use the same path, with current catalogue/customer/PII rights.
The list opens only on a click and performs no commerce mutation.

![Product list in the Studio with picture, category, product number, status, price, stock and number of variants](assets/screens/products.jpg)

*The product list with search, filters, columns and Ask your list.*

Personal search terms remain in a short-lived in-memory handoff; pinned views hold
only their safe criteria. Shop/account transitions
clear handoffs. Unknown identity fields and SQL are rejected by the native grid
schema, and app filters use their normal per-field admission.

Flow and shop/app design proposals open in their graphical editors with canonical
state, undo/history, private review and selected publication.

## 5. Work from current facts and remember explicit preferences

![Personal workspace with next steps, goals and cards](assets/screens/workspace.jpg)

*Your next steps names a sold-out product. Goals and cards follow below.*

The personal workspace shows a bounded selection of actual work: sold-out products,
the actor's failed/uncertain runs, prepared translations and failed jobs of active
apps. Each opens its native owner. Resolved stock work disappears on refresh;
users without a domain's right receive neither its IDs nor its counts. This is a
sample of current work, not a forecast or a complete business-health score.

Choose **Remember my instructions / Meine Vorgaben merken** to save explicit
shop-wide preferences as a private `guidance` source. For example:

> Use a calm, precise brand voice. Do not assert environmental certifications
> without evidence. / Verwende einen ruhigen, präzisen Ton. Behaupte keine
> Umweltzertifizierungen ohne Nachweis.

The next merchant task receives bounded current guidance with source ID, hash and
revision, even when the task uses different search words.

Source history, editing and archiving use the ordinary knowledge owner. Archive to
withdraw a preference; changed/withdrawn sources invalidate an in-flight saved evidence snapshot. Guidance
cannot be published to shoppers and never grants permissions or bypasses approval.
Only a personal merchant decision can create guidance; external documents are
never silently promoted into this category.

## Verification and extension

The suites `durable_agents`, `need_verdicts` and `saved_view_sentences` run these paths over
HTTP and PostgreSQL. Their recorded model answers exercise the real adapters without
paid calls; they are not evidence of a live model's reasoning. A
[dated record](evidence/agentic-workspace-2026-10-20.md) holds browser results of an earlier release.
See [saved runs](durable-agent-runs.md), [App Studio](app-studio.md),
[knowledge](knowledge-workspace.md), [grids](agentic-grids.md) and
[visual shop editing](personal-workspace-and-shop-design.md) for the owning contracts.
