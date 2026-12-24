# src/developer

App Studio at the server. The apps component owns versions, reviews and drafts; this folder calls the model, the build runner and the installer.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`agent_connection.rs`](agent_connection.rs): Credential-free local coding-agent connection shared by native editors.
- [`brief.rs`](brief.rs): One brief gets one answer: a proposal as an immutable draft, the entry of the system index that already does it or that another shop offers, or a reason why App Studio cannot build it.
- [`builds.rs`](builds.rs): App Studio builds live in the apps component; this module supplies the shop main language and the payment provider actions.
- [`generation.rs`](generation.rs): Structured provider output becomes a reviewable immutable manifest; it cannot write files or call shell tools.
- [`hook_generation.rs`](hook_generation.rs): Writes a checkout rule with a model: one run fixes the contract and its examples, a second one writes the program, the runner compiles it in the locked container and the test bench runs the examples on the result.
- [`mod.rs`](mod.rs): Prompt-generated declarative apps and native coding-agent handoff, never unsandboxed model code.
- [`model_run.rs`](model_run.rs): One model call of App Studio: it holds an inference slot of this process and of the cluster only while the model answers, and every call counts against the daily AI quota of the shop.
- [`modules.rs`](modules.rs): Native Rust modules in App Studio.
- [`reviews.rs`](reviews.rs): The reviews of an App Studio build at the server: it adds what only it knows (the system index and the shop language), lets a model judge on request, opens the review page for the browser runner and turns its measurement into the interface review.
- [`routes.rs`](routes.rs): Developer HTTP transport and coding-agent task export; explicit staging precedes live release.
- [`run_builds.rs`](run_builds.rs): App Studio for agent runs: one build from an approved brief, the build an interrupted attempt already saved, and taking a released build back.
- [`runner.rs`](runner.rs): App Studio work for the signed runner (`scripts/glass_qa_runner.py`): it leases hook builds and interface measurements of any shop, reports that it still works on them and sends back what it measured.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

Generation keeps existing same-identity action access settings; new synthesized native actions default to MCP off. Task exports include the editor reference, choice, automation and scope contracts documented in [guided apps](../../docs/app-assistants.md).

In `components/apps/src/domain/`, `generation_brief.rs` compiles the bounded description of an app (entities, settings, placements) into ordinary native views, bindings and handlers. It owns no business model and no executor. `generation_bindings.rs` completes missing data bindings without widening a restricted list of actions. All outputs still pass the current native validator and package admission.

Saved versions are immutable. Their digests, history, archive and staging under a row lock belong to
[`build_versions.rs`](../../extensions/services/app-storage/src/build_versions.rs), the private autosaves to
[`drafts.rs`](../../extensions/services/app-storage/src/drafts.rs) of the shared storage crate.
[`app_builds.rs`](../../components/apps/src/service/app_builds.rs) checks the developer rights, the environment the shop
owns, the compiled package and the approval, then calls the real installer in the same transaction. A failure commits
nothing. Going live stays with the [release](../staging/README.md), which checks the rights and the live version of
every selected unit.
