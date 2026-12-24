# src/documents

Knowledge documents and product questions. The intelligence component owns the domains, their rights and the retrieval.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`domain_search.rs`](domain_search.rs): Knowledge domain search route; the intelligence component owns the domains, their rights and the retrieval.
- [`knowledge_host.rs`](knowledge_host.rs): The server side of the knowledge port: model context, product detail, catalogue localization and private app evidence.
- [`mod.rs`](mod.rs): Source-bound knowledge ingestion, retrieval and product questions share tenant/product visibility.
- [`preview.rs`](preview.rs): Retrieval preview route; the intelligence component owns the audience and locale rules.
- [`product_knowledge.rs`](product_knowledge.rs): Product knowledge route; the intelligence component owns the facts and graph evidence.
- [`questions.rs`](questions.rs): Product question route; the intelligence component owns the answer, its citations and the re-admission.
- [`tools.rs`](tools.rs): Knowledge workspace/source MCP tools delegate to the same authorized HTTP operations and schemas.

Owned by a component:

- [`content.rs`](../../components/catalog/src/domain/content.rs): Field-level content fallback: a missing or `null` translation inherits the main language, an empty one stays empty.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.
