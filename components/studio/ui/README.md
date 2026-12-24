# studio UI

The user interface of the `studio` component, beside its Rust crate. It is part of
the one frontend source tree that `frontend/` builds, type-checks, tests and gates
(see [the frontend source guide](../../../frontend/src/README.md#component-ui-folders)).

- Studio areas: [`admin/dashboard`](admin/dashboard/README.md), [`admin/environments`](admin/environments/README.md), [`admin/extensibility`](admin/extensibility/README.md), [`admin/health`](admin/health/README.md), [`admin/imports`](admin/imports/README.md), [`admin/preview`](admin/preview/README.md), [`admin/proposals`](admin/proposals/README.md), [`admin/reports`](admin/reports/README.md), [`admin/setup`](admin/setup/README.md), [`admin/views`](admin/views/README.md), [`admin/workspace`](admin/workspace/README.md).

Each area keeps its own folder contract (`README.md`). Imports use relative paths;
shared building blocks come from `frontend/src/shared` and `frontend/src/kit`. This UI
imports the UI of another component only when this component depends on it in
`components.json` (checked by `frontend/scripts/architecture.mjs`); otherwise the
other component contributes its part through a Studio slot.
