# Modular B2B commerce

**Studio setup and access:** [Channel wizard fixes, reusable roles, current grants, central B2B configuration and guided company creation](studio-access-and-setup.md).

VEYNDO supports company purchasing on the same catalog, currency calculation,
cart, inventory transaction, payment-provider contract, order and document owners
used by B2C and POS. A company is inside one merchant tenant. A sales channel is a
shared selling context; an unrelated SaaS merchant remains a separate tenant.

**UCP buyers:** [Discoverable offer negotiation](b2b-ucp-negotiation.md) connects the same RFQs, merchant inbox and purchasing approvals to UCP checkout. This is a versioned VEYNDO extension, not an official UCP price-negotiation capability.

## Enter company purchasing as a buyer

Choose **Business account** in the standard storefront. It opens the existing
customer account at company purchasing. If unsigned, sign in with your own
customer account first; the dialog retains the destination after authentication.
An existing session is reused. **My account** still opens the ordinary overview.

The entry does not log into a shared demonstration account, assign a company,
select a unit or change prices. Merchants link the customer's existing identity
to purchasing units under **Companies & purchasing → Customers & employees**.
Without a current assignment the portal explains that company access must first
be enabled. Unit selection, RFQs, approval, budgets and purchases continue through
the same authorized native operations described below.

## Build only the modules a buyer needs

Company purchasing is on by default. **Settings → Company purchasing** switches it off, or only quotes,
approvals, lists, quick order, EDI or private catalogs; limits and approvals of existing units keep applying.

