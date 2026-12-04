# admin/imports

The import centre: staged catalogue imports with chunked upload and resume, validation progress, confirmed publication and cancellation, and rejected rows as a paged list and CSV download. See [catalogue imports](../../../../../docs/catalog-imports.md#import-centre).

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`ImportsRoute.tsx`](ImportsRoute.tsx): The page; writes need `catalog.write`, publication and cancellation go through a confirmation dialog.
- [`import-model.ts`](import-model.ts): Pure rules: file parsing, chunk offsets for resume, progress and the formula-safe CSV of rejected rows.
- [`imports-i18n.ts`](imports-i18n.ts): EN/DE/ES/FR vocabulary of the page.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares the `imports` route (group commerce, right `catalog.read`) for [the registry](../../../../../frontend/src/admin/shell/registry/README.md).

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
