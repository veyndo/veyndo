# OAuth 2.0 client credentials

Machine clients authenticate with the client credentials grant (RFC 6749 §4.4) and receive
short-lived bearer tokens that the existing permission checks enforce.

## Clients

| Request | Right |
| --- | --- |
| `GET /api/workspace/oauth-clients` | `team.manage`, personal session |
| `POST /api/workspace/oauth-clients` `{"name","scopes":[…],"expiresInDays":90,"tokenLifetimeSeconds":3600}` | `team.manage`, personal session |
| `POST /api/workspace/oauth-clients/{id}/rotate` `{"graceSeconds":3600}` | `team.manage`, personal session |
| `DELETE /api/workspace/oauth-clients/{id}` | `team.manage`, personal session |

Scopes must be a subset of the creator's own rights. The client secret is returned once and
stored only as a digest. Clients expire after 1–365 days; at most 32 are usable per shop. Rotation
keeps the previous secret valid for at most seven days. Revocation deletes all tokens at once.
Creation, rotation, revocation and every token issuance are audited as `oauth_client.*` events.
A client belongs to the live shop, not to a sandbox. Studio manages clients under
**Developers → API & integrations → OAuth clients**.

## Tokens

```
POST /api/oauth/token
Authorization: Basic base64(client_id:client_secret)
Content-Type: application/x-www-form-urlencoded

grant_type=client_credentials&scope=orders.read
```

The answer is `{"access_token","token_type":"Bearer","expires_in","scope"}` with
`cache-control: no-store`. A requested scope outside the client's scopes is `invalid_scope`;
unknown clients, wrong secrets and clients whose creator left the shop are `invalid_client` (401).
Tokens live 60–86400 seconds; a client keeps at most 20 live tokens. Too many token requests of
one client answer `slow_down` (429) with `Retry-After`; keep a token until it expires.

A token resolves through the same credential snapshot as integration keys: its scopes are
intersected with the creator's current membership on every request, and route permissions,
tenant checks and row-level security apply unchanged. A token scoped to `orders.read` is refused
on `/api/merchant/customers` and on any write. Routes keep their full rights: the order list also
needs `customers.pii`, so grant it together with `orders.read` for order sync. Over MCP a token sees
the tools its scopes admit, and each call rechecks the rights of the operation it reuses.
Use exactly one client authentication method (Basic or form fields); both at once is `invalid_client`.
