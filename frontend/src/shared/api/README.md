# shared/api

Typed commerce contracts, scoped transports and authenticated downloads.

Each file starts with its responsibility. See [the source inventory](../../../../docs/module-inventory.md) for the full map.

## Modules

- [`download.ts`](download.ts): Authenticated binary download, never placing session credentials in a URL.
- [`customer-session.ts`](customer-session.ts): Current tenant-scoped customer identity shared by Store API and final checkout submission; guest requests omit the header.
- [`merchant-session.ts`](merchant-session.ts): Private merchant-session rejection signals shared by all JSON transports.
- [`request-json.ts`](request-json.ts): Coalesce simultaneous identical core reads with complete identity; no persisted response cache.
- [`shop-api.ts`](shop-api.ts): shop api: Typed commerce contracts, merchant/store transports and binary download helper.
- [`shop-scope.ts`](shop-scope.ts): Canonical browser shop scope for storefront URLs and tenant-isolated customer storage.
- [`types.ts`](types.ts): The request contracts: `ApiRequestFn` for screens (catalogued paths only), the open `RequestFn` app surfaces receive, and `forApps`, which hands a screen's transport to an app surface.
- [`account-types.ts`](account-types.ts): Native personal account response shared by merchant and platform authentication.
- [`agent-stream.ts`](agent-stream.ts): Decode bounded UTF-8 SSE chat frames; dispatch scoped updates while the native result is pending.
- [`browser-session.ts`](browser-session.ts): Native browser credentials stay HttpOnly; JavaScript carries only an anti-CSRF proof and a public mode marker.
- [`installation.ts`](installation.ts): The public addresses of this installation, named by the server in the page. The code has no host names of its own: a page without them stays on its own origin.
- [`studio-origin.ts`](studio-origin.ts): Browser sessions are admitted only on the configured Studio origin. Another host (the service directory) asks the server where that is, so sign-in is sent there instead of failing as missing access.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../docs/testing.md); file presence does not mean full test coverage.
