//! What orders and payments show for the groups of an experiment, or for a channel since a layout was published, read from the payment ledger in one statement.
use crate::domain::goal::Figures;
use sqlx::PgExecutor;
use veyndo_core::Result;

/// Whose orders are read.
pub enum Orders<'a> {
    /// The carts an experiment assigned, by group.
    Experiment(&'a str),
    /// Every order of a channel since a moment, as the tested group.
    Channel {
        /// The sales channel.
        channel: &'a str,
        /// The moment of the publication.
        since: &'a str,
    },
}

/// The currency, the kind of shop and the unit costs the figures are read with.
pub struct Basis<'a> {
    pub currency: &'a str,
    /// Whether the shop is a private sandbox, where orders carry a simulated payment.
    pub simulated: bool,
    pub products: &'a [String],
    pub costs: &'a [i64],
}

/// The control group and the tested group.
pub async fn figures(
    e: impl PgExecutor<'_>,
    t: &str,
    orders: Orders<'_>,
    b: &Basis<'_>,
) -> Result<[Figures; 2]> {
    let (experiment, channel, since) = match orders {
        Orders::Experiment(id) => (Some(id), None, None),
        Orders::Channel { channel, since } => (None, Some(channel), Some(since)),
    };
    let rows = sqlx::query_file!(
        "src/store/experiment_figures.sql",
        t,
        experiment,
        channel,
        since,
        b.currency,
        b.simulated,
        b.products,
        b.costs
    )
    .fetch_all(e)
    .await?;
    let mut out = [Figures::default(); 2];
    for row in rows {
        out[usize::from(row.arm == 1)] = Figures {
            units: row.units,
            paid_orders: row.paid_orders,
            failed_checkouts: row.failed_checkouts,
            captured_minor: row.captured_minor,
            refunded_minor: row.refunded_minor,
            costed_net_minor: row.costed_net_minor,
            cost_minor: row.cost_minor,
        };
    }
    Ok(out)
}
