//! The companies a signed-in employee may act for: which kernel principal their request then uses, which agreements they reach with it and what they may bind.
#[cfg(not(feature = "b2b"))]
pub(crate) use absent::Employee;
#[cfg(not(feature = "b2b"))]
pub(crate) use absent::Seats;
#[cfg(feature = "b2b")]
pub(crate) use installed::Employee;
#[cfg(feature = "b2b")]
pub(crate) use installed::Seats;

#[cfg(feature = "b2b")]
mod installed {
    use crate::foundation::App;
    use serde_json::Value;
    use veyndo_b2b::domain::representation::{self, Seat};
    use veyndo_b2b::store::units;
    use veyndo_core::{Error, Result, StatusCode};
    use veyndo_kernel::async_trait::async_trait;
    use veyndo_kernel::eis::caller::{Person, Representation};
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

        /// The units of the company whose orders the employee sees.
        pub(crate) fn order_units(&self, company: &str) -> Vec<String> {
            self.0
                .iter()
                .filter(|seat| seat.company == company && seat.member.allows("companyOrders"))
                .map(|seat| seat.unit.clone())
                .collect()
        }

        /// Whether the employee sees what the shop pays the company as its partner.
        pub(crate) fn reads_payouts(&self, company: &str) -> bool {
            representation::holds(&self.0, company, "payouts")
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

        /// The employee as the one who acts for the company.
        pub(crate) fn employee(t: &str, company: &str, account: &str) -> Option<Employee> {
            Some(Employee {
                tenant: t.into(),
                company: company.into(),
                account: account.into(),
            })
        }
    }

    /// An employee who acts for their company, named by their account.
    #[derive(Clone)]
    pub(crate) struct Employee {
        tenant: String,
        company: String,
        account: String,
    }

    impl Employee {
        pub(crate) fn person(&self) -> Person<'_> {
            Person {
                reference: &self.account,
                representation: self,
            }
        }
    }

    #[async_trait]
    impl Representation for Employee {
        /// Refuses to bind the company to a sum its units do not leave to this employee. New terms and an employee's own
        /// proposal state no sum, so they need a unit without any limit.
        async fn admits(
            &self,
            conn: &mut sqlx::PgConnection,
            currency: &str,
            amount_minor: Option<i64>,
        ) -> std::result::Result<(), KernelError> {
            let total =
                amount_minor.map_or(u64::MAX, |minor| u64::try_from(minor).unwrap_or(u64::MAX));
            units::held_seats(conn, &self.tenant, &self.company, &self.account)
                .await
                .and_then(|seats| {
                    representation::binds_directly(&seats, &self.company, currency, total)
                })
                .map_err(|failed: Error| match failed.0 {
                    StatusCode::FORBIDDEN => KernelError::unauthorized(failed.1),
                    StatusCode::SERVICE_UNAVAILABLE => KernelError::busy(failed.1),
                    _ => KernelError::internal(failed.1),
                })
        }
    }
}

#[cfg(not(feature = "b2b"))]
mod absent {
    use crate::foundation::App;
    use serde_json::Value;
    use veyndo_core::Result;
    use veyndo_kernel::eis::caller::Person;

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
        pub(crate) fn order_units(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
        pub(crate) fn reads_payouts(&self, _: &str) -> bool {
            false
        }
        pub(crate) async fn unit_order(&self, _: &App, _: &str, _: &str) -> Result<Option<Value>> {
            Ok(None)
        }
        pub(crate) fn employee(_: &str, _: &str, _: &str) -> Option<Employee> {
            None
        }
    }

    /// Without company purchasing there is no employee.
    #[derive(Clone)]
    pub(crate) enum Employee {}

    impl Employee {
        pub(crate) fn person(&self) -> Person<'_> {
            match *self {}
        }
    }
}
