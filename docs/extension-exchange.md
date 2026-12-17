# Exchange commerce extensions

A supplier publishes a quality register. Another developer publishes dispatch bookings that read that register. A merchant can find both, verify the sources against local publisher keys and ask Veyndo to rebuild and test the pair before handing it to a reviewer. Each supplier can distribute one static JSON file on infrastructure they control. A shop does not need a central registry account.

## Run the whole exchange locally

From a checkout with the [Rust build prerequisites](quickstart.md) and Python 3, choose a new directory.

```sh
python3 scripts/testing/extension_exchange.py --build --output exchange
```

The [conformance test](../scripts/testing/extension_exchange.py) signs two modules with separate public test keys. It builds one common catalogue and two independent catalogues. Both paths must reproduce the same request bytes and native review. It checks the missing provider, changed source, changed license, modified signatures, revoked keys, false pins, edited drafts and existing tickets. The key seeds are public. **Never add those test keys to a shop.** This exercise needs no database, AI provider or payment account. The first Cargo build may download dependencies.

Look at `exchange/request.json` for the buyer of the extensions, `exchange/mirror.json` for the public catalogue and `exchange/review.json` for the result. The sample tests five record operations. The quality register must be available before dispatch. The resulting read permission lets dispatch look up inspections. Enforcement of a shipment hold is outside this contract.

## Author and distribute

1. Start from the [two example modules](../sdks/cli/examples/commerce/extension.json). Give each source a stable ID prefixed with its publisher, a version, a port, a locale and examples of permitted transitions. Keep real customer data, secrets and merchant acceptance tests out of public modules.
2. The publisher runs the [native signing command](commerce-ir.md#rebuild-and-distribute) with a private seed supplied on stdin. The signing output contains a bundle and a public key suggestion. Transfer the public key fingerprint independently to each operator.
3. The operator checks identity and records the approved keys in a private trust file. Its shape is `{"collective":{"first":"BASE64_PUBLIC_KEY"}}`. Only the explicit key file supplies trust. The CLI ignores keys shipped with signing results.
4. Build a static snapshot. Host the resulting file on a static website, attach it to a release or copy it to a local directory. Only distribute materials you have permission to publish. The build command writes a new file locally.

```sh
cli=sdks/cli/target/debug/veyndo
"$cli" commerce mirror build --keys trusted.json --output catalog.json quality.signed.json dispatch.signed.json
```

## Discover and compose

Use these commands with the generated test directory to inspect the two packages. The search result includes the exact digest to review, declared dependencies, version, host range, agent visibility, license and key fingerprint. A client can read a file or pipe a snapshot to `search -` and `pull -`. The client sends no shop credentials to mirrors.

```sh
cli=sdks/cli/target/debug/veyndo
keys=exchange/test-keys.json
mirror=exchange/mirror.json
"$cli" commerce mirror search "$mirror" --keys "$keys" --port logistics.dispatch
"$cli" commerce mirror search "$mirror" --keys "$keys" --publisher collective
```

Review the returned sources and choose exact pins. These two pins are for the public test vectors only. Replace both when using your own signed releases.

```sh
"$cli" commerce mirror pull "$mirror" --keys "$keys" \
  --request exchange/request.json --output assembled.json \
  --pin 0772375a8d4cedbbef3141bfca160a242990e2d3c646dd881cf92838a8676f1a \
  --pin 94dac4697a4e35d2996d25471189b49e948971f14b3202fecbd8fc5865f784f4
cmp assembled.json exchange/locked.json
target/debug/veyndo --commerce resolve assembled.json "$keys"
```

To combine independent catalogues, feed the first output into the next pull as its request. Use a fresh output file on every invocation. The incoming request owns the goal, the native operations and all acceptance cases. Pull refuses to replace a different source or alter a sealed review. It never silently chooses another version. To replace a pin, return to the original draft and compare the two assembled requests with [commerce extend](commerce-ir.md#review-and-hand-off) using your own packages.

## Interoperability contract

* A snapshot is one UTF-8 JSON object with `format` equal to `veyndo.mirror/1` and a `bundles` array. Use 1 to 128 distinct releases per file and at most 1 MiB. A request permits up to eight modules, twelve mirror entries and 256 KiB. Each bundle is the exact `bundle` field from the [native signer](../src/capabilities/extension/artifact.rs).
* Canonical JSON uses recursively sorted object keys, compact UTF-8 serialization and unchanged array order. A pin is the lowercase hexadecimal SHA-256 digest of the canonical bundle. Builders order bundles by pin. A search derives the index from authenticated sources. Search and pull reject the snapshot if any entry fails verification. Split trust domains into separate files so removing one key need not affect unrelated catalogues.
* Verify the hash of `source` against `lock.source`. Verify Ed25519 over the UTF-8 bytes of `veyndo.source/1`, one LF and the lowercase hexadecimal SHA-256 digest of the canonical array `[metadata,lock,manifestSignature,contractSignature]`. See the [independent CLI reader](../sdks/cli/src/commerce/mirror.rs). Pins bind the selected bytes. Operators still need an independent freshness policy for rollbacks and revoked keys.
* The host uses its own keys and checks compatibility, compiled manifest, contract, granted access, dependency order and merchant tests. A valid snapshot conveys no permission to install. A sandbox install needs a distinct reviewer. These commands do not update a shop or deploy a public service.
