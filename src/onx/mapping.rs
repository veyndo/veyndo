//! Explicit onX 1.0.0 ⇄ native conversions without I/O: decimal money ⇄ minor units, addresses, lines, statuses and the fields Veyndo keeps but does not act on.
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use veyndo_core::document::{lenient, view};

/// Why an onX value cannot become a native one; `field` is the onX path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Issue {
    pub(crate) field: String,
    pub(crate) message: String,
}
fn issue(field: &str, message: &str) -> Issue {
    Issue {
        field: field.to_owned(),
        message: message.to_owned(),
    }
}

/// The largest absolute minor amount exchanged: 10^15 keeps every value exact as a JSON number.
const MAX_MINOR: i128 = 1_000_000_000_000_000;

/// An onX money number in minor units of a currency with `scale` decimals; more decimals than the
/// currency has, a negative or a non-finite value is refused instead of rounded.
pub(crate) fn minor(value: &Value, scale: u8, field: &str) -> Result<i64, Issue> {
    let Value::Number(number) = value else {
        return Err(issue(field, "must be a number"));
    };
    let text = number.to_string();
    let parsed = decimal_minor(&text, scale).ok_or_else(|| {
        issue(
            field,
            &format!("must have at most {scale} decimal places in this currency"),
        )
    })?;
    if !(0..=MAX_MINOR).contains(&parsed) {
        return Err(issue(
            field,
            "must be zero or positive and below 10^15 minor units",
        ));
    }
    i64::try_from(parsed).map_err(|_| issue(field, "is out of range"))
}

/// A decimal text (with an optional exponent) as an exact count of 10^-scale units.
fn decimal_minor(text: &str, scale: u8) -> Option<i128> {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (negative, digits) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let all = format!("{whole}{fraction}");
    let trimmed = all.trim_start_matches('0');
    if trimmed.len() > 30 {
        return None;
    }
    // value = all * 10^(exponent - fraction digits); in units: shift by `scale` more.
    let shift = exponent - fraction.len() as i32 + i32::from(scale);
    let mut units: i128 = if trimmed.is_empty() {
        0
    } else {
        trimmed.parse().ok()?
    };
    if shift >= 0 {
        for _ in 0..shift {
            units = units.checked_mul(10)?;
        }
    } else {
        for _ in 0..(-shift) {
            if units % 10 != 0 {
                return None;
            }
            units /= 10;
        }
    }
    Some(if negative { -units } else { units })
}

