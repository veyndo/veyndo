# The `veyndo` command-line client

`veyndo` manages shops, catalogues, apps and agents from a terminal. It is a client: it calls
the public HTTP and MCP APIs with your own credential through the generated Rust SDK
(`sdks/rust`, crate `veyndo-sdk`), so every command has exactly the rights, tenant checks,
quotas and approvals the same call has from Studio or your own code. It has no database
access. The commands for an operator ([move a shop](#move-a-shop)) work only for an account the server
admits to its platform console.

**Server and client are two programs.** The server binary built from the repository root is
also called `veyndo` (`target/*/veyndo`, `/app/veyndo` in the production image) and carries
operator flags such as `--provision`, `--bootstrap-operator`, `--database-authority`,
`--operation-contracts`, `--sign-app` and `--sign-package`. The client lives in `sdks/cli` (crate `veyndo-cli`)
in its own Cargo workspace with its own target directory, so the two executables never
overwrite each other, and no production image contains the client.

## Install

From a repository checkout:

```bash
cargo install --locked --path sdks/cli
```

[The CLI release workflow](../.github/workflows/cli-release.yml) builds macOS and Linux
archives (x86_64 and arm64) for a `cli-v*` tag and attaches them with their SHA-256 to a draft
GitHub release; each archive holds the binary, the license and bash/zsh/fish completions.

Shell completions:

```bash
veyndo completions zsh > "${fpath[1]}/_veyndo"
```

`veyndo completions bash|zsh|fish|elvish|powershell` prints the script for any shell.

## Sign in

```bash
veyndo --server https://shop.example.com login --email you@example.com
```

```bash
veyndo --server https://shop.example.com login --with-key --shop my-shop
```

The first sign-in names your server; there is no built-in one. It is stored with the
credential, so later commands do not need `--server`. Every command except `completions` needs
a named server, also those that only work on local files.

| Way | What it stores | Notes |
| --- | --- | --- |
| `--email` | A personal session (12 hours) | Password and authenticator or recovery code are prompted without echo; `--password-stdin` reads the password from stdin. Needed for `shop list`, `shop create` and anything that requires a personal session. |
| `--with-key` | An integration key | Create it in **Developers → API & integrations** with the scopes you need. The key is read from stdin or a hidden prompt, never from an argument. A key belongs to one shop, so `--shop` is required. |
| `VEYNDO_API_KEY` + `VEYNDO_SHOP` | Nothing | For CI. The environment key takes precedence over a stored credential. |

The server offers no browser device sign-in yet; when it does, `login` will use it. The
credential is written to `credentials.json` in `$VEYNDO_CONFIG_DIR`, else
`$XDG_CONFIG_HOME/veyndo`, else `~/.config/veyndo`, with mode 0600 in a 0700 directory. It is
never printed: not by `status`, not in `--json` output, not in MCP snippets and not in error
messages. `veyndo logout` ends a personal session on the server and removes the file.

`veyndo status` shows the server, whether it is reachable, the selected shop, the credential
type and its granted permissions. It exits 0 even when signed out.

## Shops

```bash
veyndo shop list
```

```bash
veyndo shop use my-shop
```

```bash
veyndo shop create my-second-shop --name "Second shop"
```

`create` needs a live personal session and the same account rights as Studio's *new shop*;
it selects the new shop. `--shop` (or `VEYNDO_SHOP`) overrides the selection for one command.

## Catalogue and orders

```bash
veyndo products list --search lamp --limit 20
```

```bash
veyndo products get <product-id> --json
```

```bash
veyndo orders list --state open
```

```bash
veyndo orders get <order-id>
```

Lists follow the server's cursor pages until `--limit` (50 without it) and take `--search`. Tables
show a summary; `--json` prints the server's records unchanged, so scripts can use `jq`.
`products list` and `products get` read a sandbox instead of the live shop with `--sandbox <id>`;
the order commands read the live shop.

### Import a CSV

```bash
veyndo products import catalog.csv --tax-rate 19
```

The import uses the native catalogue intake (`/api/merchant/catalog/intake`, the same path as
Studio's *Add products → CSV*). Columns: `name`, `price` required; `description`,
`productNumber`, `imageUrl` optional; UTF-8, at most 50 rows and 200 kB per batch.
`--format shopify` reads a Shopify product export. Prices are in the shop currency;
`--tax-rate` is required when the shop has more than one rate.

The products are created in a **private sandbox**, never in the live shop: a new sandbox
named after the file, or `--sandbox <id>`. Each row gets a product ID derived from the sandbox
and the row, so running the same import again reports `unchanged` instead of creating
duplicates. A row you edit becomes a new product in the sandbox (the ID follows the row), so
fix mistakes in the sandbox or in a fresh one. Image URLs pass the same public-egress checks as
in Studio.

### Review and release

```bash
veyndo sandbox diff <sandbox>
```

```bash
veyndo sandbox release <sandbox>
```

`diff` names each change by its kind and name. For a changed business model, offer, resource pool,
product, promotion or setting it lists the values that differ, for a model or offer also how many agreements stay open
on the version that is replaced, and which changes can only be released together.

`release` lists the changes and asks for confirmation; `--yes` approves without the prompt
(required without a terminal). Without `--key` it releases every change that waits for nobody;
`--key product:<id>` (repeatable) releases a selection. All changes go live in one release or none
does, at most 2,000 at once. Each change is released with the state of both shops you reviewed; a
change edited after the diff is refused.

What somebody changed in the live shop meanwhile stays. Where both shops changed the same place,
the client prints it with both values and ends with exit code 7, also with `--yes`. Answer each
place with `--mine <unit>#<pointer>` for the live shop or `--other <unit>#<pointer>` for the
sandbox; a unit without a pointer answers all its places. `veyndo sandbox create` and
`veyndo sandbox list` manage sandboxes; a shop has at most ten.

```bash
veyndo sandbox contents <release>
```

`contents` shows what the live shop consisted of after a release: the software, what the models
on sale need and what was new, changed or removed. `--all` lists every part of the shop.
`veyndo sandbox list` names the releases. `veyndo sandbox record` records the live shop without a
release. [Release manifests](model-digests.md#release-manifests) explains the record.

```bash
veyndo sandbox take-back <release>
```

`take-back` returns the live shop to what it was before a release, in one step. It lists what
comes back, what was changed since and stays, what is switched off because the release added it,
and what that means for open carts, running flows, bookings and agreements. Orders, payments and
stock stay. Nothing changes until you confirm or pass `--yes`.

- A place that was changed again since the release waits: `--mine <unit>#<pointer>` leaves it as it
  is now, `--other <unit>#<pointer>` takes what it was before the release.
- `--keep <unit>` leaves a whole unit as it is.
- `--app <id>=back` lets an app go back although its earlier version does not know every value, which
  deletes these values; `--app <id>=stay` keeps the app.
- Taking back is a release of its own, so `take-back` with its ID brings the changes back.

It needs `environments.manage` and the right to write every unit that changes.

## Apps

```bash
veyndo app new advisor my-advisor
```

```bash
veyndo app validate my-advisor
```

```bash
veyndo app deploy my-advisor
```

```bash
veyndo app logs my_advisor --sandbox <sandbox> --follow
```

`app new` without a template lists them. The templates are the app-owned patterns App Studio
offers (`advisor`, `returns`, `erp`, `edi`, `furniture`), copied with your Manifest ID and
version 0.1.0, plus a README; the [app tutorials](app-tutorials/README.md) explain each one.

`app validate` checks the files (JSON, ID, semantic version, English name, permissions, a
`contract.json` that names the same app and version) and then asks the server's compiler with
`POST /api/apps/review`, which writes nothing and returns the canonical digest, permissions and
added permissions. `--offline` skips the server. Findings exit with 10.

`app deploy` reviews the package and installs it **into a sandbox** with `approve: true`, the
reviewed digest, the complete permission list and the contract digest, exactly the consent
Studio asks for; it needs `apps.manage` and `team.manage`. A `contract.json` beside the
Manifest is sent along. For a signed package (Manifest `distribution`), sign the Manifest and
contract offline with the server binary (`veyndo --sign-app manifest.json contract.json <
seed`, see [signed packages](app-platform.md#signed-packages-versions-and-rollback)); the
installation verifies the signature against the operator's `APP_PUBLISHERS`. Published
versions are immutable: raise `version` for every changed package. Release the sandbox to
publish the app.

`app logs` reads the metadata-only activity log (`GET /api/apps/<app>/activity`): recent
calls with status and duration, and event deliveries with their state. It never shows
payloads. `--follow` polls every three seconds.

## Business models

```bash
veyndo model plan combined-messdienst storefront
```

```bash
veyndo model compile my-model.json
```

| Command | What it does | Right |
| --- | --- | --- |
| `model plan <profile> [channel]` | The tasks of a published model for `storefront` (default), `admin`, `agent` or `embed` | `settings.read` |
| `model discover [query]` | The operations that fit a goal and that the credential may call | `apps.read` |
| `model compile <file>` | Checks and publishes a definition (`{"rootId","versionReq","definitions"}`) and prints its digest. Its offer [goes on sale](modular-business-models.md#what-a-shop-sells), unless the settings name another version or a newer one is sold | `settings.write` |
| `model release-status` | The number of templates, operations and modules of the server; with `--json` also what it reports about its own checks | `settings.read` |
| `eis verbs` | The kernel verbs and their input schemas | `settings.read` |
| `eis action-space` | What an actor may do, for the shop or one agreement, and why the rest is blocked | `orders.read` |
| `eis exec <verb>`, `eis discover-exec <selector>` | Runs one verb and prints its receipt; `eis exec --query-only` reads | `orders.write`, reads `orders.read` |
| `eis register-wasm`, `eis setup --file` | Registers a price evaluator; creates principals, mandates, pools and offers from a file | `settings.write` |

The arguments of a verb come from `--args-json`, for `eis exec` also from `--args-file`; the `eis` commands always print JSON. Pass
`--idempotency-key` when you may have to repeat a write. A mandate that needs another person's
approval stops the call as in every other channel. [Business models](modular-business-models.md)
explains models and offers, [mandates and approvals](kernel-authority.md) the limits.

`veyndo handover export --out <file>` and `veyndo handover import --file <file>` carry models,
offers and generated pages in [an older format](shared-capabilities.md#two-older-formats-for-moving-a-business)
that gets no new features. It removes fields by their name and does not look at values, so read the
file before you pass it on. To move a shop with its orders and balances, use
[`veyndo move`](#move-a-shop).

## A business as a package

`veyndo package` takes the business of a shop to another installation as files in a folder, for
example in a Git repository. [Business packages](business-package.md) describes the files, what may
leave and what the other shop approves.

```bash
veyndo package export bench-day --publisher werkstatt --name bench-day --release 1.0.0 --card card.json
veyndo package export bench-day --prices --texts --yes
veyndo package check bench-day --sandbox <id>
veyndo package import bench-day --input mail=office@example.com
veyndo package import bench-day --sandbox <id> --mine promotion:first_day
veyndo package list
```

- `export` shows what would leave and writes nothing without `--yes`. `--prices` and `--texts`
  release all prices and all texts, `--decisions <file>` decides single places, and `--with` and
  `--without` add or leave out parts by their key. While a place is open, the exit code is 10.
  A folder that already holds a package keeps its publisher, name, version and card, and every
  file that is no part of the package, such as `.git` or a README.
- Sign the folder with the server binary: `veyndo --sign-package <folder> <key id> < seed`.
- `check` lists every permission, contract of an app, page source, price and address, what becomes of
  each part the shop has already, every page this installation cannot build yet, and every reason
  against the package. With a reason against it the exit code is 10, while a place
  waits for a choice it is 7.
- `import` lists the same, asks for confirmation and writes into the sandbox. `--yes` approves
  exactly what is listed. Without `--sandbox` it makes a new one. A missing `--input` ends with
  exit code 2 and writes nothing. Release the sandbox to publish the business.
- Over [an earlier version](business-package.md#a-new-version) what your shop changed stays. Answer
  each place both sides changed, and every changed price, tax and term, with `--mine
  <unit>#<pointer>` for your shop or `--other <unit>#<pointer>` for the publisher. `--keep <unit>`
  leaves a whole part as it is. `--yes` answers none of them.

All of them need `environments.manage`, `list` needs `environments.read`.

## Agents

```bash
veyndo ops list
```

```bash
veyndo ops check plan.json
```

`ops list` calls `merchant.operations.list` (the [typed operations graph](business-capabilities.md#the-typed-operations-graph)):
every operation the credential may call, with writes, risk, cost and whether it needs approval;
`--all` includes the ones it may not call now, `--name` selects some. `ops check` calls
`merchant.operations.check` with a plan, `{"steps":[{"name":…,"arguments":{…}}]}` or the bare
array (`-` reads stdin). It runs nothing and prints each step's verdict (`allowed`,
`approval`, `blocked`, `unknown`) with its reason codes, unmet prerequisites and argument
errors. A plan that is not executable exits with 10, so a CI job can gate on it.

```bash
veyndo agent eval -- --only pricing-raise-lamp
```

`agent eval` runs [the agent evaluation benchmark](agent-evaluation.md) from a repository
checkout (`--repo` or `VEYNDO_REPO`, else the nearest parent directory with
`scripts/agent_evaluation.py`); arguments after `--` go to the runner. It uses its own local
server and twin shops, never your hosted shop.

### MCP clients

```bash
veyndo mcp
```

prints the endpoint (`<server>/mcp`, shop in `x-tenant`) and configuration for Claude Code,
Claude Desktop and Cursor (`--client claude-code|claude-desktop|cursor` for one). The HTTP
snippets reference `$VEYNDO_API_KEY` instead of containing a key; give MCP clients a scoped
integration key, because a personal session expires after 12 hours. The Claude Desktop
snippet starts `veyndo mcp serve`, a stdio bridge that forwards each JSON-RPC line to the
server with the stored credential, so no secret goes into the client's configuration.

## Move a shop

A shop leaves one installation and goes on at another with everything it owes. What happens in each step, and what stays
behind, is described in [managed hosting](managed-hosting.md#moving-a-running-shop-to-another-installation). Sign in at
both servers with a personal account; `VEYNDO_CONFIG_DIR` keeps the two credentials apart on one computer.

The operator of the target reads the key of that installation:

```bash
veyndo move key
```

The owner freezes the shop at the source, loads the archive and notes its fingerprint:

```bash
veyndo move start --to KEY --keep-days 30
```

```bash
veyndo move download shop.veyndo-move
```

The operator of the target takes the file in. The command waits for the check and prints the arrival code
(`move start` waits for its archive in the same way; `--no-wait` returns at once):

```bash
veyndo move receive shop.veyndo-move --digest FINGERPRINT --owner owner@example.com
```

The owner lets go at the source with that code and gets the opening code:

```bash
veyndo move confirm ARRIVAL-CODE
```

The operator opens the shop at the target:

```bash
veyndo move open SHOP OPENING-CODE
```

| Command | Who | What |
| --- | --- | --- |
| `move status` | Owner, both sides | The state, the end of the locked copy, and at the target what still has to be connected |
| `move cancel` | Owner, source | Takes the move back until `move confirm` |
| `move pages` | Owner, target | Builds the generated pages from their source |
| `move list` | Operator, both sides | Every shop that arrives or leaves |
| `move discard SHOP` | Operator, target | Removes an arrived shop that was not opened, after its ID was typed again or with `--yes` |

`move start` asks for the code of the second factor without echo when `--code` is left out; `--keep-days` takes 1 to 365
and is 30 without it. A refused archive ends with
exit code 6 or 7 and names the table, the row or the balance that does not fit.

## Output and exit codes

Tables go to stdout and notes to stderr; `--json` makes stdout one JSON document (or one JSON
line per entry with `app logs --follow`).

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Unexpected failure (server internal error, undecodable response, cancelled release) |
| 2 | Wrong command line, no server named, or a confirmation that needs a terminal |
| 3 | Not signed in, or the credential expired or was revoked |
| 4 | Permission denied for this shop or operation |
| 5 | Shop, sandbox, product, order or app not found |
| 6 | Invalid input: file, CSV, plan, manifest or argument value refused |
| 7 | Conflict with newer state, or a place both sides changed waits for an answer; review again and retry |
| 8 | Server unreachable, busy, rate limited or over quota |
| 10 | A check reported findings (`app validate`, `app deploy`, `ops check`, `agent eval`), or `sandbox release` found no change that waits for nobody |

## Server address

`--server`, `VEYNDO_SERVER` or the value stored at login, in this order. Without any of
them a command stops and says how to name one. Plain HTTP is accepted only for loopback addresses
(`http://127.0.0.1:8080`, `http://[::1]:8080`, `http://shop.localhost:3000`). An address with a user name,
a query or a fragment is refused.

## Development and tests

The crate is its own workspace, so its checks name its manifest:

```bash
cargo clippy --locked --manifest-path sdks/cli/Cargo.toml --all-targets -- -D warnings -W clippy::too_many_lines
```

```bash
cargo test --locked --manifest-path sdks/cli/Cargo.toml
```

The HTTP suite `cli_client` ([scripts/cli_client.py](../scripts/cli_client.py)) drives the
built client against the suite server: personal and key sign-in, wrong passwords and keys,
shop list/use/create, catalogue reads and pagination, CSV import into a sandbox with replay,
refused CSV and sandbox, diff and explicit release, app scaffold, offline and server
validation, deploy into a sandbox and logs, operations list and check, the MCP bridge,
completions and exit codes. It fails if any stored secret appears in any output.

```bash
cargo build --manifest-path sdks/cli/Cargo.toml
```

```bash
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only cli_client
```

The suites `shop_move` and `shop_move_screens` prove the shop move between two installations.

`scripts/testing/workspace_boundaries.py` also checks the client's own manifest: its only
local dependency is `veyndo-sdk`, and its external crates are a reviewed list.

## Not covered yet

- Browser device sign-in (the server has no device-authorization endpoint) and OS keychain
  storage; the 0600 file is the store on every platform.
- Creating or revoking integration keys from the CLI; use Studio or the identity API.
- Imports larger than one reviewed batch of 50 rows; split the file.
- Signing app packages in the client; signing stays an offline step of the server binary.
