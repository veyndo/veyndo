# App Studio: one app, connected experiences

App Studio combines visual editing, app data, installed configuration, coding-agent
proposals and the existing release workflow. These are different views of the same
Manifest and authorized Rust runtime. External providers need their own acceptance.

## Work from the shared canvas

**Design** opens the app's placements together on a zoomable **Overview**. Open a
placement, show **Elements** or **Properties** as needed and use the **Agent** dock on
the right with the selected element as context, screenshot/URL references and a
before/after preview of its proposal. Buttons and inputs offer **Edit behavior**. The
section selector leads to data, settings, connections and versions of the same draft.
[Illustrated Canvas workflow and precise scope](visual-workspace-canvas.md).

## Start with where the app helps

Choose **New app → Connected experience** on the [start page](assets/screens/app-patterns.jpg)
to extend several places at once. Select up to six areas, for example a product detail
panel, a global header banner and a checkout summary. Each receives an editable view and
its own content model, inside one app package. A header does not accidentally inherit a
required product context.

The setup starts with the localized **App name** and one content-language selector. Illustrated placement cards are grouped into Shop &
content, Purchase & account, Administration, Point of sale and Company purchasing.
One placement is preselected. The summary shows the selected areas and lets you remove
them. At six selected areas, additional cards are disabled until one is removed;
with none selected, draft creation stays disabled and explains the next step.

![Creating the app Material advice with three places selected](assets/screens/app-creation-areas.jpg)

*The app Material advice with three selected places; up to six are possible. The summary on the right lists them and says that this is a private draft.*

On a [phone](assets/screens/app-creation-areas-phone.jpg), the name, language and places follow each
other in one column. In the [dark theme](assets/screens/app-creation-areas-dark.jpg) the
layout stays the same.

**Technical options & agent access** contains the **Technical app ID** and the switches
for MCP and public reads. An invalid identifier opens this section for correction.
**Create editable draft** opens an ordinary Manifest; selecting a placement installs
nothing.

The catalogue includes product detail, shop homepage, global header, cart,
checkout before details, checkout summary, customer account and the private
admin/POS/company placements, as well as a page of its own and a block for the shop
designer. Choosing a placement does not grant rights
or make a draft public. Public views remain read-only unless a separately reviewed
contract permits a specific action.

## Image captions

Select an image in **Design** to edit its caption in the current content language.
The native image control renders that text below its asset. The AI button prepares
a reviewed suggestion from the current app/image description; no record image is
selected in the design inspector. Captions follow the normal version and release path. [Shared caption workflow](visual-workspace-canvas.md).

## Work on the app, with help when needed

The canvas stays central. With a placement open, **Elements** shows the toolbox: drag a block
onto the stack, two-column or 12-column canvas. Click
is the keyboard/touch alternative. Select a block to edit its actual properties.
Drag existing blocks or use the accessible ordering buttons.

The toolbox starts at 180 px and can be resized between 148 and 280 px; properties
can be resized between 280 and 500 px. Drag the separators or focus one and use
Left/Right. Your browser remembers the widths; they are not part of the app.

![The App Studio designer with elements on the left, the form on the canvas and its properties on the right](assets/screens/app-studio-designer.jpg)

*Elements, canvas and properties. The table and the form belong to the merchant view; **Shopper view** opens the other placement.*

A form in **Design preview · sample data** shows structure, not editable customer
records. Select it to change the actual field labels under **Edit form fields** in
Properties. **Data fields** opens its data model. **Working sandbox preview** runs the draft with
real records and the same authorized actions as a released app.

### The assistant is a separate side panel

Use **AI assistant** in the app toolbar, **Coding agent** in the section selector or
**Agent** above the canvas. All three open the same panel beside the canvas in
**Design**. **Agent** or the close button hides it again; unfinished text stays. On a
phone the page scrolls to the panel.

![The agent panel beside the canvas, with a choice of Veyndo AI, Codex and Claude Code](assets/screens/app-studio-agent.jpg)

*The panel names the selected view, its placement and the content language. Reference addresses and pictures go below the request.*

Describe the desired change. **Veyndo AI** uses the configured provider; **Prepare a
proposal** returns a proposal for review. For **Codex** and **Claude Code**, **Prepare
agent task** exports the current Manifest and schema; the browser does not start a local
shell. The result comes back through **Review returned changes**, with the same proposal
review and validation. Schema download and manual JSON import are collapsed
under **Schema & manual import**. Credentials are never embedded in agent tasks.

