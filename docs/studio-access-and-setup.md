# Studio setup, roles and safe delegation

VEYNDO uses the same tenant and permission owners for Studio, HTTP, MCP, API
keys, app callbacks and background Flow execution. A hidden menu is a convenience;
it is never the security boundary.

## Browser walkthroughs

The pictures on this page show a fictional shop. Guides with more pictures of these screens:
[set up your business](shop-setup.md), [sales channels](channel-management.md),
[App Studio](app-studio.md) and [company purchasing](b2b-commerce.md).

A personal account can create additional shops with **Create shop** in **Team & access**.
There is no limit on the number of shops per account.

## Create POS and marketplace channels

Open **Sales channels → Create sales channel**. The first step contains the name,
visibility and type-specific settings; the second selects languages and catalogue;
the third reviews the configuration before the versioned save.

![First step of a new sales channel with the choice of storefront, headless API, point of sale or marketplace](assets/screens/channel-wizard-type.jpg)

*The first step asks where you want to sell and for the name of the channel.*

New channels start in the shop's **main content language**, independently of the
Studio interface language. Missing names, POS countries, languages and catalogue
selections receive field errors. A name entered in another language does not
silently satisfy a missing main-language name. Existing channels retain the shared
translation editor and inheritance. The same backend validates creation, edits,
MCP writes and selected publication.

## Find marketplaces and B2B

Open **Marketplaces** to connect seller accounts, manage their product offers
and review incoming orders. The menu opens the marketplace workspace for the
installed app. It appears when the current role has access to that workspace.

**B2B** appears when company purchasing is enabled in **Settings → Company
purchasing** and the current role can read it. The menu contains **Companies**, **B2B quotes**
when quotes are enabled and permitted, and the **EDI workspace** when EDI is
enabled and the app is installed. Marketplace offers and order imports belong
to the marketplace account that supplied them.

## Return from an app example

**Back to overview** returns to App Studio's assistants and app library. The App
Studio tab also returns there. Neither action deletes the current versioned or
autosaved draft. Close the assistant to continue the draft, or open an existing
version. Private previews are closed when leaving the designer.

## Reusable team roles

Open **Team & access → Roles**. Every shop receives Owner, Admin, Editor and
Viewer definitions. Create a named role, select searchable permissions, then assign
it to members or invitations. Every option displays a translated label alongside
its technical scope, including API-key and App Studio action selectors.

![Team members with their roles, below them four standard roles and one role of the shop](assets/screens/team-and-roles.jpg)

*Three team members, the four standard roles and Shipping desk, a role of this shop.*

- Roles are persisted per tenant, revisioned and audited through entity history.
  Restoring a role creates a new revision and repeats current delegation checks.
- Owner authority is reserved and immutable. The last active owner cannot be
  demoted. Other standard roles may be edited or paused; only unused custom roles
  may be deleted after dependency inspection and confirmation.
- Member overrides replace the role's permissions; selecting inheritance uses its
  current definition. Changing a role affects inherited grants, not independent
  explicit overrides. A paused role blocks its memberships even with overrides.
- No delegate may grant, retain on reassignment, or reactivate permissions they
  do not currently hold. Owner assignment additionally requires current ownership.
  Delegation and invitation acceptance serialize with role/member edits on the
  same tenant lifecycle lock and recheck the current actor.
- Broad settings, catalogue and app/team grants include the narrower scopes of their
  area. Separate channel, automation, developer, environment, knowledge, overview and
  app-read scopes support narrower roles. The authoritative
  list comes from `/api/auth/access`; platform-operator credentials stay separate.
- Integration keys intersect their explicit scopes with the creator's current
  active membership and role on each request. Editing a role never expands a key's
  original scope. Queued flows and callbacks rehydrate current grants.
- A role says what someone may open and do. How much money a person or an agent may bind
  in an agreement is set under [Mandates & budgets](kernel-authority.md).

Studio filters navigation, direct workspace admission and initial data loading. The
first sidebar group also follows the business models the shop runs; it never shows an
entry the current rights do not open.
It refreshes rights on focus and periodically, discarding old views when grants
change. Normal same-user session renewal preserves drafts through the login
overlay; rights changes reload the affected workspace. Servers still check every
request immediately, regardless of an old browser view.

