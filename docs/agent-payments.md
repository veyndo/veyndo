# Let agents pay for real

A shopping agent can pay with a credential it was given, instead of handing
the buyer over to a browser checkout. Veyndo checks who the agent is, whether
the credential covers this exact purchase and whether your rules allow it,
before any payment provider is called. The protocols below only translate: checkout,
prices, stock and the payment ledger are the same as for every other order.

| You want | Use | Section |
| --- | --- | --- |
| An agent built on OpenAI/Stripe's Agentic Commerce Protocol to buy | ACP checkout sessions with a Shared Payment Token | [ACP](#acp-checkout-sessions) |
| A Google UCP platform to pay with a signed mandate | UCP payment handlers and the AP2 mandate extension | [UCP and AP2](#ucp-payment-handlers-and-ap2-mandates) |
| To know which agent is buying | Visa Trusted Agent Protocol signatures | [Agent identity](#agent-identity) |
| Limits for agents | Rules in Studio → **Agent payments** | [Merchant rules](#merchant-rules) |
| To build the provider side | `input.delegatedCredential` in the provider RPC | [Provider contract](#provider-contract) |

**What is tested:** the paths run locally against a neutral contract-fixture
provider (`scripts/agent_payments.py`). No real PSP is called; Stripe's side
belongs to the private Stripe service. See [what is not covered](#limits).

## What an agent purchase is

Every path ends in the same native checkout. The protocol adapter presents one
**agent purchase** to the payments owner (`components/payments/src/service/agent_payments.rs`):

- **who:** the verified agent identity, or *unverified*;
- **what it pays with:** a **delegated credential** — a Stripe Shared Payment
  Token (`spt_…`), a network agentic token reached through a PSP (Visa
  Intelligent Commerce, Mastercard Agent Pay) or an AP2 payment mandate — with
  its limits: seller, maximum amount, currency, expiry, single use and,
  when given, the checkout it was issued for;
- **what was authorised:** the verified AP2 checkout mandate, if any.

Inside the checkout transaction Core then checks, in this order: your rules,
the credential's own limits against the exact order total, that the credential
was never used before (across all shops), that the selected payment method
declares it can charge this kind of credential, and only then binds the
credential to the payment attempt. A refusal rolls the whole order back and
returns a stable code. The provider is called afterwards by the usual payment
worker.

## ACP checkout sessions

Base URL: `https://SHOP/store-api/acp` (send `x-tenant` when you use the
platform host). Version: ACP `2026-04-17`.

| ACP call | Native operation |
| --- | --- |
| `POST /checkout_sessions` | new cart, items, buyer, address |
| `POST /checkout_sessions/{id}` | change items, buyer, address or `selected_fulfillment_options` |
| `GET /checkout_sessions/{id}` | current quote from Commerce Core |
| `POST /checkout_sessions/{id}/complete` | native checkout with the Shared Payment Token |
| `POST /checkout_sessions/{id}/cancel` | cancel the open cart |

```sh
curl -fsS https://SHOP/store-api/acp/checkout_sessions \
  -H 'Content-Type: application/json' -H 'API-Version: 2026-04-17' \
  --data '{"line_items":[{"id":"notebook","quantity":1}],"currency":"eur",
    "buyer":{"email":"buyer@example.test"},
    "fulfillment_details":{"name":"Ada Buyer","address":{"name":"Ada Buyer",
      "line_one":"Street 1","city":"Berlin","state":"BE","country":"DE","postal_code":"10115"}}}'
```

The answer is a `CheckoutSession` with integer minor amounts (`line_items`,
`totals` with `items_base_amount`, `subtotal`, `fulfillment`, `tax`, `total`),
`fulfillment_options` from your shipping methods and `status`
`not_ready_for_payment`, `ready_for_payment`, `completed` or `canceled`.

Complete it with the token and an `Idempotency-Key`:

```sh
curl -fsS https://SHOP/store-api/acp/checkout_sessions/$ID/complete \
  -H 'Content-Type: application/json' -H "Idempotency-Key: $(uuidgen)" \
  --data '{"payment_data":{"token":"spt_123","provider":"stripe",
    "allowance":{"max_amount":1250,"currency":"eur","merchant_id":"SHOP",
      "checkout_session_id":"'$ID'","expires_at":"2026-11-29T13:00:00Z"}}}'
```

Both the schema form (`payment_data.instrument.credential.token`) and the
example form (`payment_data.token`) are accepted. `allowance` is the
`delegate_payment` allowance the token was issued under; when the agent passes
it, Core checks it (`merchant_id` may be the shop or the provider merchant account). Without it, Core binds the token to this checkout and its
total, and the provider enforces the token's real usage limits (Stripe does).

**Things to know:**

- The session ID carries the native cart capability (`cs_` + cart token), like
  UCP's `context_token`. Keep it out of logs and URLs you share.
- ACP's platform `Authorization` bearer is not used for authority; anonymous
  agents are guests. Use [agent identity](#agent-identity) and
  [rules](#merchant-rules) to restrict who may buy.
- Errors use ACP's shape: `{"type":"invalid_request","code":"credential_already_used","message":"…"}`.
- ACP `state` (region) is not stored: native addresses use validated
  subdivision IDs, not free text.
- `payment_data.billing_address` is the address of the invoice and nothing else. Goods go to the address the session
  showed. Goods to be shipped in a session without one are `not_ready_for_payment`, and `complete` refuses them with
  `400` until an update names the address; the address of a card does not stand in for it.
- When nothing in the session travels, the billing address decides over the tax
  ([What is delivered, and when](checkout.md#what-is-delivered-and-when)), so a card from another country can change the
  total. More than the session showed, or than the `allowance` permits, is refused with `credential_amount_exceeded`; the
  agent reads the session again, which now states the new total, and completes that one. A lower total is charged as it is.
- ACP and UCP lines name a product and a quantity, never a commercial offer. When
  the cart holds that product under one offer, an update keeps the offer.

## UCP payment handlers and AP2 mandates

`/.well-known/ucp` lists:

- `payment_handlers`: one entry per installed, connected and enabled provider
  method that declares `delegated_credential`, with ID
  `veyndo.<app>.<method>` and `config.credential_kinds`;
- the capability `dev.ucp.common.payment.ap2_mandate` (extends checkout);
- `keys`: the shop's Ed25519 signing key (the same key that signs
  [signed offers](agentic-commerce.md#signed-offers)).

A platform negotiates AP2 through its `UCP-Agent` profile, or a native client
sends `x-veyndo-ucp-ap2-version: 2026-08-25`. Then:

1. Every checkout response carries `ap2.merchant_authorization`: a detached JWS
   (`<header>..<signature>`, `alg` `EdDSA`, `kid` of the shop key) over the
   RFC 8785 canonical JSON of the checkout without `ap2` and `context_token`.
2. `complete` requires `ap2.checkout_mandate`, an SD-JWT+kb whose disclosed
   `checkout` claim is the checkout the platform received, including the
   merchant authorization. Core verifies, in order: the issuer signature with a
   registered **AP2 issuer key** (`kid`), every disclosure digest, the holder key
   binding (`cnf.jwk`), `aud` = the shop and `nonce` = the checkout ID, `sd_hash`,
   expiry, the embedded merchant authorization with the shop's own key, and that
   ID, currency, total and lines equal the cart **now**.
3. The payment instrument is the payment mandate:
   `payment.instruments[0] = {handler_id, credential:{type:"ap2_payment_mandate", token}, billing_address}`.
   Core checks its signature, expiry, payee = the shop and the exact total and
   currency, then forwards it to the provider, which verifies it per AP2.
4. The checkout mandate's `jti` (or digest) is accepted once per shop.

`billing_address` becomes the billing address of the cart. When nothing in it travels, that address decides over the tax
([What is delivered, and when](checkout.md#what-is-delivered-and-when)), so a card from another country can change the
total after it was signed. A higher total is refused with `credential_amount_exceeded`; the agent reads the checkout again,
which now states the new total, and has that one approved. A lower total is charged as it is.

Refusals use the extension's codes: `mandate_required`, `agent_missing_key`,
`mandate_invalid_signature`, `mandate_expired`, `mandate_scope_mismatch`,
`merchant_authorization_invalid`, `merchant_authorization_missing`, plus
`mandate_replayed`.

The stored evidence contains the mandate digest, its signer, expiry and ID, and
the digest of the payment mandate. Merchant authorizations are signed with
Ed25519; the AP2 0.2 text names ES256–ES512, and UCP notes the question is open.
Verification of ES256 issuer keys is supported.

Without AP2 a UCP completion may still carry a Shared Payment Token instrument
(`credential.type: "shared_payment_token"`). Without either, the completion uses the
payment method selected in the cart, as any checkout does.

## Agent identity

A request signed with [Visa Trusted Agent Protocol](https://developer.visa.com/capabilities/trusted-agent-protocol)
(RFC 9421 `Signature-Input`/`Signature`, components `@authority` and `@path`,
parameters `created`, `expires`, `keyid`, `alg`, `nonce`, `tag`
`agent-browser-auth` or `agent-payer-auth`) is verified against:

1. a key you registered in Studio → Agent payments → Recognised agents, or
2. a key the operator configured for every shop in `AGENT_IDENTITY_KEYS`
   (`{"visa_tap":[{"kid":"…","kty":"OKP","crv":"Ed25519","x":"…","name":"…"}]}`).

The window must be valid now and at most eight minutes long; a nonce is
accepted once per key. Ed25519, ECDSA P-256 and RSA-PSS keys are supported. A
present but invalid signature is refused (`agent_signature_invalid`,
`agent_signature_expired`, `agent_signature_window_too_long`,
`agent_key_unknown`, `agent_signature_replayed`, …); no signature means an
unverified agent.

A [Web Bot Auth](chatgpt-plugin.md#verified-agents-web-bot-auth) signature
(`tag="web-bot-auth"`, draft-ietf-webbotauth-httpsig-protocol-01) is verified the
same way, with two differences: it covers `@authority` and its own
`Signature-Agent` member instead of `@path`, its `keyid` is the key's RFC 7638
thumbprint (register it under scheme `web_bot_auth` with that key ID), the
nonce is optional and the window may be up to an hour. When no registered or
operator key matches, the key is looked up in the JWK Set at the covered
`Signature-Agent` URL, and the agent is identified as
`web_bot_auth:<host of that URL>`. A Web Bot Auth key that neither a registry nor
that directory knows leaves the agent unverified instead of refusing the request.

The verdict (`visa_tap:<keyid>`, `web_bot_auth:<host or thumbprint>`, name, tag)
travels with the purchase: your rules key on it, the provider receives it with
the credential and Studio shows it next to each agent payment. On `/mcp` it is
also set as the request's verified agent identity for every tool, including the
personal-agent gateway's identity binding. Other RFC 9421 schemes plug in at
`components/identity/src/service/agent_identity.rs` (`SCHEMES`). An identity
never grants a merchant or customer right.

## Merchant rules

Studio → **Commerce → Agent payments** (read: `payments.read`, change:
`payments.manage`). One row for **every agent** (shop default), one for
**agents without a verified identity**, and one per recognised agent. An agent's
own row replaces the default; blocked categories add up.

| Rule | Refusal code |
| --- | --- |
| Accept purchases | `agent_not_allowed` |
| Blocked category IDs | `agent_category_blocked` |
| Maximum per order | `agent_order_limit_exceeded` |
| Maximum per day (this agent, this currency, today) | `agent_daily_limit_exceeded` |
| Require a signed AP2 mandate for autonomous purchases | `agent_mandate_required` |
| Your approval needed from | `agent_approval_required` (HTTP 409) |

The approval threshold applies because the operations graph marks
`checkout.complete` as an irreversible, high-risk operation
(`capabilities::requires_approval`); the rules never grant anything and do not
replace checkout's own checks. Above the threshold Core records one approval
request for exactly this cart, revision, agent and amount. You approve or deny
it under **Purchases waiting for you**; the agent then retries the same cart,
and the approval is used once.

These rules refuse a purchase before it is placed. To judge placed agent orders together
with fraud providers, velocity and chargeback history, and to hold them for a person, use
[risk rules](risk.md#rules) (`risk_agent_verified`, `risk_mandate_present`, …).

Credential refusals (HTTP 402): `credential_expired`,
`credential_amount_exceeded`, `credential_seller_mismatch`,
`credential_currency_mismatch`, `credential_session_mismatch`,
`credential_already_used`, `credential_unsupported`; and from the provider
`credential_declined`.

**Recent agent payments** lists each purchase with agent, protocol, amount,
credential kind, state (sent to provider, charged, refused), payment state, the
token digest, limits and verified mandates. Tokens are never stored after the
provider confirmed the outcome.

## Provider contract

A method declares the capability `delegated_credential` and optionally
`delegatedCredentials` (`shared_payment_token`, `network_token`,
`ap2_payment_mandate`; default the first). Core sends the credential once, on
`create` (or `authorize`), as `input.delegatedCredential`:
`credentialId`, `kind`, `scheme`, `token`, `tokenDigest` (`sha256:<hex>`),
`constraints` (`seller`, `sellerAccountRef`, `maxAmountMinor`, `currency`,
`expiresAt`, `singleUse`, `checkoutSessionId`, `declared`), `agent` and
`mandates`. It is removed from the `context` echo.

Every success receipt must echo
`delegatedCredential: {credentialId, tokenDigest, consumed: true, providerRef?}`;
a missing or mismatched echo never marks the order paid. A refusal is
`status: "cancelled", confirmed: true` with `consumed: false` and one of the
refusal codes; Core cancels the attempt and releases stock. See
[the provider API](payment-provider-api.md#delegated-agent-credentials).

## Limits

- Exercised against the local contract fixture only. Real Stripe Shared Payment
  Tokens, network tokens and AP2 payment mandates need the provider services and
  their own sandbox acceptance; nothing here is a live PSP result.
- None of the bundled provider apps declares `delegated_credential` yet. Only the example
  `extensions/apps/payment-provider` does, so a shop needs a payment app of its own for it.
- Visa's public key directory is not fetched; keys come from Studio or
  `AGENT_IDENTITY_KEYS`. Visa's consumer recognition and payment containers are
  not verified.
- AP2 issuer trust is the keys you register (UCP "trusted platform provider");
  verifiable-presentation flows (OpenID4VP) are not implemented.
- JCS canonicalisation follows serde's number formatting; UCP checkouts carry
  integer amounts.
- The ACP adapter does not implement ACP webhooks, `delegate_payment` (that is
  the PSP's endpoint) or ACP's request signing; the TAP signature is the
  identity signal.
- Pure decisions (credential limits, echo, mandate and signature checks, rules)
  have unit tests with negative controls; they are not part of the Lean proof.

## Verification

```sh
cargo test -p veyndo-payments -p veyndo-identity --lib -- mandate delegated agent_policy agent_signature jwk
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only agent_payments
```
