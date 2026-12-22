# Your workspace. Your shop. One controlled change path.

Veyndo now has a personal Studio entry and an app-owned visual editor for the
standard storefront. They use existing native identities, operations, app records,
proposal tasks, history, sandbox review and checkout. The private original
Storyfront editor continues to own Storyfront Experiences.

Image and hero properties also provide [multilingual image captions](visual-workspace-canvas.md)
with reviewed AI suggestions, separate from accessibility alt text. The same
caption tools are used in product media and App Studio image controls.

## Start with your work

Open **My workspace** after signing in with a personal merchant account. Select a
suggested starting layout for owner, service, purchasing, content or development.
Add cards, move them by dragging or with the up/down buttons, pin views and save
several named work areas. The shell, shop switch, language and live/sandbox switch
stay in their familiar positions.

![Current personal merchant workspace](assets/product-tour-20261102/workspace.jpg)

Save the workspace before leaving through the sidebar. Opening a workspace card
also saves it first. Concurrent windows use optimistic revisions; a conflict is
shown instead of overwriting the newer version. The last twenty revisions can be
loaded into an editable draft. Preferences belong to the person and live shop;
they do not become shared sandbox/release units. Integration keys cannot impersonate
their creator to read these preferences.

Native product, customer and order grids can pin their current non-personal
filters/sort into this workspace. Free search, customer names/emails and order
search text are deliberately excluded. Opening a pin uses a short-lived in-memory
handoff, not a URL or a second saved-view database. Current server permissions
still govern every resulting query. Column order/density keep the existing grid owner.

