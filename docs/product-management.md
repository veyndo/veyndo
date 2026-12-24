# Product management and category navigation

**Merchant catalogue setup:** [CSV upload, URL extraction, described demo products, private image jobs and native staged review](merchant-catalogue-setup.md).

Studio has one **Products** workspace. The **Products** tab provides a server-filtered, cursor-paginated list; **Categories** provides the translated category tree. Select a product to edit the complete native aggregate, or choose **New product**. A new product starts inactive. Set its number, name, price, stock and assignments, then save. Activation makes it available through the same Store API consumed by the storefront.

The interface supports English, German, French and Spanish. Content editors use every enabled shop content language. Change **Content language** to edit the corresponding name, short description, rich description, specifications and SEO fields. Missing/null fields inherit the shop main language; an explicitly empty description stays empty. Viewing a fallback never saves a fabricated translation. Existing rich descriptions remain language-specific. Changing the Studio interface language keeps the selected product, content language and unsaved draft open; switching shops or environments starts a separate scoped workspace.

**3D product media:** [Upload GLB models, bind SKU materials, preview privately and publish with the product](product-3d-models.md).

## Product detail workspace

The product header keeps the image, name, product number, version, unsaved state,
activation and save action together. The shared **Content language** picker stays
above every section. There is no separate back row or language card pushing the
editor down the screen. The desktop header stays visible while scrolling.

The section navigation groups product information, sales and availability, and
content and trust. Installed product-tab apps appear in their own group and retain
the same product context and permissions. Arrow keys move focus; Enter or Space
opens the focused section. On narrow screens, a grouped **Product section** selector
replaces the sidebar ([product editor on a phone](assets/screens/product-editor-phone.jpg)). Both controls retain the same unsaved draft and content locale.

Name and product number share the first row; the short description follows at full
width. Each section explains its purpose, review moderation has an explicit empty
state, and version history remains accessible inside the editing panel.

