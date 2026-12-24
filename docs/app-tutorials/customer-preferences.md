# Workshop 3 — Customer preferences in the existing editor

Create a private customer section with merchant notes and a **Standard/Priority**
choice. The app stores these fields in its own model and links them to an owned
customer. It does not make private customer data public or duplicate the CRM.

[Workshop setup and release steps](README.md) ·
[Installable customer example](../../extensions/apps/assistant-examples/customer.json)

## 1. Configure the assistant

Open **Developers → New app → Admin app** and enter the app name **Customer
preferences**. Under **Where should it appear?**, select **Customer · additional
fields** and clear the preselected **Product · new submenu**. Open **Technical options &
agent access**, set a unique **Technical app ID** such as `tutorial_customer` and leave
**Expose action to MCP / agents** off. Choose **Create editable draft**; confirm
**Replace current draft?** only after saving earlier work.

## 2. Keep the customer relation; edit labels and choices

In **Data models**, the assistant supplies required indexed `customer_id` with
**Core object → Customer · additional fields**, translated `title` and `body`, plus
`segment` choices.
Keep **Allow shoppers to read this model** off. Rename the displayed labels to
**Preference subject**, **Merchant notes** and **Service level**.

![The data model Customer preferences with the customer link, Preference subject and Merchant notes](../assets/screens/app-customer-fields.jpg)

*The model with the link to the customer and the renamed labels. The Service level field follows below.*

For `segment`, retain technical values `standard` / `priority`; edit their
displayed labels through **Content language**. Changing a caption is not changing
stored choice identity. An unknown choice is rejected by the native validator.

An optional new field can be added with **Add field**. For example, add a boolean
`contact_requested` with a translated label. This records a merchant workflow
request; it is not legal marketing consent and must not replace the existing
privacy/consent owner.

## 3. Place the form and set rights

In **Design**, open the placement and keep the customer context on its form. A
**Selection** control from **Elements** can bind to `segment` in that same form. In
**Connections → Menus & surfaces**, inspect the **Customer · additional fields**
placement and its actions. Reading requires
`customers.read`; saving requires `customers.write`. Keep public, MCP and AI
access separate and off unless the intended capability is reviewed.

The generated form already uses the native write action. Additional independent
inputs join it only when the model and current record resolve to one form. Do
not turn customer IDs into freely editable text controls.

## 4. Test the actual customer placement

Save the version, install it in a sandbox with two synthetic customers and select that
sandbox in the top bar. Open customer
A, add a subject/note, select **Priority**, save and reopen. Customer B must not
show A's app record. Try a read-only teammate and verify saving is denied. An
anonymous storefront request must not reveal either customer's records.

Switch the content language and check main-language fallback. Follow the [common release
steps](README.md#the-same-release-steps-for-every-workshop) for the package only, then open
**Customers → customer** with the intended live team role.

## Ask the coding agent

```text
Improve this private Customer preferences app. Add an optional contact_requested
boolean and a translated display label. Bind it to the existing customer form;
keep customer_id, existing choices, stored field types and action rights. Use
customers.read and customers.write. Do not expose personal records to the
Storefront API, MCP or AI automatically. Do not treat this field as marketing
consent. Keep implementation and resources in the app's own directory.
```

## Ownership and regression evidence

The canonical assistant produces a normal Manifest. The repository keeps an
installable result under `extensions/apps/assistant-examples/customer.json`.
`app_assistants` tests real customer/order fields, scope checks, private reads,
MCP opt-out and foreign-reference rejection.

[Next: Scheduled review](scheduled-review.md) · [All five workshops](README.md)
