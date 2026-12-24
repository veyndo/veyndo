//! The dashboard figures of the active business models, counted with the same filters as the lists behind them.
use super::listing::{ActiveModels, Kind, count};
use super::view_sources;
use sqlx::PgConnection;
use veyndo_core::record_page::RecordFilter;
use veyndo_core::request_context::RequestContext;
use veyndo_core::store::planning::plan_for_values;
use veyndo_core::{PortFuture, Result, State, economic_time};
use veyndo_payments::service::payout_provider;
use veyndo_payments::store::split_list::{self, due, owed};
use veyndo_pricing::store::usage_periods::open_units;
use veyndo_studio::domain::business_figures::{
    ActiveAccess, BusinessFigures, Due, DuePayouts, OpenUsage, OwedBack, ReturnsDue, Units,
};
use veyndo_studio::domain::saved_view::{Definition, Page, Source};
use veyndo_studio::ports::BusinessRecords;

/// A return is announced one day ahead.
const DAY: i64 = 86_400;

pub(crate) struct Records;

/// The records of the active models in one state, and how many more no active model stands behind.
struct Counted<'a> {
    tenant: &'a str,
    kind: Kind,
    names: Vec<String>,
}

impl Counted<'_> {
    async fn of(
        &self,
        conn: &mut PgConnection,
        state: &str,
        ends_before: Option<i64>,
    ) -> Result<i64> {
        self.matching(conn, state, ends_before, Some(self.names.clone()))
            .await
    }

    async fn elsewhere(&self, conn: &mut PgConnection, state: &str, here: i64) -> Result<i64> {
        Ok(self.matching(conn, state, None, None).await? - here)
    }

    async fn matching(
        &self,
        conn: &mut PgConnection,
        state: &str,
        ends_before: Option<i64>,
        models: Option<Vec<String>>,
    ) -> Result<i64> {
        let filter = RecordFilter {
            models,
            states: Some(vec![state.into()]),
            ends_before,
            ..RecordFilter::default()
        };
        count(conn, self.tenant, self.kind, &filter).await
    }
}

async fn returns_due(conn: &mut PgConnection, records: Counted<'_>) -> Result<ReturnsDue> {
    let now = economic_time::seconds(&mut *conn, records.tenant).await?;
    let out = records.of(&mut *conn, "handed_over", None).await?;
    Ok(ReturnsDue {
        due: records
            .of(&mut *conn, "handed_over", Some(now + DAY))
            .await?,
        overdue: records.of(&mut *conn, "handed_over", Some(now)).await?,
        elsewhere: records.elsewhere(conn, "handed_over", out).await?,
        out,
        due_before: now + DAY,
    })
}

async fn open_usage(conn: &mut PgConnection, records: Counted<'_>) -> Result<OpenUsage> {
    let periods = records.of(&mut *conn, "open", None).await?;
    let (units, next) = open_units(&mut *conn, records.tenant, Some(&records.names), None).await?;
    Ok(OpenUsage {
        periods,
        units: units
            .into_iter()
            .map(|row| Units {
                meter_unit: row.meter_unit,
                units: row.units,
            })
            .collect(),
        more_units: next.is_some(),
        elsewhere: records.elsewhere(conn, "open", periods).await?,
    })
}

async fn active_access(conn: &mut PgConnection, records: Counted<'_>) -> Result<ActiveAccess> {
    let count = records.of(&mut *conn, "active", None).await?;
    Ok(ActiveAccess {
        count,
        elsewhere: records.elsewhere(conn, "active", count).await?,
    })
}

fn by_currency(rows: Vec<split_list::DuePayouts>) -> Vec<Due> {
    rows.into_iter()
        .map(|row| Due {
            currency: row.currency,
            currency_scale: row.currency_scale,
            shares: row.shares,
            amount_minor: row.amount_minor,
        })
        .collect()
}

/// How many shares the active models have, and how many more no active model stands behind.
fn shares_of(here: &[split_list::DuePayouts], every: &[split_list::DuePayouts]) -> (i64, i64) {
    let sum = |rows: &[split_list::DuePayouts]| rows.iter().map(|row| row.shares).sum::<i64>();
    (sum(here), sum(every) - sum(here))
}

async fn owed_back(conn: &mut PgConnection, records: Counted<'_>) -> Result<OwedBack> {
    let amounts = owed(&mut *conn, records.tenant, Some(&records.names)).await?;
    let every = owed(conn, records.tenant, None).await?;
    let (shares, elsewhere) = shares_of(&amounts, &every);
    Ok(OwedBack {
        shares,
        elsewhere,
        amounts: by_currency(amounts),
    })
}

async fn due_payouts(conn: &mut PgConnection, records: Counted<'_>) -> Result<DuePayouts> {
    let amounts = due(&mut *conn, records.tenant, Some(&records.names)).await?;
    let every = due(&mut *conn, records.tenant, None).await?;
    let (shares, elsewhere) = shares_of(&amounts, &every);
    Ok(DuePayouts {
        shares,
        elsewhere,
        amounts: by_currency(amounts),
        payout_provider: payout_provider::connected(conn, records.tenant).await?,
    })
}

async fn read(a: &State, h: &RequestContext, tenant: &str) -> Result<BusinessFigures> {
    let (settings, _) = super::shop_settings(a, tenant).await?;
    let mut figures = BusinessFigures::default();
    let mut tx = a.db.begin_read_snapshot().await?;
    plan_for_values(&mut tx).await?;
    let active = ActiveModels::read(&mut tx, tenant, &settings.active_business_models).await?;
    for (kind, name) in [
        (Kind::Rentals, "returnsDue"),
        (Kind::Usage, "openUsage"),
        (Kind::Entitlements, "activeAccess"),
        (Kind::Splits, "duePayouts"),
        (Kind::Splits, "owedBack"),
    ] {
        let Some(names) = active.all_names(kind) else {
            continue;
        };
        if !kind.readable(h) {
            figures.withheld.push(name);
            continue;
        }
        let records = Counted {
            tenant,
            kind,
            names,
        };
        match kind {
            Kind::Rentals => figures.returns_due = Some(returns_due(&mut tx, records).await?),
            Kind::Usage => figures.open_usage = Some(open_usage(&mut tx, records).await?),
            Kind::Entitlements => {
                figures.active_access = Some(active_access(&mut tx, records).await?);
            }
            _ if name == "owedBack" => {
                figures.owed_back = Some(owed_back(&mut tx, records).await?);
            }
            _ => figures.due_payouts = Some(due_payouts(&mut tx, records).await?),
        }
    }
    tx.commit().await?;
    Ok(figures)
}

impl BusinessRecords for Records {
    fn figures<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        tenant: &'a str,
    ) -> PortFuture<'a, BusinessFigures> {
        Box::pin(read(a, h, tenant))
    }
    fn sources<'a>(&'a self, a: &'a State, tenant: &'a str) -> PortFuture<'a, Vec<Source>> {
        Box::pin(view_sources::sources(a, tenant))
    }
    fn page<'a>(
        &'a self,
        a: &'a State,
        h: &'a RequestContext,
        tenant: &'a str,
        view: &'a Definition,
        page: &'a Page,
    ) -> PortFuture<'a, serde_json::Value> {
        Box::pin(view_sources::page(a, h, tenant, view, page))
    }
}
