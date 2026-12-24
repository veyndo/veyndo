//! Named inputs: a flow or a rule writes `input:<kind>:<name>` where a value belongs to one shop only, and every shop keeps the value of its own under that name.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::declarations::identifier;
use veyndo_automation::rules::definition;
use veyndo_core::document::view;
use veyndo_core::{Result, bad, conflict};

const PREFIX: &str = "input:";
/// Every shop has a sales channel of this name, so it names no particular shop.
const MAIN_CHANNEL: &str = "default";

/// What a promotion or a setting that names an input itself is told.
pub const ONLY_IN_RULES: &str = "Only rules and flows name inputs; refer to a rule here";

/// What a named input stands for.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InputKind {
    CustomerGroup,
    SalesChannel,
    Product,
    Category,
    Manufacturer,
    ProductStream,
    PropertyGroup,
    PropertyOption,
    ShippingMethod,
    PaymentMethod,
    TaxRate,
    KnowledgeSource,
    Mail,
    Webhook,
    Text,
}

impl InputKind {
    pub const ALL: [Self; 15] = [
        Self::CustomerGroup,
        Self::SalesChannel,
        Self::Product,
        Self::Category,
        Self::Manufacturer,
        Self::ProductStream,
        Self::PropertyGroup,
        Self::PropertyOption,
        Self::ShippingMethod,
        Self::PaymentMethod,
        Self::TaxRate,
        Self::KnowledgeSource,
        Self::Mail,
        Self::Webhook,
        Self::Text,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CustomerGroup => "customerGroup",
            Self::SalesChannel => "salesChannel",
            Self::Product => "product",
            Self::Category => "category",
            Self::Manufacturer => "manufacturer",
            Self::ProductStream => "productStream",
            Self::PropertyGroup => "propertyGroup",
            Self::PropertyOption => "propertyOption",
            Self::ShippingMethod => "shippingMethod",
            Self::PaymentMethod => "paymentMethod",
            Self::TaxRate => "taxRate",
            Self::KnowledgeSource => "knowledgeSource",
            Self::Mail => "mail",
            Self::Webhook => "webhook",
            Self::Text => "text",
        }
    }

    /// Whether a value of this kind can name a person. The others name a record of the shop.
    pub const fn names_people(self) -> bool {
        matches!(self, Self::Mail | Self::Webhook | Self::Text)
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }

    /// The kind of an entity a source condition selects by id. Countries, currencies, languages and states mean the
    /// same in every shop.
    fn of_entity(entity: &str) -> Option<Self> {
        Some(match entity {
            "customer_group" => Self::CustomerGroup,
            "sales_channel" => Self::SalesChannel,
            "category" => Self::Category,
            "product_manufacturer" => Self::Manufacturer,
            "product_stream" => Self::ProductStream,
            "property_group" => Self::PropertyGroup,
            "property_group_option" => Self::PropertyOption,
            "shipping_method" => Self::ShippingMethod,
            "payment_method" => Self::PaymentMethod,
            "tax" => Self::TaxRate,
            _ => return None,
        })
    }

    /// How the name of an input of this kind starts when a saved definition gets one.
    const fn prefix(self) -> &'static str {
        match self {
            Self::CustomerGroup => "group",
            Self::SalesChannel => "channel",
            Self::Product => "product",
            Self::Category => "category",
            Self::Manufacturer => "manufacturer",
            Self::ProductStream => "stream",
            Self::PropertyGroup => "property",
            Self::PropertyOption => "option",
            Self::ShippingMethod => "shipping",
            Self::PaymentMethod => "payment",
            Self::TaxRate => "tax",
            Self::KnowledgeSource => "source",
            Self::Mail => "mail",
            Self::Webhook => "webhook",
            Self::Text => "text",
        }
    }

    /// Whether a shop may store the text as a value of this kind.
    fn admits(self, value: &str) -> bool {
        if value.trim() != value || value.is_empty() || value.len() > 1000 {
            return false;
        }
        match self {
            Self::Mail => value.split(',').map(str::trim).all(is_mail),
            Self::Webhook => is_address(value),
            Self::Text => true,
            _ => value.len() <= 100 && !value.contains(char::is_whitespace),
        }
    }

    /// A value a definition can be checked with while its input has none.
    const fn stand_in(self) -> &'static str {
        match self {
            Self::Mail => "open@example.invalid",
            Self::Webhook => "https://example.invalid/",
            _ => "open",
        }
    }
}

