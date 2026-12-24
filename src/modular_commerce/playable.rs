//! Which offers on sale a simulated year can be played with: whatever a buyer chooses, they lend one thing for a time and, if they bill use, bill it by the month. Goods, services and access can come with it. Everything else is named with the reason.
use super::relations::is_in;
use super::sale::{self, OnSale};
use super::{internal, models_on_sale, shop_settings};
use crate::foundation::App;
use serde::Deserialize;
use std::collections::BTreeMap;
use veyndo_catalog::store::catalog_reads;
use veyndo_catalog::store::references::known_ids;
use veyndo_core::{Result, StatusCode};
use veyndo_host::model_relations::{Composition, RelationGraph, RelationKind};
use veyndo_host::profile::CommitmentSpec;
use veyndo_intelligence::domain::year::offer::{
    Bookable, Branch, ExtraLine, Fact, LaterLine, LaterPart, Lines, LoanLine, Promise, Unplayable,
    UsageLine,
};
use veyndo_intelligence::ports::Playable;
use veyndo_inventory::store::allocations as windows;
use veyndo_kernel::terms::UsageTariff;
use veyndo_orders::store::commerce_models::list_model_definitions;
use veyndo_pricing::service::conversion::exact_amount;

/// A model as the storefront lists it.
#[derive(Deserialize)]
struct Listed {
    id: String,
    version: String,
    source: String,
    offer: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
}

/// The offers of the models the shop published itself. A built-in model without one is no offer of the shop's own.
pub(crate) async fn offers(a: &App, t: &str) -> Result<Playable> {
    let mut playable = Playable::default();
    let (settings, _) = shop_settings(&a.core, t).await?;
    for model in models_on_sale(a, t, "").await? {
        let Ok(listed) = serde_json::from_value::<Listed>(model) else {
            continue;
        };
        if listed.source != "custom" {
            continue;
        }
        let model = format!("{}@{}", listed.id, listed.version);
        let Some(named) = &listed.offer else {
            playable.others.push((model, Unplayable::OtherPromises));
            continue;
        };
        let mut tx = a.core.db.begin().await?;
        let defs = list_model_definitions(&mut tx, t).await?;
        let active = settings.active_business_models.as_slice();
        let sold = match sale::on_sale(&mut tx, t, (&defs, active), &named.id).await {
            // Withdrawn since it was listed.
            Err(refused) if refused.0 == StatusCode::CONFLICT => None,
            sold => sold?,
        };
        tx.commit().await?;
        let Some(sold) = sold else { continue };
        match bookable(a, t, &sold, &model).await? {
            Ok(offer) => playable.offers.push(offer),
            Err(reason) => playable.others.push((model, reason)),
        }
    }
    Ok(playable)
}

