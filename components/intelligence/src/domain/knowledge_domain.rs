//! The four knowledge domains, the source kinds that belong to each, and how complete a retrieval over them was.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};

/// The four V5 Knowledge Graph domains, strictly separated from authoritative kernel ledgers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeDomain {
    Enterprise,
    BusinessModel,
    SoftwareArchitecture,
    Experience,
}

impl KnowledgeDomain {
    pub const ALL: [Self; 4] = [
        Self::Enterprise,
        Self::BusinessModel,
        Self::SoftwareArchitecture,
        Self::Experience,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enterprise => "enterprise",
            Self::BusinessModel => "business_model",
            Self::SoftwareArchitecture => "software_architecture",
            Self::Experience => "experience",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "enterprise" => Some(Self::Enterprise),
            "business_model" => Some(Self::BusinessModel),
            "software_architecture" => Some(Self::SoftwareArchitecture),
            "experience" => Some(Self::Experience),
            _ => None,
        }
    }

    /// Knowledge Graph retrieval never mutates authoritative stock, payment, booking, or agreement ledgers.
    pub fn allows_authoritative_ledger_write(self) -> bool {
        false
    }

    /// The right that reading this domain needs besides `knowledge.read`: the one its origins need.
    pub fn origin_permission(self) -> Option<&'static str> {
        match self {
            Self::BusinessModel => Some("settings.read"),
            Self::SoftwareArchitecture => Some("apps.read"),
            Self::Enterprise | Self::Experience => None,
        }
    }
}

/// The domain a source kind belongs to; it is stored with the source when the source is written.
pub fn classify_source_domain(source_kind: &str) -> KnowledgeDomain {
    match source_kind.trim().to_ascii_lowercase().as_str() {
        "model" | "profile" | "offer_plan" | "pricing" | "policy" => KnowledgeDomain::BusinessModel,
        "manifest" | "app" | "contract" | "route" | "api" | "operation" => {
            KnowledgeDomain::SoftwareArchitecture
        }
        "experiment" | "scenario" | "feedback" | "repair" | "attempt" | "ui_qa" => {
            KnowledgeDomain::Experience
        }
        _ => KnowledgeDomain::Enterprise,
    }
}

/// Whether the vector half of a source search took part. A search that could not run says so with
/// its reason, so nobody reads its remaining lexical hits, or their absence, as a complete answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticState {
    Used,
    /// The caller asked for lexical evidence only.
    NotRequested,
    /// No admitted source carries a vector of the current model yet.
    NotIndexed,
    Unavailable(&'static str),
}

impl SemanticState {
    /// The state as evidence and API answers carry it.
    pub fn describe(self) -> Value {
        match self {
            Self::Used => json!({"state": "used"}),
            Self::NotRequested => json!({"state": "not_requested"}),
            Self::NotIndexed => json!({"state": "not_indexed"}),
            Self::Unavailable(reason) => json!({"state": "unavailable", "reason": reason}),
        }
    }
}

/// The passages of a source search and the state of its vector half.
#[derive(Clone, Debug)]
pub struct Retrieval {
    pub sources: Value,
    pub semantic: SemanticState,
}

/// One domain's passages and the relations of the records behind them, as planning, saved contexts,
/// run evidence and API answers carry them; never an authoritative ledger.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DomainContext {
    pub domain: Value,
    /// False when the credential may not read the domain; nothing was searched then.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub permission: Value,
    pub authoritative_ledger: Value,
    pub storage_owner: Value,
    /// Whether the search was complete.
    pub semantic: Value,
    /// The passages, or a marker when they did not fit a prompt.
    pub sources: Value,
    pub relations: Value,
    /// The compiled contracts of the installed apps (software architecture in planning).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub system_index: Value,
    /// What other shops of this installation offer for the request (software architecture in planning).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub shared: Value,
    /// The latest experiment results (experience).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub experiment_results: Value,
    /// The latest attempts of this shop that ended without a result (experience).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub recent_attempts: Value,
}

