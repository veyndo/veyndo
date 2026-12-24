# A visual workspace for shops and apps

Shop design and App Studio show real pages side by side and let you work directly
on one selected page or element. Both share the overview and the contextual tools
described below; each keeps its own definitions and its own way to publish.

## Image captions

**Products → Media**, **Shop design → select an image or hero → Edit**, and
**App Studio → Design → select an image** expose an **Image caption** field.
Choose an enabled content language in the existing editor language selector.
Missing/null translations inherit the shop's main language; an explicitly empty
caption stays empty. Captions appear below the image. Accessibility alternative
text remains separate. Rich document images preserve captions in their existing
`title` attribute and display them in Preview and the storefront.

**Suggest with AI** uses the shared native `merchant.media.caption` operation,
current `assistant.use` permission and central inference configuration. Review or
edit the suggestion and choose **Use in draft**, then save through the native
editor. Generation itself saves and publishes nothing. The operation is also
available through the ordinary MCP registry and generated input contracts.

Owned product assets and bundled public fashion images provide decoded, bounded
image evidence. Public HTTPS images use the existing DNS-pinned, public-only fetch
policy with no redirects. Credentials and private-network destinations are denied.
Images are reduced to a PNG thumbnail before inference. When pixel evidence is
unavailable, the review explicitly says that the suggestion uses current content.
An App Studio image has no selected app-record image in the design inspector, so
its caption suggestion uses the app/image description rather than invented pixels.

Changing image, language, current text or request scope discards a pending proposal.
Revoked UI access hides generation; native authorization still runs on every call.
Product captions remain part of the product aggregate. Page captions stay inside
the site-builder app document. App images use the existing localized `Block.text`.

## One overview for shops and apps

Shop design and App Studio use the same zoomable scene board. Drag its
background to pan, use the zoom control or press `+`, `-` and `0` while the board
has keyboard focus. **Fit all** fits the current group. At most four scenes are
mounted together; additional pages are reached with the view arrows. A large
catalogue is never loaded just to fill the overview.

![Shop design overview with home, product, category and a content page](assets/screens/shop-canvas.jpg)

*Four of five scenes: home, product page, category and a content page. The arrows lead to the rest.*

### Shape the shop