/// Minor units as the exact onX money number.
pub(crate) fn money(minor: i64, scale: u8) -> Value {
    let factor = 10_i64.pow(scale.into());
    let sign = if minor < 0 { "-" } else { "" };
    let (whole, fraction) = (minor.abs() / factor, minor.abs() % factor);
    let text = if scale == 0 {
        format!("{sign}{whole}")
    } else {
        format!(
            "{sign}{whole}.{fraction:0width$}",
            width = usize::from(scale)
        )
    };
    text.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

/// A stored native decimal amount (a float the native quote already rounded) as the exact onX number.
pub(crate) fn native_money(value: f64, scale: u8) -> Value {
    let factor = 10_f64.powi(scale.into());
    money((value * factor).round() as i64, scale)
}

/// onX date-time: ISO 8601 in UTC with a `Z`, seconds and fractions optional (the spec's pattern).
pub(crate) fn timestamp(value: &str, field: &str) -> Result<String, Issue> {
    let bad = || issue(field, "must be an ISO 8601 UTC time ending in Z");
    let body = value.strip_suffix('Z').ok_or_else(bad)?;
    let (date, time) = body.split_once('T').ok_or_else(bad)?;
    let normalized = match time.matches(':').count() {
        1 => format!("{date}T{time}:00Z"),
        2 => format!("{date}T{time}Z"),
        _ => return Err(bad()),
    };
    chrono::DateTime::parse_from_rfc3339(&normalized).map_err(|_| bad())?;
    Ok(normalized)
}

/// The onX address fields (all optional in onX 1.0.0).
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct OnxAddress {
    #[serde(deserialize_with = "lenient")]
    address1: Option<String>,
    #[serde(deserialize_with = "lenient")]
    address2: Option<String>,
    #[serde(deserialize_with = "lenient")]
    city: Option<String>,
    #[serde(deserialize_with = "lenient")]
    company: Option<String>,
    #[serde(deserialize_with = "lenient")]
    country: Option<String>,
    #[serde(deserialize_with = "lenient")]
    email: Option<String>,
    #[serde(deserialize_with = "lenient")]
    first_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    last_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    location_identifier: Option<String>,
    #[serde(deserialize_with = "lenient")]
    phone: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state_or_province: Option<String>,
    #[serde(deserialize_with = "lenient")]
    zip_code_or_postal_code: Option<String>,
}

/// An onX address as the native address contract (`veyndo_pricing::customer::Address`); the
/// subdivision becomes its ISO 3166-2 code. `locationIdentifier` has no native field and is reported.
pub(crate) fn address_in(a: &OnxAddress, field: &str, kept: &mut Kept) -> Result<Value, Issue> {
    let country = a
        .country
        .as_deref()
        .map(str::trim)
        .filter(|c| c.len() == 2)
        .ok_or_else(|| {
            issue(
                &format!("{field}.country"),
                "ISO 3166-1 alpha-2 country required",
            )
        })?
        .to_ascii_uppercase();
    let first = a.first_name.clone().unwrap_or_default();
    let last = a.last_name.clone().unwrap_or_default();
    let company = a.company.clone().unwrap_or_default();
    let name = match format!("{} {}", first.trim(), last.trim()).trim() {
        "" => company.trim().to_owned(),
        full => full.to_owned(),
    };
    let state = a
        .state_or_province
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.contains('-') {
                s.to_ascii_uppercase()
            } else {
                format!("{country}-{}", s.to_ascii_uppercase())
            }
        })
        .unwrap_or_default();
    if let Some(location) = &a.location_identifier {
        kept.keep(&format!("{field}.locationIdentifier"), json!(location));
    }
    Ok(json!({
        "name": name,
        "firstName": first,
        "lastName": last,
        "company": company,
        "street": a.address1.clone().unwrap_or_default(),
        "additionalAddressLine1": a.address2.clone().unwrap_or_default(),
        "postalCode": a.zip_code_or_postal_code.clone().unwrap_or_default(),
        "city": a.city.clone().unwrap_or_default(),
        "country": country,
        "countryStateId": state,
        "phoneNumber": a.phone.clone().unwrap_or_default(),
    }))
}

/// The native address fields an onX address is built from.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NativeAddress {
    #[serde(deserialize_with = "lenient")]
    first_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    last_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    company: Option<String>,
    #[serde(deserialize_with = "lenient")]
    street: Option<String>,
    #[serde(deserialize_with = "lenient")]
    additional_address_line1: Option<String>,
    #[serde(deserialize_with = "lenient")]
    postal_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    city: Option<String>,
    #[serde(deserialize_with = "lenient")]
    country: Option<String>,
    #[serde(deserialize_with = "lenient")]
    country_state_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    phone_number: Option<String>,
}

/// A native address as an onX address; empty native fields are left out, a lone name becomes the first name.
pub(crate) fn address_out(a: &NativeAddress, email: Option<&str>) -> Value {
    let mut out = Map::new();
    let mut put = |key: &str, value: Option<&str>| {
        if let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) {
            out.insert(key.to_owned(), json!(v));
        }
    };
    let (first, last) = match (a.first_name.as_deref(), a.last_name.as_deref()) {
        (Some(f), Some(l)) if !f.trim().is_empty() || !l.trim().is_empty() => (Some(f), Some(l)),
        _ => (a.name.as_deref(), None),
    };
    put("firstName", first);
    put("lastName", last);
    put("company", a.company.as_deref());
    put("address1", a.street.as_deref());
    put("address2", a.additional_address_line1.as_deref());
    put("city", a.city.as_deref());
    put("zipCodeOrPostalCode", a.postal_code.as_deref());
    put("country", a.country.as_deref());
    let country = a.country.clone().unwrap_or_default();
    let state = a.country_state_id.as_deref().map(|s| {
        s.strip_prefix(&format!("{country}-"))
            .unwrap_or(s)
            .to_owned()
    });
    put("stateOrProvince", state.as_deref());
    put("phone", a.phone_number.as_deref());
    put("email", email);
    Value::Object(out)
}

