# admin/catalog

Central product editing, translations, assets, rich descriptions and product-scoped review publication. Writes carry API revisions and permission checks remain on the server.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`ProductCompliance.tsx`](ProductCompliance.tsx): Edits a product's safety facts in one selected content language.
- [`AiImageStudio.tsx`](AiImageStudio.tsx): Optional image-provider jobs create private previews; applying a reviewed image is explicit and revision checked.
- [`CategoriesWorkspace.tsx`](CategoriesWorkspace.tsx): Localized category tree editor; parent moves and revisions are validated in the API.
- [`CategoryTreeList.tsx`](CategoryTreeList.tsx): Windowed tree rows (only the visible rows render) with drag and drop before, into or after a category.
- [`CategoryFactQuery.tsx`](CategoryFactQuery.tsx): Single-language saved fact predicate in the existing category revision, source and staging path; browsing calls no model.
- [`EditorBuffer.ts`](../../../../../frontend/src/shared/content/editor/EditorBuffer.ts): Unsaved Markdown source participates in the aggregate's save/navigation guard without becoming product content.
- [`MarkdownSource.tsx`](../../../../../frontend/src/shared/content/editor/MarkdownSource.tsx): Live Markdown buffer updates the same structured product document; no raw HTML is rendered or persisted.
- [`MediaDropzone.tsx`](MediaDropzone.tsx): Accessible multi-file upload with drag/drop, visible progress and the same validated asset API as attachments.
- [`OptionValueNames.tsx`](OptionValueNames.tsx): Names of a family's option values in the editor's one content language, stored on the family root (`extra.optionValues`); a missing name inherits the main language, never a copied text.
- [`PairFields.tsx`](PairFields.tsx): Explicit key/value row creation and collision-safe names for properties, specifications and variant options.
- [`ProductAssignments.tsx`](ProductAssignments.tsx): Searchable category paths, retained selection and explicit channel restrictions in the native product draft.
- [`product-assignment-model.ts`](product-assignment-model.ts): Cycle-bounded category paths, enabled-region language resolution and current channel IDs.
- [`product-assignment-i18n.ts`](product-assignment-i18n.ts): Four-language assignment guidance and read-only search states.
- [`ProductAssets.tsx`](ProductAssets.tsx): Bounded upload and explicit digest-bound publication of attachments and paid files.
- [`ProductDataView.tsx`](ProductDataView.tsx): Central catalog workspace: server-filtered cursor list, product details and hierarchical categories.
- [`ProductGeneral.tsx`](ProductGeneral.tsx): Compact basics and full description with expandable identifiers and shipping flags.
- [`product-content-model.ts`](product-content-model.ts): Rich-content language resolution preserves explicit blanks and legacy text when creating translations.
- [`product-content-i18n.ts`](product-content-i18n.ts): Four-language guidance for short text, full descriptions and optional product fields.
- [`ProductEditor.tsx`](ProductEditor.tsx): Revision-aware product aggregate editor: one save, translation tabs and product-scoped linked capabilities.
- [`ProductEditorHeader.tsx`](ProductEditorHeader.tsx): Compact product identity, current save state and shared language context above every section.
- [`ProductEditorNav.tsx`](ProductEditorNav.tsx): Grouped native/app sections, manual keyboard activation and compact mobile selection.
- [`product-editor-i18n.ts`](product-editor-i18n.ts): Four-language section guidance and empty review states.
- [`ProductLocalizedContent.tsx`](ProductLocalizedContent.tsx): Consistent main-language inheritance for product rich documents.
- [`ProductSpecifications.tsx`](ProductSpecifications.tsx): Localized visible details, shared technical properties, unit-labelled dimensions and effective product-page preview.
- [`product-specification-i18n.ts`](product-specification-i18n.ts): Four-language specification guidance and safe map-editing feedback.
- [`ProductSeo.tsx`](ProductSeo.tsx): Single-language SEO fields, native-limit feedback and a responsive search preview use the native aggregate save.
- [`product-seo-i18n.ts`](product-seo-i18n.ts): Four-language preview, automatic-field and validation guidance.
- [`ProductGallery.tsx`](ProductGallery.tsx): Local drag ordering with visible drop positions and native-draft updates; inspector arrows remain the keyboard/touch alternative.
- [`product-media-i18n.ts`](product-media-i18n.ts): Four-language gallery ordering and position guidance.
- [`ProductMediaWorkspace.tsx`](ProductMediaWorkspace.tsx): One product-media workspace: cover, ordered gallery, multilingual image metadata, drag/drop and optional reviewed AI drafts.
- [`ProductPricing.tsx`](ProductPricing.tsx): Grouped native price, tax-class and availability inputs with expandable optional pricing conditions.
- [`ProductPriceTiers.tsx`](ProductPriceTiers.tsx): Existing rule and quantity-bound discount edits in the revisioned aggregate.
- [`product-pricing-i18n.ts`](product-pricing-i18n.ts): Four-language guidance for product price and availability tasks.
- [`ProductPanels.tsx`](ProductPanels.tsx): Native commerce, media, translated SEO/specifications and category panels for one editable product.
- [`ProductTextFields.tsx`](ProductTextFields.tsx): Product text uses the shared single-language editor and field inheritance; product number stays language independent.
- [`ProductVariants.tsx`](ProductVariants.tsx): Native variant family browser with cursor pagination, explicit editing and a bounded creation wizard.
- [`ReferencePriceFields.tsx`](ReferencePriceFields.tsx): Native reference-unit inputs feed the same server-calculated unit price displayed on product pages.
- [`RelatedProducts.tsx`](RelatedProducts.tsx): Retained ordered selections, scoped content-language search, cursor pagination and read-only browsing.
- [`RelatedProductRow.tsx`](RelatedProductRow.tsx): Native merchant detail reads resolve selected names/media and retain unavailable IDs for explicit removal.
- [`related-products-i18n.ts`](related-products-i18n.ts): Four-language selection, ordering, retry and native-limit guidance.
- [`ReviewModeration.tsx`](ReviewModeration.tsx): Product-scoped review publication; authoritative authorization stays in the API.
- [`RichEditor.tsx`](../../../../../frontend/src/shared/content/editor/RichEditor.tsx): Actual Tiptap WYSIWYG editor with structured safe content, media, formatting and per-language drafts.
- [`TaxClassSelect.tsx`](TaxClassSelect.tsx): Assign a product to an actual tenant tax class; legacy standard/reduced mapping remains explicit.
- [`VariantGenerator.tsx`](VariantGenerator.tsx): Reviewable, bounded batch creation uses saved parent data and keeps successful rows on partial failure.
- [`catalog-i18n.ts`](../../../../../frontend/src/shared/i18n/catalog-i18n.ts): Complete four-language catalog workspace vocabulary, separate from commerce data translations.
- [`catalog-model.ts`](catalog-model.ts): Editable native product aggregate and defaults shared by creation, detail and variant workflows.
- [`editor-document.ts`](../../../../../frontend/src/shared/content/editor/editor-document.ts): Canonical transport drops editor-only null attributes; description headings remain within the native H2/H3 contract.
- [`editor-i18n.ts`](../../../../../frontend/src/shared/content/editor/editor-i18n.ts): Four-language controls for visual/Markdown editing without changing content-language inheritance.
- [`markdown-content.ts`](../../../../../frontend/src/shared/content/editor/markdown-content.ts): Markdown admission shares the public rich-document node/URL boundary; rich-only features never silently disappear.
- [`media-model.ts`](media-model.ts): Pure gallery operations preserve order, explicit alt translations and upload bounds without fabricating language values.
- [`rich-conversion.ts`](../../../../../frontend/src/shared/content/editor/rich-conversion.ts): Lossless import of legacy blocks into structured WYSIWYG content, preserving inline emphasis.
- [`variant-family.ts`](variant-family.ts): Cursor-based family lookup for duplicate review, bounded independently of the 50-row creation limit.
- [`variant-i18n.ts`](variant-i18n.ts): Guided variant creation and editing vocabulary; content still follows shop language inheritance.
- [`variant-model.ts`](variant-model.ts): Bounded option combinations and metadata-free child payloads shared by the guided variant creator.
- [`CatalogDirectory.tsx`](CatalogDirectory.tsx): Product columns and native catalog criteria over the shared grid; media/price/content stay domain-owned.
- [`CatalogIntake.tsx`](CatalogIntake.tsx): Merchant source chooser and explicit staged creation reuse native product, media and environment owners.
- [`CatalogIntakeReview.tsx`](CatalogIntakeReview.tsx): Editable catalogue review is distinct from native creation and later publication; AI images reuse the product editor's job workflow.
- [`CatalogIntakeSource.tsx`](CatalogIntakeSource.tsx): Source-specific input remains a compact part of the existing reviewed catalogue intake.
- [`CatalogPreparation.tsx`](CatalogPreparation.tsx): One paged native projection connects saved content and durable image jobs to their existing editors.
- [`FeedEditor.tsx`](FeedEditor.tsx): One feed's settings: surface, channel, target country/currency/language, storefront address, rules, mapping, shipping, seller policies, defaults and cadence.
- [`FeedItems.tsx`](FeedItems.tsx): Item preview of one feed: search, findings filter, localized validation/mapping/surface findings, per-product inclusion, search and checkout switches, and selection for reviewed enrichment.
- [`FeedReview.tsx`](FeedReview.tsx): Review views of one feed: enrichment suggestions with their evidence to approve or reject, and the latest publication and diagnostics runs.
- [`FeedsWorkspace.tsx`](FeedsWorkspace.tsx): Feeds & shopping surfaces: the shop's feeds with item counts and last sync, and one feed's settings, item preview, suggestions and runs.
- [`ProductCurrencyPrices.tsx`](ProductCurrencyPrices.tsx): Exact per-currency decimals live in the same revisioned product draft, including variants.
- [`ProductEditorActions.tsx`](ProductEditorActions.tsx): Product mutation actions share the workspace write grant; read-only users can still inspect all product tabs.
- [`ProductEditorExtras.tsx`](ProductEditorExtras.tsx): Permission-filtered extension slots retain the current product context.
- [`catalog-intake-model.ts`](catalog-intake-model.ts): Review state carries stable native IDs; source changes discard the entire prior proposal, never overwrite existing products.
- [`feeds-model.ts`](feeds-model.ts): Feed API shapes as the server returns them, and the editor's draft of a new feed.
- [`product-columns.tsx`](product-columns.tsx): The columns of a product list, shared by the catalogue directory and saved views.
- [`useCategoryTree.ts`](useCategoryTree.ts): Lazily loaded merchant category tree: one level per expanded category, paged, plus name search and drop placement for moves; never the whole tree.
- [`useImageJob.ts`](useImageJob.ts): Restore and reconcile native image jobs across request/locale changes; only explicit merchant actions create provider work.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`ProductDataRoute.tsx`](ProductDataRoute.tsx) adapt the Studio context to the area's views.