1. Open **Shop design** and choose the sale channel. The board shows its real home,
   a selectable product, a category listing and its content pages. With a published business
   model it also offers its pages, for example **Design “Partner portal”**
   ([where a business shows](modular-business-models.md#where-a-published-business-shows)).
2. Choose **Design page** on a page. Click a section to reveal its properties.
   **Close panel** and **Pages & sections** make room for the preview; **Properties**
   opens the panel again.
3. Drag an element to the insertion line. Selected sections expose move, duplicate
   and delete controls. These edit the existing page document and undo history.
4. Return to **Page overview**, open another page and come back. The unsaved page,
   its selection and undo history stay in this workspace. A channel change warns
   before discarding unfinished work. The open page saves itself as a private draft shortly
   after its last change; before you reload, wait for *Saved* beside **Save draft**.
5. Review the existing selected sandbox publication when ready.

Use **Design product page** or **Design category page** to edit a layout for the
selected sales channel. Choose a sample product or category to check the layout
with real shop data. Move built-in sections with the grip or the arrow controls,
add content from **Elements**, or adjust the appearance in **Properties**.
Gallery and purchase controls form one section. Category filters and the product
listing can move independently. The layout appearance controls also apply to
the native purchase buttons and to the product grid on wide category pages.

Save the layout in a private sandbox and choose **Review publication** when
ready. The live product pages and collection use the approved order of sections.
**Edit product data** and **Edit category data** are separate actions in the
layout editor for changing the sample record. Storyfront Experiences use their
own editor.

### Clear editing context

The native data view has a **Back to page overview** action and its own product or
category save. Page navigation, device controls, page save and page agent tools
stay in the page designer. This prevents a product change from being confused
with an unrelated page draft. Returning restores the retained page workspace;
leaving unfinished native data requires a choice to stay or discard.

![Product editor inside Shop design](assets/screens/shop-designer-product-data.jpg)

*The data of the Everyday Leather Tote, with its own Save product button and Back to page overview above it.*

The embedded product form uses its actual available width. When space is narrow,
**Product section** replaces the side navigation, keeping media, prices, variants
and every other permitted section reachable. Read-only views explain that editing
requires a private sandbox and the existing catalogue write permission still
applies. File upload controls are absent without that permission.

Both designers offer the same bounded, keyboard-accessible properties resize
handle. In Shop design, drag the left edge of the properties rail or focus its
separator and use the arrow keys. The width is a local display preference; it
does not modify or publish content. Choosing another element returns its
properties to the top. App Studio presents the selected element's editable fields
first; general app identity and placement settings remain available below.

![Selected form in App Studio with its fields first in the properties](assets/screens/app-studio-designer.jpg)

*The title and the field labels of the selected form come first in the properties.*

### Shape every app placement together

An app starts in its placement overview, for example merchant product panel,
product detail and checkout summary. The placement name leads each scene so views
with the same app name remain distinguishable. Choose **Edit** to work on
that view. **Elements** opens the compact graphical palette; **Properties** opens
only when needed. Both can be closed. The app identity, section selector, private
environment and version save remain in the compact header.

![One app with placements at the product, on the product page and in the checkout](assets/screens/app-canvas.jpg)

*One app in three placements: a form for the merchant, cards on the product page and a note in the checkout.*

Selected stack and grid elements share move, duplicate and delete actions.
Duplicated elements get a new ID; handlers and field bindings remain in the same
Manifest. Grid duplicates receive a bounded position offset. Stack drag/drop
marks the insertion boundary and uses that boundary even when the pointer ends on
the intervening canvas area. Existing keyboard controls provide an alternative
to dragging.

For a button or input choose **Edit behavior**. The existing graphical logic
editor edits its typed click/change handler. **Open Flow Builder** reaches the
existing automation editor; an app event is the link to a shop Flow. This does not
turn a button handler into a second Flow runtime. **Data fields** and **App settings**
open the existing definitions, then the section selector returns to Design without
replacing the edited Manifest. Version save, private functional preview, staging
and selected release retain their native owners.

### One contextual agent

**Agent** opens the right dock alongside the overview or selected view. The dock
shows the selected placement, element, content language, app version and scope.
App definitions apply across channels, displayed explicitly as **All sales
channels**; page proposals retain their selected sale channel and revision.

Write a request, supply up to three public HTTPS reference pages or upload up to
two PNG/JPEG/WebP screenshots/designs. Client preparation bounds decoded image
size and encodes a reduced image; native validation independently enforces format,
byte and dimension limits. Shop and app references share the public-only,
DNS-pinned fetcher. A page that cannot be captured safely is marked unavailable.
Captured HTML is partial reference evidence, never rendered or executed.

![App Studio with the agent beside the selected view](assets/screens/app-studio-agent.jpg)

*The dock names the selected view, its placement, the content language and the app version.*

Veyndo AI uses central structured inference with image evidence. Codex/Claude Code
receive the same current Manifest, selected context, schema and bounded references
through the native task export. Invalid or stale selections are rejected before
inference. The existing `developer.task` operation exposes that context through
MCP and generated TypeScript/WIT/OpenAPI inputs. Screenshot HTTP requests have a
4 MiB limit on the two developer routes; the MCP transport allows less,
so large images use HTTP task export.

**Preview proposal** shows the candidate on the same board or selected scene.
**Current draft** switches back. Neither action adopts the candidate. Adoption
requires the existing explicit review and an unchanged Manifest/environment.
Late responses from another environment or changed selection are not adopted.
App generation retains the existing action authority and business contracts.

Reference status, URLs and digests are retained with the immutable development
version and return after reload. Raw image pixels and fetched HTML are not retained
in the build record. The current dock shows uploaded thumbnails while reviewing;
this is not a permanent original-design asset library.

## One command model for people and agents

Every change in the shop designer is a typed **edit command** with a stable target and
an exact inverse. The canvas toolbar, inline text, drag and drop, the layers panel,
keyboard shortcuts, the inspector forms, the designer agent and external agents all
produce the same commands. The browser model is `extensions/apps/site-builder/commands.ts`;
the server model is `commands.rs`; `tests/command-fixtures.json` is replayed by both, so
they apply, refuse and invert every command identically.

| Command | Target | Changes |
| --- | --- | --- |
| `insertSection`, `moveSection`, `removeSection`, `duplicateSection` | section ID | page structure; native commerce sections move but are never inserted or removed |
| `setText`, `setRichText`, `setAlt`, `setCaption` | section ID + language | one content language; `null` inherits the main language |
| `setImage` | section ID | owned product media or an HTTPS image |
| `setStyle` | section ID + `base`/`tablet`/`mobile` | padding 0–160, align, columns 1–4, full/half width, tone, hidden |
| `setProducts`, `setLink`, `setPart`, `setFields` | section ID | product source, button target, kit part configuration, form fields |
| `setChrome`, `setNavigation` | `chrome.*` (home page) | announcement, navigation links, footer note |
| `setProtected` | section ID | [protection from AI changes](personal-workspace-and-shop-design.md#protect-a-section-from-ai-changes); only people send it |
| `setTheme` | `theme.*` | accent/background/foreground, font, radius, spacing, columns, motion, brand |
| `setPageText`, `setPageMeta` | `page.*` | title and description per language; slug, kind, status, schedule, author, category |
| `nestSections`, `unnestSection`, `setCellSpan` | section ID (+ cell) | put consecutive sections side by side in a column grid, take it apart, change a column's width per viewport |

Styles are bounded tokens, never CSS text: `section-style.ts` maps them to renderer-owned
custom properties, and container queries on the page pick the base (above 1024 px), tablet
(641–1024 px) or mobile (up to 640 px) value. Because the designer frame has the device
width, what the designer shows at a viewport is what the shop shows there.

Undo and redo apply inverse commands; typing into one field within a moment is one undo
step. Autosave sends the commands' result through the ordinary `save_page` action with
the page revision. A refused stale save opens a conflict choice: merge the unsaved draft
with the newest revision on the server (a person chooses where both changed the same
place) or keep the newest version.

![Shop designer with a selected section, its toolbar and the Edit panel](assets/screens/shop-designer-section.jpg)

*The toolbar, the text in the page and the Edit panel all change the selected section through commands.*

### Agent changes are tracked, not applied blindly

![Agent panel with a typed request for the selected section and three options chosen](assets/screens/shop-designer-agent.jpg)

*A request for the selected section, before it is sent.*

`merchant.site.edit` gives the model the page, the selected sections, the viewport, the
editing language and the command schema (prompt `site-edit@2`). The model answers with
one flat, fully typed command object per change (constrained decoding handles that far
better than JSON text); the server keeps only the fields of the named operation, fills a
missing text language with the editing language, and then treats the result like any
other command. The agent can change plain and rich text, images and descriptions, styles per viewport,
buttons, product sources, sections, form fields, kit part settings, navigation links, the
announcement and footer text, theme tokens and page text. Model output is untrusted: each command is
parsed and applied to a working copy in order; a refused command is reported with its
index and a stable code and does not affect the others; the accepted set must still pass
the full page and shop validation. Each accepted command carries its inverse, an
`outsideSelection` flag and one explanation action (origin `model`, untrusted text,
sources: instruction digest, page revision, model output digest), built with the same
explanation type as other agent proposals. The designer applies the commands live and
marks them; rejecting one applies its inverse after checking that the field still holds
the agent's value.

### Review tasks, variants and page creation

`merchant.site.edit` takes `mode` (`edit` or `create`) and `variants` (1–3). The model
answers with flat typed command objects (rich text as typed `rich` blocks, navigation
`items`, form `fields`, part `config`); prompt `site-edit@2`. The prompt forbids invented customer quotes, reviews, ratings, names and product facts: the model reuses page or product text or writes a marked placeholder such as `[Customer quote]`. Each plan (each variant) is
checked on its own against the page and the shop; a variant that does not form a valid
page is refused with `invalidPage` while the others stay. Every accepted plan is stored as
a review task (`source: site.designer`, `kind: commands`, page, revision, changes,
explanation and a revision-bound `save_page` proposal): `/api/agent/tasks` lists it for the
Studio queue and the designer, `merchant.site.apply` approves it as a whole, and
`merchant.site.commands` with `taskId` and `decision` records the merchant's per-change
decision exactly once (a second decision conflicts).

### Reusable sections and new style tokens

`kind: "global"` sections name a page whose slug starts with `global-`; the renderer shows
that page's sections inside the frame and never nests global sections, and such pages are
excluded from navigation and page routes. Section styles add `width` third and two-thirds
(a six-column page grid), `ratio`, `focalX`/`focalY` (image crop per viewport) and
`motion` (none, fade, rise, zoom, blur, slide on the shop's motion tokens). Bundled demo media under
`/media/demo/` is an allowed image source besides owned `/store-api/` media and HTTPS.

### Keyboard and screen readers

The section toolbar is a labelled toolbar with arrow-key focus; the spacing handle is a
slider with its value announced; the layers panel is a multi-select listbox (Enter
selects, Shift+Enter adds, ⌥↑/⌥↓ moves, Delete removes); the command palette is a
combobox with a listbox. Results of shortcuts (copied, pasted, undone) are announced in a
polite live region; every control has a localized name in English, German, French and
Spanish.

### Column grids

A `columns` section holds one to six cells; each cell holds sections and has a span of
1–6 on the six-column grid per viewport (`base`, `tablet`, `mobile`). `nestSections`
turns 2–6 consecutive top-level sections into one grid (exact inverse: `unnestSection`),
`setCellSpan` changes a cell width, and `insertSection`/`moveSection` take an optional
`parent: {section, cell}` to place or move a section into a column. Columns never hold
forms, native commerce sections or other grids; a page holds at most 24 top-level and 48
sections in total. The designer offers **Put side by side** when several sections are
selected (layers panel: Shift-click), shows each cell with its own drop zones, and the
layers panel lists nested sections as `Column n · name`. The agent prompt (`site-edit@2`)
and MCP `merchant.site.commands` use the same commands.

![Two sections in a column grid with their nesting in the Layers panel](assets/screens/shop-designer-columns.jpg)

*Two sections side by side, each three of six grid columns wide. The Layers panel lists them as Column 1 and Column 2.*

### Page images

Page images belong to the catalog component (`page_media`, forced tenant RLS): PNG, JPEG or WebP only (type sniffed), at
most 8 MiB each and 500 per shop, immutable once stored. Merchants upload in the image
panel or drop a file straight onto a hero or image section
(`POST /api/merchant/site/media`, `channels.manage`). A page stores the shop-independent
address `/store-api/site-media/<id>`; the live storefront adds `?shop=`, and the designer
loads private sandbox images with its credential and draws blob copies, because an image
request cannot carry the Studio session. Each image is its own release unit
(`sitemedia:<id>`, identity and digest, never the bytes); a page that shows an image which
is not in the live shop is refused until the image is released with it. Alt text uses the
same reviewed suggestion flow as product images.

![Image panel with upload, media library, crop and focal point](assets/screens/shop-designer-image.jpg)

*The image panel after an upload. The uploaded picture stands first in the media library; crop, focal point and the field for the image description follow.*

### Named versions

Any version still in the page history can get a name (1–80 characters, at most 50 named
versions per record). Naming copies the version into `app_record_named_versions` (apps
component, forced tenant RLS), because the shared record
history keeps only the newest 20 versions. Named versions therefore stay listed (with the
reader's current field rights), can be restored as a new draft, and any two versions (or a
version and the current draft) can be compared side by side.

![Named versions and the comparison of two versions](assets/screens/shop-designer-versions.jpg)

*Two named versions, and the sections that differ between Winter and the current draft.*

### Simulated shoppers on the draft

**Quality → Run simulated shoppers on this draft** checks the open draft three ways and
pins each finding to the sections it concerns, with a badge on the canvas:

- a deterministic page walk: buttons to pages or products that do not exist, unsafe
  links, heroes whose next step is missing or sold out, product sections that are empty
  or show products that cannot be bought, broken navigation entries;
- the sandbox's checkout attack probes (`/api/agent/scenario-probes`); breached or
  unclear probes are pinned to the sections that sell the probed product;
- the newest customer test (`/api/agent/scenarios`); runs that did not end in a purchase
  are pinned to the sections showing the last product the shopper looked at.

Where a page edit helps, the finding has a **Fix** that dispatches typed commands (remove a
broken button, keep only buyable products, link a hero to a buyable product); checkout
findings have no page fix and are only revealed. On the live shop the check is the page
walk only, because probes and customer tests place sandbox orders.

![Shopper findings with fixes, one marked on its section in the preview](assets/screens/shop-designer-shopper-findings.jpg)

*A product that cannot be bought and a broken link. The badge marks the section with the link.*

### A/B tests of a page

The experiments owner (`intelligence_experiments`) accepts page arms (`page:<slug>`) next
to the two storefront layouts. A page experiment never applies itself, not even as part of a
[goal](knowledge-workspace.md#goals-and-experiments); the winner goes live through the reviewed release. In a
sandbox, **Quality → A/B test** creates a variant page (a copy without the shop-wide
header and brand) or picks one, and prepares the experiment. The release carries it as
`experiment:<id>` (the preregistered design only): it is refused unless both pages are
published for the channel in the live shop after the same release, and it arrives there
as a draft. On the live shop the same panel starts the test (the existing approved start)
and reads it out. While it runs, the storefront shows the assigned page in place of the
control page; a variant that is not live falls back to the control.

![Prepared A/B test of the home page against a variant](assets/screens/shop-designer-ab-test.jpg)

*A prepared test of home against the variant home-b. The test and both pages go into one release; the start follows on the live shop.*

## Verification

[Local caption acceptance](evidence/media-captions-2026-11-02.md) records the tested
source, storage, renderer and provider-fixture boundaries. See also the
[existing shop design guide](personal-workspace-and-shop-design.md),
[product media](settings-media.md) and [app workspace](app-studio-workspace.md).

[Canvas acceptance and tested boundaries](evidence/canvas-workspace-2026-11-02.md)
records the connected native and browser journeys.

## Direct product and category editing

Product and category editors load their own shared catalogue styles when opened
directly from the Canvas. Their layout does not depend on a previous visit to
Products or App Studio. Product sections remain beside the form on desktop and
use the existing compact section selector on narrow screens. The shared Canvas
wrapper owns its own spacing. Native language, revision, permission and private
save paths remain the same.

The blue action above each scene preview names its task: **Design page**,
**Design product page** or **Design category page**. The fixed toolbar also
lets you choose a view and open it at normal control size, independently of Canvas
zoom. Both entry points use the same native editor callback and disabled state.