/// The document of an input: its kind, and the value it has in this shop.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub kind: InputKind,
    #[serde(default)]
    pub value: Option<String>,
}

impl Input {
    /// Reads and checks the document of an input.
    pub fn read(data: &Value) -> Result<Self> {
        let input: Self =
            serde_json::from_value(data.clone()).map_err(|_| bad("An input needs a known kind"))?;
        match &input.value {
            Some(value) if !input.kind.admits(value) => {
                Err(bad(format!("The value is no {}", input.kind.as_str())))
            }
            _ => Ok(input),
        }
    }
}

/// An input as a record states it that nobody can change later. Such a record could not forget a person, so of a value
/// that can name one it only says that there is one.
pub fn lasting(data: &Value) -> Result<Value> {
    let input = Input::read(data)?;
    Ok(if input.kind.names_people() {
        json!({"kind": input.kind, "valued": input.value.is_some()})
    } else {
        data.clone()
    })
}

/// The inputs of a shop by name.
pub type Inputs = BTreeMap<String, Input>;

/// `someone@shop.test`, or a pattern such as `*@shop.test`.
fn is_mail(text: &str) -> bool {
    text.len() <= 254
        && !text.contains(|c: char| c.is_whitespace() || "{}<>,;\"".contains(c))
        && text.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty() && host.contains('.') && !host.contains('@')
        })
}

fn is_address(text: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        text.strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
    }) && !text.contains(|c: char| c.is_whitespace() || "{}<>\"".contains(c))
}

/// The input a text stands for.
pub fn parse(text: &str) -> Option<(InputKind, &str)> {
    let (kind, name) = text.strip_prefix(PREFIX)?.split_once(':')?;
    Some((InputKind::named(kind)?, name)).filter(|(_, name)| identifier(name))
}

fn written(kind: InputKind, name: &str) -> String {
    format!("{PREFIX}{}:{name}", kind.as_str())
}

fn each_text(value: &mut Value, visit: &mut impl FnMut(&mut String)) {
    match value {
        Value::String(text) => visit(text),
        Value::Array(items) => items.iter_mut().for_each(|item| each_text(item, visit)),
        Value::Object(fields) => fields.values_mut().for_each(|item| each_text(item, visit)),
        _ => {}
    }
}

