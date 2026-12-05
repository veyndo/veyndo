# admin/health

The shop's own operational health: measured requests and server times, a status light, rate limits, AI quota, imports, background events and limit warnings. See [operations console](../../../../../docs/operations-console.md#merchant-shop-health).

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`ShopHealthRoute.tsx`](ShopHealthRoute.tsx): Reads `/api/merchant/health` through `useRead` and shows the measured values as served; tables reuse the report table style.
- [`health-i18n.ts`](health-i18n.ts): EN/DE/ES/FR vocabulary of the page.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares the `shopHealth` route (group workspace, right `overview.read`) for [the registry](../../../../../frontend/src/admin/shell/registry/README.md).

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
