//! The native lists a saved view can show: orders, customers and products with their filters, columns and orders.
//! The lists of the business models are described where their records are read; both are resolved the same way.
//! Orders and customers offer no free text: a view would keep the name of a person after the shop has erased them.
use super::saved_view::{Choice, Column, Definition, Entry, FilterField, Reason, Source};
use chrono::{DateTime, Days, NaiveDate, Utc};
use chrono_tz::Tz;
use serde_json::{Map, Value, json};
use veyndo_app_model::Object;
use veyndo_core::{Result, bad};

/// The states of a payment and of a delivery an order list can be narrowed to.
const PAYMENT: &[&str] = &[
    "pending",
    "authorized",
    "paid",
    "captured",
    "failed",
    "refunded",
];
const DELIVERY: &[&str] = &["open", "shipped", "delivered", "returned", "cancelled"];
/// Days an order was placed in, counted from the day of the read.
const PLACED: &[&str] = &["today", "yesterday", "week", "month"];

/// What the shop itself lets its lists be narrowed by.
#[derive(Default)]
pub struct Choices {
    /// The states of the order workflow.
    pub states: Vec<Choice>,
    pub channels: Vec<Choice>,
    pub groups: Vec<Choice>,
    pub categories: Vec<Choice>,
}

/// The native record a source lists, which is what apps can add fields to.
pub fn object_of(source: &str) -> Option<Object> {
    match source {
        "orders" => Some(Object::Order),
        "customers" => Some(Object::Customer),
        "products" => Some(Object::Product),
        _ => None,
    }
}

fn column(id: &str, values: &[&str]) -> Column {
    Column::new(id, values)
}

fn orders(choices: &Choices) -> Source {
    Source {
        name: "orders",
        about: "orders of the shop",
        rights: &["orders.read", "customers.pii"],
        filters: vec![
            FilterField::new("state", Entry::Word)
                .of(choices.states.clone())
                .outliving(Reason::Unknown),
            FilterField::new("paymentState", Entry::Word).of(Choice::all(PAYMENT)),
            FilterField::new("deliveryState", Entry::Word).of(Choice::all(DELIVERY)),
            FilterField::new("placed", Entry::Word)
                .of(Choice::all(PLACED))
                .meaning("the day the order was placed; week and month reach back from today"),
            FilterField::new("from", Entry::Date),
            FilterField::new("to", Entry::Date),
            FilterField::new("channelId", Entry::Word)
                .of(choices.channels.clone())
                .outliving(Reason::Unknown),
            FilterField::new("appFilter", Entry::Fields),
        ],
        columns: vec![
            column("number", &["orderNumber", "createdAt"]),
            column(
                "customer",
                &["orderCustomer", "billingAddress.name", "customerEmail"],
            ),
            column("state", &["state", "stateLabels", "stateMainLocale"]),
            column("payment", &["payment.state"]),
            column("delivery", &["deliveries.state"]),
            column("total", &["cart.price", "currency"]),
            column("created", &["createdAt"]),
            column(
                "channel",
                &["salesChannelId", "cart.salesChannel", "channel"],
            ),
        ],
        orders: vec!["created", "number", "customer", "total", "state"],
        actions: Vec::new(),
        identity: &["id", "orderNumber"],
        resting: false,
    }
}

fn customers(choices: &Choices) -> Source {
    Source {
        name: "customers",
        about: "customer accounts and guests",
        rights: &["customers.read", "customers.pii"],
        filters: vec![
            FilterField::new("group", Entry::Word)
                .of(choices.groups.clone())
                .outliving(Reason::Unknown),
            FilterField::new("guest", Entry::Flag),
            FilterField::new("active", Entry::Flag),
            FilterField::new("appFilter", Entry::Fields),
        ],
        columns: vec![
            column("name", &["profile.name", "email"]),
            column("email", &["email"]),
            column("number", &["customerNumber"]),
            column("group", &["guest", "customerGroup"]),
            column("company", &["company"]),
            column("created", &["createdAt"]),
        ],
        orders: vec!["email", "name", "created", "number"],
        actions: Vec::new(),
        identity: &["id", "email"],
        resting: false,
    }
}

fn products(choices: &Choices) -> Source {
    Source {
        name: "products",
        about: "products of the catalogue",
        rights: &["catalog.read"],
        filters: vec![
            FilterField::new("categoryId", Entry::Word)
                .of(choices.categories.clone())
                .outliving(Reason::Unknown),
            FilterField::new("active", Entry::Flag),
            FilterField::new("lowStock", Entry::Flag).meaning("five or fewer in stock"),
            FilterField::new("search", Entry::Text),
            FilterField::new("appFilter", Entry::Fields),
        ],
        columns: vec![
            column("name", &["name", "media", "categoryIds"]),
            column("number", &["productNumber"]),
            column("active", &["active"]),
            column("price", &["price"]),
            column("stock", &["stock"]),
            column("variants", &["variantCount"]),
        ],
        orders: vec!["name", "number", "price", "stock"],
        actions: Vec::new(),
        identity: &["id", "name"],
        resting: false,
    }
}