An agent-composed pin can reopen a native directory with embedded record editing
and, for products, catalogue intake. It stores the component layout beside the
same private filter preference. [Working views and a concrete example](agentic-workspace.md#open-a-working-view).

## Review your shop setup

**Set up your shop** opens an optional six step guide for basics, products, design,
checkout, legal information and a test. Save company details directly through the
native form, use the existing tools for the other areas and explicitly review each
step. Pause and reopen at the same area; active setup also has a return banner in
live shop views. Progress belongs to your personal account and live shop, alongside
the existing workspace preference, revisions and history.
[Illustrated guide, source owners and local acceptance](shop-setup.md).

## Work with the agent

Add a goal, for example **Prepare the summer collection for our French shop**.
Launch it in the existing assistant, associate an existing proposal, inspect the
proposal's sources/changes, and use the native approval action. A goal's own
status is a personal planning status; marking it stopped does not cancel a
separate provider operation or background job.

Approving a native work sequence first saves it for the existing worker. Its shared
progress card shows waiting, running and completed steps; the workspace reports
completion only after the server confirms the write. Failed or uncertain work
offers the same explicit continue/cancel actions as the assistant. If progress
cannot be loaded, use **Reload** to read its current state without approving it
again. Translation review stays in the selected private workspace. Switching
shop, request context or task discards late responses from the previous view.

**Open Flow Builder** prepares an **inactive** native Flow draft from the goal.
Choose the real trigger, conditions, current authorized actions and language;
review it before saving/activating. This does not create a second autonomous
scheduler or promise that a sentence automatically completes a whole campaign.

## Repeat completed work as a Flow

After a native configuration task finishes, choose **Reuse as a Flow** in
**My workspace → Prepared tasks**. This opens an inactive draft in the existing
Flow Builder:

1. Choose the event and its conditions, for example **Product updated**.
2. Inspect the protected original operations. For each input, keep its saved value
   or explicitly map a product/order/document ID or product revision from the event.
   Product/category creation IDs and matching references start with a shared new
   identifier per event, so a new execution does not reuse the previous create ID.
3. Set the daily proposal limit, review the draft and save it with a name/ID.
   Activation is an explicit setting. Each matching event prepares a fresh task;
   it does not approve or execute it.
4. Open that proposal in Flow history or the personal workspace, inspect the actual
   resolved operations and approve it through the existing personal action.
5. Follow the original task progress. Repeated approval does not duplicate a write;
   changed targets still encounter the native revision/create conflict checks.

The Flow stores only `taskId`, field mappings and a daily limit. Source descriptions,
operation inputs, credentials and execution bindings are not copied into general
Flow configuration, history or release snapshots. Its editor loads the source through
actor-private run status; native save and execution require the same workspace,
original actor and the source task's original permissions. Another actor or reduced
rights cannot turn this reference into access to the private task. Workspace changes
hide previous inputs immediately and discard late responses.

This is a direct Flow action for **private configuration work**. Its source task is
operational evidence and is not a publication unit: moving the Flow to the live shop
or a different workspace fails admission. Use normal selected publication for the
resulting product/page configuration. Arbitrary background execution in live shops
and embedding this template action inside graphical pipeline nodes are not included.
Preparation itself makes no model call; an explicitly approved translation operation
can still invoke the normal configured translation provider. Daily limits are 1–100
per Flow and 100 template proposals per workspace, counted in UTC under the shared
live-shop lock. Missing event fields, unavailable sources and emergency stop produce
explicit failed preparations without a new executable task.

## Design the standard shop

1. Open a Storefront sales channel and choose **Shop design**, or open it from the
   Experiences navigation.
2. Follow **Make this shop yours** beside the actual storefront. Select an existing private workspace or create one. Live view is read-only; missing editing or environment permissions have a named next step.
3. Review the native **Shop design** and **Forms inbox** package consents. Their
   implementations remain in `extensions/apps/site-builder/` and `site-forms/`.
   Each actual package has its own digest/permission consent. Cancel or retry without
   silently installing another package. After setup you return to the Agent, Elements
   or home section you selected; draft content and credentials do not enter the URL.
4. The existing storefront is visible immediately, including the native header, hero, product cards and footer. Saved home pages open automatically. Click the hero or collection to prepare a private home-page document; **New page** remains a separate action for additional pages. No blank CMS form is required before seeing the shop.
   Additional pages use lowercase letters, numbers and dashes for their addresses.
5. **Page overview** compares home, content pages, a product and a category.
   Choose **Design product page** or **Design category page** to arrange the
   native sections for this sales channel. The overview mounts at most four
   previews at a time. The full editor has the sample picker, appearance,
   insertion and reorder controls. Edits stay in the private workspace until
   selected publication. [Visual workspace guide](visual-workspace-canvas.md#shape-the-shop).
6. Select a section in the real shared preview. Edit its heading inline or use the
   localized inspector; rich text uses the existing Tiptap/Markdown editor.
7. Open **Elements** and drag an illustrated card into the preview. Blue drop gutters show the insertion boundary; release to insert there. Click a card as a keyboard/touch alternative to insert after the selected section. Reorder using the section grip or its up/down controls; remove with the bin button. Undo/redo covers all these gestures. The palette also contains installed apps’ registered public elements; only their app/surface reference enters the page.
8. Pick actual channel products, appearance, spacing, typography and images. Switch
   desktop/tablet/mobile. Preview controls cannot place orders or submit forms.
9. Save, then choose **Review publication**. Select the intended app/page changes
   in the native staging review and publish explicitly.

![Current reference-design intake in the right agent panel](assets/product-tour-20261102/shop-agent.jpg)

![Current graphical element library beside the real shop preview](assets/product-tour-20261102/shop-elements.jpg)

![Current shop preview and editing tools](assets/product-tour-20261102/shop-editor.jpg)

### Edit the page directly

What you see in the designer is the storefront itself: the same renderer, the same
header and footer, at the size of the chosen viewport. Everything in it can be
edited where it is.

1. **Click anything.** A section shows a toolbar above it. Type into the headline
   in place; use the toolbar for the image and its screen-reader description, the
   button (product, page, collection or web address), alignment, background tone,
   half or full width, product columns and visibility. Drag the blue handle under
   the section (or focus it and use the arrow keys) to change its spacing.
2. **Style per viewport.** Desktop styles apply everywhere. Switch to **Tablet** or
   **Mobile** and every appearance change applies only there; the section shows a
   *tablet override* or *mobile override* badge and the toolbar offers **Reset to all
   viewports**. Hidden sections stay visible in the designer, dimmed, so you can still
   select them.
3. **Header and footer.** Click the shop header or open **Layers → Announcement,
   Navigation, Footer note**. The announcement bar, navigation links and footer note
   are kept on the home page, shown on every page and published with it. Text uses the
   selected content language; other languages inherit.
4. **Layers.** The **Layers** tab lists header, sections and footer in page order,
   synced with the preview. Shift- or ⌘-click to select several sections; drag rows to
   reorder; marks show viewport overrides, hidden sections and agent changes to review.
5. **Section library.** **Elements** adds ready-made sections (testimonial, image and
   text side by side, banner, featured products) next to the single elements and your
   installed apps' elements. An empty page offers a first section or the agent.
   **Insert offer sections** places your published business offers: the whole offer with
   its prices, a time picker for each bookable resource, and the customer's own access
   rights or usage. The sandbox contains your published offers and their capacity, but no
   bookings. The preview shows live values and sells nothing.
6. **Keyboard and command palette.** Press **⌘K** (Ctrl+K) for every action: insert
   any element, undo, redo, duplicate, copy and paste sections, move them, switch the
   viewport, open layers, the agent, the theme, header and footer, review or the private
   preview. Shortcuts: ⌘Z/⇧⌘Z undo and redo, ⌘D duplicate, ⌘C/⌘V copy and paste
   sections, ⌥↑/⌥↓ move, Delete removes, Esc clears the selection, ⌘S saves. Text
   fields keep their own editing keys.
7. **Saved privately as you go.** The draft saves itself about a second and a half
   after your last change, only in the private sandbox. The status beside **Save draft**
   shows *Saving…*, *Saved 14:32* or the number of agent changes waiting for review,
   and says that customers see nothing until you review and publish. **Open private
   preview** opens the sandbox storefront in a new tab.
8. **When someone else saved first.** If the page was saved elsewhere (another tab, a
   colleague, an external agent), the save is refused and the designer explains it.
   **Load newest and reapply mine** replays your unsaved changes on the newest version
   and tells you if any no longer fit; **Load newest, discard mine** keeps theirs.

The first time you open the designer, a four-step introduction explains these
gestures; **⌘K → Show the introduction** brings it back.

![Shop designer with the section toolbar, light theme, English](assets/wysiwyg-20261128/designer-toolbar-light-en.png)

![Shop designer in the mobile viewport with a mobile override and the layers panel, dark theme, German](assets/wysiwyg-20261128/designer-layers-dark-de.png)

### Edit with the agent: tracked changes

Open **Agent** with a section selected and write what you want: *make this headline
shorter*, *add a testimonial section after this*, *use our brand colours on all
buttons*. The agent sees the page, your selection and the viewport. It does not write
the page: it returns a list of the same typed changes you make by hand. The server
checks every one of them against the page and the shop (enabled languages, owned
products, bounded styles, no scripts or raw CSS) and refuses the invalid ones; the
answer says how many it refused.

The valid changes appear in the preview straight away, outlined and badged as *Agent
change*. **Tracked changes** lists each with what it changes, the model's reason
(marked as written by the model) and what it was based on: your instruction, the
page revision and the model output. **Accept** keeps a change; **Reject** undoes
exactly that change (later changes to the same field are rejected first); **Accept
all** and **Reject all** do the whole list. While changes wait for review, autosave
pauses; once they are decided, the draft saves privately as usual.

![Agent rail with tracked changes beside the edited preview, light theme, German](assets/wysiwyg-20261128/designer-agent-light-de.png)

![Agent rail with tracked changes, dark theme, English](assets/wysiwyg-20261128/designer-agent-dark-en.png)

Screenshots: local test shop (`dev-shop`, private sandbox), Chromium at 1440×900, 28 November
2026. The agent screenshots show a fixed synthetic model reply so they are reproducible; the
same request against the local `qwen3.6:35b` model returned two valid commands (shorter
headline, testimonial) with none refused.

**Design alternatives** (whole-page proposals from references and screenshots) remain
available below the chat; see [References and reviewed alternatives](#references-and-reviewed-alternatives).

### Protect a section from AI changes

Select a section and choose **Protect from AI changes** in the Layers or Properties panel.
The layers list then shows a lock. From now on no model, coding agent or integration may
change, move or remove that section; you still edit it as before, and you can lift the
protection at any time.

What each writer meets, enforced on the server and not only in the designer:

| Writer | Protected section |
| --- | --- |
| New page design or variants, coding agent result | Put back word for word at its place; the proposal lists it under *Protected and left unchanged*. |
| Agent edits as tracked changes | Every change to it is refused by name; the other changes stay. |
| MCP clients and integration keys | The write is refused as a whole and names the section; nothing is saved. |
| General Studio assistant | The proposed page save already contains the section as you saved it. |

Its place is counted from the top. Protected sections that open or close the page keep
opening or closing it when the page grows. A protected section inside a column also keeps
that column and its width. A copy of a protected section is a new, unprotected section.

Limits: page-wide colours and typography still change how a protected section looks, and
page title, address and status are not covered. An agent that uses your personal session
on the HTTP API acts as you; give agents their own integration key.

### Create pages and compare options with the agent

- **New page with the agent**: choose *New page with the agent*, name the page and describe
  it, for example *Build a landing page for our winter sale*. Veyndo creates a private page
  record and the agent fills it with sections, copy in your editing language (the main
  language as fallback), your real products, buttons, page title and description, all as
  tracked changes you accept or reject.
- **Options side by side**: set *Options* to 2 or 3 (for example *Show me 3 hero options*).
  Each option appears as a live miniature of your page; **Use this option** shows it as
  tracked changes and closes the others. An option that would not form a valid page (an
  invented product, say) is refused on its own.
- **Apply this style to all pages**: in a section's **⋯** options, copy its appearance (per
  viewport) to every section of the same kind on your other pages. Veyndo shows how many
  sections and pages change, then saves each page as a private draft through the same
  command checks.
- **Agent changes are review tasks**: every agent answer is stored as a review task. It
  appears in the Studio proposal queue, where you can approve it as a whole, and in the
  designer after a reload (**Resume … agent changes**). When you have accepted or rejected
  every change in the designer, that decision is recorded on the task.

The agent edits plain and rich text (headings, paragraphs and lists), images and their
descriptions, styles per viewport, buttons, product sources, sections, navigation links,
form fields, kit part settings, the announcement and footer, theme tokens and page text.

### Pro editing

- **Columns**: a section's width can be full, two thirds, half or a third of the page, per
  viewport; sections of partial width sit side by side and stack on mobile unless you set
  a mobile width.
- **Spacing that snaps**: dragging the spacing handle snaps to an 8 px rhythm and to the
  spacing of the neighbouring sections (the handle turns green); hold Alt for free values.
- **Reusable sections**: **⋯ → Make reusable** turns a section into a shared section that
  you edit once and that changes everywhere it is used. Its badge shows how many pages use
  it; **Edit everywhere** opens it, **Detach a copy** turns one use back into ordinary
  sections. Reusable sections are pages whose address starts with `global-`; they never
  appear as pages of their own.
- **Images**: pick from the media library (your catalogue images), crop to square,
  portrait, landscape or wide and set the focal point by clicking or with the arrow keys,
  per viewport. **Suggest a description** asks the agent for screen-reader text in the
  editing language; it only fills the field for you to review.
- **Motion**: each section can fade, rise, zoom or stay still when it enters the screen,
  on the shop's motion tokens; visitors who prefer reduced motion see a still page.
- **History**: in **History**, **Compare with the current draft** lists the changed
  sections between a version and now and shows both pages side by side.

### Quality, confidence and the keyboard

- **Quality** checks the page while you edit: text contrast, image descriptions, missing
  or repeated headings, page title and search description, button texts that do not say
  where they lead, image weight, section count and very large product sections.
  **Fix** applies the obvious remedy as a normal, undoable change (for example the
  description from your first paragraph, or the section heading as image description).
- **Try it on simulated shoppers** opens the customer simulator for this private sandbox
  and channel, so you see their findings before you publish.
- **Side by side** shows desktop, tablet and mobile at once (read-only); edit in the single
  canvas.
- Press **?** for the keyboard map.

![Quality panel with fixes, light theme, English](assets/wysiwyg-20261128/designer-quality-light-en.png)

![Three hero options side by side from the agent, dark theme, German](assets/wysiwyg-20261128/designer-variants-dark-de.png)

![Desktop, tablet and mobile side by side, light theme, German](assets/wysiwyg-20261128/designer-viewports-light-de.png)

### External agents edit drafts with the same commands

Shop page buttons that open a collection now link to `#collection/<category>`, which shows
the native listing filtered to that category.

Coding agents and other MCP clients use `merchant.site.commands`: the page ID, the
revision they read and up to 40 typed commands. The server applies them with the same
checks, saves the private sandbox draft with revision CAS (a stale revision is refused
with 409) and returns the inverse commands, so the change can be undone exactly.
`merchant.site.edit` is the designer agent's planning step (instruction, selection,
viewport) and writes nothing. Both are typed operations with facts: `merchant.site.edit`
reads and calls the model; `merchant.site.commands` writes, is reversible, low risk and
sandbox-only. Neither publishes: publication is the reviewed release.

### Cinematic experiences

**Elements → Cinematic experiences** creates a complete animated landing page (product
launch, lookbook, seasonal campaign, brand story, collection drop, gift guide) from the
shop's real products, brand theme and content languages in one click. Thirteen cinematic
elements (full-bleed hero with image or video, scroll story, parallax, text reveal, image
sequence, shoppable lookbook, slider, split screen, marquee, countdown, quote, spotlight and
a free-composition stage) are placed and edited like any section, and every section gets a
scroll timeline per viewport with preview scrubbing. The agent builds and upgrades
cinematic pages as tracked changes from real media only. See
[cinematic shopping experiences](cinematic-experiences.md).

![A cinematic page in the designer with the element palette](assets/cinematic-20261128/designer-cine-palette-light-en.png)

![Kinoreifer Aufmacher mit Element-Einstellungen, dunkles Design](assets/cinematic-20261128/designer-cine-form-dark-de.png)

### Create a theme from your brand

1. Open the home page in **Shop design** (the global home themes every channel; a
   channel home overrides it) and expand **Shop appearance**.
2. Choose **Create theme from brand**. Your company logo is preselected; add product
   images or upload up to four PNG, JPEG or WebP images. Uploads are read in your
   browser and are not stored.
3. Choose **Create theme**. Veyndo reads the colours, builds a complete theme and
   confirms that all colour pairs meet WCAG AA contrast. Adjust typography, corners,
   spacing and motion; each choice is one of a vetted set.
4. Compare **Current design** and **Brand theme** side by side in the real storefront
   preview, then choose **Apply to draft**.
5. Save the draft and choose **Review publication**. The live shop is unchanged until
   you publish the selected home-page change. History keeps the previous design, so you
   can restore it the same way.

**Motion** in Shop appearance selects off, subtle or expressive for the whole shop.
Visitors who prefer reduced motion always see a still shop. **Remove brand theme**
returns colours, fonts and scales to inheritance. Details: [shop brand themes](branding.md#shop-brand-themes).

The global `*` home supplies the inherited appearance. A channel home overrides
selected values; null/missing theme properties inherit. Editing an inherited
page in a writable channel creates a channel-specific copy with a new stable ID.
Non-home page appearance is local to that document. The native header/footer and
product/cart routes retain the channel home theme.

A section has a stable ID. Undo/redo edits the current draft; retained page history
shows revision, time, actor/source and fields. Restore the entire page or a selected
section as a new draft, then save/review. Archiving a page removes it from public
projection after publication; deleting live orders or form responses is not a
page rollback operation.

### When you change the page while a proposal waits

Every proposal for a page keeps the version it started from. When the page was changed
since, the server merges both, the same way as in [App Studio](app-studio.md):

- What only you changed stays, what only the proposal changed arrives. Sections are
  recognised by their identity, not by their position.
- A place both sides changed waits for you. The designer shows both values, your own is
  selected, and nothing is saved before you choose **Apply with these choices**.
- Protected sections stay as they are and are named.
- Your choice counts for the version you looked at. If the page changed again in the
  meantime, you are asked again.

This holds for requests from the generated page, design alternatives, results of a coding
agent, agent changes in the chat, page saves the Studio assistant prepares, and for your
own unsaved draft when somebody else saved the page. A proposal whose starting version is
unknown is refused with `409`; it never replaces the page.

| Step | HTTP |
| --- | --- |
| Look at the merged page and the open places, nothing is written | `POST /api/agent/tasks/{id}/merge` |
| Apply, with the choices of a person | `POST /api/merchant/site/apply` or `POST /api/agent/tasks/{id}/apply` with `merge` |
| Merge an unsaved draft with the saved page, nothing is written | `POST /api/merchant/site/merge` |

`merge` is `{"<document>": {"revision": N, "decisions": {"<pointer>": "mine" | "ai"}}}`.
The document key and the pointers come from the answer or from the `documents` member of
the `merge_conflict` problem. Only a signed-in person may send choices; integration keys
and MCP clients get `403`.

## References and reviewed alternatives

Open **Agent**, describe the change and choose the whole page or selected section. The agent saves the current private baseline before preparing a proposal; this never publishes the page. Select **Veyndo AI** to use the centrally configured provider. **Start with a design you like** is directly visible in the agent rail: enter up to three public HTTPS URLs, or upload/drop up to two PNG/JPEG/WebP screenshots/designs. The browser accepts files up to 12 MB each, validates dimensions (16 megapixels, 8192 pixels per side), reduces them to a 2000-pixel long edge and encodes a bounded WebP before sending. The API keeps its existing image/payload limits; a failed upload preserves previous references.

Use **Use this design brief** or describe the desired adaptation yourself. Choose style, structure and content separately; copying content starts disabled, keeping your own products and facts. The agent saves only a private baseline, then shows reviewed alternatives. A late result after a manual edit is kept and merged with that edit; after a shop or channel change it is discarded. Coding-agent export/import still uses the existing shared Codex/Claude Code handoff, without exporting browser credentials. Visual references are used by the centrally configured Veyndo AI path.

The centrally configured inference provider returns two or three alternatives.
Review its interpretation and the capture status, compare before/after in the
same renderer, then explicitly apply one native task to the sandbox. Applying
one alternative changes the page for the others: they are merged like any other proposal,
and places both alternatives changed wait for your choice.
No model can publish, change prices or run reference HTML/scripts.

The server enforces deselected style/content/structure. A section edit cannot
silently change sibling sections or the global theme. HTML capture is bounded
source evidence, **not** a full rendered browser capture. Private DNS, credentials,
unsafe protocols, redirects and unavailable sources cannot be treated as successful
capture; upload a screenshot when the URL is incomplete. Provider failure preserves
the saved page and returns an actionable error. Vision quality requires a configured
provider/model that actually supports images; synthetic fixtures only test the contract.

![Current design agent with URLs, screenshots and coding-agent choices](assets/product-tour-20261102/shop-agent.jpg)

See the [16 October local acceptance notes](assets/shop-design-20261016/README.md) for browser and contract evidence.

## Blog and form workflows

A Blog section lists published Article pages of its category. Articles support
localized titles/text/SEO description, author, category and a start time. Page
navigation and article links use `#page/<slug>` in the current SPA. Metadata is
updated by the client; this is not server-rendered per-page SEO or a complete
editorial calendar.

Forms declare stable field IDs, localized labels, type and required state. The
published form requires privacy acknowledgement and a native current cart context.
The Rust public action validates the actual published page, channel and declared
fields, appends a fresh private response and emits **`app.site_forms.submitted`**
through the existing transactional outbox. It cannot overwrite an earlier response.

Use that registered event in the native Flow Builder for a review note or an
explicitly configured app action. Event payloads contain response identifiers,
not answer text. Staff need **both `customers.read` and `customers.pii`** to inspect
answers. Submissions cannot be cloned, published or restored via page/config history.
Current limits are five submissions/cart/minute and sixty/app/shop/minute, alongside
normal native app record/byte quotas. Delivery to email/CRM requires its separately
configured authorized app/Flow; an accepted form is not proof of external delivery.

## Same storefront, same checkout

![Current synthetic Nord Atelier storefront](assets/product-tour-20261102/storefront.jpg)

The published shop reads the same app records, filtered on the server by published
state, start time and current channel. Drafts/future pages never become public
because a caller changes an app filter. Product data/prices still come from native
channel catalogue calculations; Add to cart, customer account and the original
checkout continue through their existing owners.

![Current checkout with fictional contact and address data](assets/product-tour-20261102/checkout-details.jpg)

No payment implementation was added to the page editor. A simulated order verifies
the local integration path; it does not certify real provider settlement.

![Current completed simulated order](assets/product-tour-20261102/checkout-complete.jpg)

The published page and checkout were also exercised at a 390-pixel viewport,
without horizontal document overflow. See the [capture notes](assets/workspace-20261015/README.md)
for the exact local journey and the limits of this evidence.

## Native contracts and ownership

| Surface | Existing/shared owner |
| --- | --- |
| Personal preferences | `GET/PUT /api/studio/workspace`; MCP `studio.workspace.read/save`; forced tenant+actor RLS, current personal session, CAS, 20 retained versions |
| Designer products/channels/locales | `GET /api/merchant/site/context`; native channel/catalog/pricing owners |
| Page data | `site_builder` actions `editor_pages`, `save_page`; public action `pages` with native publication projection |
| Design references/plans | `POST /api/merchant/site/plan`, `/task`, `/propose`, `/apply`; MCP `merchant.site.plan/task/propose/apply`; central inference and native tasks |
| Record history | `/api/apps/{app}/entities/{entity}/{id}/history` and `.../{version}/restore`; MCP `merchant.app.history/restore` |
| Form intake | Public `site_forms.submit`; private `responses`; managed records, native cart, outbox, Flow jobs |
| Publication | Existing environment diff/selective release; installed package fence, current domain rights, live baseline and digest conflicts |
| Renderer | One app-owned `Renderer.tsx` for preview and published pages; no duplicated Storyfront renderer |

History is bounded to twenty versions per record and sixteen MiB per app. Reads
retain original read-scope requirements and project only current schema fields.
Restore revalidates current rights/schema/CAS and requires a declared save action;
append-only inboxes have none. SQL, provider/vision quality and UI behavior are not
mathematically proved. The extracted intake predicate proves only its exact
private/live/current-cart conjunction.

## Verification and known boundaries

Run the registered `visual_workspace` suite against an isolated PostgreSQL database.
It covers personal identity/CAS/history, own/foreign tenant/key rejection,
public draft/time/channel filtering, retained app history, selective release,
concurrent native save/release, private form intake/PII/append-only checks and
local synthetic-model alternatives/explicit apply/provider failure. Existing app,
commerce, account, checkout, staging, role and tenant suites remain separate regression
checks. Browser captures above use a disposable local fashion shop and simulated
payments. Public deployment and real-model design quality require their own acceptance.

Current bounded document limits: 24 sections/page, 24 selected products/section,
12 fields/form and the native JSON-field byte limit (8 KiB). Sandbox snapshot/release
retains the existing 1,000 records/entity limit. Product selection uses native
search; explicitly chosen products are resolved in bounded batches even outside
the first catalogue page. Native channel, B2B, language and pricing checks apply.
Full catalogue visual merchandising,
server-rendered page SEO, collaborative cursors, automatic cancellation of every
provider request and continuous whole-business autonomous goals remain further work.

Continue with [staging and releases](app-studio.md), [App platform](app-platform.md),
[localization](localization.md), [native checkout](checkout.md) and the
[original Storyfront integration](storyfront.md).

## Preview-first editor repair — 15 October 2026

The editor now gives the storefront most of the available width. Pages/sections open on demand; the contextual inspector sits beside the canvas. Page metadata and SEO are collapsed while editing a section, and saving stays in the top toolbar. Desktop, tablet and mobile use independent frame widths rather than squeezing desktop CSS into a narrow column.

The preview projects the actual channel catalogue and public company identity through the existing authenticated transport. Header, hero, product cards and footer are shared native presentation components, also used by the storefront. The isolated static document loads owned styles and parent-owned React components; it starts **no shopper controller, cart, analytics, AI request or payment session**. Commerce/account actions are intentionally inactive here. This is a design preview, not a replacement for testing the public checkout or private Storyfront editor; personalized concierge results and third-party interactive widgets require their own acceptance.

Clicking the native home prepares an unsaved `site_builder` document with stable section IDs, genuine main-language/selected-language text and references to native product media. It does not copy an invalid local demo-image URL into the managed image field. Saving, history, AI proposals and selected release still use the existing app contracts. An inherited global page is forked into the selected channel only when edited. The rich editor displays inherited rich content instead of treating a locale code as fallback prose.

Regression coverage includes the real static frame, native product rendering and click selection, no cart/order calls, automatic home selection, locale/channel transport, inherited-page fork and media/translation preservation. The package owns its test cases; thin frontend adapters register them in the shared runner.

![Current shared Canvas overview on a mobile viewport, captured 2 November](assets/canvas-workspace-20261102/mobile-canvas.png)

The release review opens the currently selected sandbox rather than the first unrelated environment. Local browser acceptance followed native home → section selection → translated heading edit → CAS save → reopen → select only the page → native release → published page with the same heading and catalogue image. Mobile preview was checked at its actual 390 CSS-pixel frame width; this capture is the desktop editor's mobile preview, not a claim of a separate phone-browser checkout test.

The same local acceptance also added an actual product from the published page to the native cart, reviewed delivery/tax totals, and completed a **simulated** EUR 43.90 order (`RAC-33d99e28`) with synthetic contact/address data. The confirmation rendered and the cart count returned to zero. This does not claim a real payment-provider settlement or a hosted rollout.

![Current completed simulated purchase with fictional addresses](assets/product-tour-20261102/checkout-complete.jpg)


## Illustrated elements and compact panels

The right rail has four stable modes: **Edit**, **Elements**, **Agent**, **History**.
The left rail shows pages and the selected page’s sections, with keyboard-accessible
up/down controls. **New page** opens illustrated page/landing/blog/article/form
choices. Text formatting uses compact shared Tiptap controls; media and less common
formats live in one menu. EN/DE/FR/ES interface text and selected content-language
inheritance remain separate.

![Current visual element gallery](assets/product-tour-20261102/shop-elements.jpg)

1. Select a private sandbox and open **Elements**.
2. Pick an illustrated hero, text, product list, image, form or article list.
3. The element appears in the shared preview and its properties open for editing.
4. Save the private draft, inspect history and review the selected native release.

![Current shop inspector beside the actual preview](assets/product-tour-20261102/shop-editor.jpg)

### Apps contribute elements through their existing contract

A native app surface with `location: "storefront.block"` appears under **From your
apps**. The Care knowledge example (`extensions/apps/ontology-care/`, version
1.1.0) supplies a working example using its existing public care view and list action.
App Studio’s frontend/combined assistant and placement selector expose this location;
the exported schema and AI/coding-agent contract include it too.

A page block stores only `kind: "app"` and `extension: {app, surface}` plus the
ordinary localized title. It never copies app code or data into the page. Public
native views, data projection, current package grants and declared actions remain
owned by the app and generic runtime. Only active, same-tenant public native
surfaces can be placed; private/service-iframe surfaces cannot become page elements.
Preview grants contain only currently authorized read actions, so changing a request
by hand cannot use that grant to write. App deactivation removes its registry entry;
the editor shows an unavailable notice and the published renderer omits the element.
Re-saving/restoring/publishing validates the active reference again. App data has its
own history and publication rules; publishing a page does not copy private app data.

### One visible agent entry, including Codex and Claude Code

![Current contextual design agent](assets/product-tour-20261102/shop-agent.jpg)

**Veyndo AI** prepares two or three reviewable alternatives. **Codex / Claude Code**
prepares a task containing the current page/revision, enabled languages, at most 64
registered element summaries, the expected result shape and the existing MCP client
configuration. Credentials are placeholders only. This is an explicit local coding-agent
handoff, not an embedded Codex subscription or automatic remote execution.

Copy/download the task into your coding agent, paste its JSON result into **Returned
result**, then choose **Review changes**. `/api/merchant/site/propose` validates only
content/theme changes, selected-section scope, owned references and that the page still
keeps the revision the answer was written for; an answer for an earlier one is merged.
The returned proposal uses the same native review tasks as built-in AI. **Apply** writes
the approved revision to the private sandbox; public release remains separate. HTTP and
MCP share the same handlers and current `channels.read/manage` + `assistant.use` checks.

The real Rust/PostgreSQL suite `site_commands` covers a manual command list with exact
inverses → an agent command list for a selection (synthetic model) with per-change
explanations and refused invalid commands → accept some, reject some → one private save
→ stale-revision refusal for commands and agent edits → refusal of native-section
injection, raw CSS and foreign products → MCP parity → review and selective publication.
Component tests cover the toolbar per viewport, the spacing handle, inline text, layers
with multi-select, clipboard and shortcuts, the command palette, header and footer,
tracked changes and the autosave conflict; `command-fixtures.json` makes the browser and
server apply, refuse and invert every command identically.

The real Rust/PostgreSQL suite `document_merge` covers edits and proposals that meet on
one page, on flows, rules and promotions, and in an unsaved draft. The browser suite
`testing/glass_proposal_suite` goes from the dock of a generated page to the published
page, with a heading a person changes while the proposal waits.

The real Rust/PostgreSQL suite `visual_workspace` covers export → validation → explicit
apply, omitted/foreign/current/stale rights/revisions, no secret export, app placement,
read-only grants and selected page publication. The model wire uses a synthetic fixture;
these tests do not certify creative output from a real external model or all third-party
apps. Browser acceptance verified the actual gallery, care-element data, private save,
compact inspector and prepared Codex task. Checkout retains the previous native owner.

### Direct manipulation and the selected agent target

Drag an illustrated element onto the preview and follow the highlighted insertion
position. Existing sections expose a grip, move arrows and deletion; Undo restores
the prior edit. App form canvases also accept palette drags and movable controls.
Selecting a shop section targets the agent at that section automatically. Choose
Whole page explicitly to work on the complete design. Colors, typography and
spacing apply to the whole page; selected sections default to content editing and
show that distinction beside the controls.

For style-only references, disable Structure and Content. The host keeps the exact
native page document and asks the model only for style alternatives. Review the
interpretation, desktop/mobile preview and proposed differences, then approve in
the sandbox. Save and selected publication retain their existing revision checks.
[Actual browser and reference-model acceptance](evidence/designer-2026-10-29.md).

The [29 October public follow-through](evidence/platform-followups-hosted-2026-10-29.md)
also observes actual palette and section drags, arrow/delete/undo, selected agent
scope and three real URL-derived proposals. Desktop/mobile review and explicit
adoption save a new private revision without publishing the live shop.

## Shared scene overview

Shop design now opens a zoomable board of the current channel’s home, product,
category and content pages. Open a page for direct manipulation, reveal properties
only when needed and return without losing that page’s draft or undo history.
Product/category tiles reuse native data editors. The app editor shares the board,
contextual agent dock and proposal comparison pattern.
[Illustrated workflow and tested scope](visual-workspace-canvas.md).
