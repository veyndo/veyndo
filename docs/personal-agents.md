# Personal agents

A shopper can let a personal assistant, such as a chat assistant or a shopping
app, shop in your store on their behalf. The shopper links the assistant to their
customer account, chooses what it may do and sets spending limits. You decide
whether your shop accepts this and which assistants are allowed.

This page is for merchants, shoppers and operators. Developers who build or
connect an assistant read [ChatGPT plugin and personal agents](chatgpt-plugin.md)
for the endpoints, tools and signatures.

## What a linked assistant can do

Each permission is granted by the shopper on its own:

| Permission | The assistant may |
| --- | --- |
| Search products and see your prices | Search the catalog and look up price, availability and variants for a delivery country |
| Build a cart in your account | Create carts in the shopper's account, prefilled with saved addresses |
| Buy with your saved details, within your limits | Complete checkout, but only within the shopper's limits and approval mode |
| See your order history and reorder | Read past orders (without addresses or payment details) and add a past item to the cart; an item that belonged to an offer adds the whole offer as it is on sale now |
| See your name, email and addresses | Read the shopper's contact details |

Without the last permission an assistant never sees the shopper's name, email
or addresses, not even in cart responses. Every purchase also passes your
[agent payment rules](agent-payments.md#merchant-rules) and the normal checkout.

## For merchants

**1. Switch it on.** Studio → Commerce → **Personal agents** → **Account
linking** → *Let shoppers link personal agents*. It is off by default. Switching
it off later pauses every existing link at once; switching it on again resumes
them. Viewing needs `customers.read`; changing needs `customers.write`.

**2. Register each assistant you accept.** On the same page, fill in:

| Field | What to enter |
| --- | --- |
| Agent ID | Your own short identifier, for example `chatgpt` |
| Name | The name shoppers see on the consent page |
| OAuth client ID | The client ID the assistant's developer gives you. For ChatGPT: `https://chatgpt.com/oauth/client.json` |
| Redirect URIs | The exact callback URLs from the developer, one per line. For ChatGPT: `https://chatgpt.com/connector_platform_oauth_redirect` |
| Required verified identity | Optional. If the assistant signs its requests (Web Bot Auth or Visa Trusted Agent Protocol), enter the identity shown in Studio → Agent payments, for example `web_bot_auth:agent.example.com`. Every request under a link must then carry that signature. Leave empty if the assistant does not sign; the consent page then warns the shopper. |

Give the developer your shop's MCP address `https://SHOP.DOMAIN/mcp`. The
assistant discovers everything else from
`https://SHOP.DOMAIN/.well-known/oauth-authorization-server`.

**3. Watch the links.** The **Shopper links** list shows every link with its
permissions, approval mode and status, how often it was used to buy, and what it has spent and has
left in the current period. Customer emails appear only if
you also hold `customers.pii`. **Revoke** ends a link at once, for example after
abuse.

**Rules that still apply.** Studio → Commerce → **Agent payments** sets limits,
blocked categories and approval thresholds per assistant identity. They apply on
top of the shopper's own limits.

## For shoppers

**Linking.** In the assistant's app, choose to connect your account. You are
sent to the shop and asked to sign in. The **Personal agents** page in your
account then shows the assistant, the permissions it asks for and the spending
controls. Untick what you do not want to allow and choose:

| Approval mode | Within your limits | Above a limit |
| --- | --- | --- |
| Ask me before every purchase (default) | Waits for you | Waits for you |
| Ask me only above my limits | Buys | Waits for you |
| Never ask; refuse purchases above my limits | Buys | Refused |

Limits are set per order and per day, week or month, in the shop currency. A
day starts at 00:00 UTC, a week on Monday and a month on its first day. The page
shows what the assistant has spent in the current period and what is left. If an
order is cancelled, runs out of time to pay or is withdrawn as a whole, its
amount is free again. A purchase you approve may go above your limits. Approvals
are for one cart at one amount and end if you switch to **Never ask**.

If the assistant buys for a company unit you work for, the budget of the unit
applies as well. The lower limit decides, and your approval does not raise that budget.
An assistant can ask a colleague to approve a purchase above the unit's threshold. Only a
person gives that approval, never their assistant.

**Approving.** A purchase that waits for you appears under **Purchases by your
agents** with its items and total. Approve or decline it there; the assistant
then completes or stops.

**Revoking and deleting.** **Revoke access** stops the assistant immediately; the
link stays listed as revoked. **Delete agent profile** removes the link and its
approval records. Orders the assistant placed stay in your order history.

## For operators

| Setting | Default | Effect |
| --- | --- | --- |
| `WEB_BOT_AUTH_DIRECTORIES` | `on` | `on` fetches the key directory an agent's signature names (HTTPS, public addresses, no redirects, 64 KB, 3 s, cached by `max-age` between one minute and one day). `off` verifies only keys a shop registered or `AGENT_IDENTITY_KEYS` lists. Any other value stops the process at startup. |
| `AGENT_IDENTITY_KEYS` | empty | Operator-wide agent keys for every shop, by scheme: `{"web_bot_auth":[{"kid":"<thumbprint>","kty":"OKP","crv":"Ed25519","x":"…","name":"…"}],"visa_tap":[…]}`. |
| `COMMERCE_PUBLIC_ORIGIN` | unset | The public HTTPS origin used for `continue_url` links when a request does not arrive on a shop domain. |

No external account or secret is needed: the shop is its own OAuth
authorization server, and tokens are random values of which only digests are
stored. The schema comes with the forward migration
`customers/0011-agent-links`.

**Rate limits.** `/mcp` uses the MCP surface; the OAuth endpoints
`/oauth/agent/*` and the account pages use the store surface of the
[fleet rate limits](capacity.md#rate-limits-per-shop-and-client). A link
token is not a client identity of its own there: linked requests count against
the shop bucket and the caller's address.

**Monitoring.** The operator metrics endpoint (`/api/platform/metrics`, JSON or
`?format=prometheus`) adds per-process counters with fixed labels only:

| Metric | Outcomes |
| --- | --- |
| `veyndo_agent_signatures_total` | `verified_visa_tap`, `verified_web_bot_auth`, `unverified`, `refused` |
| `veyndo_agent_key_directories_total` | `cached`, `fetched`, `failed`, `disabled` |
| `veyndo_agent_link_requests_total` | `admitted`, `invalid_token`, `identity_required`, `linking_disabled` |
| `veyndo_agent_link_oauth_total` | `authorize_accepted`, `authorize_refused`, `token_issued`, `token_refused`, `revoked` |
| `veyndo_agent_link_purchases_total` | `admitted`, `approval_required`, `refused`, `placed`, `released`, `uncertain` |

Refused signatures and unreachable key directories also write one log line with
the refusal code or the directory host, never the signature, token, agent key or
customer. A rising `uncertain` count means checkouts under a link failed with a
server error after the limits admitted them. The order and what it counts are one
transaction: a purchase counts if its order exists, and not otherwise. `released` counts checkouts
that were refused after the limits admitted them.

## Troubleshooting

| The assistant receives | Meaning |
| --- | --- |
| `access_denied` from `/oauth/agent/authorize` | Account linking is switched off for the shop |
| `invalid_client` | The client ID is not registered or the agent is inactive |
| `invalid_request` (redirect) | The redirect URI does not exactly match a registered one |
| HTTP 401 `agent_link_invalid` | The token is unknown, expired (one hour) or revoked; refresh or link again |
| HTTP 401 `agent_identity_required` | The link requires a verified signature the request did not carry |
| HTTP 403 `agent_linking_disabled` | The merchant switched account linking off |
| `link_approval_required` (HTTP 409) | The shopper must approve the purchase in their account first |
| `link_order_limit_exceeded`, `link_period_limit_exceeded`, `link_currency_mismatch`, `link_purchase_declined` | The shopper's limits or decision refuse the purchase |
| `Company unit budget exceeded` (HTTP 409) | The budget of the purchasing unit refuses it, whatever the shopper's limits are |

## Limits

- Assistants are registered by the merchant; client ID metadata documents and
  dynamic client registration are not supported.
- "Sign in with ChatGPT" is a partner-only trial without a public specification
  and is not supported.
- Availability is decided per delivery country; there is no regional stock by
  postal code.
- See [ChatGPT plugin and personal agents](chatgpt-plugin.md#not-implemented) for
  the complete list.