/// The native lists with what the shop offers to narrow them by.
pub fn native(choices: &Choices) -> [Source; 3] {
    [orders(choices), customers(choices), products(choices)]
}

/// The first and the last day a word stands for, in the calendar of the reader.
fn placed(word: &str, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let ago = |days: u64| today.checked_sub_days(Days::new(days)).unwrap_or(today);
    Some(match word {
        "today" => (today, today),
        "yesterday" => (ago(1), ago(1)),
        "week" => (ago(6), today),
        "month" => (ago(29), today),
        _ => return None,
    })
}

/// The time zone a reader names; UTC without one.
pub fn zone(name: &str) -> Result<Tz> {
    if name.is_empty() {
        return Ok(Tz::UTC);
    }
    name.parse().map_err(|_| bad("Unknown time zone"))
}

/// The criteria of the native list a definition stands for. Days in words are those of the moment and zone of the read.
pub fn criteria(view: &Definition, now: DateTime<Utc>, zone: Tz) -> Map<String, Value> {
    let mut criteria = Map::new();
    for (name, value) in &view.filter {
        match (name.as_str(), value) {
            ("placed", Value::String(word)) => {
                let today = now.with_timezone(&zone).date_naive();
                if let Some((from, to)) = placed(word, today) {
                    criteria.insert("from".into(), json!(from));
                    criteria.insert("to".into(), json!(to));
                }
            }
            ("appFilter", fields) => {
                criteria.insert(name.clone(), json!(fields.to_string()));
            }
            // The list knows a stock that runs low and nothing for the opposite.
            ("lowStock", Value::Bool(false)) => {}
            _ => {
                criteria.insert(name.clone(), value.clone());
            }
        }
    }
    if view.source == "orders" && (criteria.contains_key("from") || criteria.contains_key("to")) {
        criteria.insert("zone".into(), json!(zone.name()));
    }
    if let Some(order) = &view.order {
        criteria.insert("sort".into(), json!(order.by));
        criteria.insert("direction".into(), json!(order.direction));
    }
    criteria
}

#[cfg(test)]
mod tests {
    use super::super::saved_view::{Direction, Order};
    use super::*;

    fn view(filter: &Value) -> Definition {
        Definition {
            source: "orders".into(),
            filter: filter.as_object().unwrap().clone(),
            columns: vec!["number".into()],
            order: Some(Order {
                by: "total".into(),
                direction: Direction::Desc,
            }),
            actions: Vec::new(),
        }
    }

    #[test]
    fn a_day_in_words_is_the_day_of_the_reader() {
        // Half past eleven in the evening in London is the next day in Berlin.
        let now = "2026-07-01T22:30:00Z".parse().unwrap();
        let read = |word: &str, name: &str| {
            let criteria = criteria(&view(&json!({"placed": word})), now, zone(name).unwrap());
            (criteria["from"].clone(), criteria["to"].clone())
        };
        let days = |from: &str, to: &str| (json!(from), json!(to));
        assert_eq!(
            read("today", "Europe/Berlin"),
            days("2026-07-02", "2026-07-02")
        );
        assert_eq!(read("today", ""), days("2026-07-01", "2026-07-01"));
        assert_eq!(
            read("yesterday", "Europe/Berlin"),
            days("2026-07-01", "2026-07-01")
        );
        assert_eq!(
            read("week", "Europe/Berlin"),
            days("2026-06-26", "2026-07-02")
        );
        assert_eq!(
            read("month", "Europe/Berlin"),
            days("2026-06-03", "2026-07-02")
        );
        assert!(zone("Berlin").is_err());
    }

    #[test]
    fn a_view_becomes_the_criteria_of_the_list_it_shows() {
        let field = json!([{"app":"care","entity":"plan","field":"visit","value":"yes"}]);
        let view = view(&json!({"state":"placed","appFilter":field,"from":"2026-01-01"}));
        let read = criteria(&view, Utc::now(), zone("Europe/Madrid").unwrap());
        assert_eq!(read["state"], "placed");
        assert_eq!(read["appFilter"], json!(field.to_string()));
        assert_eq!(
            (&read["sort"], &read["direction"]),
            (&json!("total"), &json!("desc"))
        );
        assert_eq!(
            (&read["from"], &read["zone"]),
            (&json!("2026-01-01"), &json!("Europe/Madrid"))
        );
    }

    #[test]
    fn every_native_list_names_its_columns_once_and_states_its_rights() {
        for source in native(&Choices::default()) {
            let mut ids: Vec<&str> = source.columns.iter().map(|c| c.id.as_str()).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), source.columns.len(), "{}", source.name);
            assert!(!source.rights.is_empty() && !source.identity.is_empty());
            assert!(object_of(source.name).is_some());
        }
        assert!(object_of("rentals").is_none());
    }
}