| Module | Configuration / actual behavior |
| --- | --- |
| Organization | Companies, VAT/external IDs, purchasing-unit hierarchy and cost centers. Names use one content-language editor and shop-main-language inheritance. |
| Employees | Assign existing customer identities to units, enable/pause access, choose buying/approval/list/RFQ/unit-order rights and an individual approval threshold. |
| Budgets | Optional unit budget in exact minor currency units, UTC week/month/quarter/year period and unit currency. The budget is a [mandate of the kernel](kernel-authority.md#limits-for-purchases) that people and their agents share. Parallel orders serialize against the same unit; retries count once. |
| Approval | Optional unit and/or employee threshold. Another currently authorized employee approves the exact cart, prices, methods and current policy. Changes invalidate it; self-approval is denied. |
| Catalog | Optional private product selection, searched/paged by native SQL before results leave the server. Parent selection admits native variants; the cart rechecks selection. |
| Checkout policy | Optional required purchase-order reference and allowed shipping/payment methods, selected by their translated native names. Native destination rules still apply. |
| Payment term | Optional days a company pays in, in place of the days of the payment methods that have a term. 0 means due with the order. See [payment terms](checkout.md#payment-terms). |
| Buying tools | SKU/quantity quick order, private or unit-shared repeat-order lists. A list saved from a cart keeps an offer as an offer and orders it whole, in the version on sale at that time; an offer that is booked for a time or no longer sold is refused with the reason. Shared reading does not authorize overwriting another buyer's list. |
| Quotes | Request an offer on a current company cart, exchange messages, let the merchant offer integer unit prices and an expiry, accept on the original buyer/cart, release or reject. Native tax, stock, methods and approval still apply. |
| Company history | Explicit unit-wide order permission, shared customer order details, native status/tracking projections and already-issued receipt PDFs. No matching by email. |
| Extensions | Private company/unit admin sections, a read-only authenticated buyer slot, native core references, scoped callbacks, Flow events and MCP commands. |

### Try it

1. Sign in to Studio with `b2b.manage`, `customers.write` and the necessary PII/catalog rights. Open **B2B → Companies**, choose **New company** and enter the name in the shop's main language.
2. The guided create dialog creates the first purchasing unit atomically, with an optional existing customer. Open that unit, or add another purchasing unit. Choose its currency, cost center and optional budget/approval threshold. Amount inputs explicitly use minor units: `100000` is EUR 1,000.00, not EUR 100,000.
3. Assign two existing customers: a buyer and a different approver. Keep independent rights explicit. Pause access instead of deleting historical identities.
4. Sign in as the buyer in the storefront. Open **Account → Company purchasing**, select the unit and enter a purchase-order reference. Add products, use SKU lines or a saved list.
5. Optionally request an offer; the merchant negotiates it under **B2B → B2B quotes**. For purchase approval, open the native checkout and first review addresses, delivery, payment and total. Then use **Request purchase approval** inside checkout. A different approver reviews the unit inbox and confirms the exact current quote.
6. Use **Refresh** in checkout to read the confirmed approval without changing the cart revision, then place the order. Changed items, price, methods or policy require another review and approval. A pending approval or exceeded budget disables purchase, including direct form submission. The resulting order stores the company/unit/PO and consumes the approval/offer and budget atomically. Generate an invoice in the existing order detail; permitted unit colleagues can open the same PDF.

```mermaid
flowchart LR
  Studio[Studio company policies] --> Membership[Current unit and employee grants]
  Account[Authenticated buyer account] --> Cart[Native company cart]
  EDI[Independent EDI app] --> List[Mapped private purchasing list]
  List --> Cart
  Membership --> Cart
  Cart --> Offer[Optional original-cart quote]
  Offer --> Approval[Optional separate approver]
  Cart --> Approval
  Approval --> Checkout[Shared currency / tax / stock / checkout]
  Checkout --> Order[One immutable native order]
  Order --> Budget[Same-transaction spending allocation]
  Order --> Receipt[Existing invoice and PDF owner]
  Order --> Outbox[Existing outbox / Flow / apps / MCP]
```

### What stays after a reload

Reopening the account keeps the selected unit and purchase-order reference. A confirmed approval survives a
refresh of the checkout; a changed price or revision invalidates it.

Captures of an earlier release with synthetic data:

- [Archived capture from the preceding release: Native company and purchasing-unit workspace](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-company-20261012.png)
- [Archived capture from the preceding release: Buyer account reuses the native cart, budget and purchasing policy](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-buyer-20261012.png)
- [Archived capture from the preceding release: The same account at 390 × 844 without horizontal overflow](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-buyer-mobile-20261012.png)
- [Archived capture from the preceding release: Independent approval confirmed inside the reviewed checkout](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-checkout-approved-20261012.png)
- [Archived capture from the preceding release: Actual local order completion persisted after reload](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-purchase-completed-20261012.png)
- [Archived capture from the preceding release: Public company and unit configuration after reload](https://github.com/sthamann/veyndo/blob/ced4a3887086e8c6a943d774a78bc8cca5deb5dd/docs/assets/showcase/b2b-public-unit-20261012.png)

## HTTP, MCP and app integration

Merchant commands use `POST /api/b2b/{operation}`. Buyer commands use
`POST /store-api/b2b/{operation}` with the current customer token and, for cart
operations, `sw-context-token`. MCP discovers the same `b2b.*` capabilities;
calling a tool never substitutes for a current customer identity or merchant right.
`b2b.configuration` projects only the shared main/content languages, enabled
currencies and method names; it does not disclose provider credentials.

Examples: `company.save`, `unit.save`, `member.save`, `catalog.save`, `contexts`,
`select`, `quick-order`, `list.save`, `list.apply`, `approval.request`,
`approval.decide`, `quote.request`, `quote.offer`, `quote.accept`, `unit.orders`.
Writes require expected revisions. Errors retain current state; clients must reload
and review a conflicting edit instead of force-overwriting it.

Apps can reference `b2bCompany` / `b2bUnit` through native tenant composite foreign
keys and mount `admin.b2b.company`, `admin.b2b.unit` or `account.b2b`. The buyer
slot is read-only; editable employee administration remains a merchant operation.
The EDI app uses the approved `b2b_requisition` callback to create a private buyer
list, never to impersonate a buyer and purchase automatically.

Events include `b2b.organization_changed`, `b2b.employee_changed`,
`b2b.catalog_changed`, `b2b.list_changed`, `b2b.approval_requested`,
`b2b.approval_decided`, `b2b.purchase_completed`, `b2b.quote_requested`,
`b2b.quote_changed`, `b2b.quote_selected`. Flow actions use the existing dispatcher.
App subscriptions require `events:b2b.*` (or an exact event) and `b2b.read`;
the app projection strips customer identity, addresses and private quote/cart tokens.

### Companies as partners

When a payment is divided, each share names a party. Enter the ID of a company as the
partner, and its employees with the right **Partner payouts** (`payouts`) find the
share under **Account → Partner portal**: the order number and its day, what the share is for when an order gives them several, the amount, what
refunds took back, whether it was paid out, what has to be paid back when a refund came
after the payout, what came back already and what a payout was less because of it. They see neither the order nor its buyer, its total or the shares of others.

`GET /store-api/account/commerce?company=<ID>` returns both portals: the records of the
company's orders as far as the employee's seat reaches, and `shares` with the `payouts`
right. Someone who does not belong to the company gets `403`. Without `company` the answer
holds the records of the person's own orders.

### Company purchases in the commerce kernel

An order placed in a company context belongs to the company: its agreement names
`principal:company:<company ID>`, whoever of the employees ordered. An employee
reaches the agreements of orders they placed for the company, and with
`companyOrders` those of their unit. Someone who has left the company reaches none.
Under **Account → Company purchasing** the same rule decides which rentals, deposits, access
rights, usage and contracts an employee sees, and which published offers they buy for the
unit.
A direct `commit_agreement` for the company needs `buy` and a unit without budget,
approval threshold below the total, purchase order, private catalogue or method
restriction; every other purchase goes through the company cart. The kernel record
of a direct commit names the company, not the employee.

## Compared with established B2B suites

[Shopware B2B Components](https://docs.shopware.com/en/shopware-6-en/commercial-features/b2b-components)
and [commercetools Associate APIs](https://docs.commercetools.com/api/associates-overview)
are useful references for organization, employee and purchase authorization.
This is an independently implemented native slice, not copied proprietary code
or a claim of one-to-one equivalence. VEYNDO implements organization units,
explicit employee permissions, quick orders, repeat lists, quote negotiation,
threshold approvals and unit budgets in the connected path described above.

Still open: delegated buyer-managed employee invitations, sequential/multi-level
approval chains, aggregate parent budgets, negotiated contract catalogs,
credit limits and dunning, customer-company addresses, PunchOut,
buyer-specific bulk import wizards, and partner-specific EDI/network certification.
Parent hierarchy organizes units; it does not imply role inheritance.
Budgets measure placed orders (including pending payment), not financial settlement.
An order that is cancelled, runs out of time to pay or is withdrawn as a whole gives its amount back once;
a partial return or a refund does not. Currency/period changes
are denied while purchases count, preventing edits from erasing spending.

## Evidence and limits

The registered `b2b` suite uses actual HTTP/PostgreSQL, synthetic customers and
simulated payments. It checks foreign/self denial, stale approvals and quote offers,
parallel budget contention, private search/detail/cart scope, unit-cycle races,
revocation, current MCP schemas and existing unit receipt PDF access. EDI's own
suite additionally checks import → private list → native checkout and immutable
outbound documents after a gateway restart. No real partner transport is implied.

Two extracted production policies have Lean properties: no budget admission above
the remaining balance, and no unauthorized/self/stale approval admission. The
surrounding database, async code, provider APIs and UI are tested, not formally proved.
See [EDI](edi.md), [source ownership](../src/b2b/README.md),
[formal boundary](formal-verification.md) and [multi-currency](currencies.md).

The private-catalog check also filters variant siblings before detail pagination. A real B2B purchase emits `b2b.purchase_completed`; the isolated acceptance configures a standard Flow Builder action and verifies the resulting native order tag. Approval/RFQ snapshots exclude cart bearer tokens. Existing tenant business-price/Wasm policies remain active.

## Configuration history and private publication

Company/unit editors use the shared entity history. `merchant.history`,
`merchant.history.version` and `merchant.history.restore` include `b2bCompany`,
`b2bUnit`, `b2bQuote`, `b2bList` and `b2bApproval`. Only company/unit configuration
is restorable: current employee grants, catalog selection, approvals and spending
are not rewound by history. Restore uses expected current revision and the same
hierarchy, currency/period allocation and settings validation as a normal write.
History reads require `b2b.read` plus `customers.pii`; restore adds `b2b.manage`.

Private environments clone company/unit **configuration and catalog selections**,
not employees, RFQs, lists, approvals or spending. Review `b2b-company:ID` and
`b2b-unit:ID` changes in the existing Staging & releases view. Publication adds
`b2b.manage`, read/PII rights and catalog read for units to the normal environment
management rights; unauthorized B2B diffs are hidden. Native company/unit/catalog
writers run in the release transaction, parents before children, after selected
products/settings. Unit policy and catalog writes each advance the unit revision.
Current live members and allocations remain; their period/currency guards can
reject a change that passed in the empty sandbox. Stale digests or live policy
changes reject the entire release. Existing generic deletion limitations remain.
B2B-referenced shipping/payment methods and currencies cannot be removed from
configuration without resolving dependencies.

## Concurrent checkout and customer preferences

The native budget allocation remains in the purchase transaction. The optional last-used payment-method preference is saved after commit, only when changed, and its failure cannot turn a committed purchase into an error. This avoids the customer-SHARE/unit-UPDATE inversion exposed by two parallel original-cart checkouts. `scripts/testing/b2b_checkout_race.py` holds the actual product row, observes both blocked native backends and then releases the gate. It expects one successful budgeted order and one native budget rejection, including with the separate signed tenant/system logins. It does not weaken active-customer checks or retry a financial effect.
