# Ask Veyndo: help on your website and in Studio

A customer describes what they are looking for and gets a selection of real
products. You and your team ask for help next to the screen you are working on.
Both use the current data of your business, and neither changes anything until a person
submits or approves it.

## Try it

**As a shopper** (needs a configured model):

1. Open the storefront and find **Ask Veyndo**.
2. Pick a starter for a budget, a gift or a comparison, or type your own
   request. A starter only fills the input.
3. Submit. You get product cards with the catalog's images, descriptions,
   stock and current prices.
4. Remove suggestions or restore the selection. This does not touch the basket.
5. Open a product to choose a variant, then use the normal basket and checkout.

![Home page of the Nord Atelier storefront with a wool coat, a link to the collection and the Ask Veyndo field](assets/screens/storefront.jpg)

*The storefront of a fictional fashion shop. The Ask Veyndo field stands below the opening.*

**As a merchant:**

1. Open any workspace in Studio and choose **Ask Veyndo** in the header.
2. A sidebar opens beside your screen. It names the workspace, the area and the
   selected record. Type your question, or let the sidebar prefill one about this screen.
3. Submit it. The answer arrives in the conversation, and a change
   arrives as a proposal you review.

Opening help keeps an unsaved product editor intact. A suggestion does not call
a model or apply a change until you submit or approve it.

The rest of this page says how these two entries are built and tested. What the
merchant assistant can do is described in [the AI workspace](agentic-workspace.md), the
shop editor in [personal workspace and shop design](personal-workspace-and-shop-design.md).

## Studio

`frontend/src/admin/shell/StudioHeader.tsx` shows **Ask Veyndo** on every workspace. `components/intelligence/ui/admin/assistant/WorkspaceCopilot.tsx` is the sidebar beside the current screen. It shows the same conversation, composer and proposals as the full Assistant view. The workspace or environment, the area and the selected record go into the editable question. Product list entries use the same entity navigation as orders and customers, so deep links and back navigation work.

The question describes the screen; it grants no permission and does not include unsaved field contents. The server checks authorization and shop scope. The sidebar is not modal: the editor beside it stays usable. Escape closes it when no dialog is open and returns the focus to the button. It also closes when the session expires and before the provider settings open.

```mermaid
flowchart LR
  Screen[Product / order / customer / settings] --> Context[Workspace and selected reference]
  Context --> Draft[Editable question]
  Draft --> Submit[Explicit submission]
  Submit --> Chat[Scoped agent API]
  Chat --> Evidence[Answer and stored evidence]
  Chat --> Proposal[Reviewable proposal]
  Proposal --> Approve[Permission-checked apply]
  Approve --> Result[Refreshed shop data]
```

The sidebar is one way into the same assistant; it does not give every module an agent of its own.

![Ask Veyndo beside the shop knowledge overview](assets/screens/assistant-in-shop-knowledge.jpg)

*The sidebar beside Shop intelligence names the workspace and the area. The question is typed and not sent yet.*

## Standard storefront and customer account

`frontend/src/storefront/shell/ConciergeView.tsx` offers catalogue-grounded discovery with budget, gift and comparison question starters. A starter only fills the input. Explicit submission uses `/api/concierge` with shop, language and cart context. Recommendations appear as an editable visual selection of native product cards: actual catalogue images, descriptions, stock and current currency prices. Remove individual suggestions or restore the selection; these controls do not add or remove basket items. Open the native detail page to select variants or app configuration before using the normal basket and checkout. The edited selection survives detail/back navigation within the current buyer, shop, channel, language, country and currency context. A context change hides the previous answer and fences pending results/errors. IDs outside the currently loaded catalogue page remain safe detail links without invented facts. Model prose is a separate, untrusted explanation. Questions about one product use the [product question](cognitive-commerce.md#public-answers-and-concurrent-source-changes).

A [dated record](evidence/customer-scenarios-2026-10-22.md) shows such a selection on an earlier release.

`useStorefrontAnchors.ts` restores section scrolling after SPA rendering, including browser history and reduced-motion handling. Store branding, legal content and product routes belong to the selected shop/channel. Long brand names wrap without colliding with currency/language or basket controls.

The account has separate sign-in and registration forms and the views overview, orders, addresses, downloads, profile, security and [personal agents](personal-agents.md). Employees of a company also see its purchasing, partners their portal. The overview shows orders, subscriptions and saved payment methods, and in a shop with a business model also rentals, booked times, access, usage and contracts. The orientation panel explains what the account contains. Native dialogs provide scroll containment and focus restoration. Purchase screens show status, immutable addresses, delivery/tracking, authenticated documents and paid download entitlements.

## Styling, localization and verification

- `frontend/src/storefront/styles/storefront-polish.css` owns the shared storefront presentation. Load it at the composition root after base and feature styles, not as a side effect of a state hook.
- `frontend/src/storefront/styles/experience-polish.css` owns discovery/assistant interaction surfaces. `components/customers/ui/storefront/account/account-polish.css` owns account orientation and refinements. `frontend/src/admin/styles/workspace-copilot.css` inherits Studio theme tokens.
- The vocabulary is typed in `frontend/src/shared/i18n/experience-ui-i18n.ts`, with EN/DE/FR/ES entries and identical interpolation keys.
- `workspace-copilot.test.tsx` verifies staging/reference prompts, preserved edits, focus, provider settings and expiration without model calls. `experience-discovery.test.tsx` verifies four-language starters, explicit scoped submission, SPA scrolling, retained shortlist edits and stale success/error rejection. `concierge-selection.test.tsx` covers native prices/images, duplicate IDs, removal/restore and missing-page products without basket mutations.
- Account component suites cover login/registration, order details, receipts/downloads, safe links, address defaults and expiration. `scripts/customer_accounts.py` exercises the real database.

No external model call or financial charge is needed to verify layout and question preparation.

## Clear actions and connected account setup

Studio keeps its generic button reset at low CSS specificity. Feature buttons,
list filters, column controls and selected states retain their own styling even
when their shared stylesheet loads before the Studio shell.

**Team & access → Create shop** is a visible heading action. Its inline form
suggests an editable identifier from the shop name, validates the native identifier
format, retains entered values on rejection and submits to `/api/workspaces`
with the interface language, in which the new shop starts.
Successful creation shows the shop name and an
explicit **Open shop** action. A duplicate identifier comes with localized advice.

Invitation roles wait for the current role definitions and default to the active
Viewer role. If that role is unavailable, the user must choose an allowed role;
loading options never silently selects Administrator. The server
checks every invitation. Team and developer screens reuse one `IntegrationKeys`
component with the same current rights, lifetime options, agent budgets, one-time
secret handling and revoke confirmation.

The focused `team-workspace`, `api-console`, `workspace-roles` and
`visual-workspace` frontend tests cover these screens.
