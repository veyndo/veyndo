# platform

Operator login, shop provisioning/directory and cross-shop metrics, with a separate operator transport.

Files and their individual responsibilities are listed in [the generated source inventory](../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`PlatformConsole.tsx`](PlatformConsole.tsx): Independent platform control plane: personal operator access, bounded statistics and audited shop creation.
- [`PlatformDashboard.tsx`](PlatformDashboard.tsx): Aggregate statistics from PostgreSQL; recorded orders and confirmed money remain visibly separate.
- [`PlatformLanguage.tsx`](PlatformLanguage.tsx): Locale selector shared by operator sign-in and the workspace.
- [`PlatformMoves.tsx`](PlatformMoves.tsx): The key of this installation, shops that arrive and shops that leave.
- [`move-api.ts`](move-api.ts): Sends the archive of a shop in pieces and starts its check.
- [`PlatformShops.tsx`](PlatformShops.tsx): Searchable shop directory and server-validated provisioning form.
- [`ShopStatus.tsx`](ShopStatus.tsx): The state of a shop in words, also while it moves between two installations.
- [`PlatformProtocol.tsx`](PlatformProtocol.tsx), [`protocol-details.ts`](protocol-details.ts): The recorded operator actions and their details in words. The server passes on the fields its list names for each action and keeps the rest, such as the account of an owner; the view says when it keeps all of them.
- [`limit-words.ts`](limit-words.ts): The words of the limits and cache scopes, shared by the controls and the protocol.
- [`PlatformSignIn.tsx`](PlatformSignIn.tsx): Personal sign-in verifies the current operator grant before retaining a browser session.
- [`platform-api.ts`](platform-api.ts): Tenant-independent operator API; credentials stay in the current browser session.
- [`ConfirmAction.tsx`](ConfirmAction.tsx): Confirmation of a consequential operator action: the shop ID typed again and a reason for the audit trail before the action runs.
- [`HTTPResponses.tsx`](HTTPResponses.tsx): Exact HTTP outcomes; historical undifferentiated totals never become fabricated success rates.
- [`PlatformCapacity.tsx`](PlatformCapacity.tsx): Operator capacity view: live processes and HTTP replicas, observed replica range, database size and growth, largest tables, requests per day and the cost per million requests where the deployment states its cost.
- [`PlatformOperations.tsx`](PlatformOperations.tsx): Operator platform overview: every live shop by size with measured requests, 5xx share and a status light against the objectives, sorted and filtered on the server.
- [`PlatformPerformance.tsx`](PlatformPerformance.tsx): Operator performance view: route percentiles of the answering replica, slowest shops of the window, slowest SQL statements, public cache hit rate, replica lag, queue ages and the connection budget.
- [`PlatformProtocol.tsx`](PlatformProtocol.tsx): Operator protocol: the audit trail of control-plane actions, filtered by action and shop on the server, paged by ID, with the recorded details of consequential actions.
- [`PlatformQuality.tsx`](PlatformQuality.tsx): Operator quality view: deployed commit, nightly verification, production smoke, journeys against production and the latest releases with their smoke result, read from GitHub Actions when configured.
- [`PlatformShopControls.tsx`](PlatformShopControls.tsx): Operator controls of one shop: rate plan with expiring overrides, AI and import quotas, targeted cache purge, a timed throttle and the release of quarantined events.
- [`PlatformSidebar.tsx`](PlatformSidebar.tsx): Stable operator navigation, profile and theme switch; on narrow screens a dismissible drawer. Business state remains in the console owner.
- [`operations-api.ts`](operations-api.ts): Typed operator contracts of the operations views and a loader hook with loading, error and reload states; the server owns every number.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../docs/testing.md) for backend integration and coverage limits.

## Service directory and operator controls

`AdminHub.tsx` is the public directory at `admin.` below `SHOP_DOMAIN_SUFFIX`. Merchant login uses the shared Studio origin; operator access uses the independently checked grant. `PlatformAI`, `PlatformShopDetail` and `PlatformInfrastructure` own separate editors/readouts. `platform-api.ts` keeps typed operator contracts; `shared/i18n/control-i18n.ts` supplies EN/DE/ES/FR vocabulary.
