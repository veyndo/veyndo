//! The register extends shared assisted checkout with card readers, catalogue lookup and receipt snapshots.
use crate::checkout::Assisted;
use axum::extract::{FromRef, Path, Query, State};
use serde_json::Value;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_core::{PortFuture, RequestContext};

impl veyndo_pos::ports::Register for Assisted<'_> {
    fn payments(&self) -> Option<&dyn veyndo_payments::ports::Gateway> {
        Some(&self.payments)
    }
    fn catalog<'a>(
        &'a self,
        h: &'a RequestContext,
        criteria: CatalogCriteria,
    ) -> PortFuture<'a, Value> {
        Box::pin(async move {
            Ok(
                crate::catalog_routes::catalog_page(State(self.app.clone()), h.clone(), criteria)
                    .await?
                    .0,
            )
        })
    }
    fn detail<'a>(
        &'a self,
        h: &'a RequestContext,
        id: String,
        criteria: CatalogCriteria,
    ) -> PortFuture<'a, Value> {
        Box::pin(async move {
            Ok(crate::commerce::product_detail(
                State(FromRef::from_ref(self.app)),
                h.clone(),
                Path(id),
                Query(criteria),
            )
            .await?
            .0)
        })
    }
    fn receipt<'a>(
        &'a self,
        h: &'a RequestContext,
        order: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Value> {
        Box::pin(crate::operations::receipt_snapshot(self.app, h, order, id))
    }
}
