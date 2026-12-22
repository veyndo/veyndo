//! A saved Studio view: a list a person described once, kept as typed data and resolved with the rights of whoever reads it.
//! Nothing here grants a right. A part the shop or the reader no longer has is named with its reason; the rest still works.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashSet};
use veyndo_app_platform::domain::extension_fields::{Standing, Standings, id as field_id, named};
use veyndo_core::{Result, bad};

/// How many columns, steps, filters and words a view can name.
const LARGEST: usize = 24;

/// What a person chose to see. The names are those the sources offer; no row, right or query is stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definition {
    pub source: String,
    #[serde(default)]
    pub filter: Map<String, Value>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
    /// The steps the view offers next to a record, for whoever may run them.
    #[serde(default)]
    pub actions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub by: String,
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Asc,
    Desc,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

/// Which page of a view is read, and in whose calendar its days are counted.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    /// The IANA time zone of the reader; UTC without one.
    pub zone: String,
    /// The `nextCursor` of the page before.
    pub after: String,
    pub limit: Option<i64>,
}

/// How the value of a filter is entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Entry {
    /// One of the choices.
    Word,
    /// Several of the choices.
    Words,
    Text,
    Date,
    Flag,
    /// Exact values of fields that apps add to the record.
    Fields,
}

/// A value a filter takes, with its name where the shop gives it one.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Value>,
}

impl Choice {
    pub fn named(value: impl Into<String>, label: Option<Value>) -> Self {
        Self {
            value: value.into(),
            label,
        }
    }

    pub fn all(values: &[&str]) -> Vec<Self> {
        values.iter().map(|one| Self::named(*one, None)).collect()
    }
}

/// What a source can be narrowed by.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterField {
    pub name: &'static str,
    pub entry: Entry,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// Why a value stops being a choice when the shop itself owns the choices: the list still finds the records that
    /// carry it. Without it a value that is no choice cannot be asked for.
    #[serde(skip)]
    pub outlives: Option<Reason>,
    /// What the filter compares, where its name and words do not say it.
    #[serde(skip)]
    pub meaning: &'static str,
}

impl FilterField {
    pub fn new(name: &'static str, entry: Entry) -> Self {
        Self {
            name,
            entry,
            choices: Vec::new(),
            outlives: None,
            meaning: "",
        }
    }

    pub fn meaning(mut self, meaning: &'static str) -> Self {
        self.meaning = meaning;
        self
    }

    pub fn of(mut self, choices: Vec<Choice>) -> Self {
        self.choices = choices;
        self
    }

    pub fn outliving(mut self, reason: Reason) -> Self {
        self.outlives = Some(reason);
        self
    }

    fn offers(&self, word: &str) -> bool {
        self.choices.iter().any(|choice| choice.value == word)
    }
}

/// A column with the values of a row it shows. `right` is needed next to the rights of the source.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Value>,
    #[serde(skip)]
    pub values: Vec<String>,
    #[serde(skip)]
    pub right: Option<&'static str>,
}

impl Column {
    pub fn new(id: &str, values: &[&str]) -> Self {
        Self {
            id: id.into(),
            label: None,
            values: values.iter().map(ToString::to_string).collect(),
            right: None,
        }
    }

    pub fn needing(mut self, right: &'static str) -> Self {
        self.right = Some(right);
        self
    }
}

/// A step the list offers next to a record, with the right of its operation.
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    #[serde(skip)]
    pub right: &'static str,
}

/// A list a view can show. It states its rights, never whether the reader has them.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub name: &'static str,
    /// What the list holds, in a few words.
    #[serde(skip)]
    pub about: &'static str,
    #[serde(skip)]
    pub rights: &'static [&'static str],
    pub filters: Vec<FilterField>,
    pub columns: Vec<Column>,
    pub orders: Vec<&'static str>,
    pub actions: Vec<Step>,
    /// The values that name a row and open it; they come with every row.
    #[serde(skip)]
    pub identity: &'static [&'static str],
    /// Whether no active business model creates such records any more. What was recorded stays readable.
    pub resting: bool,
}