/// The inputs a definition names. One name means one thing within a definition.
pub fn named(definition: &Value) -> Result<BTreeMap<String, InputKind>> {
    fn collect(value: &Value, found: &mut Vec<(String, InputKind)>) {
        match value {
            Value::String(text) => {
                found.extend(parse(text).map(|(kind, name)| (name.to_string(), kind)));
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
            Value::Object(fields) => fields.values().for_each(|item| collect(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(definition, &mut found);
    let mut inputs = BTreeMap::new();
    for (name, kind) in found {
        if inputs.insert(name, kind).is_some_and(|other| other != kind) {
            return Err(bad("One input name stands for two kinds of values"));
        }
    }
    Ok(inputs)
}

/// Whether a definition names the input.
pub fn names(definition: &Value, name: &str) -> bool {
    named(definition).is_ok_and(|inputs| inputs.contains_key(name))
}

/// Puts the values of the shop in place and returns the names that have none; those stay as they are written.
pub fn resolve(definition: &mut Value, inputs: &Inputs) -> BTreeSet<String> {
    replace(definition, inputs, |_| None)
}

/// The definition as it can be checked: with the values of the shop, and a stand-in where there is none yet.
pub fn filled(definition: &Value, inputs: &Inputs) -> Value {
    let mut definition = definition.clone();
    replace(&mut definition, inputs, |kind| Some(kind.stand_in()));
    definition
}

fn replace(
    definition: &mut Value,
    inputs: &Inputs,
    otherwise: impl Fn(InputKind) -> Option<&'static str>,
) -> BTreeSet<String> {
    let mut missing = BTreeSet::new();
    each_text(definition, &mut |text| {
        let Some((kind, name)) = parse(text) else {
            return;
        };
        let value = inputs
            .get(name)
            .filter(|input| input.kind == kind)
            .and_then(|input| input.value.as_deref());
        if value.is_none() {
            missing.insert(name.to_string());
        }
        if let Some(value) = value.or_else(|| otherwise(kind)) {
            *text = value.to_string();
        }
    });
    missing
}

/// An input without the address of a person, or nothing when it does not hold it. A list of addresses keeps the others;
/// any other text that holds the address goes as a whole.
pub fn without_address(input: &Input, address: &str) -> Option<Input> {
    let value = input.value.as_deref()?;
    let kept = if input.kind == InputKind::Mail {
        let all: Vec<&str> = value.split(',').map(str::trim).collect();
        let others: Vec<&str> = all
            .iter()
            .copied()
            .filter(|other| !other.eq_ignore_ascii_case(address))
            .collect();
        if others.len() == all.len() {
            return None;
        }
        others.join(", ")
    } else if holds_address(value, address) {
        String::new()
    } else {
        return None;
    };
    Some(Input {
        kind: input.kind,
        value: Some(kept).filter(|rest| !rest.is_empty()),
    })
}

/// Whether a text names the mailbox, also written for a web address. `joanna@shop.test` is not `anna@shop.test`.
fn holds_address(text: &str, address: &str) -> bool {
    let plain = |text: &str| text.to_lowercase().replace("%40", "@");
    let (text, address) = (plain(text), plain(address));
    let of_mailbox = |c: char| c.is_alphanumeric() || "._+-".contains(c);
    !address.is_empty()
        && text.match_indices(&address).any(|(start, found)| {
            let (before, after) = (&text[..start], &text[start + found.len()..]);
            !before.ends_with(of_mailbox)
                && !after.starts_with(|c: char| c.is_alphanumeric() || c == '-')
        })
}

/// Why something does not run in this shop.
pub fn without_value(missing: &BTreeSet<String>) -> String {
    let names: Vec<&str> = missing.iter().map(String::as_str).collect();
    format!("Input without a value in this shop: {}", names.join(", "))
}

/// Names the shop-specific values a rule condition or a flow still spells out, and returns the inputs that are new.
/// A value the shop already has a name for gets that name.
pub fn name_literals(definition: &mut Value, inputs: &Inputs) -> Inputs {
    let mut added = Inputs::new();
    each_place(definition, &mut |kind, text| {
        if text.is_empty()
            || parse(text).is_some()
            || !kind.admits(text)
            || (kind == InputKind::SalesChannel && text == MAIN_CHANNEL)
        {
            return;
        }
        let known = inputs
            .iter()
            .chain(&added)
            .find(|(_, input)| input.kind == kind && input.value.as_deref() == Some(text.as_str()));
        let name = match known {
            Some((name, _)) => name.clone(),
            None => {
                let taken = |name: &str| inputs.contains_key(name) || added.contains_key(name);
                let name = free_name(kind, text, taken);
                let value = Some(text.clone());
                added.insert(name.clone(), Input { kind, value });
                name
            }
        };
        *text = written(kind, &name);
    });
    added
}

/// A readable name that is not taken: the id where it reads like a word, never an address.
fn free_name(kind: InputKind, value: &str, taken: impl Fn(&str) -> bool) -> String {
    let opaque = matches!(kind, InputKind::Mail | InputKind::Webhook) || value.len() > 24;
    let mut base = kind.prefix().to_string();
    if !opaque {
        base.push('_');
        base.extend(value.chars().map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        }));
    }
    base.truncate(28);
    let numbered = (2..).map(|number| format!("{base}_{number}"));
    std::iter::once(base.clone())
        .chain(numbered)
        .find(|name| !taken(name))
        .unwrap_or(base)
}

type Visit<'a> = dyn FnMut(InputKind, &mut String) + 'a;

/// Visits every place of a rule condition or a flow that holds a value of one shop.
fn each_place(definition: &mut Value, visit: &mut Visit) {
    match definition {
        Value::Array(items) => items.iter_mut().for_each(|item| each_place(item, visit)),
        Value::Object(fields) => {
            let node: Node = view(&Value::Object(fields.clone()));
            in_condition(&node, fields, visit);
            in_action(&node, fields, visit);
            for value in fields.values_mut() {
                each_place(value, visit);
            }
        }
        _ => {}
    }
}

/// The fields that tell what an object of a definition is.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Node {
    r#type: String,
    kind: String,
    name: Value,
    action: String,
    field: String,
    path: String,
    operator: String,
}

fn texts(value: Option<&mut Value>, kind: InputKind, visit: &mut Visit) {
    match value {
        Some(Value::String(text)) => visit(kind, text),
        Some(Value::Array(items)) => {
            for item in items {
                texts(Some(item), kind, visit);
            }
        }
        _ => {}
    }
}

/// What the `values` of a native condition are.
fn condition_kind(name: &str) -> Option<InputKind> {
    Some(match name {
        "customerGroup" | "customerCustomerGroup" => InputKind::CustomerGroup,
        "salesChannel" => InputKind::SalesChannel,
        "lineItemId" | "cartLineItem" => InputKind::Product,
        "shippingMethod" => InputKind::ShippingMethod,
        "paymentMethod" => InputKind::PaymentMethod,
        _ => return None,
    })
}

/// What a compared value of an event is, when it names a record of the shop. An app and a model have the same id in every
/// shop, and so does the main channel.
fn event_kind(path: &str) -> Option<InputKind> {
    Some(match path.rsplit('.').next()? {
        "productId" => InputKind::Product,
        "salesChannelId" | "channelId" | "channel" => InputKind::SalesChannel,
        "sourceId" => InputKind::KnowledgeSource,
        "appId" | "modelId" => return None,
        name if name == "id" || name.ends_with("Id") => InputKind::Text,
        _ => return None,
    })
}

/// What a compared field of the cart or the customer holds.
fn field_kind(field: &str) -> Option<InputKind> {
    Some(match field {
        "customer.group" => InputKind::CustomerGroup,
        "customer.email" => InputKind::Mail,
        "cart.shippingMethod" => InputKind::ShippingMethod,
        "cart.paymentMethod" => InputKind::PaymentMethod,
        "cart.salesChannel" => InputKind::SalesChannel,
        _ => return None,
    })
}

fn in_condition(node: &Node, fields: &mut Map<String, Value>, visit: &mut Visit) {
    if let Some(kind) = condition_kind(&node.r#type) {
        texts(fields.get_mut("values"), kind, visit);
    }
    match node.r#type.as_str() {
        "customerEmail" => texts(fields.get_mut("email"), InputKind::Mail, visit),
        "contextField" if ["=", "!="].contains(&node.operator.as_str()) => {
            if let Some(kind) = field_kind(&node.field) {
                texts(fields.get_mut("value"), kind, visit);
            }
        }
        "eventField" if ["=", "!="].contains(&node.operator.as_str()) => {
            if let Some(kind) = event_kind(&node.path) {
                texts(fields.get_mut("value"), kind, visit);
            }
        }
        _ => {}
    }
    // A source condition names itself; a child of one states its type, and both hold their fields in a `config`.
    let source = match node.r#type.as_str() {
        "shopwareCondition" => node.name.as_str().unwrap_or_default(),
        own => own,
    };
    in_source(source, fields.get_mut("config"), visit);
}

