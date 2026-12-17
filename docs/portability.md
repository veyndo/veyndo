# Portable extension comparisons

The [TRANSCEND compiler](https://github.com/sthamann/shopware-transcend/tree/0d539fd1f75b7ff2df6bda4b5efd5caaa958e380) reads source files and produces the graph, mapping plan and manifest. The [Veyndo adapter](../scripts/portability.py) accepts a local trusted compiler checkout and a local extension directory or archive. The source remains data. The [Rust comparison](../src/capabilities/portability.rs) validates the generated manifest through the host and evaluates bounded cases through the original settings, field and lifecycle rules. No PHP, remote service, shop writes or install requests are executed.

## Reproduce

Build the Veyndo server binary from the repository root. The first command checks the committed projection without any external checkout. The next one rebuilds it with TRANSCEND. Choose a new output directory. Set ZX to the trusted checkout path and select the pinned Shopware symbols.

```sh
cargo build --locked --bin veyndo
sample=evaluations/portability/shopware
target/debug/veyndo --commerce compare "$sample/origin.json" "$sample/plan.json" "$sample/manifest.json" "$sample/cases.json"
ZX_SHOPWARE=6.7.17.0 python3 scripts/portability.py "$ZX" "$sample.json" output --fixture --cases "$sample/cases.json"
```

The Python command exits with 10 for discrepancies or untested targets. This is expected for the sample. The native command returns the detailed report even for differences. Inspect `casesMatch` and `unresolved` together. The example tests the settings and entity rules. Its list and save calls and UI remain unexecuted. For a real source omit `--fixture`. Without a case file the command only writes origin, plan and manifest.

The case format binds an independently supplied source tree hash and exact expected permission set. Each observation has a unique ID, a graph node, a normalized target, an optional prior state, input and expected outcome. A settings case supplies a single key. An accepted update compares the actual public projection, so a secret value must never occur in expected output. Entity cases check record acceptance on private, managed entities without linked or translated fields. Each mapped target requires both an accepted and a denied observation. Case results carry only hashes of the corresponding outputs. Use synthetic values and protect all local source and case files.

An automatic mapping can still be behaviorally wrong. Partially mapped cards stay open even when their individual fields pass. The report never grants installation or asserts full source equivalence. Use a separate source runtime and independent execution evidence for that decision.

## Measured scope

Nine normalized cases passed on the three [synthetic packages](../evaluations/portability). The test suite also changes the declared outcome, permission list, source hash and graph nodes and checks the refusal or difference in each case.

The second check uses seven real declaration files from three upstream repositories. [The probe](../scripts/testing/portability_probes.py) pins each Git blob by SHA and copies only those files to a temporary directory. It compares field expectations derived from the declarations. It does not import the source into Veyndo or run a complete plugin.

| Upstream source | Files | Observations matched | Remaining gap |
| --- | ---: | ---: | --- |
| [Shopware plugin](https://github.com/shopware/SwagPlatformSecurity) | 2 | 2 of 2 | Boolean configuration only. No plugin runtime |
| [WooCommerce product settings](https://github.com/woocommerce/woocommerce/tree/trunk/plugins/woocommerce) | 2 | 3 of 4 | The generated string accepts an unknown weight unit. The original selection is lost. The converter also caps this card at 16 settings |
| [Magento GiftMessage](https://github.com/magento/magento2/tree/2.4-develop/app/code/Magento/GiftMessage) | 3 | 4 of 4 | Two normalized yes or no settings only. No gift message behavior |

```sh
python3 scripts/testing/portability_probes.py "$ZX" shopware "$SHOPWARE_PLUGIN"
python3 scripts/testing/portability_probes.py "$ZX" woocommerce "$WOOCOMMERCE_PLUGIN"
python3 scripts/testing/portability_probes.py "$ZX" magento "$MAGENTO_GIFT_MESSAGE"
```

The supplied roots are the plugin directory, `plugins/woocommerce` and `app/code/Magento/GiftMessage` respectively. All three probes exit with 10 because original runtimes are outside the projection. A source change fails the pinned input check. Never interpret a count of matched settings as the percent of an extension that works.