/// The onX fields Veyndo stores with the order but does not act on, by onX path; reported back, never dropped.
#[derive(Default)]
pub(crate) struct Kept(Map<String, Value>);
impl Kept {
    pub(crate) fn keep(&mut self, field: &str, value: Value) {
        if !value.is_null() {
            self.0.insert(field.to_owned(), value);
        }
    }
    pub(crate) fn fields(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
    pub(crate) fn into_value(self) -> Value {
        Value::Object(self.0)
    }
}

/// One onX `{name,value}` custom field.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct CustomField {
    #[serde(deserialize_with = "lenient")]
    name: String,
    value: Value,
}

/// The Veyndo profile's custom fields: the tax onX 1.0.0 has no field for.
const TAX_RATE: &str = "veyndo:taxRate";
const TAX_AMOUNT: &str = "veyndo:taxAmount";
const SHIPPING_TAX_RATE: &str = "veyndo:shippingTaxRate";
const SHIPPING_TAX_AMOUNT: &str = "veyndo:shippingTaxAmount";

/// A captured onX order line.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CaptureLine {
    #[serde(deserialize_with = "lenient")]
    sku: String,
    quantity: Value,
    unit_price: Value,
    unit_discount: Value,
    total_price: Value,
    #[serde(deserialize_with = "lenient")]
    custom_fields: Vec<CustomField>,
    id: Value,
    external_id: Value,
    name: Value,
    order_id: Value,
    tenant_id: Value,
}

/// The customer of a captured order: only its email is used.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CaptureCustomer {
    #[serde(deserialize_with = "lenient")]
    email: Option<String>,
}

/// The `order` of a `create-sales-order` call (onX 1.0.0 Order without its read-only fields).
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CaptureOrder {
    #[serde(deserialize_with = "lenient")]
    external_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payment_status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<CaptureLine>,
    #[serde(deserialize_with = "lenient")]
    billing_address: Option<OnxAddress>,
    #[serde(deserialize_with = "lenient")]
    shipping_address: Option<OnxAddress>,
    #[serde(deserialize_with = "lenient")]
    customer: CaptureCustomer,
    sub_total_price: Value,
    total_price: Value,
    order_tax: Value,
    order_discount: Value,
    shipping_price: Value,
    #[serde(deserialize_with = "lenient")]
    custom_fields: Vec<CustomField>,
    #[serde(deserialize_with = "lenient")]
    discounts: Vec<Value>,
    #[serde(deserialize_with = "lenient")]
    refunds: Vec<Value>,
}

/// The order fields that are kept and reported, never acted on.
const KEPT_ORDER_FIELDS: [&str; 19] = [
    "id",
    "name",
    "status",
    "orderSource",
    "orderNote",
    "giftNote",
    "incoterms",
    "shippingCarrier",
    "shippingClass",
    "shippingCode",
    "shippingNote",
    "tags",
    "markforAddress",
    "payments",
    "customer",
    "tenantId",
    "createdAt",
    "updatedAt",
    "paymentStatus",
];

/// What the shop supplies to map one captured order: its channel, language and the currency scale,
/// and the native product of every SKU the order names.
pub(crate) struct CaptureContext<'a> {
    pub(crate) sales_channel_id: &'a str,
    pub(crate) locale: &'a str,
    pub(crate) scale: u8,
    pub(crate) products: &'a HashMap<String, String>,
}