## Personal data and shared reads

Customer records, addresses, full orders, order/customer history and document
PDFs require `customers.pii` as well as their domain scope. An order-reading scope
alone can authorize aggregate overview facts without authorizing customer data.
App callbacks retain explicit non-PII order/customer projections; full records still
require separately declared and approved PII consent plus current creator rights.
Merchant conversations/planning require `assistant.use`, `catalog.read`,
`orders.read` and `knowledge.read`, since their shared context combines these
sources. App actions retain their additional current permissions.

Flow status and cleaned node/action summaries are readable with
`automation.read`. Arbitrary stored app/AI outputs can contain data from any
domain; full raw results are conservatively restricted to actors holding all
registered scopes. Staging diffs filter actual records by domain rights; arbitrary
app records additionally require PII access. These are explicit access rules, not
a claim that every arbitrary third-party payload has been classified.

## Configure B2B centrally

Open **Settings → Company purchasing** to activate or pause company purchasing, quotes,
approvals, repeat-order lists, quick order, EDI intake and private catalogues.
The switches are typed fields in the existing versioned commerce settings,
using the existing audit and outbox. They are shop-wide security policy and cannot
be relaxed through a sales-channel override. A shop that never saved them has every
switch on.

![Company purchasing settings with one main switch and six tools for business customers](assets/screens/company-purchasing-settings.jpg)

*Enable B2B purchasing is the main switch. Each of the six tools has its own switch.*

Disabling a feature rejects its native HTTP/MCP/UCP/buyer operation. It never
waives an existing approval threshold or budget to allow a purchase. Configure
financial policy explicitly on purchasing units. Existing stored companies and
policies remain inspectable and editable while purchasing is paused.

**B2B → Companies** shows the available modules and links to settings.
**New company** uses one dialog: main-language name, VAT identifier and optional
existing customer. One native `b2b.company.create` transaction creates the company,
first purchasing unit and optional employee relationship; a foreign/invalid
customer rolls everything back. Customer linking requires the relevant customer
read/write and PII scopes. The searchable picker is debounced and returns at most
20 registered customers through indexed tenant-scoped SQL, with no passwords or
addresses. Guest purchases are not registered employee identities.

Catalog readers can search products, open details and inspect descriptions without
being offered product/category creation, uploads or active save controls. Installed
app slots retain their own granted capabilities; they do not inherit catalog writes.

## Owners and verification

| Responsibility | Source |
| --- | --- |
| Persisted roles, current grants, history/FKs/RLS | `components/identity/migrations/0001-baseline.sql`, `src/auth/roles.rs` |
| Session/key identity and delegation | `components/identity/src/store/identity.sql`, `components/identity/src/domain/permissions.rs`, `components/identity/src/http/{members,invitations,access}.rs` |
| UI navigation and refreshed grants | `frontend/src/admin/shell/permissions.ts`, `useStudioPermissions.ts` |
| Shared permission labels and role editor | `components/identity/ui/admin/team/` |
| Channel wizard field validation | `components/marketing/ui/admin/channels/ChannelEditor.tsx` |
| Native B2B configuration/onboarding | `components/b2b/src/service/commands.rs` (feature switches through the revisioned settings writer), `components/b2b/src/service/onboarding.rs` |
| Bounded customer picker/search | `src/operations/customer_lookup.rs`, `components/customers/migrations/0001-baseline.sql` |
| Real concurrent delegation/privacy/MCP checks | `scripts/workspace_roles.py`, `scripts/testing/role_races.py` |
| Shared access and setup UI regressions | `frontend/tests/unit/workspace-roles.test.tsx`, channel, B2B, App Studio and Studio workspace suites |

Run the affected database suites through `scripts/verify_integration.py --only
users workspace_roles merchant_operations tenant_isolation automation
channel_management b2b b2b_ucp pos staging`. The harness creates its own disposable
PostgreSQL database and uses synthetic people, local providers and simulated
payments. Frontend tests cover visible behavior and denied navigation. Formal
contracts cover their documented pure decision slice, not the whole SQL/UI system.
