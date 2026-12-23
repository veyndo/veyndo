# admin/environments

Create staging environments, inspect diffs and selectively publish reviewed changes.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`EnvironmentManager.tsx`](EnvironmentManager.tsx): Private environment creation and digest-bound selective release.
- [`ReleaseChange.tsx`](ReleaseChange.tsx): One reviewed change with the agreements that keep their terms and the changes it needs.
- [`ReleaseHistory.tsx`](ReleaseHistory.tsx): Past releases and what the shop consisted of after each.
- [`package/`](package/README.md): The business of the shop as signed files for another installation, and taking one over.
- [`release-units.ts`](release-units.ts), [`useUnitNames.ts`](useUnitNames.ts), [`release-units-i18n.ts`](release-units-i18n.ts): Kind and name of a unit in the words of the merchant.
- [`release-values.ts`](release-values.ts), [`useValueText.ts`](useValueText.ts), [`release-values-i18n.ts`](release-values-i18n.ts): The single values a change sets, each named by its field and written with its currency, country or language.
- [`ReleaseAttack.tsx`](ReleaseAttack.tsx): The latest saved attack test of the sandbox beside the release review; evidence only, never an approval gate.
- [`ReleaseScenarios.tsx`](ReleaseScenarios.tsx): Actor-private saved scenario evidence sits beside native release diffs without becoming an approval gate.
- [`ReleaseShopPreview.tsx`](ReleaseShopPreview.tsx): Explicit native sandbox preview rechecks the saved run; it never attests a historical render.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`EnvironmentsRoute.tsx`](EnvironmentsRoute.tsx) adapt the Studio context to the area's views.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