async fn bookable(
    a: &App,
    t: &str,
    sold: &OnSale,
    model: &str,
) -> Result<std::result::Result<Bookable, Unplayable>> {
    let arranged = match Arranged::of(&sold.lines, sold.says()) {
        Ok(arranged) => arranged,
        Err(reason) => return Ok(Err(reason)),
    };
    let branches = arranged.choices.iter().flatten().map(|(_, lines)| lines);
    let every: Vec<&Sorted> = std::iter::once(&arranged.always).chain(branches).collect();
    let mut tx = a.core.db.begin().await?;
    let mut pools = BTreeMap::new();
    let mut booked_until = None;
    for loan in every.iter().filter_map(|lines| lines.loan) {
        let resource = sold.own_subject(loan).2;
        let Some(pool) = windows::pool(&mut tx, t, &resource).await? else {
            return Ok(Err(Unplayable::NoPool));
        };
        booked_until = booked_until.max(windows::last_end(&mut tx, t, &resource).await?);
        pools.insert(resource, i64::from(pool.total_capacity));
    }
    let names: Vec<String> = every
        .iter()
        .flat_map(|lines| lines.all())
        .filter_map(|line| sold.price_product(line))
        .collect();
    let known = known_ids(&mut tx, t, &names).await?;
    tx.commit().await?;
    let (settings, _) = shop_settings(&a.core, t).await?;
    let currency = settings.currencies.selected("")?;
    let ids: Vec<String> = known.values().cloned().collect();
    let mut prices = BTreeMap::new();
    for product in catalog_reads::by_ids(&a.core, t, &ids).await? {
        let price = exact_amount(product.price, &currency.code, currency.scale)?.minor();
        prices.insert(product.id, (price, i64::from(product.stock)));
    }
    let priced = |line: &CommitmentSpec| {
        let product = known.get(&sold.price_product(line)?)?;
        let (price, stock) = *prices.get(product)?;
        Some((product.clone(), price, stock))
    };
    let lines = |sorted: &Sorted| -> Result<Option<Lines>> {
        let mut made = Lines::default();
        if let Some(line) = sorted.loan {
            let Some((product, price_minor, _)) = priced(line) else {
                return Ok(None);
            };
            let resource = sold.own_subject(line).2;
            made.loan = Some(LoanLine {
                id: line.line_id.clone(),
                product,
                price_minor,
                capacity: pools.get(&resource).copied().unwrap_or_default(),
                resource,
            });
        }
        if let Some(line) = sorted.usage {
            let Some((product, ..)) = priced(line) else {
                return Ok(None);
            };
            made.usage = Some(usage(line, product)?);
        }
        for (line, promise) in &sorted.extras {
            let Some((product, price_minor, stock)) = priced(line) else {
                return Ok(None);
            };
            let subject = match promise {
                Promise::Deliver => product.clone(),
                _ => sold.own_subject(line).2,
            };
            made.extras.push(ExtraLine {
                id: line.line_id.clone(),
                promise: *promise,
                product,
                price_minor,
                milestone: line.charge == "milestone",
                stock: (*promise == Promise::Deliver).then_some(stock),
                subject,
            });
        }
        Ok(Some(made))
    };
    let Some(always) = lines(&arranged.always)? else {
        return Ok(Err(Unplayable::OtherPromises));
    };
    let mut choices = Vec::new();
    for group in &arranged.choices {
        let mut branches = Vec::new();
        for (part, sorted) in group {
            let Some(lines) = lines(sorted)? else {
                return Ok(Err(Unplayable::OtherPromises));
            };
            branches.push(Branch {
                part: part.clone(),
                lines,
            });
        }
        choices.push(branches);
    }
    Ok(Ok(Bookable {
        offer: sold.id.clone(),
        version: sold.version,
        model: model.into(),
        always,
        choices,
        later: arranged.later,
        booked_until,
    }))
}

fn usage(line: &CommitmentSpec, product: String) -> Result<UsageLine> {
    let tariff: UsageTariff =
        serde_json::from_value(line.tariff.clone().unwrap_or_default()).map_err(internal)?;
    Ok(UsageLine {
        id: line.line_id.clone(),
        product,
        unit: tariff.unit.unwrap_or_else(|| "unit".into()),
        base_minor: tariff.base_minor,
        included_units: i64::try_from(tariff.included_units).map_err(internal)?,
        minor_per_unit: tariff.minor_per_unit,
        timing: line.timing.clone().unwrap_or_else(|| "arrears".into()),
    })
}

/// Lines that are sold together, by what a simulated person does about them.
#[derive(Debug, Default)]
struct Sorted<'a> {
    loan: Option<&'a CommitmentSpec>,
    usage: Option<&'a CommitmentSpec>,
    extras: Vec<(&'a CommitmentSpec, Promise)>,
}

impl<'a> Sorted<'a> {
    fn of(
        lines: impl Iterator<Item = &'a CommitmentSpec>,
    ) -> std::result::Result<Self, Unplayable> {
        let mut sorted = Self::default();
        for line in lines {
            match (line.commitment.as_str(), line.charge.as_str()) {
                ("loan_and_return", "once") if sorted.loan.is_none() => sorted.loan = Some(line),
                ("loan_and_return", "once") => return Err(Unplayable::NoSingleLoan),
                ("meter_usage", _) => {
                    if line.period.as_deref() != Some("month") || line.tariff.is_none() {
                        return Err(Unplayable::NotMonthly);
                    }
                    if sorted.usage.replace(line).is_some() {
                        return Err(Unplayable::TwoMeters);
                    }
                }
                ("provide_service", "milestone") | ("loan_and_return", _) | (_, "once") => {
                    let promise = Promise::of(&line.commitment);
                    let promise = promise.ok_or(Unplayable::OtherPromises)?;
                    sorted.extras.push((line, promise));
                }
                _ => return Err(Unplayable::OtherPromises),
            }
        }
        Ok(sorted)
    }

