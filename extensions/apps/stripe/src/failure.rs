//! Sanitized failures of the Stripe service: explicit rejection, the core's public diagnostic codes and uncertain outcomes that the core must reconcile with the same request key.
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// The public diagnostic codes the core forwards to the merchant; every other provider text stays private.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagnostic {
    MethodUnavailable,
    ConfigurationRequired,
    SavedMethodsUnavailable,
}

impl Diagnostic {
    pub fn code(self) -> &'static str {
        match self {
            Self::MethodUnavailable => "PAYMENT_METHOD_UNAVAILABLE",
            Self::ConfigurationRequired => "PAYMENT_PROVIDER_CONFIGURATION_REQUIRED",
            Self::SavedMethodsUnavailable => "PAYMENT_SAVED_METHODS_UNAVAILABLE",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The request is invalid or refers to another tenant, account, amount or currency.
    Rejected(&'static str),
    /// The caller is not the configured core.
    Unauthorized,
    /// The Stripe object is in a state that does not allow the operation.
    Conflict(&'static str),
    /// A known reason the merchant can fix; the core shows the translated diagnostic.
    Diagnostic(Diagnostic),
    /// The Stripe outcome is unknown (timeout, connection loss, 5xx); reconcile with the same key.
    Uncertain,
    /// Stripe refused the request definitively (4xx) with its error type and code.
    Stripe {
        status: u16,
        kind: String,
        code: String,
        decline: String,
        /// The PaymentIntent a failed confirmation left behind, if any.
        intent: String,
    },
    /// The delegated credential does not cover the payment; the code is the contract's reason.
    Credential(&'static str),
    /// Local storage failed; nothing was confirmed.
    Storage,
}

pub type Outcome<T> = std::result::Result<T, Failure>;

impl From<sqlx::Error> for Failure {
    fn from(_: sqlx::Error) -> Self {
        Self::Storage
    }
}

impl From<veyndo_connector_runtime::Error> for Failure {
    fn from(e: veyndo_connector_runtime::Error) -> Self {
        match e {
            veyndo_connector_runtime::Error::Invalid(s) => Self::Rejected(s),
            veyndo_connector_runtime::Error::Conflict => Self::Conflict("Concurrent change"),
            veyndo_connector_runtime::Error::Database => Self::Storage,
            _ => Self::Uncertain,
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            Self::Rejected(m) => (StatusCode::BAD_REQUEST, json!({"error":m})),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, json!({"error":"Unauthorized"})),
            Self::Conflict(m) => (StatusCode::CONFLICT, json!({"error":m})),
            Self::Diagnostic(d) => (
                StatusCode::CONFLICT,
                json!({"error":"Payment provider refused the operation","code":d.code()}),
            ),
            Self::Uncertain => (
                StatusCode::BAD_GATEWAY,
                json!({"error":"Stripe outcome uncertain; reconcile with the same request key"}),
            ),
            Self::Stripe {
                status, kind, code, ..
            } => (
                if status == 402 {
                    StatusCode::PAYMENT_REQUIRED
                } else {
                    StatusCode::CONFLICT
                },
                json!({"error":"Stripe refused the request","type":kind,"stripeCode":code}),
            ),
            Self::Credential(refusal) => (
                StatusCode::CONFLICT,
                json!({"error":"The delegated credential does not cover this payment","refusal":refusal}),
            ),
            Self::Storage => (
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error":"Payment service storage unavailable"}),
            ),
        };
        let mut r = (status, Json(body)).into_response();
        r.headers_mut()
            .insert("cache-control", "no-store".parse().unwrap());
        r
    }
}