impl DomainContext {
    /// The answer of a domain search.
    pub fn found(domain: KnowledgeDomain, found: Retrieval, relations: Vec<Value>) -> Self {
        Self {
            domain: json!(domain.as_str()),
            authoritative_ledger: json!(domain.allows_authoritative_ledger_write()),
            storage_owner: json!("intelligence_pg_qdrant"),
            semantic: found.semantic.describe(),
            sources: found.sources,
            relations: json!(relations),
            ..Self::default()
        }
    }

    /// The answer for a credential without the right to read the domain.
    pub fn denied(domain: KnowledgeDomain) -> Self {
        Self {
            domain: json!(domain.as_str()),
            permission: json!(false),
            authoritative_ledger: json!(domain.allows_authoritative_ledger_write()),
            ..Self::default()
        }
    }

    /// The context as run evidence keeps it: every source with its identity, without its text.
    /// Whoever may read the run later need not have the right to read what the source describes.
    pub fn without_text(&self) -> Self {
        let mut kept = self.clone();
        for source in kept.sources.as_array_mut().into_iter().flatten() {
            if let Some(source) = source.as_object_mut() {
                source.remove("text");
            }
        }
        kept
    }
}

/// The identity of a passage.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct PassageIdentity {
    #[serde(deserialize_with = "lenient")]
    pub source_id: Option<String>,
    pub content_hash: Value,
    /// The record a system-owned source describes.
    #[serde(deserialize_with = "lenient")]
    pub origin: Option<Origin>,
}

/// The record a system-owned source describes.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Origin {
    pub kind: String,
    pub id: String,
}

/// The identities of a passage list; the marker of omitted passages has none.
pub fn passages(sources: &Value) -> impl Iterator<Item = PassageIdentity> + '_ {
    sources
        .as_array()
        .into_iter()
        .flatten()
        .map(view::<PassageIdentity>)
        .filter(|p| p.source_id.is_some())
}

/// The passages of a domain a plan was really given: source and content identity, no text, each
/// once. A domain that contributed nothing, or whose passages did not fit the prompt, is not listed.
pub fn used_domains(contributions: &[(KnowledgeDomain, &Value)]) -> Value {
    json!(
        KnowledgeDomain::ALL
            .iter()
            .filter_map(|domain| {
                let mut used = Vec::new();
                for (_, sources) in contributions.iter().filter(|(d, _)| d == domain) {
                    for p in passages(sources) {
                        let identity =
                            json!({"sourceId": p.source_id, "contentHash": p.content_hash});
                        if !used.contains(&identity) {
                            used.push(identity);
                        }
                    }
                }
                (!used.is_empty()).then(|| json!({"domain": domain.as_str(), "sources": used}))
            })
            .collect::<Vec<_>>()
    )
}

/// A read the model requested itself, as the tool trace keeps it.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ToolRead {
    #[serde(deserialize_with = "lenient")]
    tool: Option<String>,
    #[serde(deserialize_with = "lenient")]
    result: ToolReadResult,
}

/// The parts of a knowledge read that say what the model received.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ToolReadResult {
    #[serde(deserialize_with = "lenient")]
    domain: Option<String>,
    sources: Value,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    content_hash: Value,
}