    fn all(&self) -> impl Iterator<Item = &'a CommitmentSpec> + '_ {
        let extras = self.extras.iter().map(|(line, _)| *line);
        self.loan.into_iter().chain(self.usage).chain(extras)
    }
}

/// An offer as its buyers see it.
#[derive(Debug)]
struct Arranged<'a> {
    always: Sorted<'a>,
    choices: Vec<Vec<(String, Sorted<'a>)>>,
    later: Vec<LaterPart>,
}

impl<'a> Arranged<'a> {
    /// The lines every buyer gets, those of each part of a choice and those that come later, or why no year can be played.
    fn of(
        lines: &'a [CommitmentSpec],
        says: &Composition,
    ) -> std::result::Result<Self, Unplayable> {
        let open = &says.open();
        let of_part = |part: &str| {
            let part = part.to_owned();
            (lines.iter()).filter(move |line| open.holds(&part, &line.line_id))
        };
        let apart: Vec<&String> = open.choices.iter().flatten().chain(&open.later).collect();
        let held = |line: &&CommitmentSpec| !apart.iter().any(|part| is_in(&line.line_id, part));
        let always = Sorted::of(lines.iter().filter(held))?;
        let mut choices = Vec::new();
        for group in &open.choices {
            let branch = |part: &String| Ok((part.clone(), Sorted::of(of_part(part))?));
            choices.push(
                (group.iter().map(branch)).collect::<std::result::Result<Vec<_>, Unplayable>>()?,
            );
        }
        let with_loan = |group: &Vec<(String, Sorted<'_>)>| {
            group
                .iter()
                .filter(|(_, lines)| lines.loan.is_some())
                .count()
        };
        let lending: Vec<_> = choices
            .iter()
            .filter(|group| with_loan(group) > 0)
            .collect();
        let one_loan = match lending.as_slice() {
            [] => always.loan.is_some(),
            [group] => always.loan.is_none() && with_loan(group) == group.len(),
            _ => false,
        };
        if !one_loan {
            return Err(Unplayable::NoSingleLoan);
        }
        let metered = |group: &&Vec<(String, Sorted<'_>)>| {
            group.iter().any(|(_, lines)| lines.usage.is_some())
        };
        let metering = choices.iter().filter(metered).count();
        if metering + usize::from(always.usage.is_some()) > 1 {
            return Err(Unplayable::TwoMeters);
        }
        if loan_waits(lines, says) {
            return Err(Unplayable::LoanWaits);
        }
        let mut later = Vec::new();
        for part in &open.later {
            let line = |line: &CommitmentSpec| {
                let promise = Promise::of(&line.commitment).ok_or(Unplayable::OtherPromises)?;
                Ok(LaterLine {
                    id: line.line_id.clone(),
                    promise,
                })
            };
            let facts = (says.relations.iter())
                .filter(|one| one.kind == RelationKind::Conditional && one.to == *part);
            later.push(LaterPart {
                part: part.clone(),
                when: facts
                    .map(|one| Fact {
                        from: one.from.clone(),
                        condition: one.condition.clone().unwrap_or_default(),
                    })
                    .collect(),
                lines: (of_part(part).map(line))
                    .collect::<std::result::Result<Vec<_>, Unplayable>>()?,
            });
        }
        Ok(Self {
            always,
            choices,
            later,
        })
    }
}