/// A captured order as the native paid-order snapshot plus the onX fields kept beside it.
pub(crate) struct Capture {
    pub(crate) paid_order: Value,
    pub(crate) kept: Kept,
}

/// The tax of one line or of shipping: from the Veyndo profile's custom fields, or zero when the
/// whole order declares zero tax. A rate is a percentage with at most two decimals.
fn tax(
    fields: &[CustomField],
    (rate_name, amount_name): (&str, &str),
    zero_tax_order: bool,
    scale: u8,
    field: &str,
) -> Result<(i64, u32), Issue> {
    let find = |name: &str| {
        fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.clone())
    };
    let as_number = |v: Value| match v {
        Value::String(s) => s
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number),
        n @ Value::Number(_) => Some(n),
        _ => None,
    };
    match (find(rate_name), find(amount_name)) {
        (Some(rate), Some(amount)) => {
            let rate = as_number(rate).ok_or_else(|| {
                issue(
                    &format!("{field}.customFields.{rate_name}"),
                    "must be a number",
                )
            })?;
            let basis = minor(&rate, 2, &format!("{field}.customFields.{rate_name}"))?;
            let amount = as_number(amount).ok_or_else(|| {
                issue(
                    &format!("{field}.customFields.{amount_name}"),
                    "must be a number",
                )
            })?;
            Ok((
                minor(
                    &amount,
                    scale,
                    &format!("{field}.customFields.{amount_name}"),
                )?,
                u32::try_from(basis).map_err(|_| issue(field, "tax rate out of range"))?,
            ))
        }
        (None, None) if zero_tax_order => Ok((0, 0)),
        _ => Err(issue(
            field,
            &format!(
                "onX 1.0.0 has no line tax: set customFields {rate_name} and {amount_name}, or declare orderTax 0"
            ),
        )),
    }
}

/// One captured line as a native paid-order line: its gross and tax in minor units, its kept fields reported.
fn capture_line(
    i: usize,
    l: &CaptureLine,
    cx: &CaptureContext<'_>,
    zero_tax: bool,
    kept: &mut Kept,
) -> Result<(Value, i64, i64), Issue> {
    let field = format!("order.lineItems[{i}]");
    let quantity = l
        .quantity
        .as_u64()
        .filter(|q| (1..=10_000).contains(q))
        .ok_or_else(|| {
            issue(
                &format!("{field}.quantity"),
                "a whole number from 1 to 10000",
            )
        })?;
    let product = cx.products.get(&l.sku).ok_or_else(|| {
        issue(
            &format!("{field}.sku"),
            "no product of this shop has this SKU",
        )
    })?;
    let unit = (!l.unit_price.is_null())
        .then(|| minor(&l.unit_price, cx.scale, &format!("{field}.unitPrice")))
        .transpose()?;
    let discount = (!l.unit_discount.is_null())
        .then(|| minor(&l.unit_discount, cx.scale, &format!("{field}.unitDiscount")))
        .transpose()?
        .unwrap_or(0);
    let from_unit = unit
        .map(|u| {
            u.checked_sub(discount)
                .filter(|net| *net >= 0)
                .and_then(|net| net.checked_mul(quantity as i64))
                .ok_or_else(|| issue(&format!("{field}.unitDiscount"), "exceeds the unit price"))
        })
        .transpose()?;
    let total = (!l.total_price.is_null())
        .then(|| minor(&l.total_price, cx.scale, &format!("{field}.totalPrice")))
        .transpose()?;
    let gross = match (total, from_unit) {
        (Some(t), Some(u)) if t != u => {
            return Err(issue(
                &format!("{field}.totalPrice"),
                "differs from (unitPrice - unitDiscount) * quantity",
            ));
        }
        (Some(t), _) => t,
        (None, Some(u)) => u,
        (None, None) => {
            return Err(issue(
                &format!("{field}.unitPrice"),
                "unitPrice or totalPrice required",
            ));
        }
    };
    let (tax_minor, basis) = tax(
        &l.custom_fields,
        (TAX_RATE, TAX_AMOUNT),
        zero_tax,
        cx.scale,
        &field,
    )?;
    for (key, value) in [
        ("id", &l.id),
        ("externalId", &l.external_id),
        ("name", &l.name),
        ("orderId", &l.order_id),
        ("tenantId", &l.tenant_id),
    ] {
        kept.keep(&format!("{field}.{key}"), value.clone());
    }
    keep_custom(
        kept,
        &format!("{field}.customFields"),
        &l.custom_fields,
        [TAX_RATE, TAX_AMOUNT],
    );
    Ok((
        json!({"productId":product,"quantity":quantity,"amount":{"grossMinor":gross,"taxMinor":tax_minor,"taxRateBasisPoints":basis}}),
        gross,
        tax_minor,
    ))
}

