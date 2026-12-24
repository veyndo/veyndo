# MCP transport

`transport.rs` preserves app MCP opt-in and request-scoped read memoization.
It calls the existing capability dispatch; it does not own prices or permissions.
The parent `mcp.rs` owns request authentication and JSON-RPC framing.

`storefront_views.rs` links tools to the kit view `ui://veyndo/kit/storefront` and adds each
result's part payload; `catalog_documents.rs` returns interface documents to hosts that announce support for MCP Apps;
`business_views.rs` reads the answers of the business-model and kernel
tools for it, `record_views.rs` turns its rentals, contracts and payouts into the record list,
and `business_parts.rs` holds the props of the parts they fill. A payload states
only what the answer states. Its cases are shared with the view's own test in
`fixtures/business-tool-views.json`.

`poppy.rs` publishes the discovery document for personal agents under a configured shop domain.

`protocol.rs` reads the JSON-RPC envelope and `tools/call` parameters through
typed views (`Envelope`, `CallParams`) and builds tool results from `ToolResult`;
`mcp.rs` announces `ServerCapabilities`.

## Open JSON

| Place | Reason |
| --- | --- |
| JSON-RPC `id` | Echoed unchanged; JSON-RPC 2.0 allows a string, number or null. |
| `RpcRequest.params` (`Raw`) and `tools/call` `arguments` | Tool inputs are open by protocol; each native operation or app tool validates them against its own input schema. |
| Results (`structuredContent`, `result`, resource contents) | The native operation's or app's output passed through unchanged. |
| App tool descriptors in `tools/list` | Published by the app gateway owner; only `name` is read (`ToolName`). |
| `initialize` client `capabilities.extensions` | Open MCP extension map; only the MCP Apps `mimeTypes` list is read. |
| `storefront_views.rs` resource documents | MCP Apps resource payloads built for the client UI, not read back. |
