//! What the kernel keeps about people: references the shop resolves, never names or contact data. Its history is append-only, so a person could not be removed from it later.
use crate::traits::KernelError;
use serde_json::Value;

/// The longest reference; longer text is prose or a document that belongs to the shop.
const MAX_REFERENCE: usize = 256;

/// Fields of a proof that describe a person instead of referring to one.
const PERSONAL_FIELDS: [&str; 14] = [
    "address",
    "birthdate",
    "city",
    "email",
    "firstname",
    "fullname",
    "iban",
    "lastname",
    "mail",
    "mobile",
    "name",
    "phone",
    "postalcode",
    "street",
];

/// `local@domain.tld`; `port@1.0.0` names a version, not a mailbox.
fn is_mailbox(word: &str) -> bool {
    let Some((local, domain)) = word.rsplit_once('@') else {
        return false;
    };
    let labels: Vec<&str> = domain.split('.').collect();
    let versioned = labels
        .iter()
        .take(2)
        .all(|label| !label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()));
    let top = labels.last().map_or("", |label| label.trim());
    !local.is_empty()
        && labels.len() > 1
        && !versioned
        && top.chars().take(2).filter(|c| c.is_alphabetic()).count() == 2
}

fn is_telephone_number(text: &str) -> bool {
    let Some(number) = text.strip_prefix('+') else {
        return false;
    };
    number.bytes().filter(u8::is_ascii_digit).count() >= 7
        && number
            .bytes()
            .all(|b| b.is_ascii_digit() || b" -/().".contains(&b))
}

/// Whether a text is or contains an e-mail address, or is a telephone number.
pub fn is_contact_data(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "<>()[]{},;:\"'/?&=|".contains(c))
        .any(is_mailbox)
        || is_telephone_number(text.trim())
}

/// The text of an outside system for the record: as it came, or a note when it holds contact data.
pub fn without_contact_data(text: String) -> String {
    if is_contact_data(&text) {
        "left out: the text of the adapter held contact data".into()
    } else {
        text
    }
}

fn personal(field: &str) -> KernelError {
    KernelError::validation(format!(
        "{field} describes a person; the kernel keeps references only, so store the data in the shop and pass its ID"
    ))
}

fn refers(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_REFERENCE
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
        && !is_contact_data(text)
}

/// Admits the ID of a party, holder or principal.
pub fn reference(field: &str, value: &str) -> Result<(), KernelError> {
    if refers(value) {
        Ok(())
    } else if is_contact_data(value) {
        Err(personal(field))
    } else {
        Err(KernelError::validation(format!(
            "{field} must be a reference of 1 to {MAX_REFERENCE} characters without spaces"
        )))
    }
}

/// Admits text that may hold words, but no contact data.
pub fn impersonal(field: &str, value: &str) -> Result<(), KernelError> {
    if is_contact_data(value) {
        return Err(personal(field));
    }
    Ok(())
}

/// Every text of a document with the path to it and the name of its own field.
fn texts<'v>(path: &str, value: &'v Value, out: &mut Vec<(String, &'v str)>) {
    match value {
        Value::String(text) => out.push((path.to_owned(), text)),
        Value::Array(items) => items.iter().for_each(|item| texts(path, item, out)),
        Value::Object(fields) => fields.iter().for_each(|(name, item)| {
            texts(&format!("{path}.{name}"), item, out);
        }),
        _ => {}
    }
}

fn describes_a_person(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(describes_a_person),
        Value::Object(fields) => fields.iter().any(|(name, item)| {
            let name = name.to_lowercase().replace(['_', '-'], "");
            PERSONAL_FIELDS.contains(&name.as_str()) || describes_a_person(item)
        }),
        _ => false,
    }
}

/// Admits a document of the shop, such as the payload of an obligation: any words, but no contact data.
pub fn impersonal_document(field: &str, value: &Value) -> Result<(), KernelError> {
    let mut found = Vec::new();
    texts(field, value, &mut found);
    found
        .iter()
        .try_for_each(|(path, text)| impersonal(path, text))
}

/// Admits the proof of a fact: figures and references, no field that describes a person.
pub fn proof(field: &str, value: &Value) -> Result<(), KernelError> {
    if describes_a_person(value) {
        return Err(personal(field));
    }
    impersonal_document(field, value)
}

/// Admits a proof written by a caller of the shop, whose words nobody has checked: every text is a reference.
pub fn stated_proof(field: &str, value: &Value) -> Result<(), KernelError> {
    proof(field, value)?;
    let mut found = Vec::new();
    texts(field, value, &mut found);
    found
        .iter()
        .try_for_each(|(path, text)| reference(path, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_reference_names_no_person() {
        for ok in [
            "adf1ef09468d4c788d44133dec6a50fe",
            "company:acme",
            "cart:5e",
            "acct:party:seller-a:EUR",
            "eval.linear@1.0.0",
            "access-plan@1.0.0-beta.rc",
            "order:SW-10023/2",
        ] {
            reference("partyRef", ok).unwrap_or_else(|e| panic!("{ok}: {}", e.message));
        }
        for refused in [
            "",
            "Vera Visitor",
            "vera@example.test",
            "party:vera@example.test",
            "mailto:Vera.Visitor@example.co.uk",
            "+4915123456789",
            "a\nb",
        ] {
            assert!(reference("partyRef", refused).is_err(), "{refused:?}");
        }
        assert!(reference("partyRef", &"x".repeat(MAX_REFERENCE + 1)).is_err());
    }

    #[test]
    fn contact_data_is_found_inside_words() {
        assert!(is_contact_data(
            "Please call Vera <vera@example.test>, today"
        ));
        assert!(is_contact_data("+49 (151) 234-56789"));
        assert!(!is_contact_data(
            "Rated with eval.linear@1.0.0 at 3+4 units"
        ));
        assert!(!is_contact_data("+12"));
    }

    #[test]
    fn an_outside_text_is_kept_unless_it_holds_contact_data() {
        assert_eq!(without_contact_data("HTTP 503".into()), "HTTP 503");
        let left_out = without_contact_data("card of vera@example.test declined".into());
        assert!(!left_out.contains("vera"), "{left_out}");
    }

    #[test]
    fn a_proof_holds_figures_and_references() {
        let kept = json!({"amountMinor": 1999, "ledgerTransactionId": "ltx:1", "window": {"resourceKey": "Room A"}});
        proof("evidence", &kept).expect("a shop's own proof may name a room");
        assert!(
            stated_proof("evidence", &kept).is_err(),
            "a caller's text must be a reference"
        );
        for personal in [
            json!({"firstName": "Vera"}),
            json!({"receiver": {"last_name": "Visitor"}}),
            json!([{"note": "vera@example.test"}]),
            json!({"to": "+4915123456789"}),
        ] {
            let refused = proof("evidence", &personal).expect_err("personal data");
            assert!(
                refused.message.starts_with("evidence"),
                "{}",
                refused.message
            );
        }
    }
}
