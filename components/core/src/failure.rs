//! Stable safe error details shared by HTTP, MCP and agent streams; legacy constructors retain their wire message.
use crate::document_merge::Met;
use crate::observability::diagnostics::Rejection;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
#[derive(Debug)]
pub struct Failure(pub StatusCode, pub String, Problem);
/// Text and documents are boxed: every fallible function returns this by value.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Problem {
    kind: Kind,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<Box<str>>,
    #[serde(flatten)]
    place: Option<Box<Place>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    current_revision: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    approval: Option<Box<Value>>,
    /// The documents whose proposal waits for a person, with both values of every place both sides changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    documents: Option<Box<Waiting>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasons: Option<Box<Value>>,
}
/// Boxed, so that every other error stays small.
#[derive(Debug, Serialize)]
#[serde(transparent)]
struct Waiting(Vec<Met>);
/// What a refusal is about.
#[derive(Debug, Default, Serialize)]
struct Place {
    #[serde(skip_serializing_if = "Option::is_none")]
    pointer: Option<Box<str>>,
    /// The unit of a shop the refusal comes from. A review that writes nothing offers to leave this one as it is.
    #[serde(skip)]
    unit: Option<Box<str>>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    ValidationError,
    AuthenticationRequired,
    PermissionDenied,
    NotFound,
    Conflict,
    QuotaExceeded,
    RateLimited,
    TemporarilyUnavailable,
    ProviderUnavailable,
    InternalError,
    RevisionConflict,
    MergeConflict,
    OutputContractError,
}
impl Kind {
    /// The serialized name, for the redacted rejection log.
    fn name(&self) -> &'static str {
        match self {
            Self::ValidationError => "validation_error",
            Self::AuthenticationRequired => "authentication_required",
            Self::PermissionDenied => "permission_denied",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::QuotaExceeded => "quota_exceeded",
            Self::RateLimited => "rate_limited",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::InternalError => "internal_error",
            Self::RevisionConflict => "revision_conflict",
            Self::MergeConflict => "merge_conflict",
            Self::OutputContractError => "output_contract_error",
        }
    }
}
pub type Error = Failure;
/// Compatibility factory for domain errors; structured details never parse human messages.
#[allow(non_snake_case)]
pub fn Error(status: StatusCode, detail: String) -> Failure {
    Failure::new(status, detail)
}
impl Failure {
    /// A spent allocation is a quota, not a rate limit: retrying cannot succeed.
    pub fn exhausted(mut self, pointer: &str) -> Self {
        self.2.kind = Kind::QuotaExceeded;
        self.2.retryable = false;
        self.place().pointer = Some(pointer.into());
        self
    }
    fn place(&mut self) -> &mut Place {
        self.2.place.get_or_insert_default()
    }
    fn new(status: StatusCode, detail: String) -> Self {
        let kind = match status {
            StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => Kind::ValidationError,
            StatusCode::UNAUTHORIZED => Kind::AuthenticationRequired,
            StatusCode::FORBIDDEN => Kind::PermissionDenied,
            StatusCode::NOT_FOUND => Kind::NotFound,
            StatusCode::CONFLICT => Kind::Conflict,
            StatusCode::PAYLOAD_TOO_LARGE => Kind::QuotaExceeded,
            StatusCode::TOO_MANY_REQUESTS => Kind::RateLimited,
            StatusCode::SERVICE_UNAVAILABLE => Kind::TemporarilyUnavailable,
            StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT => Kind::ProviderUnavailable,
            _ => Kind::InternalError,
        };
        Self(
            status,
            detail,
            Problem {
                kind,
                retryable: matches!(status.as_u16(), 429 | 503),
                scope: None,
                place: None,
                current_revision: None,
                approval: None,
                documents: None,
                reasons: None,
            },
        )
    }
    /// A refusal that another person can lift: `request` names the one action they would approve.
    pub fn needs_approval(detail: String, request: Value) -> Self {
        let mut error = Self::new(StatusCode::FORBIDDEN, detail);
        error.2.approval = Some(Box::new(request));
        error
    }
    /// `scope` is the permission the caller lacks, already resolved to its public name.
    pub fn permission(scope: &str) -> Self {
        let mut error = Self::new(
            StatusCode::FORBIDDEN,
            "Role does not permit this action".into(),
        );
        error.2.scope = Some(scope.into());
        error
    }
    pub fn validation(pointer: &str, detail: String) -> Self {
        let mut error = Self::new(StatusCode::BAD_REQUEST, detail);
        error.place().pointer = Some(pointer.into());
        error
    }
    /// A conflict with one declared part of the request, so that clients can explain it in the reader's language.
    pub fn conflict_at(pointer: &str, detail: String) -> Self {
        let mut error = Self::new(StatusCode::CONFLICT, detail);
        error.place().pointer = Some(pointer.into());
        error
    }
    /// A conflict with several causes, each stated as data, so that clients can show and explain every one of them.
    pub fn conflict_because(detail: String, reasons: impl Serialize) -> Self {
        let mut error = Self::new(StatusCode::CONFLICT, detail);
        error.2.reasons = Some(Box::new(json!(reasons)));
        error
    }
    /// An input refused for several causes, each stated as data for the same purpose.
    pub fn invalid_because(detail: String, reasons: impl Serialize) -> Self {
        let mut error = Self::new(StatusCode::BAD_REQUEST, detail);
        error.2.reasons = Some(Box::new(json!(reasons)));
        error
    }
    /// A service the named part of the request needs is not running; the same request can succeed later.
    pub fn unavailable_at(pointer: &str, detail: String) -> Self {
        let mut error = Self::new(StatusCode::SERVICE_UNAVAILABLE, detail);
        error.place().pointer = Some(pointer.into());
        error
    }
    /// The same refusal, naming the part of the request it concerns.
    pub fn at(mut self, pointer: &str) -> Self {
        self.place().pointer = Some(pointer.into());
        self
    }
    /// The same refusal, naming the part it concerns unless it names one already.
    pub fn or_at(self, pointer: impl FnOnce() -> String) -> Self {
        if self.pointer().is_some() {
            self
        } else {
            self.at(&pointer())
        }
    }
    /// The same refusal, coming from this unit unless it names one already. What the refusal says stays: it may speak of a
    /// model while the unit in its way is an app.
    pub fn about(mut self, unit: &str) -> Self {
        self.place().unit.get_or_insert_with(|| unit.into());
        self
    }
    /// The unit of a shop that would have to stay as it is.
    pub fn unit(&self) -> Option<&str> {
        self.2.place.as_ref()?.unit.as_deref()
    }
    /// Where in the request the refusal lies.
    pub fn pointer(&self) -> Option<&str> {
        self.2.place.as_ref()?.pointer.as_deref()
    }
    pub fn revision(current: i64, detail: &str) -> Self {
        let mut error = Self::new(StatusCode::CONFLICT, detail.into());
        error.2.kind = Kind::RevisionConflict;
        error.2.current_revision = Some(current);
        error
    }
    pub fn revision_at(current: i64, pointer: &str, detail: &str) -> Self {
        let mut error = Self::revision(current, detail);
        error.place().pointer = Some(pointer.into());
        error
    }
    /// A proposal and a person changed the same places: nothing is written until a person chose a side for each.
    pub fn merge(mut documents: Vec<Met>) -> Self {
        let mut error = Self::new(
            StatusCode::CONFLICT,
            "Both sides changed the same place; a person decides which value stays".into(),
        );
        for met in &mut documents {
            met.document = Value::Null;
        }
        error.2.kind = Kind::MergeConflict;
        error.2.documents = Some(Box::new(Waiting(documents)));
        error
    }
    pub fn output_contract() -> Self {
        let mut error=Self::new(StatusCode::BAD_GATEWAY,"App result does not match its declared output contract; inspect the original action before retrying".into());
        error.2.kind = Kind::OutputContractError;
        error.2.retryable = false;
        error
    }
    pub fn problem(&self) -> Value {
        let mut problem = json!(self.2);
        if let Value::Object(fields) = &mut problem {
            fields.insert("code".into(), json!(self.0.as_u16().to_string()));
            fields.insert("status".into(), json!(self.0.as_u16()));
            fields.insert("detail".into(), json!(self.1));
        }
        problem
    }
    pub fn tool_result(&self) -> Value {
        json!({"content":[{"type":"text","text":self.1}],"isError":true,
            "structuredContent":{"errors":[self.problem()]}})
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let retryable = self.2.retryable;
        // The access log reads this extension (redacted, rate-limited); it never reaches the client.
        let rejection = Rejection {
            kind: self.2.kind.name(),
            pointer: self.pointer().map(str::to_owned),
            detail: self.1.clone(),
        };
        let mut response = (self.0, Json(json!({"errors":[self.problem()]}))).into_response();
        response.extensions_mut().insert(rejection);
        if retryable {
            response
                .headers_mut()
                .insert("retry-after", "5".parse().unwrap());
        }
        response
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exhausted_allocation_is_not_a_retryable_rate_limit() {
        let error = Error(StatusCode::TOO_MANY_REQUESTS, "Spent".into()).exhausted("/agentBudget");
        assert_eq!(error.problem()["kind"], "quota_exceeded");
        assert_eq!(error.problem()["retryable"], false);
        assert_eq!(error.problem()["pointer"], "/agentBudget");
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(!response.headers().contains_key("retry-after"));
    }
    #[test]
    fn structured_failures_keep_legacy_messages_and_explicit_safe_context() {
        let permission = Failure::permission("catalog.write").problem();
        assert_eq!(permission["scope"], "catalog.write");
        assert_eq!(permission["kind"], "permission_denied");
        assert_eq!(
            Failure::revision(7, "Changed").problem()["currentRevision"],
            7
        );
        assert!(permission.get("approval").is_none());
        let waiting = Failure::needs_approval("Above".into(), json!({"approvalDigest": "d"}));
        assert_eq!(waiting.0, StatusCode::FORBIDDEN);
        assert_eq!(waiting.problem()["kind"], "permission_denied");
        assert_eq!(waiting.problem()["approval"]["approvalDigest"], "d");
        let result = Failure::validation("/items/0", "Invalid item".into()).tool_result();
        assert_eq!(result["content"][0]["text"], "Invalid item");
        assert_eq!(
            result["structuredContent"]["errors"][0]["pointer"],
            "/items/0"
        );
        assert_eq!(
            Error(StatusCode::TOO_MANY_REQUESTS, "Busy".into()).problem()["retryable"],
            true
        );
        assert_eq!(
            Error(StatusCode::CONFLICT, "Changed".into()).problem()["retryable"],
            false
        );
    }
    #[test]
    fn a_conflict_states_its_reasons_on_every_channel() {
        let reasons = json!([{"code":"missing_capability","capabilityId":"app.erp"}]);
        let error = Failure::conflict_because("Not available".into(), &reasons);
        assert_eq!(error.problem()["status"], 409);
        assert_eq!(error.problem()["reasons"], reasons);
        let tool = error.tool_result();
        assert_eq!(tool["structuredContent"]["errors"][0]["reasons"], reasons);
        assert!(
            Error(StatusCode::CONFLICT, "Changed".into())
                .problem()
                .get("reasons")
                .is_none()
        );
    }
    #[test]
    fn rejection_extension_names_the_serialized_kind_and_pointer() {
        let response = Failure::validation(
            "/address/city",
            "Structured address requires city and country".into(),
        )
        .into_response();
        let rejection = response.extensions().get::<Rejection>().unwrap();
        assert_eq!(rejection.kind, "validation_error");
        assert_eq!(rejection.pointer.as_deref(), Some("/address/city"));
        for status in [400, 401, 403, 404, 409, 413, 429, 500, 502, 503] {
            let failure = Error(StatusCode::from_u16(status).unwrap(), "x".into());
            assert_eq!(json!(failure.2.kind), json!(failure.2.kind.name()));
        }
        let revision = Failure::revision(1, "x");
        assert_eq!(json!(revision.2.kind), json!(revision.2.kind.name()));
        let contract = Failure::output_contract();
        assert_eq!(json!(contract.2.kind), json!(contract.2.kind.name()));
        let merge = Failure::merge(vec![]);
        assert_eq!(json!(merge.2.kind), json!(merge.2.kind.name()));
    }
}
