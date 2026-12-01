# Personal agents linked to a shopper account: local record, 1 December 2026

**Scope:** local source build on a development machine, PostgreSQL 17 in Docker,
the seeded `workshop` demo shop, synthetic customers, synthetic Ed25519 agent
keys. No real assistant (ChatGPT or another) was connected and nothing here is
deployed to the hosted pilot.

## What was observed

`python3 scripts/verify_integration.py --only agent_gateway` (isolated database,
fresh build) passed 21 cases:

- OAuth authorization-server and protected-resource metadata name PKCE `S256`,
  the token endpoint and the MCP resource.
- Account linking is off by default; only `customers.write` switches it on, at
  its revision; while off, `authorize` answers `access_denied` and existing links
  get HTTP 403 `agent_linking_disabled`, and they resume when switched on again.
- Registration refuses non-HTTPS redirects and identities without a scheme;
  authorization refuses unknown clients, inexact redirects, `plain` PKCE and
  unknown scopes.
- The signed-in shopper sees the agent and the requested scopes and grants a
  subset once; a limit without currency, an unknown scope and a second answer
  are refused; a wrong PKCE verifier spends the code.
- A link bound to a Web Bot Auth identity needs that valid signature; tampered,
  uncovered, expired, overlong, non-HTTPS and replayed signatures are refused; an
  unknown key leaves a guest unverified and a bound link refused.
- Without `orders` or `profile` the agent sees no history and no email, name or
  address, while its cart is bound to the shopper; with `orders` it reads history
  without personal data and reorders; only `profile` reveals contact data.
- Purchases: within limits through the merchant policy and native checkout;
  `over_limit` waits for the shopper's approval; `never` refuses above the limit;
  `always` waits for every purchase; a declined one stays refused.
- Revocation by the shopper and by the agent (RFC 7009) ends access, refresh and
  the link session; deleting the agent profile keeps the orders.
- MCP tools cover lookup, cart, checkout and `continue_url` headless; cart tools
  accept `cartToken`.

## Further automated checks

`protocols`, `agent_payments`, `agent_authorities`, `agent_evaluation` (replay,
no stale recordings), `schema_baseline` and `schema_upgrade`; Rust unit tests for
the signature profiles, key directories, link rules, metrics and admission;
clippy, rustfmt; frontend type check, format, architecture, localization and the
Studio registry test.

## Not observed

A real ChatGPT connection, a real Web Bot Auth key directory over HTTPS and
OpenAI's mTLS client certificate. The directory fetch is covered by unit tests
with a recorded key set only.