/// Keeps the custom fields Veyndo does not act on under `field`.
fn keep_custom(kept: &mut Kept, field: &str, fields: &[CustomField], used: [&str; 2]) {
    let other: Vec<Value> = fields
        .iter()
        .filter(|f| !used.contains(&f.name.as_str()))
        .map(|f| json!({"name":f.name,"value":f.value}))
        .collect();
    if !other.is_empty() {
        kept.keep(field, json!(other));
    }
}

/// Maps the `order` of `create-sales-order` to the native paid-order snapshot. Every amount is
/// converted exactly; an amount, a discount or a refund Veyndo cannot book is refused, not dropped.
pub(crate) fn capture(order: &Value, cx: &CaptureContext<'_>) -> Result<Capture, Issue> {
    let o: CaptureOrder = view(order);
    let mut kept = Kept::default();
    let fields: Map<String, Value> = view(order);
    for key in KEPT_ORDER_FIELDS {
        if let Some(v) = fields.get(key) {
            kept.keep(&format!("order.{key}"), v.clone());
        }
    }
    let external_id = o
        .external_id
        .filter(|e| !e.trim().is_empty())
        .ok_or_else(|| {
            issue(
                "order.externalId",
                "required to capture an order exactly once",
            )
        })?;
    let currency = o
        .currency
        .filter(|c| c.len() == 3)
        .ok_or_else(|| issue("order.currency", "ISO 4217 currency required"))?
        .to_ascii_uppercase();
    if !matches!(
        o.payment_status
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("paid" | "captured")
    ) {
        return Err(issue(
            "order.paymentStatus",
            "only orders paid at the selling channel (paid or captured) can be captured",
        ));
    }
    if !o.discounts.is_empty() || !o.refunds.is_empty() {
        return Err(issue(
            "order.discounts",
            "discount and refund records cannot be booked; send discounted line totals instead",
        ));
    }
    if !o.order_discount.is_null()
        && minor(&o.order_discount, cx.scale, "order.orderDiscount")? != 0
    {
        return Err(issue(
            "order.orderDiscount",
            "an order-level discount cannot be booked; send discounted line totals instead",
        ));
    }
    if o.order_tax.is_null() {
        return Err(issue(
            "order.orderTax",
            "required: Veyndo never guesses tax",
        ));
    }
    let order_tax = minor(&o.order_tax, cx.scale, "order.orderTax")?;
    let zero_tax = order_tax == 0;
    let email = o
        .customer
        .email
        .clone()
        .or_else(|| o.billing_address.as_ref().and_then(|a| a.email.clone()))
        .or_else(|| o.shipping_address.as_ref().and_then(|a| a.email.clone()))
        .ok_or_else(|| issue("order.customer.email", "buyer email required"))?;
    let shipping_source = o
        .shipping_address
        .as_ref()
        .ok_or_else(|| issue("order.shippingAddress", "required"))?;
    let shipping_address = address_in(shipping_source, "order.shippingAddress", &mut kept)?;
    let billing_address = match &o.billing_address {
        Some(a) => address_in(a, "order.billingAddress", &mut kept)?,
        None => shipping_address.clone(),
    };
    if o.line_items.is_empty() {
        return Err(issue("order.lineItems", "at least one line required"));
    }
    let mut lines = vec![];
    let (mut subtotal, mut taxes) = (0_i64, 0_i64);
    for (i, l) in o.line_items.iter().enumerate() {
        let (line, gross, tax_minor) = capture_line(i, l, cx, zero_tax, &mut kept)?;
        let field = format!("order.lineItems[{i}]");
        subtotal = subtotal
            .checked_add(gross)
            .ok_or_else(|| issue(&field, "amount overflow"))?;
        taxes = taxes
            .checked_add(tax_minor)
            .ok_or_else(|| issue(&field, "amount overflow"))?;
        lines.push(line);
    }
    if !o.sub_total_price.is_null()
        && minor(&o.sub_total_price, cx.scale, "order.subTotalPrice")? != subtotal
    {
        return Err(issue(
            "order.subTotalPrice",
            "differs from the sum of the line totals",
        ));
    }
    let shipping_gross = if o.shipping_price.is_null() {
        0
    } else {
        minor(&o.shipping_price, cx.scale, "order.shippingPrice")?
    };
    let (shipping_tax, shipping_basis) = if shipping_gross == 0 {
        (0, 0)
    } else {
        tax(
            &o.custom_fields,
            (SHIPPING_TAX_RATE, SHIPPING_TAX_AMOUNT),
            zero_tax,
            cx.scale,
            "order",
        )?
    };
    keep_custom(
        &mut kept,
        "order.customFields",
        &o.custom_fields,
        [SHIPPING_TAX_RATE, SHIPPING_TAX_AMOUNT],
    );
    if taxes + shipping_tax != order_tax {
        return Err(issue(
            "order.orderTax",
            "differs from the sum of line and shipping tax",
        ));
    }
    if o.total_price.is_null() {
        return Err(issue("order.totalPrice", "required"));
    }
    let total = minor(&o.total_price, cx.scale, "order.totalPrice")?;
    Ok(Capture {
        paid_order: json!({
            "salesChannelId": cx.sales_channel_id,
            "externalId": external_id,
            "currency": currency,
            "locale": cx.locale,
            "email": email,
            "billingAddress": billing_address,
            "shippingAddress": shipping_address,
            "lines": lines,
            "shipping": {"grossMinor":shipping_gross,"taxMinor":shipping_tax,"taxRateBasisPoints":shipping_basis},
            "totalMinor": total,
            "paid": true,
        }),
        kept,
    })
}

