# Feature guide

Every feature in one place. This guide follows the storefront, Studio, App Studio and
the operator console, says briefly what each part does and links the page that explains it.

[Current status](status.md) · [Try a complete round](first-tour.md) ·
[Watch the product films](video-tours.md) · [Build five apps](app-tutorials/README.md)

The pictures show local shops with fictional people, products and orders. Purchases use
simulated payments. The length of an animation is no response time.

What is accepted, what runs on the hosted pilot and what is still open is in
[current status](status.md).

![Home page of the Nord Atelier storefront with a wool coat, a link to the collection and the Ask Veyndo field](assets/screens/storefront.jpg)

*The storefront of a fictional fashion shop. Visitors open the collection or describe what they are looking for.*

## Find your feature

| Area | What is included | Start here |
| --- | --- | --- |
| Business models | Offers combined from sale, rental, subscription, usage, access, service and shared payment; their records, mandates and budgets | [Your business](#your-business-in-studio) |
| Shopping | Fashion catalog, categories, variants, media, prices, reviews, customer accounts and checkout | [Storefront](#storefront-and-shopping) |
| Portals | Customer account, company, partner, counter, staff, booking, marketplace and an offer on another website | [Portals](#every-place-your-business-shows) |
| Catalog | Unified editor tabs, rich descriptions, translations, variants, image galleries, 3D models and materials, categories, imports, product feeds, downloads and history | [Products](#products-and-categories) |
| Operations | CRM, addresses, customer groups, order workflows, withdrawals and returns, delivery, payments and immutable PDFs | [Customers and orders](#customers-orders-and-documents) |
| Intelligence | Reviewed proposals, private/published knowledge, goals and experiments, simulated customers and businesses, translations and image drafts | [Intelligence](#assistant-and-shop-intelligence) |
| Processes | Saved rules, coupons, campaigns, graphical branches, durable delays and app actions | [Rules and flows](#rules-campaigns-and-flow-builder) |
| Experiences | Shop design, sales channels, inherited settings, Storyfront checkout transfer and hosted private frontends | [Channels](#sales-channels-and-connected-experiences) |
| Extensions | Bundled apps, visual App Studio, checkout rules, five reviews, shared capabilities, SDK surfaces, services, webhooks and schedules | [Apps](#apps-and-app-studio) |
| Control | Team rights, scoped API keys, private stages, selected releases and their contents, a business as files, moving a shop, shop administration and diagnostics | [Workspace](#workspace-access-and-releases) · [Platform](#veyndo-platform) |
| European operation | Consent gates, channel legal documents, sector facts, guarded checkout, withdrawals, durable consumer requests and erasure | [European operation](european-operation.md) |
| Foundation | Shared HTTP, GraphQL, MCP and UCP operations, transactional storage, independent workers and bounded verification | [Core](#shared-apis-storage-and-verification) |

## Your business in Studio

### Business models and offers

A business model combines commitments: deliver goods, lend a device, book a time, meter usage,
grant access, provide a service, agree individual terms or divide a payment among partners.
**Business Models → Combine business models** publishes one offer from several of them.
**Active business models** chooses what your shop works with. **Offers** shows the version on
sale and lets you name it in the languages of your shop, revise it, end its sale or sell it
again; an order keeps the name and the terms of the version it was made on.
[Modular business models](modular-business-models.md).

### Your business as files

**Staging & releases → Business as files** packs models, offers, apps, flows, rules and pages as
readable files without any customer, for a Git repository or another installation. You sign them
on your own machine. Who takes the business over decides on every permission, price and address,
tries it in a sandbox and releases it. [Business packages](business-package.md).

### A sidebar that follows your business

With an active model, Studio starts with **Your business**: its records, tasks and the areas
the model needs, such as **Lent & reserved**, **Usage & bills** or **Partners & payouts**.
Your own saved views stand right below. Every other area stays in its usual group, and each
member sees only what their role opens. [Studio interface](studio-interface.md).

### Record lists and what is still owed

Rentals, reservations, metered periods, access rights, payouts and contracts are lists with
filters, an exact total and the steps you can take on each record. The server names the steps;
a step asks for confirmation and runs only on the revision you saw. The order page shows
**Still to do**. [Work with the records](modular-business-models.md#work-with-the-records-of-your-business).

### Mandates and budgets

**Mandates & budgets** states what a person or an agent may do, how much money they may bind,
until when, and from which amount another person has to approve. The limit a customer gives a
personal agent and the budget of a company unit are counted in the same place.
[Mandates, budgets and approvals](kernel-authority.md).

### Saved views from a sentence

Describe a list in one sentence, for example the rentals due back today and at risk, or build it
by hand. The view stands in your navigation, reads current data with your rights and names
every part that is no longer available. A member who may manage the team can share it with a
role. [Saved views](saved-views.md).

### Every place your business shows

| Place | Who uses it | What it offers |
| --- | --- | --- |
| Storefront | Shoppers | Products and published offers with price, free times and steps |
| Booking and marketplace pages | Shoppers | Offers that book a time; offers whose payment is divided among partners |
| Customer account | Signed-in customers | Orders, downloads, addresses, rentals, bookings, access rights, usage, contracts and linked agents |
| Company purchasing | Employees of a business customer | Offers for their unit, budgets, approvals, quotes and the company's records |
| Partner portal | Employees of a partner company | Their own share of each order and its payouts |
| Point of sale | Staff at a counter | Products and offers with the same cart and stock |
| **Staff tasks** in Studio | Employees | What to hand over, take back, let in or perform |
| Embedded offer | Visitors of another website | One offer as a web element; the order is finished in the shop's own checkout |

All of them read the same offer, prices and rights.
[Where a published business shows](modular-business-models.md#where-a-published-business-shows) ·
[Company and partner portals](b2b-commerce.md) · [Point of sale](pos.md) ·
[Embedded offer](../frontend/src/storefront/embed/README.md).

### The experience designer

Except for the embedded offer, each of these places is a page you can arrange in **Shop design**: move sections, edit text and
images on the page, ask the agent for a change and accept it part by part. Built-in controls
stay on the page. [Shop design](personal-workspace-and-shop-design.md#design-the-standard-shop) ·
[Canvas](visual-workspace-canvas.md) · [Cinematic sections](cinematic-experiences.md) ·
[Pages built from a business model](glass-experiences.md).

## Marketplace channels

The Marketplaces app supports Amazon, eBay and Kaufland through an independent Rust app.
It adds seller connections, per-channel translated offer/media/field/price overrides,
automatic standard mapping previews, native leased synchronization jobs and a private
review inbox. Verified paid source snapshots become native customer/orders/stock and
shared invoices; seller credentials stay server-side. Live seller onboarding, category
schema automation, stock propagation and fulfillment/refund write-back remain explicit
limits. [Walkthrough, provider contracts, ownership and tests](marketplaces.md).

## Storefront and shopping

### Nord Atelier: the demo catalog

New demo shops use **Nord Atelier**, a fictional capsule collection with **12 parent products, 34 purchasable SKUs, seven categories and 136 product translations**. Clothing has S/M/L sizes, sneakers have EU 38–42, and accessories use one-size options. English, German, Spanish and French names and descriptions are supplied. Twelve generated WebP product photographs are shipped with the repository; no image-provider call is needed to browse them.

The collection includes a coat, knit, shirt, trousers, dress, blazer, T-shirt, jeans, skirt, sneakers, leather tote and scarf. Categories and product search use the actual catalog. Larger lists use bounded pages rather than downloading every product. Existing shop edits survive reseeding. [Catalog contents and seeding rules](fashion-demo.md).

![Collection of the storefront with category buttons, search and product cards with prices](assets/screens/collection.jpg)

### Product detail, variants and quantity

A product page combines its gallery, localized description, manufacturer/properties, variant choices, current SKU, stock, price, delivery information, reviews and product questions. Selecting a size resolves a real purchasable product with its own inventory; missing combinations and unavailable stock cannot become valid purchases through a browser choice. Merchant-configured galleries can contain multiple images; the default fashion fixture supplies one photograph per product.

Quantity minimums, steps, maximums and customer-group tiers feed the same server calculator used by the cart. Configured list/regulation/reference prices and eligible discounts are product pricing features, rather than a second browser calculator. Consumers and authenticated business customers can receive different configured prices and tax display. Channel, country and customer context affect availability.

![Three steps: the wool coat in size M, the same coat in size L, and the checkout with the coat in size L](assets/screens/product-sizes.gif)

*A visitor changes the coat from size M to size L. Stock and SKU change with the size, and the checkout holds the coat in L.*

### Reviews, recommendations and product questions

Submitted reviews start pending. Studio exposes publication/hiding controls; public ratings count only published reviews. A verified-purchase flag is derived from an actual completed customer purchase, not a shopper-supplied checkbox. Cross-selling uses configured same-shop products. Merchant-approved co-purchase associations can supply recommendations without exposing private customer identities.

**Ask Veyndo** and product questions use eligible catalog facts and explicitly published sources when a model is configured. Missing facts and provider failures remain visible. These controls do not imply a model is included in every installation, and the source-retrieval test below can be used without inference. Personalization has a shopper toggle; its bounded session affinity and persisted discovery/comparison policy change retrieval/layout selection, not model weights or proven sales uplift. [Ask Veyndo](ui-experience.md) · [Product list, filters and sorting](storefront-listing.md).

### One-page checkout

The cart opens one checkout containing guest/sign-in/account entry, contact, separate billing/delivery addresses, optional company details, shipping choices, payment choices, coupon entry and the order summary. Product images, quantities, discounts, shipping, tax and total come from the server quote. Changing address or methods invalidates a previous review; input drafts remain available.

**Review order** confirms the authoritative quote. **Order with obligation to pay** is a separate explicit action bound to its revision and amount. Concurrent retries use a stable idempotency key and return the original order; they cannot quietly charge a changed total. Checkout locks the selected inventory and stores immutable product, customer, address and method snapshots.

![Three steps of the checkout: contact details, review with the total, and the saved order](assets/screens/checkout-steps.gif)

*Enter the address, review the total, place the order. The last step shows the order number, the billing address, the simulated payment and the day the coat is ready for pickup.*

Demo payment simulates authorization. Bank transfer and invoice use manual states and can carry [payment terms](checkout.md#payment-terms) of 1 to 365 days. The native **PayPal Orders v2** adapter supports configured Sandbox/Live accounts, provider approval, durable capture/refund attempts and webhook verification. A verified approval queues capture automatically; a browser return alone is not proof of payment. Pending or uncertain outcomes require reconciliation, not a repeated purchase. The [Stripe app](stripe.md) adds cards, wallets and local methods; the private Shopware Payments connector is a separate requirement. [Checkout behavior and payment boundaries](checkout.md).

### Customer accounts and downloads

Customer identities are separate from Studio users. Accounts support registration/sign-in, personal/contact fields, saved payment methods, an address book with independent billing/delivery defaults, password change, logout, own order history, subscriptions and linked [personal agents](personal-agents.md). What the published business promises, such as rentals, bookings, access rights and usage, stands in [the same account](assets/screens/customer-portal.jpg). A typed guest email does not authenticate an existing account or grant access to its previous orders.

Historical orders without an immutable customer-ID binding remain unassigned to
accounts, including after registration with a matching email. CRM lookup still
requires current merchant/PII rights; paid guest downloads use the exact original
cart proof. Email matching never grants old order/PDF/file ownership.

Paid digital files become available through purchase entitlements. Orders pin immutable asset IDs; replacing or withdrawing a public file does not silently replace the purchased bytes. Full refunds revoke relevant access; partial refunds retain it. All-digital carts omit physical shipping; mixed carts calculate it for physical items. A guest or a customer can ask for [erasure](european-operation.md#erase-a-guest). Shoppers cannot recover a forgotten password or change their email address themselves. [Customer and download contracts](merchant-operations.md).

## VEYNDO Studio

The shell provides a shop switcher, live/private-stage selector, English/German/French/Spanish interface language, theme toggle, refresh, conversation entry and storefront access. Content editors use the shop's enabled content languages, which can extend beyond the four interface languages.

With an active business model the sidebar starts with **Your business**; the entries it lifts leave their usual group. This is the full list. A member sees the entries their role opens.

| Group | Workspace | Purpose |
| --- | --- | --- |
| Intelligence | My workspace | Personal areas with work cards, pinned views and reports |
| Intelligence | Set up your business | Optional guide through six setup areas |
| Intelligence | Assistant | Persistent conversations and reviewed changes |
| Intelligence | Shop today | Figures of the business, orders, value, inventory and unclear payments |
| Intelligence | Shop intelligence | Sources, connections, observations, goals, experiments and simulations |
| Intelligence | Agent commerce | Public shopping journey, adapters and connection boundaries |
| Commerce | Products | Product list, eleven editor tabs, category tree, feeds and shopping surfaces |
| Commerce | Import centre | Check, validate and publish catalogue files |
| Commerce | Orders | Workflow, payment, fulfillment, documents and notes |
| Commerce | Payments | Unclear payments, risk, payouts, disputes and subscriptions |
| Commerce | Agent payments | Rules for purchases by agents |
| Commerce | Business Models | Offers, active models, records and capacity |
| Commerce | Customers | Profiles, address books, groups and linked orders |
| Commerce | Personal agents | Which assistants shoppers may link |
| Commerce | Point of sale | Registers, parked carts and counter sales |
| Experiences | Shop design | Pages, sections, themes and page versions |
| Experiences | Storyfronts | Owned Experience connections/editor links and optional companion publication |
| Experiences | Sales channels | Storefront, headless and point-of-sale channels |
| Experiences | Rules & flows | Conditions, campaigns and event processes |
| Experiences | Apps | Discover, install, inspect and manage packages |
| Workspace | Developers | App Studio, shared capabilities, system index and API/MCP explorer |
| Workspace | Staging & releases | Private tests, selected publication and past releases |
| Workspace | Shop health | Measured calls, errors and times of the shop |
| Workspace | Team & access | Members, shops, sessions and integration keys |
| Workspace | Mandates & budgets | What people and agents may bind |
| Workspace | Settings | Company, taxes, countries, languages, methods, AI connections and moving the shop |

**My views** follows the first group. **B2B** (companies, quotes, EDI) and **Marketplaces** appear when they are in use, and an installed app can add its own entry.

### Shop today and the price playground

**Shop today** starts with the figures of the active business models, such as returns due within a day or usage not billed yet, and each figure opens its list. Below, Shop today and personal workspace areas share configurable reports for ordered revenue, order count, average order, refunds, best products, sales channels, observed traffic, conversion and the purchase journey. Select periods, daily/weekly/monthly/yearly grouping, timezone, currency and channel scope. Add, reorder and resize cards, select charts or tables and save your personal overview. Existing native orders and consent eligible observations supply the values. [Build an overview and understand the numbers](merchant-reports.md).

The side preview has a **Price playground** for quantity and consumer/business-group context. It calls the actual calculator without creating a cart, order or inventory mutation. The selected product can become context for a conversation. [Studio interface](studio-interface.md).

![Report overview with period, grouping, currency and channel filters and a line chart of the order revenue by week](assets/screens/merchant-reports.jpg)

*Order revenue of the last 90 days by week, compared with the period before.*

## Products and categories

### Searchable product list

Search by name/product number and filter active status, category or low stock. The default page is 25 products with bounded cursor pagination. Create a unique product, maintain its price/stock and other fields, save and activate deliberately; new products start inactive. Tenant and revision checks apply to UI, HTTP and MCP writes alike. Stable validated import IDs are also admitted through the product-creation API; duplicate IDs conflict.

![Product list in the Studio with picture, category, product number, status, price, stock and number of variants](assets/screens/products.jpg)

### Eleven connected editor tabs

| Tab | What you can maintain |
| --- | --- |
| General | Name/description, product number, manufacturer identifiers, EAN/GTIN, digital/free-shipping flags and rich description |
| Prices & stock | Gross price, stock, tax assignment, min/step/max quantities, delivery, list/regulation/reference prices and rule/group quantity tiers |
| Media | Gallery, cover, order, alt text, upload/URL entry and optional private AI image drafts |
| Variants | Existing child SKUs and reviewed option combinations with independent number, price and stock |
| Categories & channels | Multiple category assignments and explicit per-channel visibility |
| Specifications | Translated properties/specifications plus weight and dimensions |
| SEO | Localized metadata and slug fields; a complete route/CMS generator is separate |
| Cross-selling | Search and assign other products belonging to the same shop |
| Attachments & downloads | Immutable product files and paid digital access |
| Reviews | Inspect and publish/hide customer submissions |
| Safety & product information | Translated manufacturer/responsible-person contacts, warnings and sector-specific product facts |

Each editor uses one **Content language**. Inherited values are distinguishable from explicit translations; a missing/null value inherits, while an intentional empty description remains empty. Saving binds the product revision and updates its relevant translations/associations atomically. [Full field contracts](product-management.md).

![Product editor, section General: name, product number, short description and the visual text editor](assets/screens/product-general.jpg)

![Animation: the same product in the editor in English, German and French](assets/screens/product-languages.gif)

*One selector switches the whole editor between the content languages of the shop.*

### Pricing, quantities and inventory

The price/stock tab combines current gross price, tax, inventory, purchase limits, quantity steps and optional list/regulation/reference prices. Tier rows can target a customer group and saved rule. Delivery and free-shipping fields feed checkout; changing a parent does not invent stock for its independently purchasable child SKUs. Save the reviewed revision to apply changes.

![Product editor, section Prices & stock: price, tax, stock, delivery time and list price](assets/screens/product-pricing.jpg)

### Visual and Markdown descriptions

The visual editor supports bold/italic/underline, headings, quotations, lists, links, safe image/video blocks, undo/redo and preview. It stores bounded typed document blocks, not executable HTML. Markdown edits the same description through an explicit **Apply Markdown** step; unapplied source changes block an accidental save. Some rich attributes/video/underline are outside the Markdown subset and are disclosed rather than silently discarded.

### Variant combination generator

Add up to five option groups, enter comma-separated values and **Generate combinations**. Review up to 50 combinations, deselect unwanted rows and set each SKU, price and stock before creation. Existing variants remain independently editable. Creation reports individual failures and permits an explicit retry; newly created children start inactive. The parent's live stock is not a sum guessed from the browser table.

![Product editor, section Variants: three sizes with their own number, price and stock](assets/screens/product-variants.jpg)

*Each variant has its own product number, price and stock. Below, the option values get the names that customers read.*

### Galleries and image drafts

Add PNG/JPEG/WebP files or an allowed image URL, preview a cover, reorder, set alt text and save the product. Drag/drop and multiple selection share the same admission path. Uploads are bounded to 8 MiB each, 20 gallery images and 50 retained assets per product; successful files remain available when another upload fails. Public delivery follows explicit linkage/publication, not possession of a private URL.

**AI image studio** is optional: generation/edit jobs require enabled image capability, a configured independent image model and server-held credentials. Results are private review drafts with persisted job/revision state. They do not replace live media automatically. The supplied fashion photographs are checked-in artwork, not evidence of a live image-provider call during this tour. [Media and job behavior](settings-media.md).

![Product editor, section Media: ordered gallery with cover image, upload area and the fields of the selected image](assets/screens/product-media.jpg)

### Categories, specifications, SEO and digital assets

Categories form a translated parent/child tree. Page, folder and HTTPS link types have separate active/navigation-visible controls; inclusion of descendant products is explicit. A channel chooses its navigation root. Product pages remain cursor-paginated; category navigation is bounded to 2,000 nodes. A category can add products through a saved query on confirmed facts. Dynamic product groups and manufacturer records are not implemented; pages are designed in [Shop design](personal-workspace-and-shop-design.md).

Specifications expose localized merchant properties and dimensions; SEO stores translated title/description/slug information. Attachments use immutable bytes and deliberate publication. Product digital access and review moderation have their own tabs and rights. [Categories and product scope](product-management.md) · [Asset/purchase ownership](merchant-operations.md).

![Category tree after a drag, with the moved category Small gifts below Accessories and open in the editor](assets/screens/category-tree.jpg)

*Small gifts was dragged from Home into Accessories. The editor on the right shows the parent category.*

![Product editor, section Attachments & downloads: upload form and the files of the product](assets/screens/product-downloads.jpg)

*The files of a product. Each one is published or unpublished on its own.*

### Category and channel assignment

Assign one product to multiple categories and select its permitted sales channels. This connects category navigation to actual product visibility; the parent inclusion rule and each channel's navigation root remain explicit.

![Product editor, section Categories & channels: chosen categories on the left, sales channels on the right](assets/screens/product-assignments.jpg)

### Specifications and physical properties

Add translated specification rows and maintain named property/value entries such as the bundled Nord Atelier brand. Weight, width, height and length are independent physical fields used by the native product contract. Content-language changes follow the same inheritance rules as the description.

![Product editor, section Specifications: details as name and value, with a preview of the product page](assets/screens/product-specifications.jpg)

### SEO metadata

Maintain the selected language's meta title, meta description and readable URL ending. The search preview beside the fields shows title, address and description. These fields are persisted product metadata; they do not claim automatic search-engine ranking or a complete CMS route generator.

![Product editor, section SEO: meta title, meta description, readable URL ending and the search preview](assets/screens/product-seo.jpg)

### Cross-selling

Search the current shop's catalog and select the related products explicitly. The linked recommendations belong to this product and are separate from merchant-approved observed co-purchase relationships in Shop intelligence.

![Product editor, section Cross-selling: three ordered recommendations and the product search below](assets/screens/product-cross-selling.jpg)

### Review moderation

Open Reviews to inspect customer submissions and their status. Publish or hide actual submissions deliberately; only published reviews contribute to the public rating.

![Product editor, section Reviews: one review waiting for publication and two published ones](assets/screens/product-reviews.jpg)

### Imports, exports and product feeds

The **Import centre** takes JSON and NDJSON files with product documents: upload, check, look at rejected rows, publish
([catalogue imports](catalog-imports.md)). The **Assistant** turns a CSV file, a web address or a description into reviewed products in a sandbox
([catalogue setup](merchant-catalogue-setup.md)). Orders, customers and products leave as NDJSON or CSV in a background job
([bulk exports](bulk-exports.md)). **Products → Feeds & shopping surfaces** publishes the catalogue to
Google Merchant Center, Meta and ChatGPT once their accounts are connected ([product feeds](product-feeds.md)).
Every product and category can carry [custom fields](custom-fields.md).

## Customers, orders and documents

### CRM, address books and customer groups

Search customers and maintain contact/company/VAT/phone/birthday fields, preferred payment, language, channel and permitted status/group information. Billing and delivery defaults are independent. Address fields include recipient/company, street/number, postcode/city, country/subdivision and additional lines. Product/customer/order links open the relevant central editor within the current shop/stage.

Customer groups have translated names and configurable gross/net display. Rules and pricing can target them. Group/status changes revalidate authority and revoke stale customer sessions/cart privileges. Required groups and referenced shipping/payment definitions have dependency guards; an in-use object cannot simply be removed through the UI. New guest orders retain an explicit guest identity instead of acquiring account ownership by email. [CRM/history](entity-history.md) · [Operations](merchant-operations.md).

![A customer in Studio with contact details, birthday, customer group and the start of the address book](assets/screens/customer-detail.jpg)

![Customer groups with the group Partner boutiques, which sees net prices](assets/screens/customer-groups.jpg)

*The field **Pricing and checkout behavior** decides whether a group sees gross or net prices.*

### Order workflow and fulfillment

The bounded chronological order list opens immutable items, quote/addresses/customer snapshots, payment/delivery, tracking, documents and activity. Next actions are derived from the shop's state machine; they are not arbitrary status strings. Revision and request-key checks guard transitions. Saved changes emit events for flows.

The workflow definition can contain translated custom states/edges under validation. Invalid/unreachable transitions, removal of persisted states and illegal terminal/cyclic definitions fail. Order workflows are also selectable release units. An order that a business model describes shows each agreed step and completes only when nothing is owed. Delivery stores tracking and internal dispatch/delivery state; a status change does not purchase a carrier label or prove physical delivery.

![One order in Studio with its status, the next steps, what is still open, the items and the payment](assets/screens/order-detail.jpg)

*An order shows its status, the steps you can take and what is still open.*

### Payments and numbered PDFs

Payment receipts remain distinct from order status and recorded order value. Manual confirmation and configured provider capture/refund use their own permissions. Durable workers reconcile provider jobs; an uncertain external result is visible. Invoice, delivery-note and cancellation PDFs have immutable numbered snapshots and stable request-key behavior. Company/channel issuer and order data are frozen when issued; later customer/company edits do not rewrite a PDF. Cancellation documents do not themselves refund a payment. A method whose provider supports it takes partial and several captures ([payments](payments.md)).

Issuer details must be configured before generation. Templates support the four interface languages within the renderer's font limitations. Legal/e-invoice compliance, arbitrary document templates and carrier services are not implemented. [Document and payment scope](merchant-operations.md).

**Payments** collects what needs a decision: operations whose result nobody knows (**Unclear**), orders held for [risk](risk.md) review, [payouts](payouts.md), [disputes](disputes.md) and [subscriptions](subscriptions.md).

### Withdrawals, returns and refunds

A withdrawal takes back the parts it names, asks for the goods and refunds exactly what was paid for them once they are back or proven to be sent. Several partial withdrawals add up. [Withdrawals, returns and refunds](merchant-operations.md#withdrawals-returns-and-refunds).

### Version history and validated restore

Supported histories cover products, categories, customers, orders, company/shared/channel settings, rules, campaigns, flows, channels and knowledge sources. **Version history** loads bounded revisions and exact Before/After fields. Actor, origin and reason are recorded where known; pre-history edits are not reconstructed with invented authors.

Restoring a supported state requires an explicit confirmation and the current revision. It runs normal validation and creates a new revision. **Product stock is preserved**; customer credentials/identity provenance remain current; restored knowledge needs publication review again. Orders are inspectable and do not replay financial operations. Deleted objects are not generally resurrected by this control. [Exact entity-history boundary](entity-history.md).

![Animation: a shortened product text, its version history, the confirmation and the restored text](assets/screens/product-history.gif)

*A change is taken back: the version history compares both states, and the confirmed restore is saved as a further version.*

## Test, autopilot and agent channels

| You want to | Use | Guide |
| --- | --- | --- |
| Try to cheat your own cart and checkout before a release | Attack test | [Customer simulator](customer-scenarios.md#attack-test) |
| Test a private copy of your shop, also with an imported catalog | Shop twin | [Shop twin](shop-twin.md) |
| Watch a rental, marketplace or purchasing business work with every role | Whole business | [Simulate a whole business](customer-scenarios.md#simulate-a-whole-business) |
| See what your shop does with an offer over up to 366 days | A year | [Run an offer through a year](customer-scenarios.md#run-an-offer-through-a-year) |
| Let an agent change prices inside a daily limit and take changes back | Autopilot | [Autopilot levels](knowledge-workspace.md#autopilot-levels-and-the-daily-limit) |
| State a goal with limits and a budget, and run layout experiments that stop, decide and take back by themselves | Experiments | [Goals and experiments](knowledge-workspace.md#goals-and-experiments) |
| Give buying agents a quote they can verify | Signed offers | [Signed offers](agentic-commerce.md#signed-offers) |
| Reorder from another shop on the same installation | Reorder | [Trade network](trade-network.md) |
| Be found by personal agents | Poppy file | [Poppy discovery](agentic-commerce.md#poppy-discovery) |
| Let shoppers link a personal agent with limits and approvals | Personal agents | [Account linking](chatgpt-plugin.md#account-linking-for-personal-agents) |
| Offer the shop as a ChatGPT commerce plugin | MCP tools, continue_url | [ChatGPT plugin](chatgpt-plugin.md) |
| Keep every model request on models you host yourself | Sovereign AI mode | [Sovereign AI mode](sovereign-ai.md) |

## Assistant and shop intelligence

### Conversations and reviewed changes

The merchant assistant persists conversations, messages, verified context and proposals. It receives bounded current catalog, history, observations, eligible sources and selected app facts/tools. The server attaches actual product/app/record revisions. A merchant reviews the stored fields and explicitly approves; application is atomic and rejects stale state. An LLM cannot grant permissions, execute SQL, approve itself or silently modify live content.

Choose configured **Ollama**, **OpenAI Responses** or **Anthropic Messages** adapters. Cloud API credentials differ from consumer subscriptions; calls may incur provider charges. Missing configuration, malformed output and provider failures are reported without silent substitution. Conversation leases and process admission keep network calls outside database transactions. Remote app-service mutations are not made atomic by a model proposal. [Provider setup](connectors.md).

A need described in one sentence gets one answer: use what is there, combine it, install an app, take over what another shop offers, build something new, or refuse it and say why. [One entrance for every need](durable-agent-runs.md#one-entrance-for-every-need).

![Merchant assistant before the first message: orders of today and searchable products, three starting points, buttons that add products or a document, and the message input](assets/screens/assistant.jpg)

### Connected views of the knowledge workspace

| View | Use it for |
| --- | --- |
| Overview | Actual catalog/source/publication/observation totals and next steps |
| Sources | Private documents, published product/shop sources and connected app evidence |
| Connections | Products, curated needs/complements and provenance-aware relationships |
| Test & use | Question/product/audience selection and exact available evidence |
| AI boundaries | Explicit bounded pricing autonomy, current rights, product-specific limits and [sovereign AI mode](sovereign-ai.md) |
| Learning & decisions | Observed co-purchases, simulation provenance and explicit recommendation decisions |
| Visitor insights | Consented traffic and behavioral observations, connected to shop knowledge |
| Experiments | [Goals](knowledge-workspace.md#goals-and-experiments) with limits, a budget and a deadline; experiments that stop, decide and take back by themselves |
| Customer simulator | One to six editable fictional buyers test private native search, baskets and simulated purchases; saved runs support stock/budget/failure comparison. [Guide](customer-scenarios.md) |

Catalog facts, curated demo relationships, private app evidence, observed purchases and merchant-approved recommendations remain distinguishable. Transactional event projection deduplicates repeated order/capture evidence. Publishing/dismissing a hypothesis changes eligibility for customer recommendations; Memory is durable shop evidence, not online model-weight training. [Knowledge workspace](knowledge-workspace.md).

![Shop intelligence overview with the number of products, sources, published sources and observed co-purchases](assets/screens/knowledge-overview.jpg)

### Private sources, explicit publication and real retrieval

Add text, searchable PDF, TXT or Markdown up to 2 MiB; choose document/data sheet/manual/care guide/FAQ/shipping/returns/warranty/brand kind and whole-shop or product scope. Sources store fingerprints/chunks and start private. A customer publication decision is separate and revision-bound. Editing resets public approval, removes old embeddings and rebuilds chunks. Archive/restore retains the deliberate private review boundary. Scanned PDFs need prior OCR.

![A private care guide is reviewed and published for customers](assets/screens/knowledge-publication.gif)

*A source starts private. Publishing it is a separate decision with its own review.*

**Test & use** runs real lexical retrieval with no LLM call or write. It displays exact excerpts, source IDs/fingerprints and audience eligibility. Configured live answers can additionally use Qdrant semantic candidates, checked against current PostgreSQL state. Private Gmail/Analytics evidence informs authorized merchant planning, not public product answers. [Publication and retrieval details](knowledge-workspace.md).

![Evidence test: a question about washing the coat, the product facts, and the care guide and returns policy found for it](assets/screens/knowledge-evidence.jpg)

### AI translations and media jobs

Enable and save a target content language in Settings. A translation job processes bounded product steps, persists progress/drafts and supports resume/cancel. Names, descriptions, SEO and human-readable rich/specification text can be translated; IDs, URLs, units and document structure stay fixed. Review and apply individual/all bounded drafts; concurrent manual changes become conflicts, and repeat apply is idempotent. Results never change live products automatically.

Media generation/edit jobs similarly produce private review drafts. Both paths require available provider capabilities and their independent workers. They validate structure and revisions; they do not certify linguistic accuracy, product truth or image quality. [Translation workflow](international-commerce.md#translate-the-whole-product-catalogue-with-ai) · [Image jobs](settings-media.md).

## Rules, campaigns and Flow Builder

### Saved rules and starter processes

New shops have a main channel, three starter rules and two order/payment note flows. They do not automatically activate marketing discounts or external messages. Rules expose typed conditions with typed configuration, nested AND/OR/NOT/XOR and saved-rule references. Event projection freezes relevant definitions/facts for the admitted execution. A Boolean preview evaluates the actual cart without effects.

The registry binds 108 of 114 catalogued condition types; six unsupported types remain visibly disabled. [Condition inventory and lifecycle](automation.md).

![Rule editor with a cart amount and a nested choice of customer group or shipping country](assets/screens/rule-editor.jpg)

*The rule Free gift wrap applies from a cart of 150, if the customer is a member or the parcel goes to Germany or Austria.*

### Coupons and campaigns

Create translated percent/fixed discounts, coupon codes or automatic campaigns and free-shipping effects. Configure priority, exclusivity, active windows, rule eligibility and global usage caps. Applying the code `TRY10` of the [playground](playground.md) uses actual tax-adjusted totals; concurrent redemption counts use transactional checks. Search/edit/enable/remove definitions through dependency-aware, revision-bound operations. [Campaign semantics](automation.md).

![Campaign Winter weeks with coupon code, 15 percent discount, redemption limit, condition and dates](assets/screens/campaign-editor.jpg)

*The code WINTER15 gives 15 percent from a cart of 100, at most 500 times, between two dates.*

### Branches, actions, delays and execution traces

The Flow canvas builds an acyclic graph of 1–100 steps: condition Yes/No branches, actions, delay and stop. Native actions include customer/order tags, custom fields, attribution, group/status changes, guarded order/payment/delivery transitions, documents and download access. Configured email, installed app actions and AI proposals add external/approval boundaries. Flows also start from what an agreement does, such as an overdue step or a returned rental, but never fulfil or skip an obligation ([what an order still owes](automation.md#what-an-order-still-owes)). Values that belong to one shop are [named inputs](automation.md#values-of-one-shop-named-inputs).

![A flow grows from one note to a condition with an action in its Yes branch](assets/screens/flow-branch-added.gif)

*The flow Order received writes an internal note. The condition checks for an order of a partner boutique, and its Yes branch tags the order.*

Delays up to 30 days persist as scheduled continuations. SQL leases/node receipts survive restarts and refresh current rights before actions. The workspace periodically refreshes actual branch decisions, steps, results and errors. Confirmed effects are not blindly repeated; ambiguous external effects need reconciliation. Events include catalog/order/payment/delivery, knowledge decisions and namespaced app events. [Runtime, actions and limitations](automation.md).

## Settings and international commerce

### Company, brand and channel inheritance

Maintain structured legal/company identity, address, contact, private bank fields, brand text and logo. The scope selector chooses the shared basis or a channel override. Missing/null fields inherit; a string replaces only that field; explicit empty optional values stay empty. Reset restores inheritance. Channel/basis revision checks prevent stale saves and preserve drafts.

Company logos are bounded PNG/JPEG/WebP uploads normalized to PNG and private until linked. Storefront brand/logo/legal notice use an explicit public projection excluding private banking/domestic tax fields. Document issuer uses the order's channel and an immutable snapshot. [Company settings](company-settings.md).

![Company details in the settings: legal name, logo upload and the address in separate fields](assets/screens/company-details.jpg)

*Name and address fields feed documents and the legal page of the storefront.*

### Countries and destination taxes

The geography picker bundles 249 ISO-assigned country entries plus explicitly separate Kosovo, with names/aliases/codes, continents and US subdivisions. Tenant overlays can add validated custom countries/subdivisions. Choose delivery destinations, then provide explicit tax coverage and eligible methods; enabling a country does not invent a zero tax rate.

Tax classes have country rates/fallbacks and prioritized destination rules for subdivisions, exact/prefix/range postcodes, UTC date windows and saved-rule conditions. The resolver uses authoritative pre-tax/pre-discount facts, avoids recursive quote conditions and preserves completed order snapshots. Shipping tax supports highest/proportional allocation. This is merchant configuration, not a live worldwide tax-law service. [International contracts](international-commerce.md).

![Tax settings with two tax classes, two destination rules and the rates of six countries](assets/screens/tax-destination-rules.jpg)

*One rate per delivery country, and two destination rules that take precedence, here for Heligoland and the Canary Islands.*

### Languages, shipping and payment settings

Shop-main and enabled content locales drive product/category/settings/app editors. Custom content locales extend beyond the four interface languages; they do not automatically translate UI vocabulary. Shipping/payment names, country/region labels, tax labels, specifications, SEO and rich content use deliberate field inheritance. Settings contain one selected language instead of duplicate language walls.

Shipping maintains fees, country/rule availability, delivery times and tax allocation; payment maintains manual/simulated/configured provider mode, country/customer eligibility and descriptions. A channel inherits checkout settings until an explicit field-level override. Switching a dirty scope asks for save/discard. Dependency checks protect referenced methods and preserve existing order snapshots. [Shared basis and overrides](settings-media.md).

![Language settings with British English as main language and five enabled content languages](assets/screens/content-languages.jpg)

*British English is the main language of this shop. German, Spanish, French and Dutch are enabled as well.*

![Shipping method Standard delivery with fee, free delivery threshold, delivery time and countries](assets/screens/shipping-methods.jpg)

![Payment method Invoice, confirmed by the shop itself, for business customers with a term of 14 days](assets/screens/payment-methods.jpg)

## Sales channels and connected experiences

### Main storefront and three-step channel creation

A shop's persisted main storefront cannot be deleted or changed to headless. It can be paused/resumed or made private; personal previews allow an authorized merchant to inspect it while public shoppers and agents are denied. Additional storefront/headless channels share its catalog/team but have distinct names, enabled languages, navigation root, selected products and settings overrides. Channel-bound carts cannot be silently reassigned to another channel.

The creation assistant has **Basics → Catalog & languages → Review & create**. It supports searchable product selection and inherited settings; the final review is explicit. Separate SaaS shops have independent data/membership, whereas channels belong to one shop. Unused additional channels have revision/dependency-checked lifecycle operations. **Domains & experiences** displays each owned address, channel assignment and editor link. DNS/certificate provisioning for external domains remains an operator responsibility. [Channel creation](studio-api-and-channels.md#sales-channels) · [Management, domains and previews](channel-management.md).

![Sales channels of a shop: main storefront, a second storefront, a headless app and a point of sale](assets/screens/sales-channels.jpg)

*Four sales channels of one shop. They share catalogue and team, but have their own names and languages.*

![The three steps of a new sales channel: basics, catalogue and languages, review](assets/screens/channel-wizard.gif)

*Atelier Outlet becomes a storefront with three languages and the entire catalogue. **Create sales channel** stands in the last step.*

### Managed Storyfront experiences

Experience onboarding installs the public Storyfront integration in the same transaction as its owned frontend binding. Apps, Storyfronts and the channel connection list show the same domain/channel and open the existing deployment-selected editor. App deactivation is blocked while its frontend dependencies remain. Installation neither copies private code nor publishes a draft.

Original Storyfront runs as a separate service connected to Veyndo's catalogue and native checkout. [Generic connection contract](experience-integration.md) · [What the hosted pilot runs](status.md#hosted-pilot-earlier-release).

### Optional companion catalog publication and checkout transfer

For independently operated companion installations, the Storyfront app connects to an **operator-configured private companion service**. It publishes a bounded catalog snapshot with real SKU mappings, translations and allowed product media, reports job status/counts and opens its configured storefront. Shopper intent transfers through a single-use cart ticket into the authoritative VEYNDO checkout. The ticket expires, is consumed once and rotates the cart token; merchant credentials do not enter the shopper link.

A native install alone does not deploy the private service, generate an AI story release or enable customer account SSO. Provider configuration, consent/tracking, continuous sync and companion ownership remain explicit. [Storyfront integration](storyfront.md).

### Trusted identity, Studio handoff and hosted frontends

A trusted server can verify a merchant, provision an owned empty/fashion shop, use inherited structured inference and bind a public frontend alias to an active channel. Identity assertions are route-bound, short-lived and protected against durable replay. The shared signing key delegates verified identity authority and stays in trusted server runtimes; it is never a browser integration key.

A personal merchant can issue a **one-use 60-second Studio ticket**. Redeeming it rechecks current membership; Studio removes `login_ticket` from the URL before network requests. Normal personal sessions result, without a password/bearer token in a link. Hosted frontend aliases and shop IDs share collision checks; requests resolve authoritative tenant/channel from storage. The public proxy strips cookies/merchant Authorization, disallows redirects and restricts endpoints/body sizes.

These adapters are opt-in and disabled without operator configuration. Trusted inference has a durable 50-call allowance per verified email per UTC day; this is a prototype abuse boundary, not SaaS billing. [Trust contract, routes and configuration](experience-integration.md).

## Apps and App Studio

### Discover, install and inspect

The library has **Installed** and **Discover**, search and categories, status filtering, passive cover/icon metadata and a common detail page. **Discover** lists the bundled apps without connecting an external service; Shop design, Forms inbox and the Migration Assistant are installed from their own screens. Experience-created shops already show Storyfront installed/enabled because the mount transaction owns that installation. Details expose **App details**, **App workspace**, **App data** and **Version & permissions**. Activation is revision-bound and permission checked; an installed app can retain records when disabled.

The bundled catalog is not an external marketplace of arbitrary vetted services. Product Lab and custom packages can be installed from reviewed manifests separately. [Library and package lifecycle](app-library.md).

![The Apps page with the Discover tab: categories, search and apps that can be installed](assets/screens/apps.jpg)

*Three apps are installed here; 17 more are found by category or search.*

### Bundled apps

| App | What it does | Configuration / boundary |
| --- | --- | --- |
| Personalize this product | Product inscription form, Wasm validation, server-calculated taxed surcharge and immutable order configuration | Install/enable its package |
| Shop design and Forms inbox | Page designer of the shop; forms with one private inbox | [Shop design](personal-workspace-and-shop-design.md) |
| PayPal | Native provider configuration/status plus authoritative Orders v2 checkout/capture/refund path | Own Sandbox/Live account; server-held credentials. [Recorded sandbox acceptance](shopware-payments-acceptance.md) belongs to an earlier release |
| Stripe | Cards, wallets and local payment methods, saved cards, subscriptions, disputes and payouts | Own account; [setup and limits](stripe.md) |
| Shopware Payments | Published integration/settings contract with explicit availability status | Official private standalone connector required; not silently substituted with demo payment |
| Storyfront | Managed Experience connections/editor links, or companion catalog publication/status and checkout transfer | Experience mounts install the integration automatically; private rendering, publication and companion setup remain separate |
| Marketplace Studio | Offers, orders and stock mapping for Amazon, eBay and Kaufland | [Limits](marketplaces.md) |
| Google Merchant Center, Meta Commerce Manager, OpenAI Agentic Commerce | Publish the product feed | Merchant account per surface; [product feeds](product-feeds.md) |
| Google Analytics | Consent-gated GA4 storefront events plus acquisition/product reports and private evidence | Configured tracking/OAuth service; measurements disclose thresholds/sampling, not causal uplift |
| Gmail | Read-only label-based support import, initial/history cursor sync and private planning evidence | Configured OAuth service; no attachments or mail-sending capability |
| Slack | Configured channel/order or deliberate Flow notifications with bounded escaped templates | Own service/token/destination; notifications require explicit setup |
| Email delivery | SMTP with verified TLS, Resend or SendGrid, text/HTML/CC/BCC, previews/test mode, four-language order confirmations and durable receipts | Own service/sender/credentials; disabled/test mode initially; provider acceptance differs from inbox delivery |
| Klaviyo, HubSpot, Contentful, Algolia, Vercel | Marketing events, CRM contacts, content import, search index and storefront deployments | Own account; [service integrations](service-integrations.md) |
| Migration Assistant | Imports products, customers and orders from another shop system | [Migration](agentic-migration.md) |

OAuth/token refresh and connector queues live in independent app services with their own encrypted configuration/storage. Imported content is evidence, never an instruction. Disconnect fences/removes its active planning sources. Order-event and equivalent Flow notifications are two distinct paths; intentionally choose one if only one message is wanted. [Connected apps](connected-apps.md) · [Email delivery](email-delivery.md).

![Email Delivery app with SMTP sender, test mode and the choice of automatic mails](assets/screens/email-delivery-app.jpg)

*Example values for an SMTP server. Test mode is on, so no external mail is sent.*

### Guided app starting points

**Developers → App Studio → New app** offers storefront, admin, connected experience, payment connector, shipping connector, ERP/external systems, event/Flow actions, incoming webhook and scheduled automation. Choose placement, translated fields and explicit exposure to create an ordinary editable manifest. A template is a contract starting point, not an implementation of every provider's business logic.

Editor placements include an independent admin module, product-general section/new product submenu, customer/order fields, product-detail surface and storefront page. App data lives in namespaced records in four fixed shared tables with validated same-shop core references; the host binds the currently open product/customer/order. Missing context cannot cause an unfiltered private read. [Assistant types and mounts](app-assistants.md).

![App Studio start page with the form that describes a new app in words](assets/screens/app-studio-start.jpg)

*An app starts with a name and a description of what it should do. Nothing goes to a model before Prepare with AI is pressed.*

### Visual design and typed data models

The palette contains text, forms, grids, cards, inputs, choices, dates, buttons, images, tabs/frames, metrics and charts. Drag/drop onto a snapping raster; resize, select several controls, align/distribute, set tab order and open properties/code-behind. Stacked/grid layouts remain available. Undo/redo edits the same manifest. One content-language selector serves localized view/field text. Public forms are rejected; explicit public reads remain separate from authenticated writes.

![Four steps in App Studio: overview of the placements, one placement open, the elements, the agent panel](assets/screens/app-studio-tour.gif)

*The Product advisor has two placements. **Edit** opens one of them; **Elements** and **Agent** open the panels beside it.*

![The App Studio designer with elements on the left, the form on the canvas and its properties on the right](assets/screens/app-studio-designer.jpg)

*The merchant view of the Product advisor with sample data. The input form is selected, so its title and field labels can be changed.*

Data models include date/time, explicit-currency money, scaled decimals, private images/files, rich text and multiple relations alongside translated/JSON/scalar fields. Shared app record/reference/index tables enforce RLS, scoped relations, recursive validation, uniqueness and quotas. Explicit rename/remove/convert/fill migrations retain bounded recovery snapshots; arbitrary SQL is prohibited. [Manifest/storage contracts](app-platform.md).

![The data model of the Product advisor with its three fields](assets/screens/app-studio-data-models.jpg)

*Its model Care guide keeps a product ID, a title and a text for each care topic.*

### Working preview, immutable versions and app data

F5 runs the current autosaved draft in an actor-private, expiring sandbox without publishing a package. Changes hot-reload actual app records; schema edits reset the private preview. For publication, select a staging sandbox, save an immutable version, inspect changes/digest and approve installation. **Working sandbox preview** runs the actual native renderer with real managed records. For embedded forms, choose a real matching object, save, reopen and inspect persisted data/revision. Package publication and app-data publication are independent.

![The working sandbox preview of the Product advisor with three saved care notes for the Harbor Wool Coat](assets/screens/app-preview-record.jpg)

Code-behind can validate a form, call its allowed gateway action, refresh the view
and display a translated result. Breakpoints pause between bounded instructions.
The sequence below saves a care note for one product in the private preview. Publishing the package is a separate step.

![The sandbox preview before and after a care note is saved](assets/screens/app-preview-sequence.gif)

*The preview starts empty for the chosen product. After saving, the care note is in the table.*

**Edit** on an existing app opens the same canvas for the next compatible version. App Studio Trash supports recoverable project archival; it does not erase installed versions or their records. [App Studio workflow, limits and tests](app-studio.md).

### Rules for the checkout from a description

From a description such as "10 euros off from 10 pieces" App Studio writes a checkout rule as a small TypeScript program. It is built in a locked container without network and runs in the bounded engine of the checkout; frozen examples show what it decides. [Rules and the locked build](app-studio.md#rules-for-the-checkout-written-from-a-description).

### Five reviews before a release

A version made in App Studio goes live only after five separate reviews of exactly this version: architecture, security, behaviour, interface and economics. **Versions & releases** shows each result and starts what is open. [Five reviews](app-studio.md#five-reviews-before-a-release).

### Shared capabilities

**Developers → Shared** offers a checked version of an app, a flow or a business model to the other shops of the installation. You see every field that leaves and decide which values become named inputs. The other shop gets a private copy and releases it after its own tests. There is no public catalogue. [Share a capability](shared-capabilities.md).

### Coding agents, custom services and SDK surfaces

The Coding agent view exports a task/manifest contract with credential placeholders for an authorized external Codex/Claude workflow; it does not launch a CLI or shell. AI generation is optional and produces a reviewed draft. Visual and agent editing share the manifest/version path.

Full apps can own admin modules, product/order panels, storefront pages/home/header/detail/cart/account surfaces, namespaced HTTP aliases, MCP tools, selected planning facts and an independent service/database/model. Product Lab is a runnable example. Custom UI runs in an opaque iframe with a scoped SDK bridge; it receives no merchant bearer token and cannot replace parent DOM. Per-action rights, public reads, MCP exposure and selected planning tools are separate decisions. [Full app platform and SDK](app-platform.md).

External calls have deadlines/payload/admission limits and do not hold a core DB connection. Operator configuration supplies trusted service/UI origins. Canonical signatures, dependency/channel validation, scoped app callback keys and server-enforced surface grants are implemented. A service with source code of its own is built and deployed outside Veyndo.

### App events, schedules and signed webhooks

Apps emit namespaced events and subscribe through durable at-least-once delivery. Receivers deduplicate with stable keys. Flow-enabled actions use the same authorized gateway. Scheduled emit actions support bounded six-field **UTC** schedules, at most eight per app and at most one tick/minute/schedule; SQL prevents duplicate ticks across restarts/replicas. Private stages do not execute them.

Incoming webhook declarations admit bounded typed payloads signed with an operator-held HMAC key, timestamp and stable event ID. Identical repeats return the original receipt; different bytes under one ID fail. Public customer/order references are forbidden. These contracts still require real provider/service implementations. [Schedules/webhook evidence](app-assistants.md#events-cron-and-incoming-webhooks).

### Pure Wasm commerce hooks

Four checked-in B2B purchase policies cover company limit, EUR 100 budget reserve, EUR 50 minimum and EUR 250 single-order cap. Approved WAT is compiled/probed before activation; checkout uses no host imports/WASI/network/filesystem, 10,000 fuel units, 1 MiB memory and a 256 KiB stack. Saved changes refresh stale process caches; traps roll back the purchase. These are alternative policies for one B2B ABI, not arbitrary PHP plugins or a general compiler. [Policy examples and activation](../extensions/README.md).

The personalization app uses its separate generic configuration/cart-contribution ABI to connect customer input, validation, taxed surcharge and order display. It does not gain unrestricted host access from App Studio.

## Workspace access and releases

### Personal membership and precise rights

A personal identity can belong to multiple independent shops with owner/administrator/editor/viewer defaults, roles of its own and fine permissions for catalog, customers, orders, documents, payments, settings, team, apps and knowledge. Invitations, memberships and integration keys cannot delegate beyond the actor's current authority. Every request checks active membership in PostgreSQL. Role/revocation changes apply to later requests across replicas; the final owner is protected.

Invitations expire after 24 hours and are used once. Codes are shared manually; automatic invitation mail is not implemented. A forgotten password is recovered by a mailed link or an identity service, and a second factor protects the account ([account security](account-security.md)). The local instance bootstrap token is privileged setup authority, not a merchant integration credential. Customer, merchant and platform sessions remain distinct. [Access rules](security.md) · [Operations permissions](merchant-operations.md).

![Team members with their roles, below them four standard roles and one role of the shop](assets/screens/team-and-roles.jpg)

*Shipping desk is a role the shop created itself.*

### Expired-session recovery and API/MCP keys

Protected Studio links require sign-in before private content loads. An expired active session presents a blocking reauthentication dialog, preserving drafts and editor context. Only the same account/current membership can resume; failed writes are not replayed. Authorization/provider/network errors are distinguished from authentication expiry.

Create named, hashed, scoped integration keys with **1–90 days** of validity. Eligible personal administrators can explicitly choose no expiry. Keys are shown once and are rechecked against the creator's current membership. The API explorer lists source-derived methods and paths with access metadata; installed app routes are discovered at runtime. Its live tester supports authorized GET and MCP `tools/list`, with a selected scoped key, without replacing Studio identity or exposing operator binary routes. [Sessions and explorer](studio-api-and-channels.md).

![A new integration key with name, lifetime and one selected permission](assets/screens/api-access.jpg)

*An integration key gets a name, a lifetime and only the permissions it needs. Each permission shows a readable name with its technical ID.*

### Private stages and selected publication

A sandbox clones catalog/translations/categories, settings/company, experience state, rules/flows/campaigns/channels, published business models with their offers and capacity pools, app packages, selected public app data/documents and B2B company/unit policies/catalog selections. It excludes live customer accounts/orders, payment attempts/provider keys, observed shopper behavior, private app records and B2B employees/financial decisions. Sandbox inventory is simulated; publishing product content preserves live stock. Unauthenticated access to the private tenant is blocked. Authorized members can run synthetic guest purchases and customer scenarios in a full sandbox; personal read-only previews cannot place orders. External services stay off, except a separate [test service](app-platform.md#service-apps-in-a-sandbox) the operator sets for an app.

**Review changes** compares stage content with its recorded live baseline. Select only the needed units; each names what it cannot go live without, and **Select these too** adds it. App packages and app data are units of their own. Each selected domain requires its own current rights. A release is atomic and holds up to 2,000 changes. What somebody changed in the live shop meanwhile stays; where both changed the same place, the live value stays until you choose. [Clone and release boundary](workbench.md#what-a-sandbox-contains).

### What a release contained

**Release history** in the same view shows past releases: which parts the shop consisted of, what was new, changed or removed, which software ran and what the models on sale needed. A script checks the record independently. [Release manifests](model-digests.md#release-manifests).

![Sequence: changed product text in a sandbox, one change selected, contents of the release](assets/screens/selective-release.gif)

*Only the Harbor Wool Coat is selected, so the other four changes stay in the sandbox. The release history lists the coat as changed.*

### Take a release back

**Take back** in the release history first shows [what would come back, what stays and what waits for you](assets/screens/release-take-back.jpg). Then the shop is what it was before that release, in one step. Orders, payments, stock and agreements stay, and taking back can be taken back. [Take a release back](modular-business-models.md#take-a-release-back).

### Move a shop to another installation

**Settings → Move the shop** takes a running shop to another installation with its open payments, deposits, usage and bookings. People carry one file and four short texts; the two installations need no connection. Until the last step at the source the move can be taken back. [Moving a running shop](managed-hosting.md#moving-a-running-shop-to-another-installation).

## VEYNDO Platform

### Separate operator console and shop directory

The public service hub at **admin.veyndo.ai** links merchant and platform entry points. A platform grant is separate from merchant ownership and the bootstrap token. Operators see a bounded searchable shop directory, staging separately, per-shop team/business/channel/app information and 7/30/90-day statistics. Access is checked on every operator request; platform access does not automatically authorize every merchant Studio.

Metrics distinguish recorded gross order value, simulation and confirmed captures by currency. Captures are not net revenue after refunds/fees. Stored lifetime HTTP requests are not visitors. Daily buckets use the database/UTC calendar. [Metric definitions](platform.md).

![Overview of the operator console with shops, orders, customers, recorded order value and API activity](assets/screens/operator-overview.jpg)

*The shops of one installation with their orders of 30 days. All orders were paid with simulated payments, so confirmed captures stay at zero.*

### Shop creation, addresses and inherited AI

Create an empty/sample shop with an optional existing owner. No shared-password demo customers are created by operator provisioning. Payments start simulated. With configured wildcard routing, shops use `https://SHOP_ID.veyndo.ai`; old public query links retain product/channel/language context. Studio/private stages keep their authenticated origin. DNS/certificates, arbitrary custom domains and billing are separate operator work. **Moving shops** takes in or hands over a running shop ([how a move works](managed-hosting.md#moving-a-running-shop-to-another-installation)).

Global provider configuration has an enabled/default **Ollama/OpenAI/Anthropic** choice, provider models/endpoints and independent image capability/model. Shops inherit it or have an explicit override. Provider keys are write-only and encrypted with the runtime key; they are not returned to the browser. A configured status reports saved configuration, not provider health or a completed inference call. Disabling a provider denies use; there is no silent fallback. [AI and address controls](platform.md).

![Central AI configuration with the default provider and the settings of Ollama, OpenAI and Claude](assets/screens/operator-ai-providers.jpg)

*One AI configuration for every shop. Ollama is the default here; OpenAI and Claude wait for a key.*

### Pause, trash and restore

Pause requires a reason and current revision. It blocks new customer actions/AI/writes and defers queued automation across the shop and its stages; admitted merchant reads and existing payment reconciliation remain available. Already running work may finish. **Move to trash** requires exact shop-ID confirmation and preserves records for recovery.

![Dossier of a shop in the operator console with the controls to pause it or move it to the trash](assets/screens/operator-shop-lifecycle.jpg)

*The dossier of one shop: its size, the lifecycle controls, the business identity and the team.*

Restore reactivates preserved records. Trash is not physical erasure/GDPR purge and does not refund orders, cancel external subscriptions or erase provider obligations. Platform activity records operator changes. [Lifecycle admission](platform.md#shop-lifecycle-and-dossier).

### Actual infrastructure diagnostics

Infrastructure probes PostgreSQL version/size/connections, Qdrant readiness, Rust pool/cache/queue state and measured mean/maximum HTTP timings. Linux cgroups can expose current-process/container CPU/RAM with sufficient samples; unavailable values display a dash. These are current probes, not invented fleet utilization, p99 latency, capacity or guaranteed failover.

![Infrastructure page with the state of PostgreSQL, Qdrant and the Rust process and the API activity per channel](assets/screens/operator-infrastructure.jpg)

*PostgreSQL and Qdrant answer their probes. Container CPU and memory stay empty because this process does not run in a Linux container.*

## Shared APIs, storage and verification

### HTTP, GraphQL, MCP and UCP

Browser shopping, merchant HTTP, [GraphQL](graphql.md) and protocol adapters call shared operations; the [API reference](reference/README.md) lists every route and operation. MCP publishes typed shopping/knowledge/merchant/app tools filtered by current rights; direct invocation is independently authorized. The stdio bridge forwards to the running Core rather than implementing another calculator. The native HTTP MCP subset uses stateless JSON responses and no SSE subscription. UCP's documented checkout adapter shares carts, quotes and order behavior.

The selected `ai.veyndo.app.shopping.b2b_negotiation` extension adds native RFQs,
buyer counterproposals, merchant offers, original-cart acceptance, current purchasing
constraints and separate approval requests to that checkout. Its profile negotiates
software compatibility, never company authority; prices, budget, stock, final order
and Flow events stay with the same native owners. [Versioned contract and working
purchase sequence](b2b-ucp-negotiation.md). This vendor extension does not claim a
ratified upstream commercial-negotiation capability or autonomous bargaining.

A reachable HTTPS endpoint and account-side registration are still required for hosted ChatGPT/Claude clients. A shopper's personal agent signs in through [account linking](personal-agents.md), a program through [OAuth client credentials](oauth-clients.md); an integration key is no replacement for either. [Connection instructions](connectors.md) · [API catalog](studio-api-and-channels.md).

![Agent commerce in Studio: connections for ChatGPT, Claude and MCP, and the calls of agents](assets/screens/agent-commerce.jpg)

*In this local shop no ChatGPT or Claude account is connected; the local bridges for MCP and UCP are ready.*

### Durable state and independent workers

Ordinary **PostgreSQL** is authoritative for products, inventory, orders, users/rights, conversations/proposals, history, app records, relationships, source vectors and durable queues. **Qdrant** is a private rebuildable search index; candidates are hydrated/checked against current tenant, product revision, digest, price and stock. The AGE and pgvector extensions are not used.

Atomic stock/order/idempotency/outbox transactions avoid partial commerce writes. Independent HTTP, memory/outbox, payment, app-event, translation, media and agent roles use SQL leases/receipts. An HTTP-only process needs the appropriate workers for queued effects. Core tables and managed app tables use forced RLS together with scoped application operations and tenant-aware foreign keys. Production must use a non-owner, non-bypass role with strict startup admission; schema-owner local runs are a separate development configuration. Explicit trusted system scope and database administrators remain privileged. [Architecture](architecture.md) · [Storage/migration](managed-hosting.md) · [Isolation](tenant-isolation.md).

### What the verification establishes

The required check on every change covers source and table ownership, component dependencies, the schema order and localization. The daily run adds Rust formatting/lint/tests, property and port-contract tests, store isolation under forced row security, generated HTTP/MCP contract cases, real isolated PostgreSQL/HTTP suites, browser journeys and the Lean proofs with their Rust/Lean differential suite. Formal claims name exact production rules and exclude SQL/provider/browser/whole-system correctness.

Million-product commerce measurements are dated workload-specific observations; they do not establish semantic recall or production capacity. This remains an extensible working prototype with explicit gaps in real PSP certification, full production identity/provider acceptance, automatic relocation/failover and legal compliance. [Testing](testing.md) · [Formal boundary](formal-verification.md) · [Performance](benchmarks.md) · [Current status](status.md).

## Multi-currency shops and channels

Configure a shop currency registry and select offered/default currencies per sales
channel. Customers switch currencies on a server-requoted cart. Merchants choose
automatic saved-rate conversion, exact fixed product/variant prices or durable
bulk generation. Payments, refunds, documents and order history retain original
precision. Revenue reports separate invoice currencies. The same context is
exposed through Store API, MCP and the implemented UCP checkout routes.
[Currency settings, rates, API contract and limits](currencies.md).

## Modular B2B and EDI

Native company units, current employee rights, private catalogs, currency-bound
budgets, separate approval, RFQ negotiation, quick order and repeat lists reuse
the existing checkout, inventory, order, document and Flow owners. A company can also be a
partner that sees its share of each order. The Studio and
customer account use the same API/MCP contracts. [Setup, source owners and precise
B2B comparison](b2b-commerce.md). The independent `extensions/apps/edi/` package owns
bounded EDIFACT/UBL/cXML parsing, mapped private requisition import and immutable
native document export; no Core codec or second ledger. [EDI profiles, deployment
and network/certification limits](edi.md).

## Partial fulfillment and direct carriers

Orders can split physical line quantities into multiple packages without repricing
or decrementing inventory again. Shared HTTP/MCP, current rights, revision checks,
customer package visibility and Flow events use the existing native order owner.
Package-specific delivery notes and immutable private carrier PDFs use the native
receipt store. A provider-neutral shipping assistant declares the same native
job/callback contract; no shipping provider is bundled or configured.
[Shipping workflows and limits](shipping-workflows.md).

## 3D product media

Upload self-contained GLB models, preview them in Studio and bind native product variants to their own geometry or an embedded material. Shoppers rotate and zoom inside the normal gallery, with the selected SKU retaining its native price, stock and checkout. [Setup, model contract and sandbox publication](product-3d-models.md).

## App services without a Veyndo server

Parts of the app platform also run as independent Rust services with HTTP, MCP and JavaScript
access, their own database login and an OAuth identity provider of yours.

| You want to | Service |
| --- | --- |
| Try price, shipping, discount and validation examples without any effect | [App Runtime](app-runtime-service.md) |
| Read the records of installed private apps | [App Data reader](app-data-service.md) |
| Change app records with approval, state rules and history | [App Data writes](app-data-writes.md) |
| Inspect, cancel, retry or resolve app jobs | [App job supervision](app-job-supervision-service.md) |
| Review and install app packages | [App installation](app-package-installation-service.md) |
| Read and update the settings of an app, secrets encrypted | [App settings](app-settings-service.md) |

## Keep the guide current

For a feature change, update its section and detailed guide, [retake the picture](documentation-site.md#retake-the-pictures) of a changed screen and correct the sentence beside it. Keep provider configuration, local contract tests and observed external results distinguishable. Dated evidence keeps its own pictures. Main-branch Pages builds render these Markdown sources and copy the media automatically. [Documentation publishing](documentation-site.md).
