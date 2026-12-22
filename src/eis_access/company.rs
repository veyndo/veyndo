//! The companies a signed-in employee may act for: which kernel principal their request then uses, which agreements they reach with it and what they may bind.
#[cfg(not(feature = "b2b"))]
pub(super) use absent::Seats;
#[cfg(feature = "b2b")]
pub(super) use installed::Seats;

#[cfg(feature = "b2b")]
mod installed {
    use crate::foundation::App;
    use crate::modular_commerce::{kernel_store_for_app, map_kernel_err};
    use serde_json::Value;
    use veyndo_b2b::domain::representation::{self, Seat};
    use veyndo_b2b::store::units;
    use veyndo_core::Result;

    /// The employee's active memberships.
    pub(crate) struct Seats(Vec<Seat>);

    impl Seats {
        pub(crate) async fn load(a: &App, t: &str, account: &str) -> Result<Self> {
            if !crate::project::process_includes("b2b") {
                return Ok(Self(Vec::new()));
            }
            let mut tx = a.core.db.begin().await?;
            Ok(Self(units::seats(&mut tx, t, account).await?))
        }

        /// Whether the employee currently belongs to the company.
        pub(crate) fn of(&self, company: &str) -> bool {
            self.0.iter().any(|seat| seat.company == company)
        }

        pub(crate) fn buys(&self, company: &str) -> bool {
            representation::holds(&self.0, company, "buy")
        }

        /// Whether the employee sees the orders of this unit.
        pub(crate) fn reads_orders(&self, company: &str, unit: &str) -> bool {
            self.0.iter().any(|seat| {
                seat.company == company && seat.unit == unit && seat.member.allows("companyOrders")
            })
        }

        /// The order, if one of the units whose orders the employee sees placed it.
        pub(crate) async fn unit_order(
            &self,
            a: &App,
            t: &str,
            order: &str,
        ) -> Result<Option<Value>> {
            for seat in self.0.iter().filter(|s| s.member.allows("companyOrders")) {
                let mut tx = a.core.db.begin().await?;
                let found = units::orders(&mut tx, t, &seat.unit, Some(order)).await?;
                if let Some(found) = found.into_iter().next() {
                    return Ok(Some(found.data));
                }
            }
            Ok(None)
        }

        /// Refuses to bind a quote the company's units do not leave to this employee.
        pub(crate) async fn may_bind(
            &self,
            a: &App,
            t: &str,
            company: &str,
            quote: Option<&str>,
        ) -> Result<()> {
            // The verb itself answers a missing, unknown or foreign quote.
            let Some(quote) = quote else { return Ok(()) };
            let quote = match kernel_store_for_app(a).get_quote(t, quote).await {
                Ok(quote) => quote,
                Err(missing) if missing.code == "validation_error" => return Ok(()),
                Err(failed) => return Err(map_kernel_err(failed)),
            };
            representation::binds_directly(
                &self.0,
                company,
                &quote.currency,
                u64::try_from(quote.total_minor).unwrap_or(u64::MAX),
            )
        }
    }
}

#[cfg(not(feature = "b2b"))]
mod absent {
    use crate::foundation::App;
    use serde_json::Value;
    use veyndo_core::Result;

    /// Without company purchasing nobody acts for a company.
    pub(crate) struct Seats;

    impl Seats {
        pub(crate) async fn load(_: &App, _: &str, _: &str) -> Result<Self> {
            Ok(Self)
        }
        pub(crate) fn of(&self, _: &str) -> bool {
            false
        }
        pub(crate) fn buys(&self, _: &str) -> bool {
            false
        }
        pub(crate) fn reads_orders(&self, _: &str, _: &str) -> bool {
            false
        }
        pub(crate) async fn unit_order(&self, _: &App, _: &str, _: &str) -> Result<Option<Value>> {
            Ok(None)
        }
        pub(crate) async fn may_bind(
            &self,
            _: &App,
            _: &str,
            _: &str,
            _: Option<&str>,
        ) -> Result<()> {
            Ok(())
        }
    }
}
