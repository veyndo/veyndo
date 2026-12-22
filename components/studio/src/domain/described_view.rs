//! A view a person describes in a sentence: the words the planner may answer with, taken from the lists the person can read now.
use super::saved_view::{Choice, Definition, Entry, Lost, Part, Source};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write;
use veyndo_app_platform::domain::extension_fields::ExtensionField;

/// The longest title of a view.
pub const TITLE: usize = 120;
/// How many named choices of a filter and how many app fields the planner is told.
const TOLD: usize = 30;

/// What the planner makes of the sentence. It opens as a draft in the editor of the views; only the person saves it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Described {
    pub title: String,
    pub definition: Definition,
}

/// A list with the app fields the person can read in it.
pub struct Offered {
    pub source: Source,
    pub fields: Vec<ExtensionField>,
}

/// The response schema of a described view. A model server may use it as a grammar only, so the words are told apart.
pub fn schema(offered: &[Offered]) -> Value {
    if offered.is_empty() {
        return json!({"type": "null"});
    }
    let sources: Vec<&str> = offered.iter().map(|one| one.source.name).collect();
    let names = json!({"type": "array", "maxItems": 24, "items": {"type": "string"}});
    json!({"anyOf": [{
        "type": "object",
        "additionalProperties": false,
        "required": ["title", "definition"],
        "properties": {
            "title": {"type": "string", "minLength": 1, "maxLength": TITLE},
            "definition": {
                "type": "object",
                "additionalProperties": false,
                "required": ["source", "filter", "columns", "order", "actions"],
                "properties": {
                    "source": {"type": "string", "enum": sources},
                    "filter": {"type": "object"},
                    "columns": names,
                    "order": {
                        "type": ["object", "null"],
                        "additionalProperties": false,
                        "required": ["by", "direction"],
                        "properties": {
                            "by": {"type": "string"},
                            "direction": {"type": "string", "enum": ["asc", "desc"]}
                        }
                    },
                    "actions": names
                }
            }
        }
    }, {"type": "null"}]})
}

/// When the planner answers with a view to keep, and every word the lists take. A definition can be written from it
/// without a tool call, and it is checked against the same lists afterwards.
pub fn words(offered: &[Offered], main_locale: &str) -> String {
    if offered.is_empty() {
        return String::new();
    }
    let mut told = String::from(
        "Views to keep: when the person wants to see a certain list again and again (every morning, always, as an entry in the menu, save this list), or asks for a list of business records such as rentals, reservations, access, usage, payouts or contracts, answer with saved_view={title,definition} and leave view null. This takes precedence over view. Veyndo opens it as a draft; the person can change it and saves it, so never say that it is saved, and it needs no operations, app or development: the verdict is use with the entry studio. title: a short name in the response locale. definition.filter: an object with the filters of the source named here only; days in words are counted anew at every read, so never write a date for today. definition.columns: column ids of the source in reading order; include the column that shows the reason when the person asks why. definition.actions: the steps offered next to each record; include the fitting ones when the person asks what can be done. A field an app adds is a column by its id; a searchable one can be filtered as appFilter=[{app,entity,field,value}]. Sources:",
    );
    for one in offered {
        describe(&mut told, one, main_locale);
    }
    told
}

/// One source on a line: what it lists, its filters with their words, its columns, orders and steps.
fn describe(told: &mut String, one: &Offered, main_locale: &str) {
    let Source {
        name,
        about,
        filters,
        columns,
        orders,
        actions,
        ..
    } = &one.source;
    let filters: Vec<String> = filters
        .iter()
        .filter(|field| field.entry != Entry::Fields)
        .map(|field| {
            let words = choices(&field.choices, main_locale);
            let takes = match field.entry {
                Entry::Word => format!("one of {words}"),
                Entry::Words => format!("array of {words}"),
                Entry::Text => "text".into(),
                Entry::Date => "YYYY-MM-DD".into(),
                Entry::Flag => "true or false".into(),
                Entry::Fields => String::new(),
            };
            let meaning = field.meaning;
            let between = if meaning.is_empty() { "" } else { "; " };
            format!("{}({takes}{between}{meaning})", field.name)
        })
        .collect();
    let columns: Vec<&str> = columns.iter().map(|column| column.id.as_str()).collect();
    let steps: Vec<&str> = actions.iter().map(|step| step.id).collect();
    // Writing to a string does not fail.
    let _ = write!(
        told,
        "\n{name}: {about}. filters {}. columns {}. order by {}. actions {}.",
        listed(&filters),
        columns.join(","),
        listed(orders),
        listed(&steps)
    );
    let fields: Vec<String> = one
        .fields
        .iter()
        .take(TOLD)
        .map(|field| {
            let label = field
                .label
                .get("field")
                .map_or("", |label| text(label, main_locale));
            let searchable = if field.indexed { ", searchable" } else { "" };
            format!("{} ({label}{searchable})", field.id)
        })
        .collect();
    if !fields.is_empty() {
        let _ = write!(told, " app fields {}.", fields.join(", "));
    }
}