/// The fields of a source condition that hold ids, with the entity the ids belong to, such as `customer_group`.
fn entity_fields(name: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    definition(name)
        .and_then(|row| row.pointer("/config/fields")?.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(field, spec)| {
            Some((field.as_str(), spec.pointer("/config/entity")?.as_str()?))
        })
}

fn in_source(name: &str, config: Option<&mut Value>, visit: &mut Visit) {
    let Some(config) = config.and_then(Value::as_object_mut) else {
        return;
    };
    let own = match name {
        "cartLineItem" => Some(("identifiers", InputKind::Product)),
        "cartLineItemWithQuantity" => Some(("id", InputKind::Product)),
        "customerEmail" => Some(("email", InputKind::Mail)),
        "customerCustomerNumber" => Some(("numbers", InputKind::Text)),
        _ => None,
    };
    let selected = entity_fields(name)
        .filter_map(|(field, entity)| Some((field, InputKind::of_entity(entity)?)));
    for (field, kind) in own.into_iter().chain(selected) {
        texts(config.get_mut(field), kind, visit);
    }
}

fn in_action(node: &Node, fields: &mut Map<String, Value>, visit: &mut Visit) {
    // A flow of one step names the app action itself; a step of a pipeline has a configuration.
    if let Some(call) = fields.get_mut("appAction").and_then(Value::as_object_mut) {
        in_arguments(call.get_mut("arguments"), visit);
    }
    if node.kind != "action" {
        return;
    }
    let Some(config) = fields.get_mut("config").and_then(Value::as_object_mut) else {
        return;
    };
    match node.action.as_str() {
        "action.change.customer.group" => {
            for field in ["groupId", "customerGroupId"] {
                texts(config.get_mut(field), InputKind::CustomerGroup, visit);
            }
        }
        "knowledge.extract" => {
            texts(config.get_mut("productId"), InputKind::Product, visit);
            texts(
                config.get_mut("sourceId"),
                InputKind::KnowledgeSource,
                visit,
            );
        }
        "app_action" => in_arguments(config.get_mut("arguments"), visit),
        _ => {}
    }
}

