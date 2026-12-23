# admin/dashboard

The overview of the shop. Its cards come from the Studio slot `admin.dashboard`; the figures and reports of the active business models are in [`admin/reports`](../reports/README.md).

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`OverviewView.tsx`](OverviewView.tsx): OverviewView renders verified shop state and typed user actions.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`OverviewRoute.tsx`](OverviewRoute.tsx) adapt the Studio context to the area's views.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