- **General:** name, unique shop-local product number, short description, visual rich description, manufacturer identity, manufacturer number, EAN/GTIN, digital product and free-shipping flags.
- **Prices & stock:** selling price, tax rate and the actual tax class appear together, followed by stock and delivery time. Comparison prices, order quantities, reference units, currency-specific prices and rule-bound discounts have separate expandable sections. Configured sections open immediately. The lowest 30-day price accepts cent steps; native stock-safe saving and tax/currency calculation remain unchanged.
- **Media:** drag images onto another gallery position to reorder, or select an image and use Move earlier / Move later. The first image is the cover; visible positions and a drop target explain the result. Save the product to retain the order. The upload area becomes compact once images exist. Supports external HTTPS image URLs and actual PNG/JPEG/WebP uploads for saved products. Uploaded bytes start private and the gallery action explicitly publishes the selected digest.
- **Variants:** see existing child SKUs first, with separate option, number, price and stock information. Open **Add variants** for the optional creation form; create a child with its own number, option values, prices and stock; open its independent editor. A reviewable generator creates up to 50 Cartesian combinations per batch; existing combinations are skipped, child option edits are supported, and the server rejects concurrent duplicates.
- **Option value names:** the family's main product names each option value (a colour, a size such as `one-size`) in the selected content language, under **Option value names** in the variants section. The value key stays the identity for variant matching, swatches, carts and integrations; a missing or `null` name inherits the main language, then shows the key itself, and no fallback is ever saved as a translation. Names are stored in the product document (`extra.optionValues`: group → value → content language → name) on the family root and apply to every variant; a variant's editor points to its main product. Catalogue reads resolve them per request into `extra.optionLabels`, which the product page, gallery text, POS, MCP/UCP product reads and the cart line label (`Harbor Wollmantel · Haferbeige / M`) use; the label is frozen into the order snapshot at placement. Storefront search also matches names in the requested language and its fallbacks; that branch reads only main products that store names (no extra index, so a shop with very many named products scans them). No schema change: the names live in the existing `products.extra` JSON.
- **Colour dots:** on the product page a value of the group `color` has a dot when its colour is known: from its value key, else from its name in the shopper's language. Common colours, woods, metals and stones are known in English, German, French and Spanish, and so are hexadecimal values. Any other value shows its name alone.
- **Categories & channels:** search full translated category paths, retain and remove selections above the results, or show selected categories only. Choices render in batches of 50 over the existing bounded category tree. Read-only users can search while assignment controls remain disabled. Channel names use the selected enabled content locale and shop main-language fallback. Each channel shows its kind, inactive/private state and any explicit catalogue exclusion. An empty product channel selection hides the product from every channel. Existing channel-level explicit product lists can restrict this further; an empty channel-level list means the whole catalog. The persisted default storefront also respects activation and per-product channel visibility.
- **Specifications:** separate visible details in the selected content language, shared technical properties and structured weight/dimensions with explicit kg/mm units. The preview combines shared properties and effective translated details like the product page. Missing detail keys inherit individually from the main language; removing an own key restores that fallback. Add each new name/value row explicitly; renaming commits on blur and refuses a duplicate without overwriting either value. Native limits remain 40 entries, 100 UTF-8 bytes per key and 1,000 per value.
- **SEO:** edit one enabled content language at a time, with automatic product-text defaults, explicit own/blank values and per-field reset to inheritance. A multiline description and search preview share regional/main-language resolution with the storefront. The preview shows the actual encoded product path; a new product must first be saved. Invalid URL separators and native UTF-8 size limits are explained before save.
- **Cross-selling:** search by product name or number in the selected content language. Keep selected names/images above the results, reorder with arrows and remove explicitly. Native cursor pagination loads more matches; failures offer retry. Select up to 20 products and save through the ordinary aggregate. Read-only users can search without changing assignments. On the product page, manual recommendations use the existing product tile, native contextual prices and current cart/channel/company admission. Removed or unavailable products are omitted; no technical ID links are rendered.
- **Attachments & downloads / Reviews:** publish files and paid downloads of the product and moderate its reviews.
- **Safety & product information:** maker, responsible person and warnings in the selected content language ([European operation](european-operation.md)).

Merchant-defined [custom fields](custom-fields.md) extend a product as well. [Filters and facets](storefront-listing.md) of the shop and
[product feeds](product-feeds.md) read the same product data.

![Product editor, section General: name, product number, short description and the visual text editor](assets/screens/product-general.jpg)

*The sections on the left, one selector for the content language, and the full description as formatted text.*

More sections in pictures: [Media](assets/screens/product-media.jpg) ·
[Variants](assets/screens/product-variants.jpg) ·
[Specifications](assets/screens/product-specifications.jpg) ·
[Prices & stock](assets/screens/product-pricing.jpg) ·
[Categories & channels](assets/screens/product-assignments.jpg) ·
[Cross-selling](assets/screens/product-cross-selling.jpg) and its
[recommendations on the product page](assets/screens/product-recommendations.jpg) ·
[SEO](assets/screens/product-seo.jpg) ·
[Attachments & downloads](assets/screens/product-downloads.jpg) ·
[Reviews](assets/screens/product-reviews.jpg).

Recorded checks: [Product workspace verification](evidence/product-workspace-2026-10-29.md) ·
[Category/channel browser and Store API checks](evidence/product-assignments-2026-10-30.md) ·
[SEO save and storefront metadata checks](evidence/product-seo-2026-10-30.md) ·
[Specification editing and storefront checks](evidence/product-specifications-2026-10-30.md) ·
[Recommendation native journey](evidence/product-recommendations-2026-10-30.md).

The General section keeps the product name, number and short description together.
The full description follows with direct **Visual editor / Markdown / Preview**
controls. Preview uses the shared shop content renderer and does not change the
draft. Unapplied Markdown blocks preview until applied or discarded. Manufacturer,
GTIN and optional shipping flags are grouped in an expandable section; configured
values open it automatically.

