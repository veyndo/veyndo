//! What the shop published about the offers in an order, for orders whose lines do not say it themselves.
use crate::domain::sold_parts::OfferTerms;
use sqlx::PgConnection;
use std::sync::OnceLock;
use veyndo_core::PortFuture;
use veyndo_pricing::offer::OfferLineRef;

pub trait SoldOffers: Send + Sync {
    /// What usage of the counted lines among `sold` costs. A line of an offer nobody finds any more is left out.
    fn usage<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        tenant: &'a str,
        sold: &'a [OfferLineRef],
    ) -> PortFuture<'a, OfferTerms>;
}

static OFFERS: OnceLock<Box<dyn SoldOffers>> = OnceLock::new();
pub fn install_offers(provider: Box<dyn SoldOffers>) {
    let _ = OFFERS.set(provider);
}
/// None in a server without composed offers: its orders hold none.
pub(crate) fn offers() -> Option<&'static dyn SoldOffers> {
    OFFERS.get().map(Box::as_ref)
}