/// Whether something is lent only after access or use. Access starts with the payment and use ends with the return, so a year
/// could not hand the thing over on the day it was booked for.
fn loan_waits(lines: &[CommitmentSpec], says: &Composition) -> bool {
    let promises = |part: &str, wanted: &[&str]| {
        (lines.iter())
            .any(|line| is_in(&line.line_id, part) && wanted.contains(&line.commitment.as_str()))
    };
    let graph = RelationGraph {
        instances: Default::default(),
        relations: says.in_time(),
    };
    (graph.relations.iter())
        .filter(|one| promises(&one.from, &["grant_access", "meter_usage"]))
        .any(|one| {
            let behind = graph.waiting_for(&one.from);
            behind
                .iter()
                .any(|part| promises(part, &["loan_and_return"]))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn line(id: &str, promise: &str, more: &Value) -> CommitmentSpec {
        let mut line = json!({"lineId":id,"commitment":promise,"charge":"once","resourceType":"capacity_window"});
        for (name, value) in more.as_object().unwrap() {
            line[name] = value.clone();
        }
        serde_json::from_value(line).unwrap()
    }

    fn loan(id: &str) -> CommitmentSpec {
        line(id, "loan_and_return", &json!({}))
    }

    fn meter(id: &str, period: &str) -> CommitmentSpec {
        let more = json!({"charge":"usage","period":period,"tariff":{"minorPerUnit":150}});
        line(id, "meter_usage", &more)
    }

    fn service(id: &str) -> CommitmentSpec {
        line(id, "provide_service", &json!({"charge":"milestone"}))
    }

    /// What a year makes of an offer, or why it makes nothing of it.
    fn arranged<'a>(
        lines: &'a [CommitmentSpec],
        stated: &Value,
    ) -> std::result::Result<Arranged<'a>, Unplayable> {
        let parts = (lines.iter()).filter_map(|line| line.line_id.split_once(':'));
        let says = Composition {
            parts: parts.map(|(part, _)| part.to_owned()).collect(),
            relations: serde_json::from_value(stated.clone()).unwrap(),
            ..Composition::default()
        };
        Arranged::of(lines, &says)
    }

    fn refused(lines: &[CommitmentSpec], stated: Value) -> Option<Unplayable> {
        arranged(lines, &stated).err()
    }

    #[test]
    fn a_year_is_played_with_one_loan_and_use_billed_by_the_month() {
        let named = |lines: &[CommitmentSpec]| {
            arranged(lines, &json!([])).map(|found| {
                let always = found.always;
                (always.usage.is_some(), always.extras.len())
            })
        };
        let goods = line("kit", "deliver", &json!({}));
        assert_eq!(named(&[loan("a")]), Ok((false, 0)));
        assert_eq!(named(&[meter("b", "month"), loan("a")]), Ok((true, 0)));
        let all = [
            loan("a"),
            goods,
            service("s"),
            line("d", "grant_access", &json!({})),
        ];
        assert_eq!(named(&all), Ok((false, 3)));
        assert_eq!(named(&[meter("b", "month")]), Err(Unplayable::NoSingleLoan));
        assert_eq!(
            named(&[loan("a"), loan("b")]),
            Err(Unplayable::NoSingleLoan)
        );
        assert_eq!(
            named(&[loan("a"), meter("b", "week")]),
            Err(Unplayable::NotMonthly)
        );
        let unpriced = line(
            "b",
            "meter_usage",
            &json!({"charge":"usage","period":"month"}),
        );
        assert_eq!(named(&[loan("a"), unpriced]), Err(Unplayable::NotMonthly));
        let two = [loan("a"), meter("b", "month"), meter("c", "month")];
        assert_eq!(named(&two), Err(Unplayable::TwoMeters));
        for other in [
            line(
                "a",
                "loan_and_return",
                &json!({"charge":"recurring","period":"month"}),
            ),
            line("a", "split_settlement", &json!({})),
            line(
                "a",
                "grant_access",
                &json!({"charge":"recurring","period":"month"}),
            ),
        ] {
            assert_eq!(named(&[loan("b"), other]), Err(Unplayable::OtherPromises));
        }
    }

    #[test]
    fn whatever_a_buyer_chooses_lends_one_thing_and_meters_it_once() {
        let either = json!([{"kind":"alternative","from":"small","to":"large"},{"kind":"alternative","from":"kit","to":"start"}]);
        let goods = line("kit:goods", "deliver", &json!({}));
        let rest = [goods, service("start:talk")];
        let with = |more: &[CommitmentSpec]| [more, &rest].concat();
        let lines = with(&[
            loan("small:loan"),
            loan("large:loan"),
            meter("use:meter", "month"),
        ]);
        let found = arranged(&lines, &either).unwrap();
        let parts: Vec<Vec<&str>> = (found.choices.iter())
            .map(|group| group.iter().map(|(part, _)| part.as_str()).collect())
            .collect();
        assert_eq!(parts, [["kit", "start"], ["large", "small"]]);
        assert!(found.always.loan.is_none() && found.always.usage.is_some());
        let one_lends = with(&[loan("small:loan"), service("large:talk")]);
        assert_eq!(
            refused(&one_lends, either.clone()),
            Some(Unplayable::NoSingleLoan)
        );
        let always = with(&[loan("rental:loan"), loan("small:loan"), loan("large:loan")]);
        assert_eq!(
            refused(&always, either.clone()),
            Some(Unplayable::NoSingleLoan)
        );
        let twice = with(&[
            loan("small:loan"),
            loan("large:loan"),
            meter("use:meter", "month"),
            meter("large:meter", "month"),
        ]);
        assert_eq!(refused(&twice, either), Some(Unplayable::TwoMeters));
    }

    #[test]
    fn a_later_part_is_known_with_the_facts_it_waits_for() {
        let stated = json!([
            {"kind":"conditional","from":"rental","to":"check","condition":"damaged"},
            {"kind":"conditional","from":"start","to":"check","condition":"fulfilled"}]);
        let lines = [
            loan("rental:loan"),
            service("start:talk"),
            service("check:work"),
        ];
        let found = arranged(&lines, &stated).unwrap();
        let facts = |later: &LaterPart| -> Vec<(String, String)> {
            let fact = |fact: &Fact| (fact.from.clone(), fact.condition.clone());
            later.when.iter().map(fact).collect()
        };
        let [check] = found.later.as_slice() else {
            panic!("one part comes later: {:?}", found.later)
        };
        assert_eq!(
            facts(check),
            [
                ("rental".into(), "damaged".into()),
                ("start".into(), "fulfilled".into())
            ]
        );
        assert_eq!(check.lines[0].promise, Promise::ProvideService);
        assert_eq!(
            found.always.extras.len(),
            1,
            "what comes later is nobody's to order"
        );
    }

    #[test]
    fn an_offer_inside_of_another_one_is_played_with_its_own_choice_and_later_part() {
        let stated = json!([
            {"kind":"alternative","from":"small","to":"large"},
            {"kind":"conditional","from":"small","to":"check","condition":"damaged"}]);
        let parts = json!({"small": {}, "large": {}, "check": {}});
        let inner = json!({"parameters": {"composedOf": parts, "relations": stated}});
        let around = json!({"hire": inner, "course": {}});
        let says = Composition::of(&|name| (name == "composedOf").then_some(&around)).unwrap();
        let lines = [
            loan("hire:small:loan"),
            loan("hire:large:loan"),
            service("hire:check:work"),
            service("course:talk"),
        ];
        let found = Arranged::of(&lines, &says).unwrap();
        let [group] = found.choices.as_slice() else {
            panic!("one choice: {:?}", found.choices)
        };
        let parts: Vec<&str> = group.iter().map(|(part, _)| part.as_str()).collect();
        assert_eq!(parts, ["hire:large", "hire:small"]);
        assert_eq!(found.later[0].part, "hire:check");
        assert_eq!(found.later[0].when[0].from, "hire:small");
        assert_eq!(found.always.extras.len(), 1);
    }

    #[test]
    fn a_thing_that_waits_for_access_or_use_is_not_played() {
        let access = line("pass:key", "grant_access", &json!({}));
        let lines = [
            loan("rental:loan"),
            access,
            service("talk:talk"),
            meter("use:meter", "month"),
        ];
        let after = |from: &str, to: &str| json!({"kind":"depends_on","from":from,"to":to});
        assert_eq!(
            refused(
                &lines,
                json!([after("talk", "rental"), after("rental", "use")])
            ),
            None
        );
        for waiting in [
            json!([after("pass", "rental")]),
            json!([after("pass", "talk"), after("talk", "rental")]),
            json!([after("use", "rental")]),
        ] {
            assert_eq!(refused(&lines, waiting), Some(Unplayable::LoanWaits));
        }
    }
}
