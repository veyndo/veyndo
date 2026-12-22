//! Source-bound knowledge ingestion, retrieval and product questions share tenant/product visibility.
use crate::auth::SecureRoutes;
use crate::foundation::App;
use axum::Router;
use axum::routing::get;
use axum::routing::post;
use knowledge_host::Knowledge;
use veyndo_intelligence::service::product_questions;
mod domain_search;
mod ingestion;
mod knowledge_host;
mod lifecycle;
mod preview;
mod product_knowledge;
mod tools;
pub(crate) use tools::{knowledge_invoke, knowledge_schema};
mod parser;
mod questions;
mod retrieval;
pub(crate) use ingestion::*;
pub(crate) use parser::extract_pdf;
pub(crate) use questions::*;
pub(crate) use retrieval::*;
pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/knowledge/documents",
            &[("GET", "knowledge.read"), ("POST", "knowledge.write")],
            get(list)
                .post(ingest)
                .layer(axum::extract::DefaultBodyLimit::max(256 * 1024)),
        )
        .secure_route(
            "/api/knowledge/documents/upload",
            &[("POST", "knowledge.write")],
            post(upload).layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .secure_route(
            "/api/knowledge/workspace",
            &[("GET", "knowledge.read")],
            get(veyndo_intelligence::http::workspace::workspace),
        )
        .secure_route(
            "/api/knowledge/product/{id}",
            &[("GET", "knowledge.read")],
            get(product_knowledge::product_knowledge),
        )
        .secure_route(
            "/api/knowledge/preview",
            &[("POST", "knowledge.read")],
            post(preview::preview),
        )
        .secure_route(
            "/api/knowledge/domains/search",
            &[("POST", "knowledge.read")],
            post(domain_search::search),
        )
        .secure_route(
            "/api/knowledge/documents/{id}",
            &[
                ("GET", "knowledge.read"),
                ("PUT", "knowledge.write"),
                ("PATCH", "knowledge.write"),
            ],
            get(lifecycle::detail)
                .put(publish)
                .patch(lifecycle::edit)
                .layer(axum::extract::DefaultBodyLimit::max(256 * 1024)),
        )
        .secure_route(
            "/api/knowledge/documents/{id}/lifecycle",
            &[("POST", "knowledge.write")],
            post(lifecycle::lifecycle),
        )
        .secure_route(
            "/api/knowledge/documents/{id}/index",
            &[("POST", "knowledge.write")],
            post(index),
        )
        .route("/store-api/product/{id}/questions", post(question))
}

pub(crate) use lifecycle::edit as restore_edit;