/// The native order fields the onX order and fulfilment views read.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NativeOrder {
    #[serde(deserialize_with = "lenient")]
    pub(crate) id: String,
    #[serde(deserialize_with = "lenient")]
    order_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    sales_channel_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    money: NativeMoney,
    #[serde(deserialize_with = "lenient")]
    payment: NativeState,
    #[serde(deserialize_with = "lenient")]
    pub(crate) line_items: Vec<NativeLine>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) deliveries: Vec<NativeDelivery>,
    #[serde(deserialize_with = "lenient")]
    billing_address: Option<NativeAddress>,
    #[serde(deserialize_with = "lenient")]
    shipping_address: Option<NativeAddress>,
    #[serde(deserialize_with = "lenient")]
    order_customer: NativeCustomer,
    #[serde(deserialize_with = "lenient")]
    external: NativeExternal,
    #[serde(deserialize_with = "lenient")]
    amount_net: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    amount_total: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    shipping_total: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    customer_comment: Option<String>,
}

/// The exact total and currency of a native order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct NativeMoney {
    #[serde(deserialize_with = "lenient")]
    minor: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    currency: NativeCurrency,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct NativeCurrency {
    #[serde(deserialize_with = "lenient")]
    code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    scale: Option<u8>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct NativeState {
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NativeCustomer {
    #[serde(deserialize_with = "lenient")]
    customer_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    email: Option<String>,
    #[serde(deserialize_with = "lenient")]
    first_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    last_name: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NativeExternal {
    #[serde(deserialize_with = "lenient")]
    pub(crate) order_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) partner_id: Option<String>,
}

/// One native order line.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NativeLine {
    #[serde(deserialize_with = "lenient")]
    pub(crate) id: String,
    #[serde(deserialize_with = "lenient")]
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) product_number: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) quantity: u64,
    #[serde(deserialize_with = "lenient")]
    price: NativeLinePrice,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NativeLinePrice {
    #[serde(deserialize_with = "lenient")]
    unit_price: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    total_price: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<String>,
}
impl NativeLine {
    /// The SKU partners address this line by: the product number, else the product ID.
    pub(crate) fn sku(&self) -> &str {
        self.product_number.as_deref().unwrap_or(&self.id)
    }
}

