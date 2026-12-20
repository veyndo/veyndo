//! Cashier additions to assisted checkout, including card readers, product lookup and receipt access.
use serde_json::Value;
use veyndo_catalog::types::catalog_page::CatalogCriteria;
use veyndo_checkout::ports::AssistedCheckout;
use veyndo_core::{PortFuture, RequestContext};

pub trait Register: AssistedCheckout {
    /// The payment provider transport, for card readers of the register's provider account; none without card readers.
    fn payments(&self) -> Option<&dyn veyndo_payments::ports::Gateway> {
        None
    }
    /// One page of the channel's catalogue.
    fn catalog<'a>(
        &'a self,
        h: &'a RequestContext,
        criteria: CatalogCriteria,
    ) -> PortFuture<'a, Value>;
    /// One product with its family and prices.
    fn detail<'a>(
        &'a self,
        h: &'a RequestContext,
        id: String,
        criteria: CatalogCriteria,
    ) -> PortFuture<'a, Value>;
    /// The immutable snapshot of an issued receipt after the document, order and PII rights.
    fn receipt<'a>(
        &'a self,
        h: &'a RequestContext,
        order: &'a str,
        id: &'a str,
    ) -> PortFuture<'a, Value>;
}