/// The knowledge the model read itself with a tool, by domain: the passages of a search or one
/// opened source. An answer that did not fit the trace carries a marker and no source.
pub fn read_domains(trace: &[Value]) -> Vec<(KnowledgeDomain, Value)> {
    trace
        .iter()
        .map(view::<ToolRead>)
        .filter_map(|read| {
            let result = read.result;
            match read.tool.as_deref()? {
                "knowledge.domain.search" => Some((
                    KnowledgeDomain::parse(result.domain.as_deref()?)?,
                    result.sources,
                )),
                "knowledge.preview" => Some((KnowledgeDomain::Enterprise, result.sources)),
                // Only merchant sources can be opened by their ID.
                "knowledge.source.detail" => Some((
                    KnowledgeDomain::Enterprise,
                    json!([{"sourceId": result.id?, "contentHash": result.content_hash}]),
                )),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_knowledge_domains_stay_separated_from_authoritative_ledgers() {
        assert_eq!(KnowledgeDomain::ALL.len(), 4);
        for d in KnowledgeDomain::ALL {
            assert_eq!(KnowledgeDomain::parse(d.as_str()), Some(d));
            assert!(!d.allows_authoritative_ledger_write());
        }
        assert_eq!(KnowledgeDomain::parse("ledger"), None);
        let wrapped = json!(DomainContext::found(
            KnowledgeDomain::SoftwareArchitecture,
            Retrieval {
                sources: json!([{"sourceId": "s1:0"}]),
                semantic: SemanticState::Used,
            },
            vec![],
        ));
        assert_eq!(wrapped["domain"], "software_architecture");
        assert_eq!(wrapped["authoritativeLedger"], false);
        assert_eq!(wrapped["storageOwner"], "intelligence_pg_qdrant");
        assert_eq!(wrapped["semantic"], json!({"state": "used"}));
        assert_eq!(wrapped["sources"][0]["sourceId"], "s1:0");
        for (kind, domain) in [
            ("manifest", KnowledgeDomain::SoftwareArchitecture),
            ("app", KnowledgeDomain::SoftwareArchitecture),
            ("offer_plan", KnowledgeDomain::BusinessModel),
            ("model", KnowledgeDomain::BusinessModel),
            ("experiment", KnowledgeDomain::Experience),
            ("scenario", KnowledgeDomain::Experience),
            ("repair", KnowledgeDomain::Experience),
            ("attempt", KnowledgeDomain::Experience),
            ("document", KnowledgeDomain::Enterprise),
            ("guidance", KnowledgeDomain::Enterprise),
        ] {
            assert_eq!(classify_source_domain(kind), domain, "{kind}");
        }
    }

    #[test]
    fn an_unavailable_search_names_its_reason_and_differs_from_an_empty_one() {
        let failed = json!(DomainContext::found(
            KnowledgeDomain::Experience,
            Retrieval {
                sources: json!([]),
                semantic: SemanticState::Unavailable("vector_index_unavailable"),
            },
            vec![],
        ));
        let empty = json!(DomainContext::found(
            KnowledgeDomain::Experience,
            Retrieval {
                sources: json!([]),
                semantic: SemanticState::NotIndexed,
            },
            vec![],
        ));
        assert_ne!(failed, empty);
        assert_eq!(
            failed["semantic"],
            json!({"state": "unavailable", "reason": "vector_index_unavailable"})
        );
    }

    #[test]
    fn only_domains_whose_passages_reached_the_plan_are_recorded() {
        let given = json!([{"sourceId":"d:0","contentHash":"h","text":"private"},
            {"omittedRecords":2,"readToolsRequired":true}]);
        let nothing = json!([]);
        let omitted = json!({"omitted":true,"reason":"context_byte_budget"});
        assert_eq!(
            used_domains(&[
                (KnowledgeDomain::Enterprise, &given),
                (KnowledgeDomain::BusinessModel, &nothing),
                (KnowledgeDomain::Experience, &omitted),
            ]),
            json!([{"domain":"enterprise","sources":[{"sourceId":"d:0","contentHash":"h"}]}])
        );
    }

    #[test]
    fn evidence_keeps_identities_and_a_saved_context_reads_back() {
        let context = DomainContext {
            sources: json!([{"sourceId":"d:0","text":"private","origin":{"kind":"app","id":"a"}}]),
            ..DomainContext::denied(KnowledgeDomain::SoftwareArchitecture)
        };
        let kept = json!(context.without_text());
        assert_eq!(
            kept,
            json!({"domain":"software_architecture","permission":false,"authoritativeLedger":false,"storageOwner":null,"semantic":null,"relations":null,
                "sources":[{"sourceId":"d:0","origin":{"kind":"app","id":"a"}}]})
        );
        let read: DomainContext = view(&kept);
        let origin = passages(&read.sources).next().unwrap().origin.unwrap();
        assert_eq!((origin.kind.as_str(), origin.id.as_str()), ("app", "a"));
        // A context saved before domains had passages of their own.
        let old: DomainContext = view(&json!({"omitted":true,"reason":"context_byte_budget"}));
        assert_eq!(passages(&old.sources).count(), 0);
    }
}