**What should change?** offers a small edit (**Improve the current app**), new models,
settings and views together (**Extend the complete app**) and [checkout
rules](app-studio.md#rules-for-the-checkout-written-from-a-description). The review of a
proposal offers **Test this version privately** before you use it. An answer that fails
validation is sent back to the model once, the program of a checkout rule twice.
[Walkthrough](agentic-workspace.md#3-generate-and-test-a-complete-native-app).

## Make a button do something

Select a button and choose **Edit behavior**. Choose understandable operations such as
**Check form**, **Run app action**, **Show message**, **Check condition** or **Open
view**. The steps are drawn as a flow with both branches of a condition. BASIC and JSON
show the same instructions as text.

This does not create a second automation engine. Server actions retain their
current permissions. Native record changes emit the existing `app.record.changed`
event; open the real Flow Builder to continue with a server-side workflow.

## App settings after installation

In the app editor, **App settings** declares up to 16 fields: identifier, localized
label, type and required flag. Supported types are text, secret, boolean and integer.
Do not place a token or other real configuration value in a declaration.

After installation, open **Apps → installed app → App settings**. A personal
administrator with `team.manage` can enter values and explicitly approve them for
the active package digest. Writes also carry the current revision. Secret inputs
are write-only, cleared after saving, and are never returned by GET. Empty secret
inputs preserve a configured value; the API supports explicit null for clearing an
optional value. Changing a package digest requires review/re-entry.

Values reuse the existing authenticated app-secret encryption and tenant/app/digest
fences. They are operational **live-only** state: they are not copied into a
sandbox, published with a release, restored from history or included in native
browser payloads. Caller input plus resolved settings must fit the existing 64 KiB transport budget.
Only declared **private service actions** receive the resolved
object as server-owned `_appSettings`. Caller input cannot override it. Native
browser views and public actions receive no settings secrets. A sandbox gets the
[test settings of its service](app-platform.md#service-apps-in-a-sandbox) from the operator.

## Data models: isolation and practical limits

App models use validated logical identifiers in four fixed shared PostgreSQL
tables: `app_models`, `app_records`, `app_record_indexes` and
`app_record_references`. Full tenant/app/model/record keys, forced signed row
security and composite references isolate records. Declaring an index creates
lookup rows in fixed indexes; it creates no physical table or index and grants no
SQL access. See [storage and migration](app-data-storage.md).

| Resource | Bound |
| --- | --- |
| Models / package | 12 |
| Fields / model | 16 |
| Indexed or unique fields / package | 64 |
| Registered package IDs / shop | 128 |
| Stored rows / tenant-app | 100,000 |
| Recorded storage / tenant-app | 64 MiB |
| Native list page | 100 records |
| Declared equality filters / request | 4 |

Installation serializes through the existing tenant lock. Existing package IDs can
still update at the cap. These limits bound growth in the shared runtime; they are no
proof of unlimited capacity. Review schema changes before installation and release.

## API access that is understandable and explicit

**Developers → API & integrations** separates key name, lifetime and expiry days. Permissions are
searchable, grouped by responsibility, and display a readable caption with the
technical ID in parentheses. The same picker is used by team/role configuration.

![A new integration key with name, lifetime and one selected permission](assets/screens/api-access.jpg)

*A key for a price comparison feed. It is valid for 30 days and may only read products and categories.*

Personal administrators may explicitly choose **No expiry**. The API uses
`nonExpiring: true`; lists return `expiresAt: null`. These keys count toward the
existing active-key cap, remain restricted to current creator membership and are
immediately revocable. An integration credential cannot mint a permanent child
key. No expiry is not an owner impersonation or a frozen permission grant.

## What the tests cover

The suites `app_studio`, `app_preview`, `app_schema`, `app_surfaces` and `merchant_operations` exercise the
server and PostgreSQL behind this page: secret redaction, private service delivery,
rejected unknown fields and stale revisions, foreign shops, missing rights, sandbox
denial and revoked keys. Frontend tests cover placements, dragging and ordering, resizing,
branching, settings and an assistant that keeps unfinished text. The rule that only a
personal administrator may change settings is also proven in Lean; that proof does not
cover SQL, encryption or the browser. See [testing](testing.md),
[app security](app-security.md) and [formal verification](formal-verification.md).

## App idea and optional rule checks

The section **App idea** holds the goal, the requirements and the examples of the app, see
the [business-capability guide](business-capabilities.md#executable-first-slice). Describe
the outcome and open the agent with that brief, or continue in **Design**. If the goal
lacks a text in the shop's main language, the page says so and offers the switch.
**Optional automatic rule checks** shows the examples with expected and observed
decisions; saving and installing run them again. **Back to overview** keeps the draft and
opens the app library.

## Find an unfinished app connection

**Versions & releases** shows the panel **Before publishing**. It checks references in the draft:
placements to native views, blocks/actions to models, model relations, nested UI
calls, API routes, schedules/webhooks, and Intelligence model/tool declarations.
A broken reference names the affected object and opens its existing design, data or
connection editor. Commerce hooks without frozen decision examples link to the app
idea/checks view. Optional features are not demanded from an ordinary content app.

These are actionable draft hints. Rust validation at save/install, current runtime
rights and explicit MCP tool admission remain authoritative. Required settings are
listed as declarations; the panel does not read secrets or pretend installation
configuration has been completed. Use the **Customer simulator** in the same section to
test the version installed in the sandbox before you release it.
