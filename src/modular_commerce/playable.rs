//! Which offers on sale a simulated year can be played with: those that lend one thing for a time and, if they bill use, bill it by the month. Everything else is named with the reason.
use super::{internal, models_on_sale, shop_settings};
use crate::foundation::App;
use serde::Deserialize;
use std::collections::BTreeMap;
use veyndo_catalog::store::catalog_reads;
use veyndo_core::Result;
use veyndo_host::profile::CommitmentSpec;
use veyndo_intelligence::ports::{Bookable, LoanLine, Playable, Unplayable, UsageLine};
use veyndo_inventory::store::allocations as windows;
use veyndo_kernel::terms::UsageTariff;
use veyndo_pricing::service::conversion::exact_amount;

/// A model as the storefront lists it, as far as it is sold by lines.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    version: String,
    source: String,
    offer: Option<Sold>,
    #[serde(default)]
    offer_plan: Option<Plan>,
    #[serde(default)]
    parameters: Parameters,
}

#[derive(Deserialize)]
struct Sold {
    id: String,
    version: i32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Plan {
    lines: Vec<CommitmentSpec>,
    /// Parts of which a buyer takes one, and parts a fact adds later: a simulated year has nobody who decides either.
    choices: Vec<Vec<String>>,
    later: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Parameters {
    price_products: BTreeMap<String, String>,
}

/// The offers of the models the shop published itself. A built-in model without one is no offer of the shop's own.
pub(crate) async fn offers(a: &App, t: &str) -> Result<Playable> {
    let mut playable = Playable::default();
    for model in models_on_sale(a, t, "").await? {
        let Ok(listed) = serde_json::from_value::<Listed>(model) else {
            continue;
        };
        if listed.source != "custom" {
            continue;
        }
        let model = format!("{}@{}", listed.id, listed.version);
        match bookable(a, t, &listed, &model).await? {
            Ok(offer) => playable.offers.push(offer),
            Err(reason) => playable.others.push((model, reason)),
        }
    }
    Ok(playable)
}

async fn bookable(
    a: &App,
    t: &str,
    listed: &Listed,
    model: &str,
) -> Result<std::result::Result<Bookable, Unplayable>> {
    let nothing = Plan::default();
    let (loan, usage) = match lines_of(listed.offer_plan.as_ref().unwrap_or(&nothing)) {
        Ok(lines) => lines,
        Err(reason) => return Ok(Err(reason)),
    };
    let product = |line: &CommitmentSpec| listed.parameters.price_products.get(&line.line_id);
    let (Some(sold), Some(lent)) = (&listed.offer, product(loan)) else {
        return Ok(Err(Unplayable::OtherPromises));
    };
    let resource = loan.resource_key.as_deref().unwrap_or(&listed.id);
    let mut tx = a.core.db.begin().await?;
    let pool = windows::pool(&mut tx, t, resource).await?;
    let booked_until = windows::last_end(&mut tx, t, resource).await?;
    tx.commit().await?;
    let Some(pool) = pool else {
        return Ok(Err(Unplayable::NoPool));
    };
    let usage = match usage {
        None => None,
        Some(line) => {
            let tariff: UsageTariff =
                serde_json::from_value(line.tariff.clone().unwrap_or_default())
                    .map_err(internal)?;
            let Some(carried) = product(line) else {
                return Ok(Err(Unplayable::OtherPromises));
            };
            Some(UsageLine {
                id: line.line_id.clone(),
                product: carried.clone(),
                unit: tariff.unit.unwrap_or_else(|| "unit".into()),
                base_minor: tariff.base_minor,
                included_units: i64::try_from(tariff.included_units).map_err(internal)?,
                minor_per_unit: tariff.minor_per_unit,
                timing: line.timing.clone().unwrap_or_else(|| "arrears".into()),
            })
        }
    };
    let (settings, _) = shop_settings(&a.core, t).await?;
    let currency = settings.currencies.selected("")?;
    let prices = catalog_reads::by_ids(&a.core, t, std::slice::from_ref(lent)).await?;
    let Some(price) = prices.first() else {
        return Ok(Err(Unplayable::OtherPromises));
    };
    Ok(Ok(Bookable {
        offer: sold.id.clone(),
        version: sold.version,
        model: model.into(),
        loan: LoanLine {
            id: loan.line_id.clone(),
            product: lent.clone(),
            price_minor: exact_amount(price.price, &currency.code, currency.scale)?.minor(),
            resource: resource.into(),
            capacity: i64::from(pool.total_capacity),
        },
        usage,
        booked_until,
    }))
}

/// The one line that lends and the line that meters, or why the offer cannot be played.
fn lines_of(
    plan: &Plan,
) -> std::result::Result<(&CommitmentSpec, Option<&CommitmentSpec>), Unplayable> {
    if !plan.choices.is_empty() || !plan.later.is_empty() {
        return Err(Unplayable::OtherPromises);
    }
    let lines = &plan.lines;
    let of = |promise: &'static str| {
        lines
            .iter()
            .filter(move |line| line.commitment == promise)
            .collect::<Vec<_>>()
    };
    let (loans, meters) = (of("loan_and_return"), of("meter_usage"));
    let [loan] = loans.as_slice() else {
        return Err(Unplayable::NoSingleLoan);
    };
    if meters.len() > 1 || lines.len() > loans.len() + meters.len() || loan.charge != "once" {
        return Err(Unplayable::OtherPromises);
    }
    let usage = meters.first().copied();
    if usage.is_some_and(|line| line.period.as_deref() != Some("month") || line.tariff.is_none()) {
        return Err(Unplayable::NotMonthly);
    }
    Ok((loan, usage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn line(promise: &str, more: &Value) -> CommitmentSpec {
        let mut line = json!({"lineId":promise,"commitment":promise,"charge":"once","resourceType":"capacity_window"});
        for (name, value) in more.as_object().unwrap() {
            line[name] = value.clone();
        }
        serde_json::from_value(line).unwrap()
    }

    #[test]
    fn a_year_is_played_with_one_loan_and_use_billed_by_the_month() {
        let loan = line("loan_and_return", &json!({}));
        let tariff = json!({"minorPerUnit":150});
        let month = line(
            "meter_usage",
            &json!({"charge":"usage","period":"month","tariff":tariff}),
        );
        let week = line(
            "meter_usage",
            &json!({"charge":"usage","period":"week","tariff":tariff}),
        );
        let unpriced = line("meter_usage", &json!({"charge":"usage","period":"month"}));
        let goods = line("deliver", &json!({}));
        let monthly = line(
            "loan_and_return",
            &json!({"charge":"recurring","period":"month"}),
        );
        let named = |lines: &[&CommitmentSpec]| {
            let plan = Plan {
                lines: lines.iter().map(|line| (*line).clone()).collect(),
                ..Plan::default()
            };
            lines_of(&plan).map(|(_, usage)| usage.is_some())
        };
        assert_eq!(named(&[&loan]), Ok(false));
        assert_eq!(named(&[&month, &loan]), Ok(true));
        assert_eq!(named(&[&month]), Err(Unplayable::NoSingleLoan));
        assert_eq!(named(&[&loan, &loan]), Err(Unplayable::NoSingleLoan));
        assert_eq!(named(&[&loan, &week]), Err(Unplayable::NotMonthly));
        assert_eq!(named(&[&loan, &unpriced]), Err(Unplayable::NotMonthly));
        assert_eq!(named(&[&loan, &goods]), Err(Unplayable::OtherPromises));
        assert_eq!(named(&[&monthly]), Err(Unplayable::OtherPromises));
        for open in [
            json!({"choices":[["machine","kit"]]}),
            json!({"later":["check"]}),
        ] {
            let mut plan: Plan = serde_json::from_value(open).unwrap();
            plan.lines = vec![loan.clone(), month.clone()];
            assert_eq!(lines_of(&plan).err(), Some(Unplayable::OtherPromises));
        }
    }
}