impl Source {
    fn filter(&self, name: &str) -> Option<&FilterField> {
        self.filters.iter().find(|field| field.name == name)
    }

    /// The first right of the source the reader lacks.
    pub fn missing(&self, may: May<'_>) -> Option<&'static str> {
        self.rights.iter().copied().find(|right| !may(right))
    }

    /// What of the source the reader can choose from now.
    pub fn offered(&self, may: May<'_>) -> Self {
        let mut offered = self.clone();
        offered
            .columns
            .retain(|column| column.right.is_none_or(may));
        offered.actions.retain(|step| may(step.right));
        offered
    }
}

/// Whether the reader holds a right.
pub type May<'a> = &'a (dyn Fn(&str) -> bool + Sync);

/// A part of a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Source,
    Filter,
    Column,
    Order,
    Action,
    /// The role the view is shared with.
    Role,
    /// Describing a view in a sentence.
    Sentence,
}

/// Why a part is not what it was saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// The reader lacks a right.
    Right,
    /// A business model was changed, replaced or switched off.
    Model,
    /// An app was removed, switched off or no longer has the field.
    App,
    /// The role is gone or inactive.
    Role,
    /// No AI is connected.
    Ai,
    /// The shop or this version of Veyndo no longer knows it.
    Unknown,
}

/// One lost or changed part of a view.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    pub part: Part,
    pub name: String,
    pub reason: Reason,
    /// The value of a filter, the right or the app the reason is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// The part still does what it says, for the records there are.
    pub kept: bool,
}

impl Lost {
    pub fn new(part: Part, name: impl Into<String>, reason: Reason) -> Self {
        Self {
            part,
            name: name.into(),
            reason,
            about: None,
            kept: false,
        }
    }

    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = Some(about.into());
        self
    }

    pub(super) fn kept(mut self) -> Self {
        self.kept = true;
        self
    }
}

/// What of a view the reader gets now.
#[derive(Clone, Debug)]
pub struct Resolved {
    /// The parts that work, in the form a view is saved in.
    pub works: Definition,
    pub columns: Vec<Column>,
    pub lost: Vec<Lost>,
    /// Whether the reader may read the source at all.
    pub readable: bool,
}

/// The column id of a field an app filter names.
fn filtered_field(filter: &Value) -> Option<String> {
    let text = |name: &str| filter.get(name).and_then(Value::as_str);
    Some(field_id(text("app")?, text("entity")?, text("field")?))
}

impl Definition {
    /// Every app field the definition shows or is narrowed by.
    pub fn app_fields(&self) -> BTreeSet<String> {
        let shown = self.columns.iter().filter(|id| named(id).is_some());
        let filtered = self.filter.values().filter_map(Value::as_array).flatten();
        shown
            .cloned()
            .chain(filtered.filter_map(filtered_field))
            .collect()
    }

    /// The bounds and shapes of a definition. What its names stand for is resolved at every read.
    pub fn validate(&self) -> Result<()> {
        let name = |text: &str| {
            !text.is_empty()
                && text.len() <= 200
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_:.-".contains(&b))
        };
        let distinct = |names: &[String]| {
            names.len() <= LARGEST
                && names.iter().all(|one| name(one))
                && names.iter().collect::<HashSet<_>>().len() == names.len()
        };
        if !name(&self.source) {
            return Err(bad("A view needs the list it shows"));
        }
        if self.columns.is_empty() || !distinct(&self.columns) {
            return Err(bad("A view shows 1 to 24 different columns"));
        }
        if !distinct(&self.actions) {
            return Err(bad("A view offers at most 24 different steps"));
        }
        if self.order.as_ref().is_some_and(|order| !name(&order.by)) {
            return Err(bad("Invalid order of a view"));
        }
        if self.filter.len() > LARGEST
            || self
                .filter
                .iter()
                .any(|(key, value)| !name(key) || !is_filter_value(value))
        {
            return Err(bad("Invalid filter of a view"));
        }
        Ok(())
    }

