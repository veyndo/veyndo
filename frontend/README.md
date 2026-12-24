# Experience applications

The Studio, customer storefront and SaaS operator console are independent React 19/TypeScript entry modules. `src/main.tsx` mounts `application/ApplicationRouter.tsx`, which selects an application; Studio workspaces load lazily instead of shipping all management screens in the conversation bundle.

```text
src/
  application/ root routing and lazy-load recovery
  admin/       Studio shell, extension registry and global styles
  storefront/  storefront shell, embeddable elements and styles
  platform/    operator console: login, shops, statistics and operations
  shared/      building blocks used by all three
  kit/         tokens, UI parts, storefront parts, catalog, api and query client
```

The Studio and storefront screens of a component live beside its Rust crate, in
`components/<name>/ui/admin/<area>` and `components/<name>/ui/storefront/<area>`. This folder builds,
type-checks, tests and formats both roots as one tree ([source guide](src/README.md#component-ui-folders)).

Every feature folder has a README and every source file has a responsibility comment. The [complete module inventory](../docs/module-inventory.md) is checked in CI. The Rust module/test mapping remains in [the source map](../docs/source-map.md).

## Connected AI interaction

Studio exposes contextual **Ask Veyndo** beside the current workspace, using the existing scoped conversation and reviewable proposals while keeping editors mounted. The standard storefront exposes catalogue-grounded discovery and a separate customer-account workspace. See [the interaction architecture and verification boundaries](../docs/ui-experience.md).

## State and boundaries

`admin/shell/useStudioController.ts` owns merchant session, workspace, staging, conversation and command state. `StudioContext` exposes that state to focused composition views, not to shared building blocks. `requests.ts` preserves the separate live and selected-environment transports. `useServerHealth.ts` checks public server availability independently of merchant login.

`storefront/shell/useStorefrontController.ts` owns shopping context and routing. `useCatalog.ts` owns debounced catalogue reads, cursors and obsolete-response rejection. `usePersonalization.ts` owns opt-in ordering and signal submission; it cannot change authoritative product prices. Product details split rendering, purchasing, reviews, questions and attachments into explicit modules.

Shared modules cannot import Studio, storefront or operator code. Applications cannot import each other's workspaces. Type-only dependencies are checked for ownership but do not count as runtime cycles. The only outside-tree source import allowed by the architecture check is the documented public `extensions/sdk/analytics.js` adapter.

Files have no length limit; the Studio stylesheets have a line budget that only shrinks (`scripts/admin-styles-budget.json`). Ordered stylesheet entry imports preserve existing cascade order.

## Build and tests

```sh
npm ci
npm run format:check
npm run build
npm run architecture
npm run test:coverage
```

Unit/component tests use Testing Library and the real components/transports, with explicit synthetic HTTP fixtures and no external providers. Their coverage includes **all TS/TSX source files**, including untouched files. `npm run test:coverage:full` deliberately fails until all measured frontend statements, lines, branches and functions reach 100%; the current result must not be advertised as 100%.

See [the cross-language testing guide](../docs/testing.md) for PostgreSQL/Qdrant integration, Lean scope, reports and CI gates. UI integration fixtures are not proof that all products, accounts or provider configurations work in production.

Local in-place builds retain content-addressed chunks for already-open sessions. Deployment packaging should start in a fresh directory. Application and Studio workspace error boundaries offer an explicit reload if a chunk was removed by a deployment.
