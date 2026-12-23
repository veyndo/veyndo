# Capability catalogue

`registry.rs` binds each native operation once to its catalogue name, input schema,
domain owner, read-agent exposure and its typed facts, from which the MCP safety hints follow. `admission.rs`
applies current domain permissions before discovery and execution; domain handlers
still own object, PII, CAS and business checks. Metadata never grants access.

`facts.rs` declares the typed facts of every operation (permission, reversibility,
risk, data, side effects, graph edges); `registry.rs` refuses a missing, stale or
contradictory declaration and a test proves the permissions match admission.
`planner.rs` serves `merchant.operations.list` and `merchant.operations.check` from the
registry; `surfaces.rs` declares the UCP capabilities and the operations behind them,
from which UCP discovery and the buyer allowlist are generated.

`schema.rs` owns native input descriptions, `outputs.rs` shared result contracts; `catalog.rs` joins native
operations with those of the shop's memory. Native and app tools share one description
([`tool_contract.rs`](../../components/core/src/tool_contract.rs)). `dispatch.rs` selects the existing domain owner; it does not
implement another business service. See [the operation registry](../../docs/business-capabilities.md#the-operation-registry-underneath)
for the boundary and its limits.

Domain selection returns a boxed future synchronously before polling the child.
Do not rebuild one asynchronous match that embeds every domain future: debug and
coverage poll frames can overflow the worker stack even when the future state is
small. Keep native permissions unchanged and run real HTTP/MCP domain suites.

## Open JSON

| Place | Reason |
| --- | --- |
| `schema.rs` input and output schemas | JSON Schema documents are open by definition; grid fields are extended with `document::merge`. |
| Operation input `Value` handed to domain owners | Each owner reads its arguments through its own typed request struct; `dispatch.rs` reads only the routed `id`/`productId` (`DirectTarget`). |
| `registry::export` schemas | The offline contract export embeds each operation's schemas unchanged inside the typed `ExportedOperation`. |
