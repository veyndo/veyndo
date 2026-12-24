# A business as files for another installation

A shop can pack its whole business: the models it sells, their offers and prices, its apps, flows, rules and pages, also those made with [Glass](glass-experiences.md). The result is a folder of readable files that also lives in an ordinary Git repository. The publisher signs it. Another installation needs the files and the public key of the publisher, nothing else. It has its own database and its own platform key, and it never contacts the first one.

[Shared capabilities](shared-capabilities.md) hands single apps, flows and models to other shops of the same installation. [A move](managed-hosting.md#moving-a-running-shop-to-another-installation) takes one shop with its customers and orders to another host. A package does neither: it carries the business and no customer.

## Pack

| Where | How |
| --- | --- |
| Studio | **Staging & releases → Business as files → Pack** |
| Command line | `veyndo package export <folder>`, see [the CLI](cli.md#a-business-as-a-package) |
| HTTP | `POST /api/business-packages/preview`, then `POST /api/business-packages/export` |
| MCP | `merchant.package.preview`, `merchant.package.export` |

It needs `environments.manage`, and for every part the right to manage it. Packing changes nothing in the shop.

1. **Name it.** `publisher` and `name` in small letters, digits, `-` and `_`, a version such as `1.0.0`, a title in the main language of the shop, a description and a licence.
2. **Look at every part.** The preview lists each unit, why it goes along, which of its fields stay, and every place that waits for a decision.
3. **Decide each place.** The value may leave, or it becomes a named input that the other shop states itself. All prices (`"together": ["terms"]`) and all texts (`"freeText"`) can be released at once. Everything else needs its own decision.
4. **Export what was shown.** The export repeats the `digest` of the preview with `"approve": true`. If the shop changed since, it answers `409` with `/package/preview`.
5. **Sign the folder** on a machine that has the private key. The server never sees it:

   ```bash
   veyndo --sign-package <folder> <key id> < seed
   ```

   `veyndo` is the server program here. The seed is 32 bytes in Base64. The command prints the public key, which the other operator registers in `APP_PUBLISHERS` as `{"<publisher>": {"<key id>": "<public key>"}}`, like for [signed apps](app-security.md).

### What belongs to the business

- The model versions in *Models your shop runs*, with the models they contain, their offers, capacity pools, price rules, and the products they take prices from.
- Active apps, flows, rules, promotions and price rules of the shop, published pages, and everything one of these refers to.
- The pages made with [Glass](glass-experiences.md) that are live, each as [what it is made from](#pages-made-with-glass).

A product goes along only when an offer, a rule or a promotion refers to it, not with the whole catalogue. A product that a flow or a page names becomes a named input, because the other shop has products of its own. What every new shop starts with stays, and so does everything that is switched off. Add a part with `with` or leave one out with `without`. A part that something else needs cannot be left out.

An app that runs a service of its own, that a publisher signed or that ships with Veyndo does not travel. The package names it under `requires` with version and digest, and the other installation must run exactly that one. The same holds for the capabilities a model needs.

An app the shop made itself travels as its definition with its [contract](app-platform.md#signed-packages-versions-and-rollback) beside it. The contract says which tools an agent runs without asking, which ports the app offers and calls, which documents its views show and how a version is taken back. The preview lists every field of it, and a preset text in a view waits for a decision like every other text. An app that calls the port of another app of the shop brings that app along.

In the other shop a person approves each tool, port, rollback and view of the contract as an ask of its own (`contract`). The contract passes the same check as at an installation: it names this app and this version, every tool and port exists in the definition, and it is written the way a shop stores it. The release then installs definition and contract together, so the ports answer without another installation. A contract grants no right; the permissions are asks of the definition.

A published version keeps its contract. If the shop has the version without a contract, the one that arrives is a difference: it `waits` for a person, or is `taken` where the shop has the app from an earlier version of this business. Either way its statements are asks. If the shop has the version with another contract, only its own can stay (`sameNumber`).

### Pages made with Glass

A page made with Glass is a document that one installation built, signed and measured for one shop. That document never leaves. What travels as `surface:storefront`, `surface:embed` or `surface:admin` is what a build starts from: the surface, the model it sells as `id@version`, the visual direction, the name on the page, the language and what a person wrote.

- **A written page** brings its source files below `src/`. What the build adds stays: the actions of the model, the texts, `package.json` and everything in `dist/`.
- **A generated page** brings the areas a person edited or locked, and nothing else, because the other installation generates the rest from the model.

Every source file and every area waits for a decision like any other text, and a mail address, a key or the name of the shop in it for one of its own. A page needs its model in the package. Four kinds of pages stay, and the preview says so under `left`:

| Reason | The page |
| --- | --- |
| `unsealed` | is not the one this installation built and signed |
| `undescribed` | comes from a release that kept no description beside it; build it again |
| `unreadable` | has a source with control characters or a line of more than 1,000 characters, such as a packed program |
| `unsold` | sells a model that does not leave with it: the shop no longer has the model, published it without a definition, or does not sell it in this business |

### What may leave

Only fields on the written list of their kind leave: [`fixtures/document-release.json`](../fixtures/document-release.json), read by [`document_release`](../components/core/src/document_release/). It is the same list and the same check as for [shared capabilities](shared-capabilities.md#what-may-leave). A field that is not on it stops the export and is named, and no decision releases it.

A model leaves with all [relations between its parts](modular-business-models.md#relations-between-the-parts): waiting, choices, times, prices and refunds are part of the business. Two things in them belong to the shop that sells:

- **Who is paid.** The partner of a share never leaves. The package says how many shares there are, for what role and how large each is. No file names a partner, and no digest in it was made over one.
- **Which pool.** A capacity pool goes along as a unit of its own. If the shop has none under that name, the name becomes an input.

Customers, orders, agreements, subscriptions, stock, credentials and settings of the shop are no part of a package. Values of [named inputs](automation.md#values-of-one-shop-named-inputs) stay too; the package only says that an input `mail` of the kind mail address exists.

## The files

```text
bench-day/
  business.json                       publisher, name, version, card, needs, inputs and every unit with its digest
  signature.json                      publisher, key id, digest and signature
  models/workshop-day@1.0.0.json
  offers/…  pools/…  price-rules/…  products/…  promotions/…  rules/…  flows/…  apps/…  pages/…  surfaces/…
```

Each file is JSON with sorted names, two spaces of indentation and a line break at the end. A text of several lines, such as a program, is written as `{"$lines": ["…", "…"]}`, so Git compares it line by line. A file is named after its unit. A name that is longer than 100 characters or has other characters than small letters, digits, `-`, `_`, `.` and `@` is shortened and ends with 12 characters of the digest of the key.

A package has exactly one form. Whoever reads it writes it again and refuses any difference. The `digest` of a unit and of `business.json` follows [the one rule for digests](model-digests.md#the-rule). The signature is Ed25519 over the canonical JSON of `{"statement": "veyndo-business-package/<format>", "publisher", "keyId", "digest"}`, where `digest` is that of `business.json`. It therefore covers every byte of every unit.

`format` in `business.json` is the oldest format that holds the package, so an installation that is not up to date still takes every package it understands:

| Format | Holds | Read by |
| --- | --- | --- |
| `1` | apps as their definition alone | every installation |
| `2` | at least one app with its contract | installations from the release that introduced it. An earlier one answers `format`, before anything is written. |

A package with contracts states `2`, one without states `1`, and any other pairing is refused with `layout`.

A page made with Glass changes no format, because the folder and the fields of one belong to format `1`. An installation from before pages travelled reads such a package, names the page under `against` with the reason `surface`, and imports nothing of it. Pack the business without its pages for such an installation.

`README`, `.git` and other files beside the folders of the package are ignored by Studio, by the command line and by the signing. In a request over HTTP or MCP, a file that `business.json` does not name is refused.

[`scripts/testing/business_files.py`](../scripts/testing/business_files.py) reads, writes and signs packages in Python from this page alone.

One package holds up to 2,000 units and 32 MiB. A request over MCP is limited to 64 KiB and an answer to 1 MiB, so a larger package goes over Studio, HTTP or the command line.

## Take over

| Where | How |
| --- | --- |
| Studio | **Staging & releases → Business as files → Take over** |
| Command line | `veyndo package import <folder>` |
| HTTP | `POST /api/environments/{id}/package/review`, then `POST /api/environments/{id}/package` |
| MCP | `merchant.package.review`, `merchant.package.import` |

The files go into a [private sandbox](modular-business-models.md#release-a-model-from-a-sandbox). Taking over needs `environments.manage`, and for every part the right to manage it. The review writes nothing. It answers with who signed the package, with everything that is `against` an import, and with `asks`. Each of these has an `id` over its unit, place and value:

- `permission`: every permission of an app and of a flow.
- `contract`: every tool, port, rollback and view the contract of an app states.
- `code`: every source file and every edited area of a page made with Glass. It runs in the browser of whoever opens the page. Addresses in it are read together with it.
- `price`: every price, price rule and value a model uses when the offer does not state it, and every program of an app that changes an amount. A compiled program is shown by its digest.
- `address`: every address of others the package would call or write to. An address is known by its scheme, by `//` at its start, by a path behind a host name, or by a common ending such as `.com`. A bare host name with another ending is not recognised, so read what the steps of a flow pass on.

For an input the review suggests the value the shop has under the same name, if the caller has `automation.read`.

`shares` lists what the models give to partners: `model`, `role`, `shareBps` (1/10000 of every payment) and the `input` that waits for a name. Nobody is proposed. State a partner of your own for each before the import, under the reference the shop pays it by. It is no mail address, not the shop itself (`merchant`), and no partner has two shares of one model. A later version keeps the partners you named.

The import repeats the `digest`, sends `"approve": true`, the ids of all approved `asks` and a value for every input. Where the shop has some of the parts already, it also repeats `upgrade.digest` of the review. It is one transaction. If anything is missing, no row is written.

What arrives:

- Units that are not there yet. A unit that is there with the same content stays as it is, with the values the shop gave its inputs. One with other content is [compared place by place](#a-new-version).
- Only what the editors of the shop could save. A signature does not make up for a promotion of 500 percent.
- Flows, switched off. A flow calls or writes to nobody before a person of the shop switched it on.
- Products without stock. Enter it after the release.
- Values for the inputs as [named inputs](automation.md#values-of-one-shop-named-inputs) of the shop. A mail address, a web address and a text are taken as they are, and `unchecked` names them.
- The models of the package in *Models your shop runs*, beside those the shop already sells.
- Pages made with Glass as their sources, which [wait for a build](#build-a-page-that-arrived). What is live stays live.

Test the sandbox and release it like any other change. Price rules and the origin of the business are [units of the release](model-digests.md#units-of-the-business-model) too.

### Build a page that arrived

A page that arrives writes no page. Its sources stand with the origin of the business and go live with it. The live shop then builds the page itself. In a private sandbox a build is refused with `live`, because the page verifier reaches live shops only.

1. **Read and build it.** Studio lists every page under **Staging & releases → Business as files** with its sources. **Build the page** asks for the name that stands on it. The server writes the actions and texts of this shop's model, builds the document and queues it for the page verifier of this installation. A page offers what the person who has it built [may do](modular-business-models.md#who-may-act-and-at-which-price) with that model; such a mandate is part of no package.
2. **Wait for the measurement.** It is [the same check](glass-experiences.md) as for every other page. A result of the publisher is not part of a package and would not count.
3. **Put it online.** Until then the page of the shop stays.

Over HTTP these are `GET /api/business-packages/pages` with `channels.read`, `POST /api/business-packages/pages` with `channels.manage`, and `POST /api/merchant/commerce/glass/promote`. The build repeats the `digest` of the page that was read and sends `"approve": true`; another page answers `409` with `page`. What somebody [locked](glass-experiences.md) on the page that is live when the build starts stays, unless `"replace": true` lets it give way, which needs `settings.write`. An area that arrives with the same words but without the lock counts as a change, too. The run names who let it give way. Putting such a page online asks [the same question](glass-experiences.md#regions-that-survive-a-new-build) about the page that is live by then and takes `"allowLockedOverride": true`.

**An installation without a page verifier** has no `GLASS_QA_SIGNING_KEY` and can build no page. The review says so before anything is written, with `"reason": "buildHost"` at the page, and the answer of the import repeats it under `pages`. The page is no reason against the import: the models, offers, flows and apps arrive and sell. A build is refused with `buildHost`. Once the operator set the verifier up, the page can be built without another import.

A shop that packs an imported business again takes its own build of a page if it made one, and otherwise what the publisher signed.

### Texts and currency

A package states the main language it was written in and the languages every text exists in. It can be taken over by a shop whose main language is one of them and whose currency is the same. Prices are never converted. The shop keeps the texts in its own languages, and additional prices of a product in the currencies it has. An export of the unchanged business states all of them again.

### A new version

The same version a second time answers with `"replayed": true` and changes no row. A higher version goes the same way as the first one: check, decide, import into a sandbox, release. What your shop changed itself stays.

Every unit is compared with the signed version the shop took over before. The review names for each one in `state` what becomes of it:

| `state` | Meaning |
| --- | --- |
| `taken` | Only the publisher changed it. The new content arrives. |
| `kept` | Only the shop changed it, or a person left it as it is. |
| `merged` | Both changed it at different places. Both changes stand together. |
| `waits` | Both changed the same place, or a price, a tax or a term changed. A person chooses. |
| `new`, `same` | The shop did not have it, or has it already |
| `dropped` | The publisher left it out. It stays in the shop. |
| `gone` | The shop deleted it, and the publisher left it as it was. It stays deleted. |
| `refused` | This installation cannot take it; `against` says why. |

![Review of version 1.1.0 of a business in a shop that has version 1.0.0: a price waits for a choice, a flow and a description are taken over, a page stays](assets/screens/business-new-version.jpg)

*The price is 18 in the shop and 22 in the new version, so the shop chooses. A flow and a description arrive. The page stays as the shop has it.*

- **A price, a tax and a term always wait**, also when only the publisher changed them. No two sides are ever put together there.
- **The choice.** `decisions` names a side for each place, as in `{"promotion:first_day": {"revision": 0, "decisions": {"/amount": "mine"}}}`: `mine` is the shop, `ai` the version that arrives. `keep` lists units that stay as they are. Ask for the review with the same choices again. Its `upgrade.digest` stands for the shop, the package and the choices, and the import repeats all three. If somebody changed one of these parts in the sandbox since, the answer is `409` with `/package/looked`.
- **A model is one choice.** The version on sale, its price rules, its offer and the settings that name it belong together. If the publisher sells another version, `sells:<model>` waits as a whole. An offer the shop has goes on under its next number.
- **A published version never changes.** If both sides published other content under one number, only the one of the shop can stay (`sameNumber`). The same holds for the contract of an app. Ask the publisher for a higher number.
- **Inputs keep their value.** The shop is asked only for new ones.
- **An approval counts for what the shop took.** What it approved with an earlier version and still has is not asked again. A part it left out, deleted, or has something of its own in the place of, is asked for once a version brings it. A page made with Glass that is another one now is asked for with all its sources, because a build takes it as a whole.
- **Where nothing is known.** A shop that has parts of a business and never took a version over has no common state to compare with. So every difference waits.

Release everything that arrived together. The entry *Imported business* names the parts it needs, and a release of it that leaves a changed part out is refused with `/release/business/<unit>`: the next version would take the old part for a wish of your shop.

If the new version does not work out, [take the release back](modular-business-models.md#take-a-release-back). The shop is at the version before again, and you can take the next one over from there.

## Where a business came from

A shop keeps for each imported business the publisher, name and version, the signed `business.json` with its digest and signature (`business_origins`), and the signed value of every unit (`release_unit_values`, by digest). This goes along with a release and into every later sandbox. It is released only together with every part of the business that the live shop does not have; a part that was deleted in the sandbox does not count. It is the common state a next version can be compared with.

Exporting an imported business reads it too. What still says what the publisher signed needs no new decision, inputs keep their names, and texts go back in the language the publisher wrote them in. An unchanged business therefore gives exactly the files that came, with their signature, and `git status` shows nothing. One changed rule gives one changed file and a new `business.json`, now unsigned.

## Refusals

Every refusal names its reason and what it concerns as `/package/<reason>/<name>` in `errors[0].pointer`, and nothing was written.

| Reason | Meaning |
| --- | --- |
| `missing`, `unknown`, `layout`, `digest`, `format`, `size` | The files are not the package `business.json` describes |
| `unsigned`, `publisher`, `key`, `revoked`, `signature` | No valid signature of a publisher this installation knows |
| `unknownField` and the other reasons of the table in [What may leave](shared-capabilities.md#what-may-leave) | A unit holds something a package may not have |
| `review`, `permission`, `contract`, `code`, `price`, `address`, `input` | Something was not looked at, approved or stated |
| `partner` | An input names nobody who can be paid a share, or somebody who has another share of the same model |
| `older`, `version`, `behind` | The version does not follow the one that is there. The sandbox has a higher one, the same number with other content, or an earlier one than the live shop. In the last case use a new sandbox. |
| `number`, `slug` | Another product of the shop has the product number, or another page the address |
| `sameNumber` | The shop published this version of a model, a price rule or the contract of an app with other content |
| `waits`, `looked` | A choice waits that the caller may not see, or the sandbox is another one than the review showed. A place that waits for a choice is no reason here: the `409` carries it in `documents` with both values. |
| `language`, `currency`, `app`, `capability`, `model` | The sandbox or the installation does not fit |
| `invalid` | The shop could not save this product, rule or promotion as it is, an installation would refuse this contract, or no build would accept this page made with Glass |
| `page` | The business brought no such page into this shop, or another one than was read |
| `live` | A page is built in the live shop, not in a private sandbox |
| `buildHost` | This installation has no page verifier, so it cannot build the page. Only a build answers this, never an import. |
| `title` | The business has no title in its main language or no licence |
| `preview`, `identity`, `card`, `empty`, `needed` | The export has to be looked at again or named differently |

A request that cannot be read is no matter of the package. It answers `400`, names the place in the request and says what is wrong there, as in `/decisions/rule:big_order/revision` with `invalid type: string "0", expected i64`.

## Checks

The suite `business_package` runs two installations with separate databases, logins and platform keys, and refuses to start with equal keys. No process reaches another machine, and the source is switched off after the export. For each refused import it compares the rows of the target before and after, except in nine tables that background work writes by itself (`OWN_TIME` in the suite): the files (`missing`, `unknown`, `layout`, `digest`), the signature (`unsigned`, `publisher`, `key`, `revoked`, `signature`), a field on no list, a contract with another right, another version, an unknown tool or another port than its app, everything that was not approved or stated, a head that states something else than its files, and `version`, `number`, `invalid`, `language`, `currency` and `app`. The refusals `capability` and `model` of an import are not part of a suite. It runs eight reviews and eight imports at the same time, and takes the business into a shop with one of its languages and back. It lets a buyer pay in Chromium at the price from the files and compares the second export with Git. A second shop packs three live pages made with Glass; one of them has a source nobody can read and stays. The target takes the business without a page verifier, sells it, refuses the build, gets a verifier, builds and measures the pages in Chromium and puts them online; a changed byte, a forbidden call, a built document, another model and a source nobody approved leave every row as it was. The suite `business_package_screens` goes the same way in Studio only.

The suite `composed_package` packs the hire of a machine with all eight relations and a model that pays two partners. It looks for their names, and for the digests of the published models, in every file. At the second installation nothing arrives before each share has a partner and the missing pool has a name. Then both are sold there: the same story as at the publisher ends with the same prices, bills, duties and shares, now for the partners of that shop.

The suite `business_upgrade` packs three versions. The receiving shop changes a page and an amount, lends a tool on an agreement and sells. It takes the second version over and [takes the release back](modular-business-models.md#take-a-release-back) and forth while an order, a payment, stock, a flow run, an open cart and the rental stay as they are. It compares every unit and the rows of every table that holds a value. A third version meets a model version of the shop, also in a shop whose settings name none, and the last release goes back after the shop moved to a third installation. The suite `business_upgrade_screens` takes two versions over and back in Studio: once in German with the mouse, once in Spanish on a phone with the keyboard alone.