## Styles

Handwritten area styles moved from `admin/styles` (unchanged rules; rebuilding on `kit/ui` follows).

- [`media-workspace.css`](media-workspace.css): Gallery workspace: airy tiles, focused image inspector and accessible upload surfaces using Studio theme tokens.
- [`product-workspace.css`](product-workspace.css): Scoped compact product header, grouped navigation, responsive section selection and flat editing panels.
- [`catalog.css`](catalog.css): Light, precise catalog workspace with accessible tables, focused detail panels and visual authoring.
- [`catalog-editor.css`](catalog-editor.css): Visual editor and category workspace responsive styles.
- [`variants.css`](variants.css): Variant family and review table share the catalog's responsive theme and focus treatment.
- [`product-assignments.css`](product-assignments.css): Product assignments use compact searchable choices, native checkboxes and the Studio theme.
- [`related-products.css`](related-products.css): Ordered product choices use retained compact rows, visible move/remove controls and bounded native search results.
- [`product-specifications.css`](product-specifications.css): Product facts use compact labelled groups, explicit add rows and a native definition-list preview within the existing editor surface.
- [`product-content.css`](product-content.css): Product content keeps a compact vertical rhythm and uses the incumbent Studio surfaces and native disclosures.
- [`product-seo.css`](product-seo.css): Product SEO uses one readable field column and a responsive search-preview area on existing Studio theme surfaces.
- [`product-models.css`](product-models.css): Model preview and settings extend the incumbent gallery without turning GLB files into image covers.
- [`product-pricing.css`](product-pricing.css): Product pricing follows the native save path with grouped basics and optional conditions.
- [`canvas-commerce-editor.css`](canvas-commerce-editor.css): Shared native commerce handoff spacing loads with its Canvas editor in every workspace.
- [`catalog-preparation.css`](catalog-preparation.css): Readiness uses the shared paged grid; compact step controls route to native editors.
- [`catalog-intake.css`](catalog-intake.css): Catalogue setup uses the Studio palette, native modal focus containment and bounded review cards.

