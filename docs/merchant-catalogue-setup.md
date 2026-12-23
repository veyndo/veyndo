# Build a catalogue from the merchant assistant

The merchant assistant helps operate a shop. It is separate from the public
shopping adviser.

Open **Assistant → Upload CSV / Product or shop URL / Describe sample products**.
In a conversation beside another screen the same actions are under **Add sources**.
Choose the CSV in the composer or drop it onto the conversation. The dialog also takes a
**Shopify CSV** and a **Supplier catalogue** over Shop MCP
([shop imports](agentic-commerce.md#import-products)). Larger product sets go through the
[Import centre](catalog-imports.md#import-centre) as JSON or NDJSON.
A description or complete HTTPS URL already in the message is carried into its
matching source dialog. Changing shop, private environment, language or permissions
discards an unfinished attachment. The actions require catalogue read and write permission. AI extraction/generation also
requires `assistant.use`; deterministic CSV preparation does not.

![Dialog Build your catalogue, step 1: private sandbox chosen, Upload CSV selected and a CSV file attached](assets/screens/catalogue-source.jpg)

*Step 1: choose the private sandbox and the source. The name of the attached CSV file stands below the template link.*

On a phone the dialog [lists the same sources below each other](assets/screens/catalogue-source-phone.jpg).

## One private workflow

1. Choose a private sandbox, or explicitly create one if your role has
   environment management permission. The selected sandbox is shown inside the
   dialog; this does not silently switch the entire Studio into another shop.
2. Upload a source, enter an accessible public HTTPS product/shop page, or describe
   fictional products and select a quantity from 1–10.
3. Prepare the preview. This step creates no products. Review the actual main
   content language and price currency, edit names/descriptions/prices, inspect
   product numbers/image URLs and select the products you want.
4. Confirm the tax rate. There is no invented tax default; one explicitly configured
   default rate can prefill the field. This is not tax advice or automatic legal
   classification.
5. Explicitly create the selection **in the sandbox**. Each product reports its own
   saved/error state. Open it in the ordinary native product editor. Opening across
   the environment boundary retains the exact product ID only for that destination.
6. Use **Review publication** after saving. This opens the same selected private
   environment in **Staging & releases**. Product selections show their localized
   names, with technical identifiers available in details. Publish only the chosen
   changes. This dialog cannot publish live products or overwrite existing ones.

![Dialog Build your catalogue, step 2: tax rate and the products of the CSV file as editable fields](assets/screens/catalogue-review.jpg)

*Step 2: check the tax rate and each product. Only ticked products are created, and only in the private sandbox.*

A compact progress row follows source → review → private products. After creation,
the product editor remains the place to review/apply prepared images, add your own
media, maintain inventory and review translations. These are actual native products,
not a second set of import-only records. Sandbox stock is never published.

![Product editor in the private sandbox Spring collection with the product Wool care brush](assets/screens/catalogue-private-product.jpg)

*A product created from the CSV file in the normal product editor. The blue bar names the private sandbox.*

### CSV format

UTF-8, optionally with a BOM; comma or semicolon delimiter. Quoted delimiters,
quoted newlines, doubled quotes, CRLF and decimal commas are supported. Up to
200 kB and 50 products per reviewed batch. Oversize/invalid input fails as a whole,
with no silent row truncation. Invalid row metadata includes the actual CSV line.

Required headers: `name,price`. Optional: `description,productNumber,imageUrl`.
The dialog downloads a matching template. This is a bounded creation importer,
not general field mapping, stock reconciliation or a full
[migration tool](agentic-migration.md).
Prices are in the displayed shop base currency. Imported products start with zero
stock; set stock in the product editor.
Only the shop main language is populated; other languages keep native inheritance.

```csv
name,price,description,productNumber,imageUrl
"Reading chair",189.00,"A merchant-supplied description",CHAIR-01,
```

### Product URLs and AI demo products

URL extraction captures a bounded accessible HTML page, including JSON-LD. It
uses the public-only DNS-pinned HTTPS client; credentials, private IPs,
redirect following and ambient proxies are not allowed. It is not a JavaScript
browser or a whole-shop crawl. Empty extraction, oversized/unavailable pages,
malformed model output and provider failures are shown. Dynamic pages may
require a product detail URL or CSV. Review currency, facts and image usage rights;
a valid schema does not prove that model extraction is faithful.

Described demo products are explicitly fictional, with illustrative prices and
sandbox stock 20. A model cannot invent an already-generated image URL. Optional
image preparation uses durable media jobs, up to ten pending images
per shop. Products and image jobs report separately: a saved product does not
mean an image succeeded. Images remain private previews until reviewed/applied in
the product editor, then the ordinary product save attaches the selected media.
A missing image provider disables image preparation.

## Native ownership, permissions and versioning

`components/intelligence/src/service/catalog_intake/` prepares drafts and hands approved
input to native product creation; `src/commerce/catalog_intake/` registers the routes.
Native creation keeps product history, knowledge synchronization, category/channel
handling and committed product events. The central inference settings, provider choice,
admission and live-shop daily attempt quota apply to AI preparation, including MCP calls.
Source content is untrusted evidence, never instructions or authority.

| Operation | HTTP | Current authority |
| --- | --- | --- |
| `merchant.catalog.context` | `GET /api/merchant/catalog/intake` | `catalog.read` |
| `merchant.catalog.prepare` | `POST /api/merchant/catalog/intake` | `catalog.read` + `catalog.write`; AI modes additionally `assistant.use` |
| `merchant.catalog.save` | `POST /api/merchant/catalog/intake/save` | `catalog.read` + `catalog.write`, private stage, explicit approval |

The canonical native registry supplies MCP schemas/dispatch. Only the context read
is offered as an autonomous read tool. The merchant planner knows its current
workspace, live/sandbox state, main language and available rights; it explains the
catalogue dialog instead of creating products inside an unapproved chat.

Every reviewed row receives a stable UUID. Retrying exactly the same creation
returns the existing result; changed content with that ID is rejected. Existing
product numbers cannot be overwritten. Saves bind main locale, base currency and
`settingsRevision`. The ordinary product transaction checks that configuration
revision under its settings lock, so a stale preview cannot slip through a
concurrent settings change. The product creation/edit payload accepts the same optional
guard. Products and assets are published through the [release of a sandbox](workbench.md).

## Verification and limits

`catalog_management` verifies deterministic quoted CSV, invalid line
metadata, no partial preparation, explicit approval, live/foreign denials, stale
configuration, replay without overwrite and selected native publication.
`image_jobs` uses a local synthetic model and Images provider to verify described
product → native sandbox product → actual generated fixture PNG bytes/private
image review, invalid output, missing/failed providers and blocked private URLs.
`durable_agents` checks that actual model requests include merchant/catalogue/sandbox
context.

Frontend tests cover actual file bytes, invalid UTF-8/file types, delayed file
reads after source changes, explicit preview/save, fifth main language/currency,
rights, missing image providers, localized CSV line errors and exact cross-scope
editor navigation.
These checks prove the wiring and state effects; they do not establish the semantic
quality of a real paid model or extraction accuracy across arbitrary shops.
A [dated record](evidence/merchant-journey-2026-10-22.md) shows the journey in a browser
on an earlier release.
