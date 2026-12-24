# Digests of business models, plans, bundles and releases

A published model version never changes. The server proves that by computing every digest itself, from the content it stores. A digest that a caller sends is compared and otherwise ignored.

## The rule

1. Write the value as JSON. Sort the names of every object by Unicode code point. Keep the order of every list. Leave out spaces and line breaks. Write text as UTF-8 and escape only `"`, `\` and control characters.
2. Write a whole number from −2^63 to 2^64 − 1 in decimal digits. Every other number is the nearest 64-bit floating-point number. Write it with the fewest digits that read back as the same number: without an exponent from `0.00001` to below 10^16, always with a decimal point (`0.25`, `1.0`), otherwise with a signed exponent without leading zeros (`1e-6`, `1.5e+20`).
3. Take the SHA-256 of those bytes and write it as 64 lowercase hexadecimal digits.

For values without unusual numbers, that is in Python:

```python
import hashlib, json

def digest(value):
    text = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(text.encode()).hexdigest()
```

Python writes some very small and very large numbers differently. [`scripts/testing/model_plans.py`](../scripts/testing/model_plans.py) has the complete rule. In Rust it is `veyndo_host::plan::digest`. Nothing else in the server or the Studio hashes a model or a release unit.

`1` and `1.0` are different numbers for a digest. The server reads a definition the way its database returns it: a floating-point number of 10^16 or more, positive or negative, becomes the whole number that its digits state (`1.5e+16` is `15000000000000000`) if that has 64 bits, and `-0.0` becomes `0.0`.

## What each digest covers

| Digest | Value | Computed in |
| --- | --- | --- |
| Model | The list `[id, version, entries, instances, exports, parameterBindings, parameterSpecs]` of the compiled model | `ModelRegistry::compile` in [`composition.rs`](../crates/host/src/composition.rs) |
| Built-in profile | The complete profile, as `GET /store-api/commerce/models` returns it | [`plans.rs`](../src/modular_commerce/plans.rs) |
| Resolved plan | The plan with an empty `digest` field | [`resolved_plan.rs`](../crates/host/src/resolved_plan.rs) |
| Parts a purchase took | The definition of the lock behind that agreement: the obligations, edges and terms of the parts the buyer took, `partsTaken` and `soldAs`, the published lock. Its version is the published one with `+parts.1.` and the first 16 digits of the digest of `[digest of the published lock, parts]`. Only an offer with [a choice or a later part](modular-business-models.md#relations-between-the-parts) has such locks. | `taken` in [`relations.rs`](../src/modular_commerce/relations.rs) |
| Offer version | The model's digest for a first version that states nothing of its own. Every other version: the list `[offer ID, model lock ID, version, parameters]`. `parameters` holds the prices, the terms and, as `translations`, the name and the description of the offer. | `publish_next_offer_in_conn` in [`offers.rs`](../crates/kernel/src/store/offers.rs) |
| Reviewed model | The digest of the plan. With a name for the offer: the list `[plan digest, translations]`. | `reviewed` in [`offer_texts.rs`](../src/modular_commerce/offer_texts.rs) |
| Handover bundle | The bundle without its `digest` field | `bundle_digest` in [`autonomous.rs`](../crates/host/src/autonomous.rs) |
| Release unit | The value of one part of a shop, see [Release manifests](#release-manifests) | [`manifest.rs`](../components/studio/src/service/staging/manifest.rs) |
| Business package | `business.json`, see [Business packages](#business-packages) | [`business_package.rs`](../crates/host/src/business_package.rs) |
| Release manifest | The complete manifest | [`manifest.rs`](../components/studio/src/service/staging/manifest.rs) |
| Variant of a [simulated year](customer-scenarios.md#run-an-offer-through-a-year) | The units of the sandbox by key, products without `created_at` | [`agent_host.rs`](../src/agent_host.rs) |
| Result of a simulated year | `calendar`, `seed`, the values of the `assumptions` in the order of the sheet, the `shares` in the order of the choices where the offer leaves a choice, and one object per booking without the ID of its order | [`run.rs`](../components/intelligence/src/service/scenarios/year/run.rs) |

The parts of a compiled model are built from its definition like this. A nested model writes its names with the instance in front, for example `portal::access`.

- `entries` has one object per capability of the model and its nested models, by name. Each states `namespace`, `entryId`, `capability`, `version` and, where declared, `unit`.
- `instances` and `exports` are sorted lists of names without repetition.
- `parameterBindings` holds the values that apply, by namespace; the model itself has the empty namespace. A value comes from the surrounding model first, then from the definition, then from the default. A namespace without values is left out.
- `parameterSpecs` holds every declared parameter by name.

The order in which definitions and entries are sent does not matter. A changed price, period, capability or bound app does.

## Published versions

Before it stores a version, the server binds each nested model to the exact version it was compiled with (`=1.2.0`). A later release of a part therefore cannot change a model that is already sold. A model stored by an earlier release can still hold a range (`^1.0.0`). It is read with the part that was published together with it, otherwise with the latest one that existed at that time.

Publishing the same content again succeeds and changes nothing. Publishing other content under a version that exists is refused with `409`, and the stored row stays as it is. This holds for compiling over HTTP and MCP, for composing and for importing a bundle. The versions of the built-in models count as published, so a shop cannot give `rental@1.0.0` another meaning. Give changed content a new version. The database keeps the stored content as well (`orders/0028-published-model-versions`), so a server of an earlier release that still runs during a deployment cannot replace it.

An import computes the digest of the bundle and of every definition in it. A stated digest that does not match is refused with `409`. The plan of the exporting shop is in the bundle for information only: the importing shop resolves the model against its own modules and apps.

An export hands over what is published. A caller can name the model by its id or send the complete profile; a profile that differs from the published one is refused with `409`, whatever digest it states. An earlier release could store a shop's own model under the version of a built-in one. No other shop can import that version, so the bundle leaves it out together with every model that contains it and names both in `omittedDefinitions`. Exporting such a model itself is refused with `409`: publish it under a new version first.

## Checking a bundle yourself

`scripts/testing/model_plans.py` implements this page in Python, independently of the server. The suite `modular_commerce_surfaces_and_release` compares both on every run and imports a version with one changed parameter and a correctly computed digest.

## Business packages

A [business package](business-package.md) uses the same rule. The digest of a unit covers its released document, not the row of the shop, so it differs from the digest of the same unit in a release manifest. The digest of the package is that of its `business.json`, which names the digest of every unit. It is computed in [`business_package.rs`](../crates/host/src/business_package.rs).

A model and an offer of a package state a digest of their own, by the same rule and over what leaves. Where a value of the shop became an input, the name of the input stands in its place, so the digest says nothing about the value. It differs from the digest of the published model then. The other shop checks it against the files, puts its own values in the places and publishes the model under the digest of what it says now. Without such a place both are the same.

## Release manifests

Every release from a private sandbox records what the live shop consists of afterwards. The record is a manifest:

| Field | Content |
| --- | --- |
| `format` | `1`. A changed shape gets a new number. |
| `parent` | `id` and `digest` of the manifest before, or `null` for the first one |
| `software` | `version` and source `commit` of the server that wrote it |
| `requires` | `capabilities` and `apps` that the models on sale need, each with its version |
| `units` | Every unit of the shop, sorted by key, with `key`, `kind` and `digest` |

The manifest covers the whole shop, not only what was released. The first release also records the shop as it was before. If somebody changed the live shop directly since the last manifest, that state gets a manifest of its own, so the history has no gap. `POST /api/releases` records the live shop at any time; it writes nothing when nothing changed. `GET /api/releases/{id}` returns a manifest with the content of its units and what changed since its parent. In Studio, **Show contents** under **Staging & releases → Release history** opens it.

![Release history with the contents of one release: a new version of the power tariff as model and offer, and changed shop settings](assets/screens/release-contents.jpg)

*One release with the software version, the capabilities the models on sale need and what it changed: a power tariff as model and offer, and the settings of the shop.*

Taking a release back is a release too. The one that takes `R` back has the ID `R~1`, the one that takes that back `R~2`, and `R~n` always takes back `R~(n-1)`, so each of them exists once. Its manifest has the state of the shop after it like every other.

The content of a unit is stored once per digest, as the exact text the digest is computed from. PostgreSQL refuses a text that does not match its digest.

### Units of the business model

| Key | Value |
| --- | --- |
| `model:{id}@{version}` | `id`, `version`, `digest`, the stored `definition` and the `lock` that agreements are made on. A model that only occurs inside others has no lock. |
| `offer:{id}` | The newest version of an offer: `id`, `version`, `modelLockId`, `digest`, `parameters`, `active`. The name and the description are in `parameters`, so a manifest covers them. |
| `pool:{resourceKey}` | `resourceKey`, `totalCapacity`, `unit` |
| `price-rule:{name}@{version}` | A price rule the shop registered itself: `name`, `version`, `digest`, the program as text in `source`, `unitSchema`, and `active`, which says whether it takes new quotes. The rules of an app belong to the unit of the app, and those of the host to `software`. |
| `app:{id}` | `manifest`, `active` and, when the installed version has one, its [`contract`](app-platform.md#signed-packages-versions-and-rollback). A release installs both together, so ports, declared effects and rollbacks arrive with the app. |
| `business:{publisher}/{name}` | A business the shop took over from a [signed package](business-package.md): `publisher`, `name`, `version`, `digest`, the signed `head` and the `signature`. It is released together with every unit of its head that the sandbox has and the live shop lacks, or that the sandbox changed; otherwise the answer is `409` with `/release/origin/{unit}` or `/release/business/{unit}`. |

Which version of a model a shop sells is part of the unit `settings`, in `activeBusinessModels`. Stock, orders, customers, agreements and bookings are never units. A model that is priced by a price rule can be released when the live shop has the rule or the same release brings it. A version of a price rule never gets another program: such a release is refused with `409` and `/release/code/{name}@{version}`.

### Named inputs

The unit `input:{name}` is the stored input with its `kind` and `value`. Manifests cannot be changed, so they could not forget a person whose address an input held. For the kinds `mail`, `webhook` and `text` the unit therefore is `kind` and `valued`, which says whether the shop has a value. Another address is no change of the unit; the history of the input shows it until the person is erased.

### Checking a manifest yourself

```bash
python3 scripts/release_manifest.py --shop <shop> --database-url postgresql://...
```

[`scripts/release_manifest.py`](../scripts/release_manifest.py) reads the rows of the shop, builds every unit and computes every digest anew. It uses nothing from the server. It prints one line for each unit that differs, then a JSON report, and exits with `1` when anything differs. `--manifest <id>` checks a certain manifest, `--stored` leaves the live rows out and checks only the history and the stored content. The suite `business_release` runs it after each release and with one changed byte.

`--take-back <id>` reads the manifests before and after the release, the one of the release that took it back and the one before that. It names for each unit of the release whether it is `restored`, `off`, the `next offer`, `decided` by a person or `stays`, and reports every other unit that changed as a difference. The suites `release_take_back` and `business_upgrade` run it.
