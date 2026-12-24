# src/assets

Files and images. The catalog component owns product assets and image jobs, the intelligence component the caption proposals; this folder keeps their routes and the server side.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`app_files.rs`](app_files.rs): Scoped app access to the existing asset store; the catalog component owns the listing and binary reads.
- [`captions.rs`](captions.rs): Caption route and the server's public egress; the intelligence component owns the proposal and its image evidence.
- [`import.rs`](import.rs): Imported product images: the catalog component stores them; the server supplies the shop's content languages.
- [`mod.rs`](mod.rs): Product attachments and paid digital downloads: bounded binary persistence and tenant/account ACL.

Owned by a component:

- [`caption_source.rs`](../../components/intelligence/src/service/caption_source.rs): Image evidence uses owned product assets and page images, bundled demo fixtures or DNS-pinned public HTTPS; decoded thumbnails strip metadata before inference.
- [`rich.rs`](../../components/catalog/src/domain/rich.rs): Safe structured rich content, never executable HTML.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

3D models: [`model_format.rs`](../../components/catalog/src/domain/model_format.rs) validates bounded embedded GLB 2 and
material names, [`model_media.rs`](../../components/catalog/src/service/model_media.rs) the assignment to a product
against its own or its parent's assets. [`downloads.rs`](../../components/catalog/src/http/downloads.rs) serves the
merchant preview and the attachments a sales channel shows. [3D product guide](../../docs/product-3d-models.md).
