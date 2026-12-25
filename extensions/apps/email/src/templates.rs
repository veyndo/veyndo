//! Bounded immutable envelopes and non-executable multilingual templates; HTML substitutions are escaped.
use super::*;
use config::{Settings, address};
use serde::{Deserialize, Serialize};

/// The longest subject a mail is sent with, in bytes.
const SUBJECT_LIMIT: usize = 200;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    pub html: String,
    pub reply_to: String,
    pub from_email: String,
    pub from_name: String,
}
fn recipients(v: &Value) -> Result<Vec<String>> {
    let list = if let Some(s) = v.as_str() {
        vec![json!(s)]
    } else if v.is_null() {
        vec![]
    } else {
        v.as_array()
            .cloned()
            .ok_or(Error::Invalid("Invalid recipient list"))?
    };
    checked(list.len() <= 10, "Maximum ten recipients per field")?;
    list.into_iter()
        .map(|v| address(v.as_str().ok_or(Error::Invalid("Invalid recipient"))?))
        .collect()
}
pub fn envelope(v: &Value, s: &Settings) -> Result<Mail> {
    let o = v
        .as_object()
        .ok_or(Error::Invalid("Invalid mail envelope"))?;
    checked(
        o.keys().all(|k| {
            ["to", "cc", "bcc", "subject", "text", "html", "replyTo"].contains(&k.as_str())
        }),
        "Unknown mail envelope field",
    )?;
    for k in ["subject", "text", "html", "replyTo"] {
        checked(o.get(k).is_none_or(Value::is_string), "Invalid mail text")?;
    }
    let m = Mail {
        to: recipients(&v["to"])?,
        cc: recipients(&v["cc"])?,
        bcc: recipients(&v["bcc"])?,
        subject: text(v, "subject"),
        text: text(v, "text"),
        html: text(v, "html"),
        reply_to: v["replyTo"].as_str().unwrap_or(&s.reply_to).into(),
        from_email: s.from_email.clone(),
        from_name: s.from_name.clone(),
    };
    checked(!m.to.is_empty(), "Recipient required")?;
    checked(
        !m.subject.trim().is_empty()
            && m.subject.len() <= SUBJECT_LIMIT
            && !m.subject.contains(['\r', '\n', '\0']),
        "Invalid mail subject",
    )?;
    checked(
        m.text.len() <= 16000
            && m.html.len() <= 16000
            && (!m.text.is_empty() || !m.html.is_empty())
            && serde_json::to_vec(&m).unwrap().len() <= 40000,
        "Mail body exceeds limit or is empty",
    )?;
    if !m.reply_to.is_empty() {
        address(&m.reply_to)?;
    }
    Ok(m)
}
pub fn defaults() -> Value {
    serde_json::from_str(include_str!("order-templates.json")).unwrap()
}
pub fn escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
fn render(raw: &str, vars: &Value, html: bool) -> Result<String> {
    let re = regex::Regex::new(r"\{([a-zA-Z][a-zA-Z0-9]*)\}").unwrap();
    let mut output = String::new();
    let mut at = 0;
    for c in re.captures_iter(raw) {
        let whole = c.get(0).unwrap();
        output.push_str(&raw[at..whole.start()]);
        let val = vars
            .get(&c[1])
            .ok_or(Error::Invalid("Unknown mail template variable"))?;
        let val = val.as_str().map(str::to_owned).unwrap_or(val.to_string());
        output.push_str(&match html {
            // The lines of the order stand below each other in both versions.
            true if &c[1] == "items" => escape(&val).replace('\n', "<br>\n"),
            true => escape(&val),
            false => val,
        });
        at = whole.end();
    }
    output.push_str(&raw[at..]);
    Ok(output)
}
pub fn order(v: &Value, s: &Settings) -> Result<Mail> {
    render_order(v, s, defaults(), &s.templates)
}
pub fn payment(v: &Value, s: &Settings) -> Result<Mail> {
    checked(
        v["event"].get("paymentInstructions").is_some(),
        "Invoice payment instructions required",
    )?;
    render_order(v, s, payment_templates::defaults(), &s.payment_templates)
}
fn render_order(
    v: &Value,
    s: &Settings,
    defaults: Value,
    overrides: &std::collections::BTreeMap<String, config::Template>,
) -> Result<Mail> {
    let event = &v["event"];
    let o = event.get("order").unwrap_or(event);
    let c = &o["orderCustomer"];
    checked(
        c["email"].as_str().is_some_and(|s| !s.is_empty()),
        "Order customer email required",
    )?;
    let locale = v["locale"]
        .as_str()
        .or_else(|| o["cart"]["locale"].as_str())
        .unwrap_or(&s.locale)
        .split('-')
        .next()
        .unwrap_or("en");
    let mut template = defaults[locale].clone();
    checked(!template.is_null(), "Unsupported email language")?;
    if let Some(t) = overrides.get(locale) {
        for (k, val) in [
            ("subject", &t.subject),
            ("text", &t.text),
            ("html", &t.html),
        ] {
            if let Some(val) = val {
                template[k] = json!(val);
            }
        }
    }
    let (price, currency) = if !o["money"].is_null() {
        let money: veyndo_pricing::money::Money = serde_json::from_value(o["money"].clone())
            .map_err(|_| Error::Invalid("Invalid order money snapshot"))?;
        (money.decimal(), money.currency().code().to_owned())
    } else {
        let precision = o["cart"]["price"]["currencyScale"].as_u64().unwrap_or(2);
        checked(precision <= 4, "Invalid order currency precision")?;
        let price = &o["cart"]["price"]["totalPrice"];
        (
            price
                .as_f64()
                .map(|x| format!("{x:.precision$}", precision = precision as usize))
                .unwrap_or_else(|| price.as_str().unwrap_or("").into()),
            o["currencyId"].as_str().unwrap_or("EUR").into(),
        )
    };
    let default = |field: &str| text(&defaults[locale], field);
    let whole = text(&template, "text");
    // A template that was saved before the default listed the lines is the shop's own only where it says something else.
    if !default("text").is_empty() && whole == without_items(&default("text")) {
        template["text"] = json!(default("text"));
    }
    let named = |field: &str| {
        c[field]
            .as_str()
            .map(one_line)
            .filter(|name| !name.is_empty())
    };
    let called = named("firstName").or(named("name")).unwrap_or_default();
    let called = called.as_str();
    let mut vars = json!({"orderNumber":o.get("orderNumber").unwrap_or(&event["orderId"]),"firstName":called,"totalPrice":if locale=="en" {price}else{price.replace('.',",")},"currency":currency,"paymentInstructions":payment_templates::block(event,locale)?});
    // A long order lists fewer lines rather than sending no mail.
    let mut mail = Err(Error::Invalid("Mail body exceeds limit or is empty"));
    for limit in [8000, 2000, 0] {
        let items = order_lines::told(&o["cart"], locale, limit);
        let body = |field: &str| {
            let body = greeting(&text(&template, field), called);
            if items.is_empty() {
                without_items(&body)
            } else {
                body
            }
        };
        let (plain, html) = (body("text"), body("html"));
        vars["items"] = json!(items);
        mail = envelope(
            &json!({"to":c["email"],"subject":subject(&text(&template,"subject"),called,&vars)?,"text":render(&plain,&vars,false)?,"html":render(&html,&vars,true)?}),
            s,
        );
        if mail.is_ok() {
            break;
        }
    }
    mail
}
/// A name as a subject can hold it: line breaks and other control characters are spaces.
fn one_line(name: &str) -> String {
    let words = name.split(|c: char| c.is_whitespace() || c.is_control());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
/// The subject of a mail. A name that leaves no room in it is told in the mail alone.
fn subject(template: &str, called: &str, vars: &Value) -> Result<String> {
    let named = render(&greeting(template, called), vars, false)?;
    if named.len() <= SUBJECT_LIMIT {
        return Ok(named);
    }
    render(&greeting(template, ""), vars, false)
}
/// A template as it greets this buyer. For one whose name nobody knows, the place of the name closes: "Hello," instead of
/// "Hello ,", and a line that begins with the name begins behind it.
fn greeting(template: &str, called: &str) -> String {
    if !called.is_empty() {
        return template.to_owned();
    }
    let place =
        regex::Regex::new(r"(?m)^\{firstName\}[,!:]?[ \u{a0}]*|[ \u{a0}]*\{firstName\}").unwrap();
    place.replace_all(template, "").into_owned()
}
/// A template without its paragraph of order lines.
fn without_items(template: &str) -> String {
    template.replace("\n\n{items}\n\n", " ")
}
pub fn consumer(event: &Value, s: &Settings) -> Result<Value> {
    let data = &event["receipt"];
    let locale = data["locale"]
        .as_str()
        .unwrap_or(&s.locale)
        .split('-')
        .next()
        .unwrap_or("en");
    let (subject, body) = match locale {
        "de" => (
            "Anfrage eingegangen",
            "Wir haben deine Erklärung erhalten. Dies bestätigt den Eingang, keine Erstattung oder Erledigung. Bewahre diese Nachricht auf.",
        ),
        "fr" => (
            "Demande reçue",
            "Nous avons reçu votre déclaration. Ceci confirme la réception, pas un remboursement ou une résolution. Conservez ce message.",
        ),
        "es" => (
            "Solicitud recibida",
            "Hemos recibido tu declaración. Esto confirma la recepción, no un reembolso ni una resolución. Conserva este mensaje.",
        ),
        _ => (
            "Request received",
            "We received your declaration. This confirms receipt, not a refund or completion. Keep this message.",
        ),
    };
    let mut receipt = json!({"requestId":event["requestId"],"kind":event["kind"]});
    for key in ["name", "email", "reference", "message", "receivedAt"] {
        receipt[key] = data[key].clone();
    }
    let confirm = data["confirmUrl"]
        .as_str()
        .map(|url| format!("\n\n{} {url}", confirmation(locale)))
        .unwrap_or_default();
    Ok(
        json!({"to":data["email"],"subject":subject,"text":format!("{body}{confirm}\n\n{}",serde_json::to_string_pretty(&receipt).map_err(|_|Error::Database)?)}),
    )
}

/// What a guest is told next to the link that proves their address.
fn confirmation(locale: &str) -> &'static str {
    match locale {
        "de" => {
            "Bestätige die Löschung deiner Daten innerhalb von sieben Tagen mit diesem Link. Er löscht, was der Shop über dich als Gast gespeichert hat; Bestellungen und Belege bewahrt er als Geschäftsunterlagen auf. Hast du nichts beantragt, ignoriere diese Nachricht:"
        }
        "fr" => {
            "Confirmez l'effacement de vos données dans les sept jours avec ce lien. Il efface ce que la boutique a enregistré sur vous en tant qu'invité ; les commandes et les documents restent ses pièces commerciales. Si vous n'avez rien demandé, ignorez ce message :"
        }
        "es" => {
            "Confirma el borrado de tus datos en un plazo de siete días con este enlace. Borra lo que la tienda ha guardado sobre ti como invitado; los pedidos y los documentos se conservan como registros comerciales. Si no has solicitado nada, ignora este mensaje:"
        }
        _ => {
            "Confirm the erasure of your data within seven days with this link. It erases what the shop stored about you as a guest; orders and documents stay as its business records. If you did not ask for this, ignore this message:"
        }
    }
}
