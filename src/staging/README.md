# src/staging

Private environments and releases. The studio component owns cloning, snapshots, release and manifests; this folder supplies the owners of the units.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`release_host.rs`](release_host.rs): The server side of the release port: app installation and managed record saves with the bundled rules, flow checks, settings guards and the sandbox policy cache.

Owned by a component:

- [`clone.rs`](../../components/studio/src/service/staging/clone.rs): Clone only catalog and configuration, with published business models and capacity pools, into a private tenant; customers, orders, payments, agreements and capacity allocations are excluded.
- [`documents.rs`](../../components/intelligence/src/store/documents.rs): Knowledge sources: hash-bound chunks, revision-checked edits, archive and publication, written atomically with their graph relations.
- [`final_config.rs`](../../components/studio/src/service/staging/final_config.rs): Validate the final published channel/automation aggregate and initialize native POS defaults.
- [`manifest.rs`](../../components/studio/src/service/staging/manifest.rs): What a live shop consists of, recorded with every release: each unit with its digest, the software that ran and the capabilities its models need, in one unbroken history ([shape](../../docs/model-digests.md#release-manifests)).
- [`release.rs`](../../components/studio/src/service/staging/release.rs): Selected units publish in one transaction with staged digests and live baseline conflict checks.
- [`snapshot.rs`](../../components/studio/src/service/staging/snapshot.rs): Fixed publishable units: product content/translations, settings, experience, page experiments and app packages. Business models, offers and pools add their units in [`release_units.rs`](../modular_commerce/release_units.rs).

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

The company profile is released on its own: [`company_release.rs`](../../components/orders/src/store/company_release.rs) publishes the units `company` and `company-channel:{id}`, copies only linked logos and validates the final profile.

B2B configuration and catalog units belong to [`staging.rs`](../../components/b2b/src/store/staging.rs) of the B2B component; employees, orders, approvals and spending are excluded. A B2B difference is shown only with the current read and personal-data rights.