fn listed<T: AsRef<str>>(names: &[T]) -> String {
    if names.is_empty() {
        return "none".into();
    }
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    names.join(", ")
}

/// The words of a filter, with the name the shop gave them where it did.
fn choices(offered: &[Choice], main_locale: &str) -> String {
    let words: Vec<String> = offered
        .iter()
        .take(TOLD)
        .map(|choice| {
            let label = choice.label.as_ref();
            match label.map(|label| text(label, main_locale)) {
                Some(label) if !label.is_empty() && label != choice.value => {
                    format!("{}={label}", choice.value)
                }
                _ => choice.value.clone(),
            }
        })
        .collect();
    if words.is_empty() {
        return "nothing now".into();
    }
    words.join("|")
}

/// A name in the main language of the shop. Categories keep theirs as `{locale: {name}}`.
fn text<'a>(label: &'a Value, main_locale: &str) -> &'a str {
    let own = label.get(main_locale).or_else(|| {
        let mut names = label.as_object()?.values();
        names.next()
    });
    let own = own.or(Some(label));
    own.and_then(|own| own.get("name").or(Some(own)))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// What of an answer the lists do not have, in one sentence the planner can correct it by. A list no active model fills
/// can still be kept; a word that narrows it to nothing the shop knows cannot.
pub fn refusal(lost: &[Lost]) -> Option<String> {
    let parts: Vec<String> = lost
        .iter()
        .filter(|one| !one.kept || one.part == Part::Filter)
        .map(|one| {
            let part = json!(one.part);
            let part = part.as_str().unwrap_or_default();
            match &one.about {
                Some(about) if *about != one.name => format!("{part} {} ({about})", one.name),
                _ => format!("{part} {}", one.name),
            }
        })
        .collect();
    (!parts.is_empty()).then(|| {
        format!(
            "saved_view names parts its source does not offer to this person: {}. Use only the names of the schema and leave out what is missing",
            parts.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::saved_view::{Column, FilterField, Reason, Step};
    use super::*;

    fn offered() -> Offered {
        Offered {
            source: Source {
                name: "rentals",
                about: "things lent out",
                rights: &[],
                filters: vec![
                    FilterField::new("due", Entry::Word)
                        .of(Choice::all(&["today", "week"]))
                        .meaning("the day of the agreed end"),
                    FilterField::new("state", Entry::Words).of(vec![
                        Choice::named(
                            "handed_over",
                            Some(json!({"de-DE": "Übergeben", "en-GB": "Handed over"})),
                        ),
                        Choice::named("closed", None),
                    ]),
                    FilterField::new("appFilter", Entry::Fields),
                ],
                columns: vec![Column::new("machine", &[]), Column::new("risk", &[])],
                orders: vec!["end"],
                actions: vec![Step {
                    id: "return_clean",
                    right: "orders.write",
                }],
                identity: &[],
                resting: false,
            },
            fields: Vec::new(),
        }
    }

    #[test]
    fn the_planner_is_told_every_word_of_the_lists() {
        let told = words(&[offered()], "de-DE");
        assert!(told.ends_with(
            "\nrentals: things lent out. filters due(one of today|week; the day of the agreed end), \
             state(array of handed_over=Übergeben|closed). columns machine,risk. order by end. actions return_clean."
        ), "{told}");
        let schema = schema(&[offered()]);
        let definition = &schema["anyOf"][0]["properties"]["definition"];
        assert_eq!(
            definition["properties"]["source"]["enum"],
            json!(["rentals"])
        );
    }

    #[test]
    fn a_person_without_a_list_is_offered_no_view() {
        assert_eq!(schema(&[]), json!({"type": "null"}));
        assert_eq!(words(&[], "en-GB"), "");
    }

    #[test]
    fn an_answer_is_one_title_and_one_definition() {
        let answer = json!({"title": "Due today", "definition": {
            "source": "rentals", "filter": {"due": "today"}, "columns": ["machine"], "order": null, "actions": []
        }});
        let described: Described = serde_json::from_value(answer.clone()).unwrap();
        assert_eq!(described.definition.order, None);
        for field in ["sharedRole", "id", "rows"] {
            let mut more = answer.clone();
            more[field] = json!("x");
            assert!(serde_json::from_value::<Described>(more).is_err());
        }
    }

    #[test]
    fn a_wrong_word_is_named_for_the_correction() {
        let resting = Lost::new(Part::Source, "rentals", Reason::Model).kept();
        let lost = [
            resting.clone(),
            Lost::new(Part::Filter, "model", Reason::Model)
                .about("old")
                .kept(),
            Lost::new(Part::Column, "margin", Reason::Unknown),
        ];
        let told = refusal(&lost).unwrap();
        assert!(
            told.contains("filter model (old), column margin."),
            "{told}"
        );
        assert_eq!(refusal(&[resting]), None);
    }

    #[test]
    fn a_category_is_told_by_its_name() {
        let names = json!({"en-GB": {"name": "Drills", "description": "x"}});
        assert_eq!(text(&names, "de-DE"), "Drills");
        assert_eq!(text(&json!("Online"), "de-DE"), "Online");
    }
}
