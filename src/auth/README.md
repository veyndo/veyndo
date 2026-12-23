# src/auth

Accounts, sessions and rights. The identity component owns them; this folder holds the middleware and the server side of its ports.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`broker.rs`](broker.rs): Optional trusted identity exchange: signatures bind route, audience, expiry and one-use nonce.
- [`broker_inference.rs`](broker_inference.rs): Trusted server-to-server inference inherits operator settings without disclosing any provider credentials.
- [`browser.rs`](browser.rs): Browser transport for the existing personal-session ledger: host-only HttpOnly cookies, exact origins and CSRF.
- [`credentials.rs`](credentials.rs): Argon2 password operations run off the asynchronous request executor.
- [`identity.rs`](identity.rs): Resolve the current credential and membership once; bootstrap and sandbox checks share the same boundary.
- [`knowledge_identity.rs`](knowledge_identity.rs): Inspect current, expiring native credentials for the one configured Knowledge catalog pilot.
- [`mfa.rs`](mfa.rs): Personal MFA enrollment and one-use sign-in challenges share the native session and encryption owners.
- [`middleware.rs`](middleware.rs): Resolve sessions from PostgreSQL on every request: role changes/revocation work across replicas.
- [`mod.rs`](mod.rs): Personal merchant accounts, tenant memberships, scoped sessions and role enforcement.
- [`permissions.rs`](permissions.rs): Fine-grained workspace overrides.
- [`provision.rs`](provision.rs): Reusable synthetic shop provisioning for initial signup and additional shops owned by the same merchant.
- [`recovery_entry.rs`](recovery_entry.rs): Password recovery entry: the operator's own identity service, or a mailed link through the Email app of the shop the operator names.
- [`registration.rs`](registration.rs): Create an isolated merchant workspace from synthetic template data.
- [`roles.rs`](roles.rs): Tenant-owned roles: current grants, revisioned edits, dependency-checked removal and shared history.
- [`routes.rs`](routes.rs): Identity, recovery and personal-security routes share canonical authentication admission.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.
