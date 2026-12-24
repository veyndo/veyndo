# Shared inference configuration

- `settings.rs`: central operator configuration, five-second replica cache, authenticated encryption of write-only keys and server-only embedding/image connections.
- `probe.rs`: operator readiness (disabled, missing key, unconfigured Ollama placeholder, loopback in a hosted deployment) and the model-list connection test; a stored key is only sent to the saved endpoint.
- `sovereign.rs`: sovereign mode. One operator setting or `SOVEREIGN_AI=true` admits only the local route on a self-hosted endpoint; embeddings and the reranker pass the same gate, hosted providers and images are refused. It also builds the host-only report merchants see.
- `request.rs`, `protocol.rs`, `schema.rs`, `tools.rs`: the wire formats of the providers, strict schemas and read-tool calls.
- `budget.rs`: reserves the full envelope of a call before it leaves the server and never refunds an uncertain one. `meter.rs` records the answered calls and their tokens beside it.
- `provider_tests.rs`: native response parsing, strict schemas and truncation contracts.

`../inference.rs` owns provider protocols. The `platform` selection resolves the current central default at request time. Explicit provider/model choices remain available; disabled providers reject requests. API keys never enter browser responses. Encryption uses a persistent `PLATFORM_SECRET_KEY` (64 hexadecimal characters); retain it alongside database backups.

The embedding model stays separately pinned by `EMBEDDING_MODEL`: raising `EMBEDDING_MODEL_REVISION` embeds every shop again in small steps. Images inherit the OpenAI connection and need `IMAGE_GENERATION_ENABLED=true`; `OPENAI_IMAGE_MODEL` selects another model than the default. Neither setting starts paid work by itself.
