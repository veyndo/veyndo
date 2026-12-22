//! The companies a signed-in employee may act for: which kernel principal their request then uses, which agreements they reach with it and what they may bind.
#[cfg(not(feature = "b2b"))]
pub(super) use absent::Seats;
#[cfg(feature = "b2b")]
pub(super) use installed::Seats;

#[cfg(feature = "b2b")]
mod installed {
    use super::super::Claim;
    use crate::foundation::App;
    use crate::modular_commerce::{kernel_store_for_app, map_kernel_err};
    use serde_json::Value;
    use veyndo_b2b::domain::representation::{self, Seat};
    use veyndo_b2b::store::units;
    use veyndo_core::Result;
    use veyndo_kernel::store::{AmendmentDelta, PgKernelStore};
    use veyndo_kernel::traits::KernelError;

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

        /// Refuses to bind the company to a sum its units do not leave to this employee: the total of a quote, or
        /// what an accepted change adds.
        pub(crate) async fn may_bind(
            &self,
            a: &App,
            t: &str,
            company: &str,
            claim: &Claim<'_>,
        ) -> Result<()> {
            let store = kernel_store_for_app(a);
            let bound = match claim.verb {
                "commit_agreement" => quoted(&store, t, claim).await,
                "accept_amendment" | "propose_amendment" => changed(&store, t, claim).await,
                _ => return Ok(()),
            };
            match bound {
                Ok(Some((currency, minor))) => {
                    representation::binds_directly(&self.0, company, &currency, minor)
                }
                Ok(None) => Ok(()),
                // The verb itself answers an unknown or foreign subject.
                Err(missing) if missing.code == "validation_error" => Ok(()),
                Err(failed) => Err(map_kernel_err(failed)),
            }
        }
    }

    type Bound = std::result::Result<Option<(String, u64)>, KernelError>;

    fn amount(minor: i64) -> u64 {
        u64::try_from(minor).unwrap_or(u64::MAX)
    }

    async fn quoted(store: &PgKernelStore, t: &str, claim: &Claim<'_>) -> Bound {
        let Some(quote) = &claim.subject.quote else {
            return Ok(None);
        };
        let quote = store.get_quote(t, quote).await?;
        Ok(Some((quote.currency, amount(quote.total_minor))))
    }

    /// What a change of an agreement binds. New terms and an employee's own proposal state no sum beforehand, so
    /// they need a unit without any limit.
    async fn changed(store: &PgKernelStore, t: &str, claim: &Claim<'_>) -> Bound {
        let Some(agreement) = &claim.subject.agreement else {
            return Ok(None);
        };
        let agreement = store.get_agreement(t, agreement).await?;
        let currency = store.get_quote(t, &agreement.quote_id).await?.currency;
        let Some(amendment) = &claim.subject.amendment else {
            return Ok(Some((currency, u64::MAX)));
        };
        let change = AmendmentDelta::stored(&store.get_amendment(t, amendment).await?)?;
        if change.terms.is_some() {
            return Ok(Some((currency, u64::MAX)));
        }
        let (minor, currency) = change.bound()?.in_unit(&currency);
        Ok(Some((currency, amount(minor))))
    }
}

#[cfg(not(feature = "b2b"))]
mod absent {
    use super::super::Claim;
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
            _: &Claim<'_>,
        ) -> Result<()> {
            Ok(())
        }
    }
}
