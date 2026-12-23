# shared/ui

Presentational icons and product artwork.

Each file starts with its responsibility. See [the source inventory](../../../../docs/module-inventory.md) for the full map.

## Modules

- [`Brand.tsx`](Brand.tsx): Shared Veyndo identity; product branding is independent of tenant-owned company logos and session keys.
- [`ConfirmDialog.tsx`](ConfirmDialog.tsx): Shared confirmation on the `kit/ui` dialog with localized cancel and confirm actions.
- [`Icon.tsx`](Icon.tsx): Icon: Presentational icons and catalogue artwork with explicit inputs..
- [`ProductArt.tsx`](ProductArt.tsx): Product Art: Presentational icons and catalogue artwork with explicit inputs..
- [`WorkspaceBoundary.tsx`](WorkspaceBoundary.tsx): Contain a workspace render failure and let the user retry without losing the application shell.
- [`brand.css`](brand.css): Shared vector brand sizing and typography for Studio and the operator console.
- [`confirm-dialog.css`](confirm-dialog.css): Summary lists inside confirmations; the surface comes from `kit/ui`.
- [`useUnsavedWorkspace.ts`](useUnsavedWorkspace.ts): Native dirty state protects reloads and informs an optional embedded host without owning editor data.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../docs/testing.md); file presence does not mean full test coverage.

`Brand.tsx` owns the fixed Veyndo name and canonical repository/mark; `brand.css` sizes the shared identity. Merchant company logos remain tenant configuration.
