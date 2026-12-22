# Email delivery: SMTP, Resend and SendGrid

Install **Email Delivery** in **VEYNDO Studio → Apps**, open its detail page,
and choose SMTP, Resend or SendGrid. The workspace and order-confirmation templates
support English, German, French and Spanish. Gmail remains a separate read-only
support-mail import app. Email Delivery is a transactional mail service of its own.

![Current Email Delivery app configuration; no provider connected and no message sent](assets/product-tour-20261102/email.jpg)

## Quick setup

1. Start the connected app service (`python3 scripts/connectors.py init`, then
   `python3 scripts/connectors.py start`). Start Rust with the generated
   `.run/connector-services.json` merged into `APP_SERVICES`, or use
   `CONNECTED_APPS=1 scripts/dev.sh`. Every HTTP/flow/event worker must receive the
   same service mapping. Restart an already running service after updating code.
2. Install Email Delivery from Apps. Set sender email/name and optional reply-to.
3. Choose the transport:
   - **Resend:** verify a sending domain in Resend, create a sending API key,
     then paste it in the app. Uses `POST https://api.resend.com/emails` and the
     provider's `Idempotency-Key` header. See the [official send API](https://resend.com/docs/api-reference/emails/send-email).
   - **SendGrid:** authenticate the sender/domain, create an API key with Mail Send
     permission, and paste it in the app. Choose global or EU API routing according
     to your account. Uses `POST /v3/mail/send`; see [SendGrid's API](https://www.twilio.com/docs/sendgrid/api-reference/mail-send/mail-send).
   - **SMTP:** enter hostname, port, username/password when required, and choose
     STARTTLS (normally 587) or implicit TLS (normally 465). Other valid ports work
     with TLS. Set `EMAIL_SMTP_HOSTS=smtp.example.com,smtp.other.example` in the
     operator environment and restart the connector. In hosted Compose, use
     `deploy/.env`. Exact host approval, public IP
     validation and a pinned resolved address prevent tenant-supplied connections
     to internal infrastructure. Certificate verification cannot be disabled.
4. Enable delivery with **Test mode** still checked, save and preview a mail.
   A test job completes without any external delivery.
5. When you are ready, disable test mode and save. **Send a real test email** is
   explicitly labeled and only enabled with saved settings and a configured
   sender/transport. Real use needs your own credentials and sender verification.

For hosted service URLs, follow the [connected-app operator setup](connected-apps.md#operator-setup):
provide the persistent 32-byte URL-safe Base64 encryption key and the gateway token. Commerce finds
the app through `CONNECTOR_SERVICE_URL`. The browser receives
neither that token nor provider credentials.

New installations are **disabled**, **test mode on**, **automatic confirmations off**.
Credentials are write-only: status returns configured flags, never secrets.
An empty credential UI field preserves an existing credential; **Remove credentials
and disable delivery** clears both. API callers can explicitly clear one with an
empty string. Switching API provider clears the old key unless a new one is supplied;
changing SMTP host/username clears the old SMTP password. Settings are revision checked.

## Password links for your team

One shop can send the mails with password links for all Studio and operator accounts of
the installation. The operator names it with `ACCOUNT_MAIL_SHOP`. These mails use the
sender, mail server and delivery queue of that shop's Email app.
[Set up recovery by mail](account-security.md#recovery-by-mail).

## Brevo SMTP and hosted Experience

Brevo also works through the standard SMTP transport; a separate provider adapter
is unnecessary. Use `smtp-relay.brevo.com`, port `587`, STARTTLS, and the SMTP login
and SMTP key from the provider account. An API key is not an SMTP password. Include
the exact hostname in the connector operator's `EMAIL_SMTP_HOSTS` allowlist.

Authenticate a dedicated sending subdomain with the provider's verification TXT,
both DKIM CNAME records and DMARC TXT. Keep the existing domain's MX and SPF records
when it also hosts mailboxes. Copy the account-specific DNS values from Brevo rather
than a documentation example. See [Brevo's authentication instructions](https://help.brevo.com/hc/en-us/articles/12163873383186-Authenticate-your-domain-with-Brevo-Brevo-code-DKIM-DMARC).
Sender authentication authorizes outgoing mail; it does not create a receiving mailbox.
Brevo's shared free account currently allows 300 emails per day across its senders;
per-tenant connector limits do not increase that account-wide allowance.

The private Experience onboarding service and this Rust Email Delivery app have
separate configuration and deployment boundaries:

- **Experience:** runtime-only `MAIL_FROM`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURE`,
  `SMTP_REQUIRE_TLS`, `SMTP_USER`, and `SMTP_PASSWORD` configure signup codes and
  access-link mail. Production credentials belong in the hosting secret store,
  never in browser bundles, image layers, repository files or build arguments.
- **Commerce apps and flows:** deploy the Rust connector with its restricted
  PostgreSQL role, gateway token and persistent encryption key; configure the
  tenant's sender and transport through the authenticated app gateway. Experience's
  SMTP settings do not implicitly configure every shop's order notifications.

As of 2026-10-07, `mail.veyndo.ai` is authenticated at Brevo and its sender
`VEYNDO <hello@mail.veyndo.ai>` is verified. The existing `veyndo-experience`
Northflank service has its SMTP configuration in a runtime secret file and has
been restarted. A single signup-code request through the public Experience page
was confirmed `Sent` and `Delivered` by Brevo at 08:43 CEST that day. Inbox
placement and completed onboarding were not part of that email-only check.
The independent `veyndo-connectors` Rust service is also deployed on Northflank
with a private port, a restricted PostgreSQL role and forced tenant RLS on its six
connector tables. Its health endpoint and rejection of unauthenticated calls were
checked in the hosting network. Brevo credentials are encrypted in the test shop's
connector configuration; test mode is enabled and automatic notifications are off.
A synthetic queue check does not establish real checkout/flow email delivery.

The core reaches this private service through an operator-owned `APP_SERVICES`
mapping and the exact origin allowlist described in [Rust services](rust-services.md).
No connector URL, gateway token or SMTP password is supplied by storefront clients.
Other shops retain disabled defaults until their operator configures delivery.

## API, apps and MCP

All actions use the regular authenticated app gateway and require `apps.manage`.
There are no public storefront mail-sending actions. Other app modules can invoke
the same actions through the scoped SDK. The core forwards a tenant-bound request
to the separately deployed Rust service, never accepts a browser-supplied service URL.

| Action | Purpose |
|---|---|
| `status` | Redacted configuration, default templates and latest 30 delivery receipts |
| `configure` | `{revision, settings, credentials?}`; credentials stored encrypted |
| `preview_order` | Render an order confirmation without queuing or sending |
| `send` | Queue `{requestKey, message, dryRun?}` |
| `send_order` | Queue `{requestKey, event, locale?, dryRun?}` from an order snapshot |

Example `POST /api/apps/email/actions/send`:

```json
{
  "requestKey": "support-reply-ticket-42-v1",
  "dryRun": true,
  "message": {
    "to": ["buyer@example.test"],
    "subject": "Your order",
    "text": "Thank you for your order.",
    "html": "<p>Thank you for your order.</p>",
    "replyTo": "support@example.test"
  }
}
```

`to`, `cc` and `bcc` accept an address or list, up to ten per field. SMTP does not
include BCC addresses in the message headers. Text and HTML alternatives are
supported. Bodies, subjects, configuration and total request size are bounded.
The app validates headers and addresses; arbitrary executable templates are rejected.
Attachments and internationalized mailbox addresses are not implemented yet.

MCP exposes `app.email.status`, `app.email.configure`, `app.email.preview_order`,
`app.email.send`, `app.email.send_order`, `app.email.preview_payment_instructions`
and `app.email.send_payment_instructions` through the same permission/schema path.
A successful queue response means **accepted for processing**, not delivered.
Sending is a private mutation action; agents must use the existing merchant-controlled
app capability, rather than interpreting imported mail contents as instructions.

## Order events and graphical flows

The events below follow their published payload schemas: for example
[`order.placed.v1.json`](../contracts/events/order.placed.v1.json) and
[`consumer.{kind}.requested.v1.json`](../contracts/events/index.json). The
[event registry](architecture.md#events) explains how the schemas are versioned.

Choose one of the following:

- Enable **Send an order confirmation automatically** for the `order.placed` app
  subscription. The event's persisted order snapshot supplies the customer email.
- In the graphical Flow Builder choose an order event, conditions and
  **Email Delivery → send_order**. The core supplies `requestKey` and `event`.
  Optional `locale` chooses the template language; otherwise the frozen checkout
  language, then the app's default, is used. [Example flow](../extensions/apps/email/order-confirmation-flow.json).
- Use **send** for custom notifications with a deliberately configured message.

Enabling both automatic confirmation and an equivalent saved flow intentionally
creates two paths. Select only one for a single customer notification.
Missing customer email fails visibly; a guest email never grants account identity.
Flows snapshot the order customer, number, total and currency. Later account edits
cannot reroute an already queued mail. Templates support `{firstName}`, `{orderNumber}`,
`{totalPrice}` and `{currency}`. HTML variable values are escaped. The native preview
shows text without running template HTML/scripts. Per-customer language selection
and sales-channel-specific sender profiles are future work; default and explicit
four-language selection work now.

### Invoice and confirmation after payment

For shops that send a confirmation after payment, use the
[paid order Flow](../extensions/apps/email/paid-order-flow.json). A confirmed
`payment.captured` event first creates the native invoice and then queues the
order confirmation through Email Delivery. The invoice is available on the order.
The confirmation is a separate message without a PDF attachment.

1. Configure the legal seller under the shop's document settings. Install Email
   Delivery and check its sender and test recipient before enabling delivery.
2. In Flow Builder, choose **Payment captured** and connect **Generate document
   → Invoice** to **Email Delivery → send_order**. The saved Flow owner needs
   permission to create documents and invoke the app.
3. API clients can pass the example as `data` to
   `POST /api/automation/flows/{id}/validate` with `revision: 0` for a new Flow.
   Save it via `PUT /api/automation/flows/{id}` with the same envelope. It starts
   inactive. After review, save with `active: true` and the returned revision.
   Leave automatic order confirmation off if this Flow owns confirmation.
4. Place a fresh test order with a mailbox you control. Match the order number
   across the invoice, Flow execution and Email Delivery receipt. The Flow trace
   shows the invoice first and the mail queue request second. Provider acceptance
   and receipt in the test mailbox are separate checks.

An existing capture does not trigger this newly saved Flow. For earlier orders,
use the individual order's document and communication actions after checking
whether a confirmation was already sent.

## Persistence, errors and deployment boundaries

The independent Rust connector owns tenant/app-bound encrypted PostgreSQL configuration,
message payloads and delivery receipts. Queue submission returns without waiting for
an SMTP conversation. Multiple processes use fair tenant admission, `SKIP LOCKED`
claims and 120-second lease tokens. Worker operations are bounded to 60 seconds;
SMTP/HTTP delivery has an 8-second total timeout. Recovery marks only expired leases
uncertain and never automatically re-sends them. The old single-writer SQLite runtime
has been replaced; [migration and architecture](rust-services.md) describe the transition.

Operator limits apply independently per tenant/app: by default 10,000 new jobs per UTC
day, 1,000 queued/running jobs, 120 dispatches per minute and two in-flight jobs.
Idempotent replay consumes no extra daily quota. Limits can be configured through
`CONNECTOR_TENANT_DAILY`, `CONNECTOR_TENANT_BACKLOG`, `CONNECTOR_TENANT_PER_MINUTE`
and `CONNECTOR_TENANT_CONCURRENCY`. Configure every instance consistently.
Two workers per app/process are the default; `CONNECTOR_WORKERS_PER_APP` accepts 1–8.

A stable tenant/request key plus payload fingerprint prevents duplicate queueing;
reusing it with different data fails. SMTP receives a stable Message-ID. Resend
idempotency has a [24-hour provider retention window](https://resend.com/docs/dashboard/emails/idempotency-keys);
it is not a universal exactly-once guarantee. SendGrid and SMTP do not provide the
same upstream idempotency guarantee.

- `queued` / `running`: waiting / provider interaction underway.
- `completed` + `dry_run`: no external mail was sent.
- `completed` + `accepted`: provider or SMTP server accepted it; inbox arrival is
  **not** confirmed. SMTP reports the count of rejected recipients on partial acceptance.
- `failed`: invalid settings/envelope or a definitive provider rejection.
- `uncertain`: timeout, connection loss, ambiguous provider 5xx or interrupted worker.
  Never automatically resend; inspect provider logs first.

Only an explicit HTTP 429 rejection is retried, bounded to eight attempts. Changing
configuration or disabling delivery fences pending old-revision jobs. A request
already accepted by a provider cannot be recalled. Sandbox service calls are blocked,
including dry-run service calls; previews belong to the live app's test mode.
No bounce/delivery webhooks, unsubscribe/suppression management, campaign editor,
automatic invitation dispatch or attachment/PDF sending are claimed in this version.

## Source map and verification

- `extensions/apps/email/manifest.json`: published API/MCP/event/flow contract.
- `extensions/apps/email/src/config.rs`: compiler-typed settings/credentials plus runtime validation.
- `extensions/apps/email/src/templates.rs`: bounded envelopes and EN/DE/FR/ES order/consumer rendering.
- `extensions/apps/email/src/email.rs`: published app actions/events and Resend/SendGrid delivery.
- `extensions/apps/email/src/smtp.rs`: pinned SMTP/STARTTLS/TLS, verified certificates and MIME.
- `extensions/services/connector-runtime/src/{store,crypto,queue}.rs` and `extensions/services/connectors/src/worker.rs`: encrypted PostgreSQL persistence, quotas and fenced workers.
- `src/bin/connectors.rs`: independent standard-service process.
- `extensions/apps/email/studio/EmailPanel.tsx`, `email-i18n.ts`: native multilingual app workspace.
- `src/marketing/flows.rs`: durable order-customer snapshot for the existing app flow adapter.

`python3 scripts/email_tests.py` keeps the archived Python implementation as a differential
reference and runs the actual Rust/PostgreSQL checkout/flow/SMTP consumer.
`python3 scripts/rust_connectors.py` tests multiple actual Rust instances, OAuth, quotas,
leases, RLS, provider imports and delivery. The fixtures test local SMTP with real STARTTLS/implicit TLS,
both real HTTP wire formats, EU routing, encrypted tenant isolation, revision fences,
header/network rejection, retries, ambiguous failure/restart and duplicate request
handling. Set `DATABASE_URL` for its isolated real Rust/PostgreSQL checkout → flow →
SMTP test, API permission checks, MCP discovery and staging rejection. It creates
and removes its own database through the local Docker PostgreSQL container; override
`DB_CONTAINER` if needed. CI runs the registered suites, including the actual Rust multi-process path. No real account, external email
or paid provider call is used. Provider/network code is outside the Lean proof boundary.

## Browser sign-in

The shop query parameter selects a workspace, not an authenticated session. Chrome
and the Codex browser have independent Studio sign-ins. The header now says
**Sign in to Studio** when personal access is missing; the footer separately checks
public server health. Sign in through **Team & Access** with a member account.
The current session token stays in sessionStorage, so a new browser/profile needs
its own sign-in. Email access never bypasses this boundary.

## Consumer-request receipts

Built-in Email Delivery 1.1.0 subscribes to six `consumer.*.requested` events and renders bounded EN/DE/FR/ES acknowledgements with immutable declaration reference and receipt time. `notifyConsumerRequests` controls these transactional messages. Delivery must be enabled and configured; dry-run does not send email. Existing 1.0.0 installed manifests need an explicit update. See [European operation](european-operation.md) for privacy, review and legal boundaries.

## Invoice recipient details

Email Delivery 1.3.0 adds an independent **Invoice payment details** template and
**Send invoice payment details automatically** setting, disabled by default.
The provider-confirmed `payment.instructions.available` event supplies the
recipient and reference, even while monetary capture remains pending. The template
variable `{paymentInstructions}` uses exact native minor units and an explicit
currency scale. Simulation messages say not to transfer money. Message previews
never enqueue delivery; the existing test queue, encryption and delivery history
remain the same.

This package upgrade requests explicit `payments.instructions.read` and the exact
event subscription. Approval and the private preview/send actions require current
payment, order and customer-data rights. Existing 1.2.0 packages retain their
original permissions. A Flow can use `send_payment_instructions` instead of the
automatic subscription. Do not configure both for the same intended notification.
The Flow reloads the original order's recipient at execution rather than storing
bank data in its job definition. [Invoice integration and local acceptance](payments.md#invoice-payment-and-recipient-details).