/// An app says nothing about the meaning of its arguments, so only what is an address by its form counts.
fn in_arguments(arguments: Option<&mut Value>, visit: &mut Visit) {
    let Some(arguments) = arguments else {
        return;
    };
    each_text(arguments, &mut |text| {
        for kind in [InputKind::Mail, InputKind::Webhook] {
            if kind.admits(text) {
                return visit(kind, text);
            }
        }
    });
}

/// Refuses a definition that names an input of the shop as something else than it is.
pub fn agree(named: &BTreeMap<String, InputKind>, inputs: &Inputs) -> Result<()> {
    for (name, kind) in named {
        if inputs.get(name).is_some_and(|input| input.kind != *kind) {
            return Err(conflict(
                "An input of this name holds another kind of value",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Which values of a definition become named inputs, how they are named, and what a shop without a value gets.
    use super::{
        Input, InputKind, Inputs, agree, filled, lasting, name_literals, named, resolve,
        without_address, without_value,
    };
    use crate::types::flow::Flow;
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    fn input(kind: InputKind, value: Option<&str>) -> Input {
        Input {
            kind,
            value: value.map(str::to_string),
        }
    }

    fn flow() -> Value {
        json!({
            "event": "order.placed", "locale": "de-DE", "name": {"en": "Tell sales@acme.test"},
            "condition": {"type": "andContainer", "children": [
                {"type": "customerGroup", "values": ["b2b"], "operator": "="},
                {"type": "notContainer", "child": {"type": "salesChannel", "values": ["default", "outlet"]}},
                {"type": "shippingCountry", "values": ["DE"]},
                {"type": "contextField", "field": "customer.email", "operator": "contains", "value": "@acme.test"},
                {"type": "contextField", "field": "cart.paymentMethod", "operator": "=", "value": "invoice"},
                {"type": "contextField", "field": "order.state", "operator": "=", "value": "placed"},
            ]},
            "action": "pipeline", "pipeline": {"entry": "c", "nodes": [
                {"kind": "condition", "id": "c", "on_true": "a", "on_false": null, "condition": {"type": "shopwareCondition", "name": "allLineItemsContainer", "config": {"children": [
                    {"type": "cartLineItemOfManufacturer", "config": {"operator": "=", "manufacturerIds": ["018f3a5e-3f1c-7b6a-9d55-0a1b2c3d4e5f"]}},
                    {"type": "customerShippingCountry", "config": {"operator": "=", "countryIds": ["AT"]}},
                ]}}},
                {"kind": "action", "id": "a", "action": "action.change.customer.group", "config": {"groupId": "b2b"}, "next": "s"},
                {"kind": "action", "id": "s", "action": "app_action", "config": {"app": "slack", "action": "post", "arguments": {
                    "to": "sales@acme.test", "cc": "a@acme.test, b@acme.test", "hook": "https://hooks.test/T1", "text": "Order {order.number}", "link": "https://shop.test/{order.id}",
                }}, "next": null},
            ]}
        })
    }

    #[test]
    fn a_flow_is_checked_with_stand_ins_for_its_names() {
        let mut saved = flow();
        saved["active"] = json!(true);
        saved["instruction"] = json!({"en": "Tell sales"});
        let checked = |flow: &Value| -> Result<(), String> {
            let flow: Flow = serde_json::from_value(flow.clone()).map_err(|e| e.to_string())?;
            flow.validate().map_err(|e| e.1)
        };
        assert_eq!(checked(&saved), Ok(()));
        assert!(!name_literals(&mut saved, &Inputs::new()).is_empty());
        // The name of a customer group is no customer group; a check needs a value in its place.
        assert_eq!(checked(&saved), Err("Unknown native customer group".into()));
        assert_eq!(checked(&filled(&saved, &Inputs::new())), Ok(()));
    }

    #[test]
    fn a_saved_flow_names_what_belongs_to_one_shop_and_keeps_the_rest() {
        let mut saved = flow();
        let added = name_literals(&mut saved, &Inputs::new());
        let found: Vec<(&str, InputKind, &str)> = added
            .iter()
            .map(|(name, input)| (name.as_str(), input.kind, input.value.as_deref().unwrap()))
            .collect();
        assert_eq!(
            found,
            [
                ("channel_outlet", InputKind::SalesChannel, "outlet"),
                ("group_b2b", InputKind::CustomerGroup, "b2b"),
                ("mail", InputKind::Mail, "a@acme.test, b@acme.test"),
                ("mail_2", InputKind::Mail, "sales@acme.test"),
                (
                    "manufacturer",
                    InputKind::Manufacturer,
                    "018f3a5e-3f1c-7b6a-9d55-0a1b2c3d4e5f"
                ),
                ("payment_invoice", InputKind::PaymentMethod, "invoice"),
                ("webhook", InputKind::Webhook, "https://hooks.test/T1"),
            ]
        );
        let text = saved.to_string();
        for foreign in ["\"b2b\"", "\"outlet\"", "hooks.test", "a@acme.test"] {
            assert!(!text.contains(foreign), "{foreign} in {text}");
        }
        // Words, countries, states, parts of an address and texts with a placeholder mean the same in every shop.
        for kept in [
            "Tell sales@acme.test",
            "\"@acme.test\"",
            "\"default\"",
            "\"DE\"",
            "\"AT\"",
            "\"placed\"",
            "Order {order.number}",
            "https://shop.test/{order.id}",
        ] {
            assert!(text.contains(kept), "{kept} not in {text}");
        }
        let children = &saved["condition"]["children"];
        assert_eq!(
            children[0]["values"],
            json!(["input:customerGroup:group_b2b"])
        );
        assert_eq!(
            children[1]["child"]["values"],
            json!(["default", "input:salesChannel:channel_outlet"])
        );
        assert_eq!(
            saved["pipeline"]["nodes"][1]["config"]["groupId"],
            "input:customerGroup:group_b2b"
        );

        let mut again = saved.clone();
        assert!(name_literals(&mut again, &added).is_empty());
        assert_eq!(again, saved);
        let mut back = saved;
        assert!(resolve(&mut back, &added).is_empty());
        assert_eq!(back, flow());
    }

    #[test]
    fn a_value_the_shop_has_a_name_for_gets_it_and_a_taken_name_is_not_reused() {
        let inputs = Inputs::from([
            (
                "dealers".into(),
                input(InputKind::CustomerGroup, Some("b2b")),
            ),
            (
                "group_vip".into(),
                input(InputKind::CustomerGroup, Some("gold")),
            ),
        ]);
        let mut rule = json!({"type": "customerGroup", "values": ["b2b", "vip", ""]});
        let added = name_literals(&mut rule, &inputs);
        assert_eq!(
            rule["values"],
            json!([
                "input:customerGroup:dealers",
                "input:customerGroup:group_vip_2",
                ""
            ])
        );
        assert_eq!(added.into_keys().collect::<Vec<_>>(), ["group_vip_2"]);
    }

    #[test]
    fn another_shop_puts_its_own_values_in_place_and_learns_what_is_missing() {
        let mut moved = flow();
        let theirs = name_literals(&mut moved, &Inputs::new());
        let mut ours: Inputs = theirs
            .iter()
            .map(|(name, input)| {
                (
                    name.clone(),
                    Input {
                        value: None,
                        ..input.clone()
                    },
                )
            })
            .collect();
        ours.insert(
            "mail".into(),
            input(InputKind::Mail, Some("office@other.test")),
        );
        let mut here = moved.clone();
        let missing = resolve(&mut here, &ours);
        assert!(here.to_string().contains("office@other.test"));
        assert_eq!(missing.len(), theirs.len() - 1);
        assert_eq!(
            without_value(&BTreeSet::from(["group_b2b".to_string(), "webhook".into()])),
            "Input without a value in this shop: group_b2b, webhook"
        );
        let checked = filled(&moved, &ours).to_string();
        assert!(!checked.contains("input:") && checked.contains("open@example.invalid"));

        let found = named(&moved).unwrap();
        assert_eq!(found["webhook"], InputKind::Webhook);
        agree(&found, &ours).unwrap();
        ours.insert("webhook".into(), input(InputKind::Text, None));
        assert!(agree(&found, &ours).is_err());
        assert!(named(&json!(["input:mail:support", "input:webhook:support"])).is_err());
        assert!(
            named(&json!(["input:mail:Support", "input:planet:mars", "input"]))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_record_an_event_or_a_customer_number_names_belongs_to_one_shop() {
        let compared = |path: &str, operator: &str| json!({"type": "eventField", "path": path, "operator": operator, "value": "x-1"});
        for (mut condition, named) in [
            (
                compared("productId", "="),
                Some("input:product:product_x_1"),
            ),
            (
                compared("order.salesChannelId", "!="),
                Some("input:salesChannel:channel_x_1"),
            ),
            (compared("customerId", "="), Some("input:text:text_x_1")),
            // Part of an id, a state, an app and a model are no record of a shop.
            (compared("productId", "contains"), None),
            (compared("state", "="), None),
            (compared("appId", "="), None),
            (compared("agreement.modelId", "="), None),
        ] {
            name_literals(&mut condition, &Inputs::new());
            assert_eq!(condition["value"], named.unwrap_or("x-1"), "{condition}");
        }
        let mut numbers = json!({"type": "shopwareCondition", "name": "customerCustomerNumber", "config": {"operator": "=", "numbers": ["10001"]}});
        name_literals(&mut numbers, &Inputs::new());
        assert_eq!(
            numbers["config"]["numbers"],
            json!(["input:text:text_10001"])
        );
    }

    #[test]
    fn an_input_gives_up_the_address_of_one_person_only() {
        for (kind, value, rest) in [
            (
                InputKind::Mail,
                "Anna@shop.test, team@shop.test",
                Some(Some("team@shop.test")),
            ),
            (InputKind::Mail, "anna@shop.test", Some(None)),
            (InputKind::Mail, "joanna@shop.test", None),
            (InputKind::Text, "Ask anna@shop.test first", Some(None)),
            (
                InputKind::Text,
                "Ask joanna@shop.test, not anna@shop.testing",
                None,
            ),
            (
                InputKind::Webhook,
                "https://hooks.test/?to=anna%40shop.test&x=1",
                Some(None),
            ),
        ] {
            let left = without_address(&input(kind, Some(value)), "anna@shop.test");
            assert_eq!(
                left.map(|input| input.value),
                rest.map(|rest| rest.map(str::to_string)),
                "{value}"
            );
        }
    }

    #[test]
    fn a_lasting_record_names_records_of_the_shop_and_no_people() {
        let group = json!({"kind": "customerGroup", "value": "b2b"});
        assert_eq!(lasting(&group).unwrap(), group);
        for (kind, value) in [
            ("mail", "anna@shop.test"),
            ("webhook", "https://hooks.test/?to=anna%40shop.test"),
            ("text", "Ask Anna"),
        ] {
            let kept = lasting(&json!({"kind": kind, "value": value})).unwrap();
            assert_eq!(kept, json!({"kind": kind, "valued": true}));
        }
        let empty = lasting(&json!({"kind": "mail", "value": null})).unwrap();
        assert_eq!(empty, json!({"kind": "mail", "valued": false}));
    }

    #[test]
    fn the_value_of_an_input_fits_its_kind() {
        for (kind, value, fits) in [
            ("mail", "a@b.test", true),
            ("mail", "*@b.test, c@d.test", true),
            ("mail", "Ann <a@b.test>", false),
            ("webhook", "https://b.test/x", true),
            ("webhook", "ftp://b.test", false),
            ("webhook", "https://", false),
            ("customerGroup", "b2b", true),
            ("customerGroup", "two words", false),
            ("text", "two words", true),
            ("text", " padded ", false),
        ] {
            assert_eq!(
                Input::read(&json!({"kind": kind, "value": value})).is_ok(),
                fits,
                "{kind} {value}"
            );
        }
        assert!(
            Input::read(&json!({"kind": "mail"}))
                .unwrap()
                .value
                .is_none()
        );
        assert!(Input::read(&json!({"kind": "planet", "value": "mars"})).is_err());
    }
}
