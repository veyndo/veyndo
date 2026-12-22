# Digests of business models, plans and bundles

A published model version never changes. The server proves that by computing every digest itself, from the content it stores. A digest that a caller sends is compared and otherwise ignored.

## The rule

1. Write the value as JSON. Sort the names of every object by Unicode code point. Keep the order of every list. Leave out spaces and line breaks. Write text as UTF-8 and escape only `"`, `\` and control characters.
2. Take the SHA-256 of those bytes and write it as 64 lowercase hexadecimal digits.

In Python that is:

```python
import hashlib, json

def digest(value):
    text = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(text.encode()).hexdigest()
```

In Rust it is `veyndo_host::plan::digest`. Nothing else in the server or the Studio hashes a model.

## What each digest covers

| Digest | Value | Computed in |
| --- | --- | --- |
| Model | The list `[id, version, entries, instances, exports, parameterBindings, parameterSpecs]` of the compiled model | `ModelRegistry::compile` in [`composition.rs`](../crates/host/src/composition.rs) |
| Built-in profile | The complete profile, as `GET /store-api/commerce/models` returns it | [`plans.rs`](../src/modular_commerce/plans.rs) |
| Resolved plan | The plan with an empty `digest` field | [`resolved_plan.rs`](../crates/host/src/resolved_plan.rs) |
| Handover bundle | The bundle without its `digest` field | `bundle_digest` in [`autonomous.rs`](../crates/host/src/autonomous.rs) |

The parts of a compiled model are built from its definition like this. A nested model writes its names with the instance in front, for example `portal::access`.

- `entries` has one object per capability of the model and its nested models, by name. Each states `namespace`, `entryId`, `capability`, `version` and, where declared, `unit`.
- `instances` and `exports` are sorted lists of names without repetition.
- `parameterBindings` holds the values that apply, by namespace; the model itself has the empty namespace. A value comes from the surrounding model first, then from the definition, then from the default. A namespace without values is left out.
- `parameterSpecs` holds every declared parameter by name.

The order in which definitions and entries are sent does not matter. A changed price, period, capability or bound app does.

## Published versions

Before it stores a version, the server binds each nested model to the exact version it was compiled with (`=1.2.0`). A later release of a part therefore cannot change a model that is already sold.

Publishing the same content again succeeds and changes nothing. Publishing other content under a version that exists is refused with `409`, and the stored row stays as it is. This holds for compiling over HTTP and MCP, for composing and for importing a bundle. The versions of the built-in models count as published, so a shop cannot give `rental@1.0.0` another meaning. Give changed content a new version.

An import computes the digest of the bundle and of every definition in it. A stated digest that does not match is refused with `409`. The plan of the exporting shop is in the bundle for information only: the importing shop resolves the model against its own modules and apps.

## Checking a bundle yourself

[`scripts/testing/model_plans.py`](../scripts/testing/model_plans.py) implements this page in Python, independently of the server. The suite `modular_commerce_surfaces_and_release` compares both on every run and imports a version with one changed parameter and a correctly computed digest.