Rich descriptions resolve their own regional language keys independently of the
plain product text. Creating an own translation retains the currently displayed
legacy text or rich document. An own short description used as a starting point is
labelled explicitly. Missing rich content inherits; an explicit empty rich array
stays empty in both the editor and product page, while an absent rich value falls
back to the ordinary description. Viewing or switching preview creates no saved
translation. [Content editing checks](evidence/product-content-2026-10-30.md).

The TipTap editor writes a bounded JSON document, not arbitrary HTML. Supported formatting includes bold, italic, underline, headings, lists, links, images, video and undo/redo. Server admission validates document node types, marks, attributes, URL schemes, depth and size; the public React renderer uses explicit safe elements. Unsupported pasted HTML cannot become executable product content.

One product save atomically writes translations, priced fields, metadata, categories, channel overrides, knowledge-graph synchronization and a `product.created` or `product.updated` outbox event. Revision conflicts retain the browser draft and require a deliberate reload/review. Creation and updates share this operation with MCP. Durable flows can subscribe to the committed product events.

## Editing while orders arrive

The editor returns two clocks. `revision` is the existing aggregate revision,
including purchases and stock releases. `contentRevision` changes with product
content, prices, translations and configuration, but stays stable for a stock-only
purchase or cancellation. They are independent numbers, not interchangeable IDs.

The Studio omits `commerce.stock` when the person has not changed its input. Such
an update may provide the previously read `contentRevision`; a purchase between
opening and saving then does not block a description or image change. The native
operation locks the current row, verifies the content clock and preserves its
current quantity. The response supplies current `revision`, `contentRevision` and
`stock`, so the editor also refreshes the quantity it displays.

An explicit `commerce.stock` requires the current aggregate `revision`, even if a
caller also sends `contentRevision`. A stale absolute quantity cannot restore
units already purchased. Older clients that omit the content clock retain the
original aggregate CAS. Both HTTP and `merchant.product.save` use this same owner;
neither the agent nor an app bypasses the decision. A conflict includes the actual
`currentRevision` and `/revision` or `/contentRevision` pointer identifying its clock.