    /// What the reader gets of the view with the lists, apps and rights of this moment.
    pub fn resolve(&self, sources: &[Source], apps: &Standings, may: May<'_>) -> Resolved {
        let mut resolved = Resolved {
            works: Self {
                source: self.source.clone(),
                ..Self::default()
            },
            columns: Vec::new(),
            lost: Vec::new(),
            readable: false,
        };
        let Some(source) = sources.iter().find(|one| one.name == self.source) else {
            resolved
                .lost
                .push(Lost::new(Part::Source, &self.source, Reason::Unknown));
            return resolved;
        };
        if let Some(right) = source.missing(may) {
            resolved
                .lost
                .push(Lost::new(Part::Source, &self.source, Reason::Right).about(right));
            return resolved;
        }
        resolved.readable = true;
        if source.resting {
            resolved
                .lost
                .push(Lost::new(Part::Source, &self.source, Reason::Model).kept());
        }
        for (name, value) in &self.filter {
            resolved.narrow(source, name, value, apps);
        }
        for id in &self.columns {
            resolved.show(source, id, apps, may);
        }
        if let Some(order) = &self.order {
            if source.orders.contains(&order.by.as_str()) {
                resolved.works.order = Some(order.clone());
            } else {
                resolved
                    .lost
                    .push(Lost::new(Part::Order, &order.by, Reason::Unknown));
            }
        }
        for id in &self.actions {
            match source.actions.iter().find(|step| step.id == id) {
                Some(step) if may(step.right) => resolved.works.actions.push(id.clone()),
                Some(step) => resolved
                    .lost
                    .push(Lost::new(Part::Action, id, Reason::Right).about(step.right)),
                None => resolved
                    .lost
                    .push(Lost::new(Part::Action, id, Reason::Unknown)),
            }
        }
        resolved
    }
}

fn is_filter_value(value: &Value) -> bool {
    let text = |value: &Value| {
        value.as_str().is_some_and(|text| {
            !text.trim().is_empty() && text.len() <= 200 && !text.chars().any(char::is_control)
        })
    };
    match value {
        Value::Bool(_) | Value::String(_) => value.is_boolean() || text(value),
        Value::Array(list) => {
            !list.is_empty()
                && list.len() <= LARGEST
                && list.iter().all(|one| text(one) || is_field_value(one))
        }
        _ => false,
    }
}

/// One exact value of an app field: `{"app","entity","field","value"}`.
fn is_field_value(value: &Value) -> bool {
    value.as_object().is_some_and(|fields| fields.len() == 4)
        && filtered_field(value).is_some()
        && value
            .get("value")
            .is_some_and(|value| value.is_string() || value.is_boolean() || value.is_i64())
}

/// The words of a filter value: one text or a list of them.
fn words(value: &Value) -> Option<Vec<&str>> {
    match value {
        Value::Array(list) => list.iter().map(Value::as_str).collect(),
        _ => value.as_str().map(|word| vec![word]),
    }
}

impl Resolved {
    fn lose(&mut self, lost: Lost) {
        self.lost.push(lost);
    }

    fn narrow(&mut self, source: &Source, name: &str, value: &Value, apps: &Standings) {
        let unknown = || Lost::new(Part::Filter, name, Reason::Unknown);
        let Some(field) = source.filter(name) else {
            return self.lose(unknown());
        };
        let shown = match (field.entry, value) {
            (Entry::Flag, Value::Bool(_)) | (Entry::Text, Value::String(_)) => Some(value.clone()),
            (Entry::Date, Value::String(date)) => {
                let is_day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok();
                is_day.then(|| value.clone())
            }
            (Entry::Fields, Value::Array(fields)) => {
                self.narrow_by_apps(name, fields, apps);
                return;
            }
            (Entry::Word | Entry::Words, _) => {
                self.narrow_by_words(field, value);
                return;
            }
            _ => None,
        };
        match shown {
            Some(value) => {
                self.works.filter.insert(name.into(), value);
            }
            None => self.lose(unknown()),
        }
    }

