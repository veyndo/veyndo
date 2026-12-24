//! The payment term an invoice states: the days agreed with the order and the last day to pay, in the language of the document.
use serde::Deserialize;
use serde_json::Value;
use veyndo_core::document::{lenient, view};

/// The payment term checkout froze into the quote of an order.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PaymentTerms {
    #[serde(deserialize_with = "lenient")]
    net_days: Option<u16>,
    #[serde(deserialize_with = "lenient")]
    due_date: Option<String>,
}

/// A date as each language writes it in figures; English keeps the unambiguous ISO form.
fn written(date: &str, index: usize) -> String {
    match date.split('-').collect::<Vec<_>>().as_slice() {
        [year, month, day] if index == 1 => format!("{day}.{month}.{year}"),
        [year, month, day] if index > 1 => format!("{day}/{month}/{year}"),
        _ => date.to_string(),
    }
}

/// The line an invoice prints below its total; nothing for an order that is paid when it is placed.
pub fn line(terms: &Value, index: usize) -> Option<String> {
    let PaymentTerms { net_days, due_date } = view(terms);
    let (days, date) = (net_days?, written(&due_date?, index));
    Some(match (index, days) {
        (1, 1) => format!("Zahlbar innerhalb von 1 Tag, bis {date}"),
        (1, _) => format!("Zahlbar innerhalb von {days} Tagen, bis {date}"),
        (2, 1) => format!("Payable sous 1 jour, au plus tard le {date}"),
        (2, _) => format!("Payable sous {days} jours, au plus tard le {date}"),
        (3, 1) => format!("A pagar en 1 día, hasta el {date}"),
        (3, _) => format!("A pagar en {days} días, hasta el {date}"),
        (_, 1) => format!("Payable within 1 day, by {date}"),
        _ => format!("Payable within {days} days, by {date}"),
    })
}

#[cfg(test)]
mod tests {
    use super::line;
    use serde_json::json;

    #[test]
    fn the_term_names_its_days_and_the_last_day_in_the_language_of_the_document() {
        let terms = json!({"netDays": 30, "dueDate": "2027-01-22"});
        assert_eq!(
            [0, 1, 2, 3].map(|index| line(&terms, index).unwrap()),
            [
                "Payable within 30 days, by 2027-01-22",
                "Zahlbar innerhalb von 30 Tagen, bis 22.01.2027",
                "Payable sous 30 jours, au plus tard le 22/01/2027",
                "A pagar en 30 días, hasta el 22/01/2027",
            ]
        );
        assert_eq!(
            line(&json!({"netDays": 1, "dueDate": "2027-01-22"}), 1).unwrap(),
            "Zahlbar innerhalb von 1 Tag, bis 22.01.2027"
        );
        assert_eq!(line(&json!(null), 1), None);
        assert_eq!(line(&json!({"netDays": 30}), 1), None);
    }
}
