# Knowledge index

Tenant-scoped PostgreSQL knowledge relations and a rebuildable private Qdrant search index.

- `embeddings.rs`: Bounded batches of embeddings from Ollama or an OpenAI-compatible endpoint.
- `relations.rs`: Relations and their provenance in the same transaction as the commerce data.
- `search.rs`: Hybrid search over exact terms and vectors; candidates are read again from the current rows.
- `rerank.rs`: Optional reranking of at most 24 texts; without the provider the fused order stays.
- `vectors.rs`: Private Qdrant collections per model and the durable index queue in PostgreSQL.
- `vector_cache.rs`: Short-lived cache of verified collection settings.
- `vector_namespace.rs`: Namespaces of the collections and deletion of a projection through its alias.

The [source inventory](../../../../docs/module-inventory.md) is checked in CI.