The catalog baseline keeps the content clock next to stock and the aggregate
revision; a database trigger advances it for every content write. Versioned translation/FX owners continue to invalidate content;
their own existing conservative aggregate revision checks are preserved. Agent
price proposals follow the editor rule: a price-only proposal records the content
clock it was planned on and keeps the current stock; a stock change keeps the
aggregate CAS ([simulate-then-apply](shop-twin.md#approving-a-simulated-proposal)). History
restores omit quantities. Sandbox diffs/publication exclude both revision clocks
and stock; a released content unit advances the live clock without importing a
sandbox quantity. This is not a new inventory ledger or a stock-only edit API.

Everything that writes a product takes its locks in one order: the lock for product numbers where
whole products are saved, created or released, the settings of the shop, the products in the order of
their IDs, and then their texts. The editor, a catalogue import, a price run, an applied translation, the release
of a sandbox, a cancellation and a purchase keep it, so they wait for each other in line and none has to be broken off.
A purchase that a payment provider settles reserves its products before it locks them, in the order of the cart, and a
reservation holds the key of its product. So a lock on products leaves their keys free (`FOR NO KEY UPDATE`).
Another product number changes the key. Only the editor and the release can give one, and both have the settings to
themselves then, so no purchase is under way.
The products a company may buy are saved with the unit of the company first and its products after it, and a release takes
all units before the products too.
A purchase reads its products and their texts without a lock and locks the products last: every change of a text also
advances the content clock of its product, and a purchase whose clocks have moved is refused and looked at again. This
holds for an order that takes no stock, such as an access right, as well. The projection of orders into
observed pairs works through many orders in one transaction and locks no product. A new price run holds
the settings as a purchase does, so it does not wait for the purchases that are under way. A change of the settings, a
comparison of a sandbox and a release do wait for them. The purchases that come next let such a change go first for up to
two seconds, so it gets its turn in a shop that sells without a pause
([`settings_turn.rs`](../components/shop/src/store/settings_turn.rs)). The rule is written where the
locks are taken ([`product_edit.rs`](../components/catalog/src/store/product_edit.rs)), and the
`product_locks` suite runs all these writers at once.

## Categories

Category listings can also select products through a **saved confirmed-fact query**.
The editor has one content-language field for a literal fact phrase, a supported
node type and a minimum recorded confidence. This augments manual assignments;
only confirmed current public document-backed claims qualify. Requested-language
phrases use that claim language; absent phrases inherit the shop main language,
while explicit empty phrases add no matches. Source archive/privacy changes remove
graph membership immediately. Active products, channel restrictions and cursor
pagination remain native. Definitions use the same category revision/history and
selective staging release. See [connected cognition](cognitive-commerce.md).

| Behaviour | Implementation | Exact scope |
|---|---|---|
| Parent/child category tree, position, translations | `src/categories/admin.rs`; the schema baseline; `CategoriesWorkspace.tsx` (lazily loaded levels, name search) | Every enabled content language, revision checks, same-tenant parent FK, ancestor/cycle validation and shop-local edit lock |
| Category tree projection | `category_tree` (catalog/0006), maintained by the `category_tree_sync` trigger | Path from the top category, depth and direct child counts for every writer, including direct SQL; a move re-paths the moved subtree |
| Page / folder / external-link category types | Category data and public navigation renderer | `page`, `folder`, HTTPS `link`; `structuring` remains readable |
| Multiple product-category associations | `product_categories`; `categories::assignments` | Tenant-bound many-to-many links, at most 100 assignments per product |
| Parent listing includes descendant assignments | `components/catalog/src/store/category_listing.sql` | Active subtree, enabled by default; `displayNestedProducts=false` limits the listing to direct assignments |
| Active and visible are different | `src/categories/navigation.rs` | Inactive branches are inaccessible; invisible branches disappear from navigation but active category listings remain directly addressable |
| Sales-channel navigation root | `src/marketing/channels.rs`, `src/categories/navigation.rs`, channel settings form | Independent `navigationCategoryId` per storefront/headless channel; default root is `catalog-root` |
| Storefront navigation and category listing | `/store-api/navigation`, `/store-api/product` with `categoryId`; `CatalogNavigation.tsx` | Localized navigation (depth-bounded levels, one level by `parentId`, a breadcrumb by `categoryId`) and real product filtering before pagination; a listing admits its category through the projected active path, not the whole tree; no hard-coded category names |
| Catalog content staging | `components/studio/src/store/{staging_categories,staging_clone,staging_release}.rs` | Category and product units can publish selectively in one transaction; dependency order, staged digest and live baseline checks; live stock stays live-owned |

Not available: product streams/dynamic product groups, a separate page layout per category (one category layout per sales channel is edited in [Shop design](visual-workspace-canvas.md#shape-the-shop)), storefront breadcrumb rendering and deep category routes (the breadcrumb API exists), service/footer navigation roots, manufacturer/property-group entities, full inheritance masks and deleting products or categories. Private source URLs of images do not become publicly accessible.

A navigation read without `parentId`/`categoryId` returns at most 2,000 entries: a larger tree is cut after its last complete level (`complete: false`), and clients read deeper levels with `parentId`. The whole-tree merchant read (`GET /api/merchant/categories` without parameters) refuses shops above 2,000 categories. Studio's category workspace does not use it, but the product editor's category assignment, the catalogue category filter, channel navigation roots, automation and agent views do, so they are limited to shops within 2,000 categories. Many products at once are created with [staged imports](catalog-imports.md) and read with [bulk exports](bulk-exports.md). Large product catalogs remain cursor-paginated and are not loaded into the browser.

## Category tree at scale

Studio's **Categories** tab loads the tree lazily: the top level first, then one level of at
most 100 categories per expanded category, with a **Show more categories** row for the next page.
Search covers names in every content language. The list renders only the rows in view (44 px
rows plus 12 above and below), so the browser holds only the expanded levels, never the whole
tree.

![Category tree after a drag, with the moved category Small gifts below Accessories and open in the editor](assets/screens/category-tree.jpg)

*Small gifts was dragged from Home into Accessories. The editor on the right shows the parent category.*

With `catalog.write`, a category can be dragged before, into or after another one. The pointer's
height within the target row decides: the top quarter means before, the bottom quarter after,
the rest inside. A drop on the category itself or into its own subtree is refused in the
browser, and the API refuses the cycle independently. A move sends one revisioned
`PUT /api/merchant/categories/{id}` with the new parent and position; a stale revision fails
instead of overwriting. Studio then reloads the old and the new parent level and opens the
target.

Acceptance: under 200 ms per tree action at 50,000 categories (50 top categories with 1,000
children each), measured on 4 December 2026 on a developer laptop (debug build, local
PostgreSQL):

| Action | Server median (`scripts/category_tree_scale.py`, 50,054 categories) | Browser (`category-tree-scale.test.tsx`, 50,050 loaded) |
| --- | --- | --- |
| Top level / root level of 50 | 12.1 ms / 10.5 ms | first render 23.6 ms |
| 1,000-child level, first and next page | 11.1 ms / 10.4 ms | rows of all expanded levels 8.4 ms |
| Name search / 200 IDs / breadcrumb | 12.3 ms / 14.8 ms / 9.0 ms | scroll to row 30,000: 11.4 ms |
| Move a leaf / a 1,000-node subtree | 15.8 ms / 23.4 ms | collapse 9.9 ms, expand 10.4 ms, drag and drop 5.3 ms |

Server values are the median of five reads or six moves over HTTP; browser values are single
runs in jsdom without layout, so they measure React work, not paint. The tree projection
(`category_tree`) re-paths a moved subtree in the same transaction.

## APIs and MCP

| Operation | HTTP | MCP tool |
|---|---|---|
| Search/filter products | `GET /api/merchant/products?search=...&active=true&categoryId=...&lowStock=true&limit=25&after=...`; with `ids=a,b` (at most 100) only these products, variants included | `merchant.products` (without `ids`) |
| Read one editor aggregate | `GET /api/merchant/products/{id}` | `merchant.product.content` |
| Create | `POST /api/merchant/products` | `merchant.product.create` (`product` object) |
| Update | `PUT /api/merchant/products/{id}` | `merchant.product.save` (`id`, `product`) |
| Read categories | `GET /api/merchant/categories?parentId=` (top level), `?parentId={id}&limit=1..200&after={nextCursor}` (one level), `?search=text` (names in any content language, at most 50), `?ids=a,b` (at most 200), `?pathOf={id}` (breadcrumb); each element carries `path` and `childCount`. Without parameters: the whole tree of a shop within 2,000 categories (`complete: true`) | `merchant.categories` (same arguments) |
| Create/update category | `POST /api/merchant/categories`; `PUT /api/merchant/categories/{id}` | `merchant.category.create`; `merchant.category.save` |
| Public tree/listing | `GET/POST /store-api/navigation` (`?depth=1..64`, `?parentId=`, `?categoryId=`); `POST /store-api/product` with `{ "categoryId": "..." }` | Public Store API |

Explicit merchandising selections use the same `POST /store-api/product` or MCP
`catalog.search` with `{"ids":["product-id"],"limit":100}`. At most 500 nonempty
IDs are accepted, with at most 100 results per cursor page. The server intersects
these IDs with the current channel/B2B catalogue and retains active/visibility,
language, customer, currency and pricing rules. IDs never select another tenant or
expand a channel's assortment. The visual editor resolves selections in bounded
batches so a chosen product need not be on the initial catalogue page.

Reads require `catalog.read`; writes require `catalog.write`. Native product queries accept limits 1–100 (Studio uses 25), filter before limiting and return `nextCursor`; there is no expensive whole-catalog total. Category search/stock/status filters are server-side. Product numbers have a tenant-specific unique index; translated name/product-number search uses trigram indexes. Asset `?shop=` scope allows ordinary image requests to identify their tenant without authentication headers; private environments still require authorized access. The header tenant wins if explicitly supplied.

## Verification and boundaries

`python3 scripts/catalog_management.py` creates isolated synthetic tenants and runs actual HTTP/PostgreSQL/MCP/worker tests: creation, translations, formatting, duplicate numbers, cursor pages, active/channel admission, parent-category listings, nested listing control, hidden ancestry, cycles, tenant isolation, unsafe document rejection, uploaded byte delivery, event consumption and selective release of new products/categories. Existing commerce, account/marketing, merchant operations, protocol and scalability suites cover shared consumers. `frontend/tests/unit/catalog-management.test.tsx` exercises the actual list/editor, save conflicts and safe rich renderer; the browser check creates and reloads a real synthetic product.

These tests are regressions, not 100% coverage. SQL, asynchronous adapters and editor code are recorded as unproved in the formal manifest.

`production_foundations` additionally exercises purchase → content-only save →
stale content/stock rejection → cancellation → MCP content save across two real
restricted-runtime replicas. The UI regression verifies omitted untouched stock,
refreshed quantities/clocks and an explicit subsequent stock edit. These checks
do not measure large-catalogue throughput or establish fleet scaling limits.

New product pages without uploaded media render an explicit translated empty-image
state, rather than a broken image or a fictitious product photo. Public detail and
purchase views display the merchant's product number; the internal product ID
continues to identify carts, associations and API routes.

Checkout settings per channel, method removal, the gallery and private image jobs are described in [settings and media](settings-media.md); Markdown editing, integration keys and channel onboarding in [the Studio integration guide](studio-api-and-channels.md).

## Category-only product edits

The native product save endpoint and `merchant.product.save` accept an explicit
assignment-only payload: `{"revision":2,"categoryIds":["collection_id"]}`.
Read `merchant.product.content` first and retain its original revision. The list
replaces category assignments; include existing IDs when adding a category. An
optional original `contentRevision` retains content-only concurrency semantics.

This shape cannot contain full-editor fields. The shared native editor expands
it from the current authorized product, preserves translations, metadata, identity
and channel selection, omits commerce/stock writes, and still checks the submitted
clock under the normal product lock. Unknown or foreign categories fail the native
assignment check transactionally. Full product editing and creation retain their
existing metadata contract. Agent plans validate the product shape before review
and receive the same native guidance; approval does not waive current rights or CAS.

## Preparing a catalogue together

**Products → Prepare catalogue** keeps native saved products, explicit translated
names/descriptions, the latest durable image job and current-environment visibility
in one server-paged grid. The optional `preparation=true` projection on
`merchant.products` / `GET /api/merchant/products` fetches only the authorized page;
it does not scan or download all products, create a second import ledger or fetch
image binaries. HTTP and MCP use the same contract and `catalog.read` admission.

![Prepare catalogue tab with one row per product: texts per language, image and visibility](assets/screens/catalogue-preparation.jpg)

*Each row shows which texts, translations and images a product still lacks. The Merino Beanie has English texts only and no image.*

Open a text step to enter the existing product editor, or an image step to open
its media workspace. Failed image jobs remain visible after reopening/reloading;
review the provider configuration and explicitly start a new draft there. Successful
or uncertain provider requests are never repeated just by opening this overview.
A UI-language change during job creation re-reads the committed native job and
continues progress display without a second provider POST. Scoped late responses
cannot append media into a different product or sandbox.

The language indicators count explicit non-empty name / description fields in the
shop’s enabled languages. Missing translations may still inherit the configured
main language. These counts are editorial guidance, not an automated content-quality
score. **Active in this environment** is native product visibility; it does not
claim a sandbox change has reached the live shop. Use the linked existing translation
jobs and selected-publication workspace for those steps. Operational image/translation
jobs and private test orders are not configuration release units.