## Verification

During development, run affected frontend test suites, `npm run build` and `npm run architecture` from `frontend/`. Complete tests and coverage run daily through the existing workflow. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.

`ProductTextFields.tsx` edits nullable per-field names/descriptions.
`ProductLocalizedContent.tsx`, `ProductSpecifications.tsx` and `ProductSeo.tsx` own their respective content inheritance;
`TaxClassSelect.tsx` loads assignable native tax classes. Product/category languages
come from shop configuration. No inherited text is fabricated on save.

`ProductEditorNav.tsx` joins core editor sections with registered, authorized app-owned product tabs. General settings render registered contextual sections; no arbitrary app code executes in the core renderer.

`MarkdownSource`, `markdown-content` and `EditorBuffer` implement an explicit, guarded Markdown source buffer over the same safe TipTap document. `variant-model`, `variant-family` and `VariantGenerator` provide bounded combination review, current-SKU defaults, existing-family lookup and partial-failure retry. `ProductVariants` handles family cursor pagination and child option editing. Tests: `studio-product-upgrades.test.tsx` plus the real `catalog_management` suite.

Product and category editors import their catalogue styles directly. Their layout
and permission fields must render on a cold Canvas entry without first mounting
`ProductDataView`. `CanvasCommerceEditor` owns its generic wrapper stylesheet;
App Studio does not provide styles on behalf of the shop designer.

`ProductModels` uploads typed GLB assets and explicitly reuses parent assignments
inside the product draft. `ProductModelCard` edits localized model text and
selects actual material variants discovered in the shared 3D viewer.
[Merchant workflow](../../../../../docs/product-3d-models.md).
