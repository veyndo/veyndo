# Visual App Studio

## Install or update a private app package

In **Apps**, use **Import app package** and select its JSON manifest (up to 48 KB).
Veyndo reviews the exact package before presenting its version, digest, permissions,
and upgrade checks. Confirm installation only after reviewing those changes.
The existing server checks still enforce `apps.manage`, package approval, version
compatibility and data migration readiness. Changing the selected manifest clears
its previous consent. Provider credentials belong in the private service or the
installed app configuration, never in an uploaded manifest.


Describe the app you need, review its connected forms and administration views,
then try real records privately. Product relations, uploads, review states and
installation settings belong to the same versioned app definition. The visual
editor and coding agent continue editing that definition.

[Complete illustrated consultation-app journey](evidence/guided-app-2026-10-29.md)
and [latest public model and installation observations](evidence/platform-followups-hosted-2026-10-29.md#public-description-led-app-generation).

See the [connected AI workspace](agentic-workspace.md) for the 20 October context,
reviewed private execution, complete app composition, real preview, editable list
handoff and remembered merchant-guidance workflow. [Current status](status.md).

**12 October workbench update:** editable app patterns, explicit AI/agent proposal review, native control generation, approved catalogue translation jobs and scoped personalization. How to use it, ownership and verification boundaries.

App Studio and coding agents edit one Manifest. The same renderer, action gateway,
permissions and model schema power private previews and published apps. Open Studio
→ **Developers**; choose a guided app type or click an existing app's **Edit** card.

**Start building:** [five illustrated workshops](app-tutorials/README.md) take you
from a working pattern or assistant to product advice, private returns, customer
fields, scheduled flows and an ERP service contract. They include current English
screenshots, practical tests, agent prompts and the shared version/release loop.

**Connected business pattern:** [configurable furniture](furniture-configurator.md) joins material records, dimensions, bounded surcharge rules, native company approval and saved-input reorder. Its local integration evidence and outstanding hosted checks are explicit.

## Start from a description

Open **Developers → New app**, name the app and describe the information, people
and next steps. **Try a consultation app** fills an editable example with product
requests, a design upload, review status and a responsible-team setting. **Prepare
with AI** starts an ordinary private draft and opens the shared agent. If the shop
has no sandbox yet, the same action creates its first private stage.

For an empty private app, the model describes data, setting declarations and
registered admin placements. The host connects the corresponding lists, forms and
validated save buttons in the existing Manifest. Review the proposal, open the
private preview, select a real test product and exercise the upload and saved
record before publication. Continue editing any generated control in Design.

Installation settings are declared in **App settings**; configure their values
under **Apps → the installed app** after publishing. Product-bound uploads remain
private. Package-only release leaves test records in their private environment.
Restoring an earlier interface creates a new immutable version and preserves
compatible current records. [Observed complete local journey](evidence/guided-app-2026-10-29.md).

New-app preparation uses the versioned `app-brief@2` contract for typed field
constraints. Required flags and status choices remain their own properties. The
ordinary native validator checks the generated package. Existing-app editing and
advanced package import retain their existing contracts.

## The development loop

1. Choose a frontend/admin/combined/payment/shipping/integration/event/cron app
   assistant. It creates normal entities, actions and surfaces, not a hidden blueprint.
2. In **Design**, use a 12-column form raster. Drag controls from the toolbox, snap
   positions, resize by handles, use Ctrl/Command for multi-selection and align or
   distribute selected controls. Narrow screens render the same layout as a stack.
3. Press **F4** for properties: translated caption/tooltip, geometry, visibility,
   enablement, tab order, model/field/context binding. Geometry properties can be
   sorted alphabetically or by their defined category. Tab-order mode assigns order
   by clicking controls. An optional Classic appearance affects the designer only.
4. Double-click an input/button for **code-behind**. Visual instructions, BASIC and
   typed JSON edit the same bounded AST. Completion buttons insert current actions,
   form validation and refresh targets. Calls still need the surface allowlist.
5. In **Data models**, add rich field types and validation. The relationship diagram
   accepts dragging a field onto a target model. **Create workspace from model**
   adds a grid, linked record form and a validated save button.
6. Press **F5** for a private one-hour preview. It creates actual actor-private logical app
   models/records through the existing registry. Changes hot-reload after validation.
   No saving/staging/publishing is required to try a draft. Preview services cannot
   send external events, place orders or execute live payment/provider actions.
7. Use the debugger to pause before instructions or at a numbered step, continue,
   stop and inspect bounded operation metadata. It does not log customer records or
   credentials. This debugger controls UI instructions, not a remote process.
8. Save an immutable semantic version, use **Check before installing** to inspect its migration against the selected stage, review and install it in staging, run the
   [five reviews](#five-reviews-before-a-release), then release the selected app package. App records require their own explicit release selection.

**Choose the right test environment:** F5 creates an actor-private preview from
the parent live catalogue. A product created only in a separate ordinary sandbox
is not automatically copied into that preview. To test an app against that
sandbox's products, save the app version, check and install it in the selected
sandbox, then open its installed native view there. Package publication never
implicitly publishes its test records or files.

Server drafts autosave after 500 ms with optimistic revisions. They are private to
the actor and shop, restored before edits and bounded to twenty drafts/user and
64 KiB/draft. Unsaved or failed saves retain a before-unload warning. Ctrl/Command+Z
uses manifest undo/redo; F4/F5 use the same controls as the toolbar. Immutable saved
versions and recoverable App Studio trash are separate from autosaved drafts.

![Current App Studio canvas with its compact component palette](assets/product-tour-20261102/app-elements.jpg)

![Actual current private Product advisor preview after saving a coat-care record](assets/product-tour-20261102/app-preview-saved.jpg)

These 2 November captures use the actual compiled Studio, Rust gateway and isolated
PostgreSQL instance. The Product advisor preview saved a synthetic coat-care record.
See [capture provenance](assets/product-tour-20261102/README.md).

## Controls and behavior

Text, TextBox, ComboBox, CheckBox, DatePicker, Button, table/cards/form, Image,
Frame/Tabs, KPI and Chart are host-native controls. Tables can enable inline record
editing with real optimistic revisions. Image/file fields use the searchable asset
picker and private preview; uploads are available in product-bound editors.
Timers are persistent UTC **Schedules**, not uncontrolled browser loops.

The AST has `Set`, typed `If`, `Call`, translated `MsgBox`, `Navigate`, `Refresh`
and `Validate`. It is loop-free, bounded in depth/count and independently validated
by Rust against current blocks/actions/model fields. It is not JavaScript `eval`,
VBA or an unrestricted scripting language. BASIC source is a convenient encoding of
that AST; structured object expressions use the visual/JSON editor.

```vb
Validate guide_form
Call save_guides(guide_form.Record)
guide_grid.Refresh
MsgBox {"en":"Saved","de":"Gespeichert","fr":"Enregistré","es":"Guardado"}
```

The **Menus & surfaces** editor reuses views in Studio navigation or existing
product/customer/order editors. Each mount has one translated label, its team
permission and explicit allowed actions. Public mounts allow only public reads.

**Server modules** edits the four commerce hooks: as a program in TypeScript that is
built in a locked container, or as typed WIT component text.
Components read bounded immutable cart/product/app-record snapshots, with no network
or SQL imports. Source must implement the published ABI; invalid components fail
before installation. The snapshot-pricing example provides executable source.
The browser does not compile arbitrary PHP/Rust, deploy an external service or launch
Codex/Claude shell commands. Those use the existing external app/development task path.

## What a description is answered with

A description of a new app gets exactly one of three answers:

| `outcome` | Meaning | Stored |
| --- | --- | --- |
| `build` | A proposal, saved as an immutable draft with `id` and `digest` | One draft version |
| `exists` | The entry of the system index that already does it: module, operation, active or not | Nothing |
| `not_possible` | The reason why App Studio cannot build it, in the language of the person | Nothing |

The model compares the description with every entry of the shop's
[system index](app-platform.md) and can only name an entry that exists there. An
invented entry is sent back once; after that the request ends with an error. A
person who reads `exists` can still ask for an app of their own.

The Studio uses `POST /api/developer/generate`. A planner or agent uses
`POST /api/developer/briefs` with `environment`, `prompt`, `inference` and, if it
wants to name the new app, `app`. Both need `developer.manage` and install nothing.

## Rules for the checkout, written from a description

Describe a rule such as "10 euros off from 10 pieces". Two separate model runs write it:

1. **Contract.** The first run states what the rule means and three to eight examples,
   each a cart with the decision it must get. It also lists every condition of the
   request with the data that decides it. A checkout rule knows the cart lines with
   quantity, price and stock, the delivery cost, tax status, sales channel, customer
   group and the app's own records. A rule for weekdays, categories or countries is
   answered with `not_possible` and names the condition.
2. **Program.** The second run sees the contract and writes one TypeScript file. It
   cannot change the examples. When the compiler or an example refuses the program,
   it gets the message and may correct it twice. After the third failure nothing is stored.

The examples stay frozen for the author of the code. A version that an agent hands in
keeps all examples of the newest version of the app, whether or not it changes the code
and whatever version it names as its start; otherwise it is refused, over HTTP, over MCP
and when a proposal is merged. An integration key always counts as software. New examples
come from a person in the test bench or from the contract run of a new description. The
review of behaviour then shows that they changed.

### The language and the locked build

A program is one file that exports `evaluate(kind, input)`. The accepted part of
TypeScript covers constants, types, functions, conditions, loops, lists, objects and
whole-number arithmetic. Imports, classes, asynchronous code, regular expressions,
random numbers, dates and decimal numbers are refused with line and reason. The
types the program may use are in `scripts/hooks/hook.d.ts`.

The build runs in the same locked container as [Glass experiences](glass-experiences.md):
no network, no privileges, read-only files. It uses the pinned TypeScript compiler of
`frontend/`, 60 seconds, 512 MB of memory and 1 MB of output at most. The stored
version keeps source, component, compiler version and the digest of the toolchain.
Afterwards the test bench runs every example in the real component. `node
scripts/hooks/toolchain.mjs` checks the toolchain without a server.

A complete installation builds in its [page builder](glass-experiences.md#the-page-verifier-of-a-complete-installation)
instead, with the same limits and tools, and the page verifier hands the work over. A server that runs from source
needs the runner:

```sh
export GLASS_QA_SIGNING_KEY="<the same random value as on the server>"
python3 scripts/glass_qa_runner.py --base http://127.0.0.1:8080 --watch 2
```

The runner does one piece of work at a time. A build waits in the queue as long as a runner works on
something else, of this shop or another one. When no runner held any work for 30 seconds, the build ends and
says what to start; the program stays in the queue. Once a runner took the program it has two minutes.

## Five reviews before a release

A version made in App Studio goes live only when five separate reviews of exactly
this digest have passed. **Versions & releases** shows them for each version and starts them.

| Review | What it checks |
| --- | --- |
| Architecture | Contracts, unused permissions and duplicates against the system index |
| Security | Addresses in the package, secrets, public writes, personal data and approval of a service |
| Behaviour | Every frozen example in the built component, and a trial installation with a sample record per entity that is rolled back |
| Interface | Every native view in Chromium in English, German, Spanish and French at 390, 820 and 1440 pixels: text, axe, layout and the keyboard |
| Economics | Decisions for carts derived from the examples: empty, one minor unit, very large, JPY, KWD, net and gross |

Each review is a run of its own with its own versioned instruction
(`crates/cognition/prompts/app-review-*.txt`). It sees the package and never the result of
another review. The stored record names the role, the reviewer, the instruction with its
digest, the findings, the evidence and the build digest.

- **Who decides.** Fixed rules decide four of the reviews, the browser runner measures the
  interface. A model may judge in addition once the rules have passed. It is stored as
  `model:<provider>/<model>` and can only add findings. Its objection stands until a model
  judges the same version again; repeating the fixed rules does not lift it. A model that
  wrote a version of the app cannot review it, and the database refuses an author as reviewer.
- **Public writes.** Two public actions write within limits of the host: `configure` changes the
  visitor's own cart and `submit` adds one private form entry. Security lists them as a remark;
  every other public write stops the release. A price configuration needs at least one example.
- **What stops a release.** One missing, running or failed review answers the release with
  `409` and names all open roles. A changed version has a new digest and starts with none.
  A role without anything to check, such as the interface of an app without views, is
  recorded as not applicable.
- **Every way into the live shop.** The selected release and a direct installation use the
  same check. A changed definition of an app developed here has to become a version first.
  A foreign package from a file or the catalogue stays the decision of the shop owner.

Agents use `GET` and `POST /api/developer/builds/{id}/reviews`. The `POST` body names the
`digest` the caller looked at, and optionally one `role` and a `judge`.

## Native modules

**System → Native modules** lists the Rust modules of the running server with version,
contract, routes, tables and operations. **Test the contract** compares the declared
operations, permissions, routes and tables with what this process and this database
really have. **Coding task** exports a credential-free task for a developer or a coding agent.

What comes back is a descriptor. It installs nothing. The page shows it as installed only
while its source hash and contract hash are the ones of the module the server was built
with; everything else is "not installed" until a new release of Veyndo contains it.

## Shared contract and translation

```mermaid
flowchart TD
  Visual[Visual controls / properties / logic] --> M[Manifest]
  Coding[Coding agent / JSON import] --> M
  M --> V[Server validation and consent]
  V --> P[Actor-private F5 registry]
  V --> B[Immutable build and staging]
  P --> R[Native renderer and surface gateway]
  B --> R
  R --> D[Typed tenant app records / existing core callbacks]
```

The dynamic generation schema is `fixtures/app-studio-schema.json`, exposed by
`GET /api/developer/schema` and MCP `developer.task`. Rust specializes text maps
using every enabled shop language. One selected content language edits captions,
fields, menus and messages; missing translations inherit the shop main language.
OpenAI strict fixed-object wire schemas encode dynamic JSON as a string, restore
it on the server and then run domain validation; Claude/local adapters preserve
native JSON. This adaptation does not bypass the shared manifest contract.

**Improve the current app** uses bounded JSON Patch against the current Manifest.
**Extend the complete app** instead prepares a coherent new immutable version,
including new models, settings and native views together while preserving the
existing contracts. Identity and version stay host-controlled; native validation,
access preservation and proposal review still run before staging. Patch values are
JSON-encoded only on the model wire. No-op, unauthorized and conflicting edits are
rejected. If a generated candidate fails native validation, the same provider may
make **one bounded repair** with the exact error and original Manifest, under the
same quota/lease. The result must pass the same admission; this is not an open
repair loop. Prompt `app-generation@4` and rendered-context provenance identify it.

Use **Test this version privately** to try the proposed immutable build in the
actor-private native runtime before adoption. The [connected workspace guide](agentic-workspace.md#3-generate-and-test-a-complete-native-app)
records the configured-model care-note example, real multilingual record writes,
selected package-only publication and central settings after reload. Existing
workbench test boundaries retain their dated scope.
The assistant can add a missing native order/quote review workflow; proposal
review displays its steps, conditions and additional rights. Existing workflows
remain protected from AI patches. See [native app workflows](app-native-lifecycles.md)
for deliberate version changes, consent and the connected verification boundary.

An extra input for an existing record joins its form's local buffer only when
the model and record ID identify exactly one form. Saving still uses that form's
validated action and record revision. Two possible forms, different models or
records, and protected core-reference fields never create an implicit binding.

For Codex or Claude Code, export a credential-free development task with the current
Manifest, schema, guides and MCP bridge configuration. Import the result, review
permission additions and stage it through the same operations.

### Your edits survive the next AI run

Every proposal is a three-way merge. The server compares the definition the model
read, its answer and the last machine-written state of the app. What only the
model changed arrives. What a person changed stays: labels, texts, layout,
positions, order, added views and also deletions. A place both sides changed keeps
the person's value and is listed as a conflict with both values; the reviewer can
give single conflicts or all of them to the AI before using the proposal.

Members of a list are recognised by their identity (`id`, `name`, `key`), never by
position. The one table for this is `fixtures/document-identity.json`, with one entry
per kind of document (app, page, flow, rule, promotion, channel). The Rust merge
(`veyndo_core::document_merge`, which App Studio reaches through `generation_merge`)
and the reviews in the Studio both read it.

An edit made while the model works, or while the proposal is open, no longer
discards it. The Studio merges the stored answer with the current canvas again
through `POST /api/developer/builds/{id}/merge`; this needs no model call.

Each version stores who wrote it, the digest of the version it started from and
the merge documents (`developer_builds.origin`, `parent_digest`, `lineage`). The
base of the next run is the previous base plus only the model's own changes, so a
person's edit stays the person's across any number of runs. A version from before
these columns falls back to its provider; without any known origin everything
present counts as the person's work.

A coding agent takes part by sending `parent` (and `current`, when it worked on an
unsaved state) with `developer.import`. The answer lists the conflicts. An import
without either is stored exactly as sent.

The review lists every changed member of the definition with its old and new value
and shows source code line by line. Generation counts every provider call, the
repair included, against the shop's daily AI quota.

### Try modules and services before a release

**Connections** has a test bench for sandboxed modules and edits the [price rules](app-platform.md#price-rules-of-an-app) an app brings along. It runs every situation of
the open draft in the real module, shows expected and observed results and takes
over an observed result on request ([business capabilities](business-capabilities.md)).
The same section edits a typed product configuration. A version is refused while a
situation differs.

**Versions & releases** shows for a service app whether the operator approved the
version for the sandbox and for the live shop, and calls the version installed in the
sandbox ([service apps in a sandbox](app-platform.md#service-apps-in-a-sandbox)).

## Limits and tests

### Assembled app lifecycle test

The 10 November local acceptance ran `app_studio`, `app_preview`,
`app_schema`, `app_generation` and `app_surfaces` against Core and a fresh
PostgreSQL database. The model endpoint used a test response. The server
validated the response into an immutable draft, installed the draft in a
private environment and saved real scoped records. A selected release
activated the intended package and its native surfaces. A committed order
then triggered the configured Flow. Project restore retained installed
packages, records and revision digests. Invalid conversions rolled back,
and requests from another shop were rejected. The merchant and shopper
assistant paths exercised the app's admitted views and actions.

In a fresh local shop, a Chromium run signed in, opened the Product Advisor
template, added a visual block and saved a product-specific record in the
working preview. Versions 0.1.0 and 0.1.1 went through package review,
private installation and selected publication. Reopening 0.1.0 from the
version history restored its design as version 0.1.2. After that release,
PostgreSQL showed the original block active, the block added in 0.1.1 absent,
three release entries, one private test record and zero live copies of it.

Fifteen editor component tests separately covered editing and reordering
blocks, reviewing an agent proposal, reopening a saved canvas, preserving
drafts, publishing the selected package and restoring versions. These
checks use component test rendering. A hosted browser lifecycle and a
repeat with the standalone host are tracked in the
[release acceptance list](commerce-components.md#complete-product-release-acceptance).

Sixteen views, 32 blocks/view, twelve models, sixteen fields/model and 24 actions/
routes keep previews and parsing bounded. Per-app storage has database-enforced
row/byte quotas; file quotas remain with the existing product asset owner.
Schema migrations are explicit and atomic; larger/relation changes are offline.
[Full platform and trust boundaries](app-platform.md), [security](app-security.md).

Frontend regressions exercise real designer edits, undo, private autosave/conflicts,
AST calls/validation, read-only surfaces and pinned UI loading. Registered
`app_studio`, `app_preview`, `app_callbacks`, `app_schema`, `app_assets`, `app_jobs`,
`app_components`, `app_distribution` and existing staging/payment suites exercise
actual Rust/PostgreSQL paths. Browser rendering and SQL/asynchronous adapters are
not covered by the extracted Lean proofs.

### Map app data into the knowledge graph

In **Connections → Knowledge graph mapping**, first enable AI access for a model
with a native list action. Choose the selected fields and an app-owned node type.
For product/customer/order or app-record references, optionally choose an app-owned
relationship type. The label uses the same content-language selector and inheritance
as all app fields. The coding agent edits this same `intelligence.ontology` manifest.

The [care knowledge example](../extensions/apps/ontology-care/README.md) demonstrates
current records through API, MCP and authorized planner context. This projection
retains native record revisions and tenant rights; it does not turn app text into
confirmed public product claims. Deleting or renaming a draft model updates mappings;
removing a field drops its mapping without silently exposing another field.

## Native POS surfaces

POS channels expose `admin.pos.catalog`, `admin.pos.cart` and `admin.pos.receipt`
through the same visual designer and coding-agent Manifest. These are private
merchant surfaces requiring `pos.use`; catalog/cart receive `salesChannelId`,
and receipts receive `orderId`. Existing app record scopes, explicit install
consent and native order references remain authoritative. Service apps may
subscribe to projected `pos.sale_created` / `pos.sale_completed` events.
[Register setup, full commerce call path and limits](pos.md).

## Modular B2B and EDI — 12 October 2026

Native company units, current employee rights, private catalogs, currency-bound
budgets, separate approval, RFQ negotiation, quick order and repeat lists reuse
the existing checkout, inventory, order, document and Flow owners. The Studio and
customer account use the same API/MCP contracts. [Setup, source owners and precise
B2B comparison](b2b-commerce.md). The independent `extensions/apps/edi/` package owns
bounded EDIFACT/UBL/cXML parsing, mapped private requisition import and immutable
native document export; no Core codec or second ledger. [EDI profiles, deployment
and network/certification limits](edi.md).

## Current concept and implementation status

The [app-system status](app-platform.md) distinguishes the working visual/agent
builder from the complete business-capability programme. Immutable development
"builds" validate and store a Manifest; they do not compile arbitrary Rust/TypeScript
source in an isolated build service. Frozen decision examples are synthetic cases,
not historical order replay.

## Connected App Studio workbench

See the [illustrated workbench guide](app-studio-workspace.md) for multiple placements, compact adjustable panels, the contextual AI drawer, model-backed form editing, shared Flow visuals, installed app settings and scoped integration keys. These extend the existing native Manifest, runtime and release owners.

## Add fields to native shop objects

In **Data models → Extend a shop object**, select Product, Customer, Order or Company. The same versioned model then supplies private native detail fields and optional directory columns. Read [core object extensions](app-core-extensions.md) for current rights, exact indexed filters, agent context and the separation of configuration from live customer/order data.

## Shared version storage and private staging

The existing Studio/MCP version workflow now uses Apps 0.19.0 for immutable
snapshots, bounded active/archive history and recovery. Current developer rights,
reviewed digest and owned private environment remain mandatory. The required
native staging adapter uses the existing complete compiler and actual installer;
state and installation commit together. Recovering a project does not reinstall
or delete its existing live package/data. [Component acceptance](evidence/app-studio-versions-component-2026-11-06.md).

## Private autosave component

The editor's existing autosave endpoints now delegate to Apps 0.20.0. Drafts stay
private to the current actor and shop, accept the same shared typed Manifest and
retain the exact submitted locale/field values. Two windows saving the same
revision receive one success and one conflict; failed input or foreign test
environment admission leaves the previous draft unchanged. A maximum of 20 drafts
per actor and 64 KiB per submitted manifest retain the original limits. Autosaving
never installs a package or publishes a change. Native identity/rights, signed
scope and actual environment ownership remain attached.
[Implementation and independent example](evidence/app-private-drafts-component-2026-11-06.md).

## Shared data history

App data history and restoration now use Apps 0.21.0. Restoring a previous record
creates a new current revision through the existing normal save operation. Current
rights, historical read rights, field/reference validation and conflict checks all
remain in force. Interface/package rollback and live operational records retain
their separate lifecycles. [Scope and tests](evidence/app-record-history-component-2026-11-06.md).

## Shared activation and deactivation

Installed app state changes now use Apps 0.22.0 through the same administration
endpoint. Re-enabling an app still checks current rights, package consent/trust,
active dependencies and commerce/lifecycle compatibility. Connected shop frontends
and active dependent apps block deactivation. Stale revisions reject without
changing state; data and versions are retained. [Component scope](evidence/app-activation-component-2026-11-06.md).

## Shared update recovery

App update review and installation now use Apps 0.23.0 schema conversion and
recovery capture through the existing native installer. Review still attempts the
actual installation, forces deferred relational checks and rolls everything back;
it exposes model counts and a problem description, never historical field values.
A successful compatible update keeps its previous declared values in the bounded
recovery history. Unsupported conversions, disabled content languages or exhausted
revisions stop the update with its package and data unchanged. Existing sandbox
ownership, version review, publication and record restoration controls remain.
[Schema recovery evidence](evidence/app-schema-recovery-component-2026-11-06.md).
