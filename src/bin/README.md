# src/bin

This folder owns the binary entry points of the root package. Each source begins with its responsibility contract.

- [`connectors.rs`](connectors.rs): Independent Rust standard-app process; calls the [`veyndo-connectors`](../../extensions/services/connectors/src/README.md) service crate, which hosts the bundled provider apps.
- [`veyndo_kernel.rs`](veyndo_kernel.rs): The kernel without shop, for tests and diagnosis on one machine. `--replay <TENANT>` rebuilds the kernel state of one shop from its history, compares every row and exits with 1 on a difference.
- [`verified_kernel/`](verified_kernel/README.md): Generated conformance driver of the `formal_differential` suite; invokes the same production rule functions as the commerce server.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.