/// One native delivery (package) of an order.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NativeDelivery {
    #[serde(deserialize_with = "lenient")]
    pub(crate) state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub(crate) positions: Vec<NativePosition>,
    #[serde(deserialize_with = "lenient")]
    tracking_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    shipping_method: NativeMethod,
    #[serde(deserialize_with = "lenient")]
    shipping_costs: NativeLinePrice,
    #[serde(deserialize_with = "lenient")]
    pub(crate) booking: Value,
}
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(crate) struct NativePosition {
    #[serde(deserialize_with = "lenient")]
    pub(crate) id: String,
    #[serde(deserialize_with = "lenient")]
    pub(crate) quantity: u64,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct NativeMethod {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

/// The times and shop of one order as onX stamps its records.
pub(crate) struct Stamp<'a> {
    pub(crate) tenant: &'a str,
    pub(crate) created: &'a str,
    pub(crate) updated: &'a str,
}

impl NativeOrder {
    fn scale(&self) -> u8 {
        self.money.currency.scale.unwrap_or(2)
    }
    fn shipping(&self) -> Option<&NativeAddress> {
        self.shipping_address
            .as_ref()
            .or(self.billing_address.as_ref())
    }
    /// The product quantities a package holds; a package without positions (an imported order) holds every line.
    pub(crate) fn held(&self, d: &NativeDelivery) -> Vec<NativePosition> {
        if d.positions.is_empty() {
            self.line_items
                .iter()
                .map(|l| NativePosition {
                    id: l.id.clone(),
                    quantity: l.quantity,
                })
                .collect()
        } else {
            d.positions.clone()
        }
    }
    /// The SKU of one product of the order.
    pub(crate) fn sku_of(&self, product: &str) -> String {
        self.line_items
            .iter()
            .find(|l| l.id == product)
            .map_or_else(|| product.to_owned(), |l| l.sku().to_owned())
    }
}

/// A native order as the onX 1.0.0 Order.
pub(crate) fn order_out(o: &NativeOrder, s: &Stamp<'_>, include_lines: bool) -> Value {
    let scale = o.scale();
    let email = o.order_customer.email.as_deref();
    let mut out = json!({
        "id": o.id,
        "tenantId": s.tenant,
        "createdAt": s.created,
        "updatedAt": s.updated,
        "lineItems": [],
    });
    let mut put = |key: &str, value: Value| {
        if !value.is_null()
            && let Value::Object(map) = &mut out
        {
            map.insert(key.to_owned(), value);
        }
    };
    put("externalId", json!(o.external.order_id));
    put("name", json!(o.order_number));
    put("status", json!(o.state));
    put("paymentStatus", json!(o.payment.state));
    put("currency", json!(o.money.currency.code));
    put("orderSource", json!(o.sales_channel_id));
    put("orderNote", json!(o.customer_comment));
    put(
        "totalPrice",
        o.money
            .minor
            .map(|m| money(m, scale))
            .or(o.amount_total.map(|t| native_money(t, scale)))
            .unwrap_or(Value::Null),
    );
    if let (Some(total), Some(net)) = (o.amount_total, o.amount_net) {
        put("orderTax", native_money(total - net, scale));
    }
    put(
        "shippingPrice",
        o.shipping_total
            .map_or(Value::Null, |v| native_money(v, scale)),
    );
    let subtotal: f64 = o
        .line_items
        .iter()
        .filter_map(|l| l.price.total_price)
        .sum();
    put("subTotalPrice", native_money(subtotal, scale));
    if let Some(a) = &o.billing_address {
        put("billingAddress", address_out(a, email));
    }
    if let Some(a) = o.shipping() {
        put("shippingAddress", address_out(a, email));
    }
    let customer_id = o
        .order_customer
        .customer_id
        .clone()
        .unwrap_or_else(|| format!("guest-{}", o.id));
    let mut customer =
        json!({"id":customer_id,"tenantId":s.tenant,"createdAt":s.created,"updatedAt":s.updated});
    for (key, value) in [
        ("email", &o.order_customer.email),
        ("firstName", &o.order_customer.first_name),
        ("lastName", &o.order_customer.last_name),
    ] {
        if let (Some(v), Value::Object(map)) = (value, &mut customer) {
            map.insert(key.to_owned(), json!(v));
        }
    }
    put("customer", customer);
    if include_lines {
        put(
            "lineItems",
            json!(
                o.line_items
                    .iter()
                    .map(|l| line_out(o, l, s))
                    .collect::<Vec<_>>()
            ),
        );
    }
    out
}

/// One native order line as an onX line item.
fn line_out(o: &NativeOrder, l: &NativeLine, s: &Stamp<'_>) -> Value {
    let scale = o.scale();
    let total = l
        .price
        .total_minor
        .as_deref()
        .and_then(|m| m.parse::<i64>().ok())
        .map(|m| money(m, scale))
        .or(l.price.total_price.map(|t| native_money(t, scale)));
    let mut line = json!({"id":l.id,"orderId":o.id,"tenantId":s.tenant,"sku":l.sku(),"quantity":l.quantity.max(1)});
    if let Value::Object(map) = &mut line {
        if let Some(unit) = l.price.unit_price {
            map.insert("unitPrice".into(), native_money(unit, scale));
        }
        if let Some(total) = total {
            map.insert("totalPrice".into(), total);
        }
        if let Some(label) = &l.label {
            map.insert("name".into(), json!(label));
        }
    }
    line
}

/// The stable onX ID of a native delivery: its order and position in the order.
pub(crate) fn fulfillment_id(order: &str, index: usize) -> String {
    format!("{order}-d{index}")
}

/// The shipped or delivered deliveries of a native order as onX Fulfillments; open ones are not fulfilments yet.
pub(crate) fn fulfillments_out(o: &NativeOrder, s: &Stamp<'_>) -> Vec<Value> {
    let scale = o.scale();
    o.deliveries
        .iter()
        .enumerate()
        .filter(|(_, d)| matches!(d.state.as_deref(), Some("shipped" | "delivered")))
        .map(|(i, d)| {
            let mut f = json!({
                "id": fulfillment_id(&o.id, i),
                "orderId": o.id,
                "tenantId": s.tenant,
                "createdAt": s.created,
                "updatedAt": s.updated,
                "status": d.state,
                "trackingNumbers": d.tracking_code.iter().collect::<Vec<_>>(),
                "lineItems": o.held(d).iter().map(|p| json!({"sku":o.sku_of(&p.id),"quantity":p.quantity.max(1)})).collect::<Vec<_>>(),
            });
            if let Value::Object(map) = &mut f {
                if let Some(code) = &d.shipping_method.id {
                    map.insert("shippingCode".into(), json!(code));
                }
                if let Some(price) = d.shipping_costs.total_price {
                    map.insert("shippingPrice".into(), native_money(price, scale));
                }
                if let Some(a) = o.shipping() {
                    map.insert(
                        "shippingAddress".into(),
                        address_out(a, o.order_customer.email.as_deref()),
                    );
                }
            }
            f
        })
        .collect()
}

#[cfg(test)]
#[path = "mapping_tests.rs"]
mod tests;
