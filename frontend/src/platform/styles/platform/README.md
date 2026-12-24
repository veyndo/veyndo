# platform/styles/platform

Ordered stylesheet fragments; parent imports define cascade order.

Each file starts with its responsibility. See [the source inventory](../../../../../docs/module-inventory.md) for the full map.

## Modules

- [`01-platform-console.css`](01-platform-console.css): platform: operator shell — theme scope, sidebar/drawer, top bar, page rhythm and sign-in. Source order is preserved by the entry stylesheet.
- [`02-platform-shop-stats-span.css`](02-platform-shop-stats-span.css): platform: page content — statistic tiles, money, shop directory and dossier, tables, facts and the AI provider editor. Source order is preserved by the entry stylesheet.
- [`03-control.css`](03-control.css): Service hub: the public directory of merchant, operator and documentation entry points.
- [`04-operations.css`](04-operations.css): Operations views: filter rows, shop links in tables, wrapped SQL statements and a single large figure.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../../docs/testing.md); file presence does not mean full test coverage.
