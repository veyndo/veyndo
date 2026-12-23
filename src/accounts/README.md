# src/accounts

Customer accounts of the storefront. The customers component owns accounts, sessions and address books; this folder keeps the server side.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`browser.rs`](browser.rs): Host-only customer cookies adapt the existing tenant session ledger without granting merchant authority.
- [`demo.rs`](demo.rs): Public synthetic customer fixture for newly provisioned demo shops; never fills real customer addresses.
- [`mod.rs`](mod.rs): Independent customer sessions, profile/password management and owning-account order history.
- [`payment_preference.rs`](payment_preference.rs): Optional last-used payment preference is written after purchase commit, without holding cart/unit/product locks.

Owned by a component:

- [`address_restore.rs`](../../components/customers/src/store/address_restore.rs): Atomic restoration of the owning customer's address aggregate; geography, references and immutable order snapshots remain guarded.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

`address_restore.rs` rebuilds the owning customer address book through current geography/ownership checks. Account history excludes credentials. See [entity history](../../docs/entity-history.md).