    fn narrow_by_words(&mut self, field: &FilterField, value: &Value) {
        let mut works = Vec::new();
        for word in words(value).unwrap_or_default() {
            let lost = |reason| Lost::new(Part::Filter, field.name, reason).about(word);
            match field.outlives {
                _ if field.offers(word) => works.push(word),
                Some(reason) => {
                    works.push(word);
                    self.lose(lost(reason).kept());
                }
                None => self.lose(lost(Reason::Unknown)),
            }
        }
        let value = match (field.entry, works.as_slice()) {
            (_, []) => return,
            (Entry::Word, [first, ..]) => json!(first),
            _ => json!(works),
        };
        self.works.filter.insert(field.name.into(), value);
    }

    fn narrow_by_apps(&mut self, name: &str, fields: &[Value], apps: &Standings) {
        let mut works = Vec::new();
        for field in fields {
            let Some(id) = filtered_field(field) else {
                self.lose(Lost::new(Part::Filter, name, Reason::Unknown));
                continue;
            };
            let standing = apps.get(&id).unwrap_or(&Standing::Removed);
            if matches!(standing, Standing::Read(read) if read.indexed) {
                works.push(field.clone());
            } else {
                self.lose(lost_field(Part::Filter, &id, standing));
            }
        }
        if !works.is_empty() {
            self.works.filter.insert(name.into(), json!(works));
        }
    }

    fn show(&mut self, source: &Source, id: &str, apps: &Standings, may: May<'_>) {
        if named(id).is_some() {
            let standing = apps.get(id).unwrap_or(&Standing::Removed);
            let Standing::Read(read) = standing else {
                return self.lose(lost_field(Part::Column, id, standing));
            };
            self.columns.push(Column {
                id: id.into(),
                label: Some(read.label.clone()),
                values: Vec::new(),
                right: None,
            });
            self.works.columns.push(id.into());
            return;
        }
        let Some(column) = source.columns.iter().find(|column| column.id == id) else {
            return self.lose(Lost::new(Part::Column, id, Reason::Unknown));
        };
        if let Some(right) = column.right.filter(|right| !may(right)) {
            return self.lose(Lost::new(Part::Column, id, Reason::Right).about(right));
        }
        self.columns.push(column.clone());
        self.works.columns.push(id.into());
    }
}

/// Why an app field is lost, with the app it belongs to.
fn lost_field(part: Part, id: &str, standing: &Standing) -> Lost {
    let app = named(id).map_or(id, |(app, _, _)| app);
    let reason = match standing {
        Standing::Withheld => Reason::Right,
        _ => Reason::App,
    };
    Lost::new(part, id, reason).about(app)
}

/// The values of `row` that `paths` name. A dot leads into an object and through a list to each of its entries.
pub fn picked(row: &Value, paths: &[&str]) -> Value {
    if paths.iter().any(|path| path.is_empty()) {
        return row.clone();
    }
    match row {
        Value::Array(list) => list.iter().map(|one| picked(one, paths)).collect(),
        Value::Object(fields) => {
            let within = |key: &str| -> Vec<&str> {
                paths
                    .iter()
                    .filter_map(|path| {
                        let (first, rest) = path.split_once('.').unwrap_or((path, ""));
                        (first == key).then_some(rest)
                    })
                    .collect()
            };
            fields
                .iter()
                .filter_map(|(key, value)| {
                    let rest = within(key);
                    (!rest.is_empty()).then(|| (key.clone(), picked(value, &rest)))
                })
                .collect::<Map<_, _>>()
                .into()
        }
        // The path leads into something that is no object, so there is nothing to show.
        _ => Value::Null,
    }
}

#[cfg(test)]
#[path = "saved_view_tests.rs"]
mod tests;
