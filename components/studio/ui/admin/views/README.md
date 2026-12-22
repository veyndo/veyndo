# admin/views

Saved views: a list a member described once, in a sentence or by hand, and opens again from their own navigation. A view is typed data (list, filters, columns, order, steps). Opening one calls no model; the server reads it anew with the rights, business models and apps of the moment and names every part it had to leave out. See [saved views](../../../../../docs/saved-views.md).

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`SavedViewsRoute.tsx`](SavedViewsRoute.tsx): the Studio route: one view, the editor or the list of all views.
- [`ViewPage.tsx`](ViewPage.tsx) and [`ViewGrid.tsx`](ViewGrid.tsx): a page of a view in the shared grid. The columns are those of the lists themselves (`record-columns`, `order-columns`, `customer-columns`, `product-columns`), the steps those the server offers.
- [`LostParts.tsx`](LostParts.tsx): every missing or changed part with its reason.
- [`ViewEditor.tsx`](ViewEditor.tsx): the one editor, for a draft from a sentence and for changes by hand, with a preview that saves nothing.
- [`DescribedViewCard.tsx`](DescribedViewCard.tsx): what the assistant made of a sentence, shown in the conversation.
- [`SidebarViews.tsx`](SidebarViews.tsx): the member's views in the navigation.
- [`view-lists.tsx`](view-lists.tsx), [`view-model.ts`](view-model.ts), [`views-i18n.ts`](views-i18n.ts): plain names, typed form and vocabulary (EN/DE/FR/ES).

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares the `savedViews` route for [the registry](../../../../../frontend/src/admin/shell/registry/README.md). `memberViews` lets the address name a view the member saved.

## Verification

`frontend/tests/unit/saved-views.test.tsx`; the server suites `saved_views` and `saved_view_sentences`; the browser journey `saved-view`.
