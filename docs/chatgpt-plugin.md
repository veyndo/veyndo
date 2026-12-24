# ChatGPT commerce plugin and personal agents

Veyndo's shop MCP endpoint can serve as a headless ChatGPT commerce plugin and as
the gateway for personal agents that a shopper links to their account (the
pattern Walmart's Agent Gateway introduced for Meta's Muse). This page is for
developers: what is implemented, how to connect and which parts of the published
guidance are not covered. Merchants, shoppers and operators start with
[Personal agents](personal-agents.md).

Sources checked on 1 December 2026:

- OpenAI, [Build a plugin](https://developers.openai.com/commerce/guides/build-a-plugin),
  [Authentication](https://developers.openai.com/plugins/build/auth) and
  [Sign in with ChatGPT](https://developers.openai.com/commerce/guides/integrate-sign-in-with-chatgpt).
- IETF, [draft-ietf-webbotauth-httpsig-protocol-01](https://datatracker.ietf.org/doc/draft-ietf-webbotauth-httpsig-protocol/)
  (Web Bot Auth, 29 October 2026).
- Walmart, [Agent Profiles announcement](https://corporate.walmart.com/news/2026/10/Making-It-Possible-for-Agents-to-Shop-on-Behalf-of-Customers)
  (21 October 2026). Walmart's agent terms page could not be read; no OAuth
  scope list, signature scheme or API of the Walmart gateway is public.

## The MCP endpoint

`https://SHOP.DOMAIN/mcp` (Streamable HTTP, JSON-RPC). It needs no iframe or UI
resource: every tool returns `structuredContent` plus a JSON text copy, so the
plugin works headless as OpenAI recommends. The optional MCP App views stay
available to clients that announce them.

OpenAI's guide says its tool names are examples, not a required schema. This is
how Veyndo's tools map to its examples:

| Guidance example | Veyndo tool | Sign-in |
| --- | --- | --- |
| Product search | `catalog.search` | Guest |
| `get_product_details` (price, availability and variants for a ZIP code) | `catalog.lookup` (`productId`, `country`, `postalCode`) | Guest |
| Create, read, update cart | `cart.create`, `cart.quote`, `cart.replace` (an empty `items` list clears the cart) | Guest |
| `create_checkout` / `update_checkout` | `checkout.options`, `checkout.select` | Guest |
| Complete checkout | `checkout.complete` (needs an `idempotency_key`) | Guest, or a link with `purchase` |
| `continue_url` handoff | `checkout.continue` → `continueUrl`, single use, 10 minutes | Guest |
| `find_past_items` | `account.orders` (`query` filters by item name) | Link with `orders` |
| `add_past_item_to_cart` | `account.reorder` (`orderId`, optional `lineItemId`, `quantity`) | Link with `orders` and `cart` |
| Profile tool | `account.profile` | Link with `profile` |

**Cart identity without headers.** ChatGPT cannot send the `sw-context-token`
header, so every cart tool also takes the cart token as the `cartToken`
argument. `cart.create` returns it as `token`. A `cartToken` that differs from a
header token on the same call is refused.

**Product lookup.** `catalog.lookup` returns `price.amount` as a decimal string
with `currency`, `availability.status` (`in_stock`, `out_of_stock`,
`unavailable_in_location`, `unknown`), `availability.basis`, `variants` with their
own price and availability, `variantsComplete`, `fulfillment` (shipping methods
for the country) and `checkedAt`. Availability is decided by stock and by
whether the shop delivers to `country`. Veyndo holds no regional stock, so a
`postalCode` is echoed in `location` and the answer says it was not used.

**Reorder.** `account.reorder` reads the order through the customer's own order
history (the customer comes from the link, never from a tool argument), adds the
item at today's price to the shopper's cart and returns `status: "added"` with the
cart. An item that was bought as part of an [offer](modular-business-models.md#what-a-shop-sells) adds the whole
offer in the version on sale now, and `items` name it with its `offerId`. When the
item is no longer purchasable the cart stays unchanged and the
result is `status: "not_added"` with a message: also when the offer is no longer
sold, when its parts have changed, or when the shopper has to choose a time for it in the shop.

**Annotations.** Every tool carries `readOnlyHint`, `destructiveHint` and
`openWorldHint` from its typed operation facts; `checkout.complete` is
destructive.

## Account linking for personal agents

A personal agent is an OAuth 2.1 public client the merchant registers. The
shopper links it to their account with explicit consent per scope.

**Switch it on and register an agent** in Studio → Commerce → **Personal agents**
(`customers.read` to view, `customers.write` to change). Account linking is off
per shop until the merchant switches it on (`PUT /api/personal-agents/settings`
with `{"enabled":true,"revision":…}`); while it is off, `/oauth/agent/authorize`
answers `access_denied` and every link token gets HTTP 403
`agent_linking_disabled`. Register each agent with:

- **Agent ID** and **name** (the name the shopper sees).
- **OAuth client ID** the agent sends, for ChatGPT for example
  `https://chatgpt.com/oauth/client.json`.
- **Redirect URIs**, exact HTTPS URLs (loopback HTTP for native clients). For
  ChatGPT: `https://chatgpt.com/connector_platform_oauth_redirect`.
- **Required verified identity** (optional): `web_bot_auth:<host>` or
  `web_bot_auth:<key thumbprint>` or `visa_tap:<keyid>`. Every request under a link
  must then carry that verified signature. Without it the link token alone admits
  the agent, and the consent page warns the shopper.

**Endpoints on the shop host:**

| Path | Purpose |
| --- | --- |
| `/.well-known/oauth-authorization-server` | RFC 8414 metadata: `S256` PKCE, public clients (`none`), `authorization_response_iss_parameter_supported: true` |
| `/.well-known/oauth-protected-resource/mcp` | RFC 9728 metadata of `/mcp` |
| `/oauth/agent/authorize` | Validates client, exact redirect URI, `S256` challenge and scopes, then opens the storefront consent page |
| `/oauth/agent/token` | `authorization_code` (with `code_verifier`) and `refresh_token` (rotates both tokens) |
| `/oauth/agent/revoke` | RFC 7009: an access or refresh token ends the whole link |

The agent sends `Authorization: Bearer val_…` to `/mcp`. A missing, expired or
revoked token gets HTTP 401 with `WWW-Authenticate: Bearer resource_metadata=…`.

**Scopes**, each granted explicitly by the shopper:

| Scope | Allows |
| --- | --- |
| `catalog` | Search and lookup |
| `cart` | Carts in the shopper's account, prefilled with saved addresses |
| `purchase` | `checkout.complete` within the link's limits (only together with `cart`) |
| `orders` | `account.orders`, and with `cart` also `account.reorder` |
| `profile` | `account.profile`; without it, email, names and addresses are removed from every tool result |

**Consent page.** The authorization redirect opens the storefront account at
**Personal agents**. The signed-in shopper sees the agent name and the requested
permissions, may untick any of them and sets the spending controls. Approving
returns to the agent with a one-time code (one minute), `state` and `iss`.

**Spending controls** per link: a limit per order, a limit per day, week or month
(in the shop currency) and the approval mode:

| Mode | Within the limits | Above a limit |
| --- | --- | --- |
| `always` (default) | Waits for the shopper | Waits for the shopper |
| `over_limit` | Buys | Waits for the shopper |
| `never` | Buys | Refused (`link_order_limit_exceeded`, `link_period_limit_exceeded`, `link_currency_mismatch`) |

A purchase that waits returns `link_approval_required` (HTTP 409) with the
approval ID. The shopper approves or declines it in the account; the agent then
retries `checkout.complete` for the same cart revision. A declined purchase stays
refused (`link_purchase_declined`). After the shopper's gate, the merchant's
[agent payment rules](agent-payments.md#merchant-rules) and the native checkout
apply as for any agent purchase, keyed by the agent's verified identity.

**Order review, revocation and deletion.** The account lists each linked agent
with its permissions, purchases and last use, and every purchase it made or waits
to make. **Revoke access** ends the tokens and the link's customer session at
once; the link stays visible as revoked. **Delete agent profile** removes the link
and its approval records; orders stay in the order history. Merchants see every
link in Studio and can revoke one; customer emails appear only with
`customers.pii`.

**Privacy boundary.** The agent never receives a customer session token. The
link's account session is keyed by the digest of a discarded random value and is
set server-side on `/mcp` requests only when the link grants `cart`, so the link
token cannot be used on the storefront account API.

## Verified agents: Web Bot Auth

Requests to `/mcp`, ACP and UCP may carry an RFC 9421 signature in the Web Bot
Auth profile of draft-ietf-webbotauth-httpsig-protocol-01:

- `tag="web-bot-auth"`, `keyid` = the RFC 7638 JWK thumbprint, `created` and
  `expires` (at most one hour apart here; the draft recommends at most a day),
  optional `nonce` (accepted once per key when present).
- Covered components: `@authority` and the `Signature-Agent` member of the
  signature's label, `"signature-agent";key="sig1"`. The legacy bare-string
  `Signature-Agent` is accepted when it is covered without `key`. Only HTTPS
  agent URLs count.
- Key lookup: a key you registered (Studio → Agent payments, scheme
  `web_bot_auth`, key ID = thumbprint), an operator key in
  `AGENT_IDENTITY_KEYS`, else the JWK Set at the covered `Signature-Agent` URL
  (operator switch `WEB_BOT_AUTH_DIRECTORIES=on|off`, default `on`).
- Outcomes follow the draft: a valid signature is **verified**; a malformed,
  tampered, expired or replayed one is **refused** (HTTP 401 with its code); a
  key that no registry or reachable directory knows leaves the request
  **unverified**, like an unsigned one, so guest shopping keeps working.
  The directory is fetched through the server's public egress (HTTPS, public
  addresses, no redirects, 64 KB, 3 seconds, at most 32 keys), cached by
  `max-age` (one minute to one day, one hour by default); a failure is cached for
  five minutes and never evicts a cached key set.
- The verified identity is `web_bot_auth:<host of the Signature-Agent URL>` for a
  directory key and `web_bot_auth:<thumbprint>` for a registered key. It is the
  key of the merchant's agent rules, travels to the payment provider with an
  agent credential and is available to risk checks as `RequestContext.agent_identity`.

## Optional mTLS

ChatGPT can present an OpenAI-managed client certificate. Veyndo's server runs
behind the hosting ingress, which terminates TLS, so mTLS is configured there,
not in the application. Verify at the ingress that a leaf certificate is present,
chains to the "OpenAI Connectors mTLS intermediate CA" (published by OpenAI with
the "OpenAI Root CA"), is valid for client authentication and has the SAN
`mtls.prod.connectors.openai.com`; do not pin the leaf. mTLS identifies ChatGPT
as the client; the link token still identifies the shopper. Veyndo does not read
a forwarded client-certificate header, because a header from the ingress is not
a verifiable proof inside the application.

## Discovery

The shop's [Poppy file](agentic-commerce.md#poppy-discovery) names the MCP
endpoint and, in the extension `veyndo.ai/agent-identity`, the verified signature
schemes and the account-linking metadata URLs.

## Not implemented

| Item | Status |
| --- | --- |
| Sign in with ChatGPT | Available only to selected commerce partners in a limited trial; no public specification. Not implemented. |
| ChatGPT client ID metadata documents (CIMD) | The authorization server registers clients in Studio; `client_id_metadata_document_supported` is `false`. |
| Dynamic client registration | Not offered; register the agent in Studio. |
| ChatGPT Wallet / in-chat payment | OpenAI describes it as still in progress. Purchases use the shop's checkout or `continue_url`. |
| Poppy sign-in (`auth`, private_key_jwt delegations) | Poppy agents authenticate with private_key_jwt client assertions, which this authorization server does not accept; Poppy's own sign-in is not announced. |
| UCP `dev.ucp.common.ask` | Public at ucp.dev (2026-08-25), but Poppy 1.0 defines only `openapi` and `mcp` API entries, so it would not add a Poppy entry. Not implemented. |
| Regional stock by postal code | Not modeled; availability is per delivery country. |
| Walmart Agent Gateway compatibility | Walmart's protocol is not public; this gateway follows the published OAuth, MCP and Web Bot Auth standards. |
