//! Payment effects whose result nobody heard: which operations count, when the provider is asked about one, what its
//! answer means and when a person takes over. The effect is not sent again while it is unclear.
use crate::domain::attempt::Attempt;
use crate::domain::settlements;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::StatusCode;
use veyndo_core::document::{lenient, view};

/// How often one operation is sent, always with the same request key.
pub const SENDS: i32 = 8;
/// A request can still be on its way for so long. Before, "not known" at the provider proves nothing.
pub const ON_ITS_WAY_SECS: i64 = 60;
/// Without a statement of the provider a person decides after this time.
const SILENT_SECS: i64 = 24 * 3600;
/// An operation the provider still works on, such as a bank refund, gets this time.
const PENDING_SECS: i64 = 14 * 24 * 3600;
/// The waits between two questions; the last one repeats.
const WAITS: [i64; 8] = [5, 15, 60, 300, 900, 3600, 10_800, 21_600];

/// Operations that are asked about also when an earlier release left them without a result.
pub const FOLLOWED: [&str; 4] = ["authorize", "capture", "refund", "void"];

/// Whether the operation moves or releases money at the provider. A session the buyer still has to approve moves none,
/// so its creation may be repeated; a charge without the buyer moves it at creation.
pub fn moves_money(p: &Attempt, op: &str) -> bool {
    match op {
        "create" => {
            let ctx = p.ctx();
            ctx.funding.off_session == true || ctx.delegated_credential.is_object()
        }
        // PayPal orders are left to expire; nothing is sent there.
        "cancel" => p.provider != "paypal",
        "terminal_collect" => true,
        _ => FOLLOWED.contains(&op),
    }
}

/// What a failed call says about the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The shop refused it before anything was sent.
    Stopped,
    /// It did not leave the shop; it may be sent again.
    NotSent,
    /// The provider answered with a refusal. One question confirms that nothing happened.
    Refused,
    /// Nobody knows.
    Nothing,
}

pub fn heard(status: StatusCode) -> Heard {
    match status {
        StatusCode::CONFLICT => Heard::Stopped,
        StatusCode::UNPROCESSABLE_ENTITY => Heard::Refused,
        StatusCode::BAD_REQUEST
        | StatusCode::NOT_FOUND
        | StatusCode::TOO_MANY_REQUESTS
        | StatusCode::SERVICE_UNAVAILABLE
        | StatusCode::INTERNAL_SERVER_ERROR => Heard::NotSent,
        _ => Heard::Nothing,
    }
}

/// The operation a question is about.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub operation: &'a str,
    /// The request key it was sent with.
    pub key: &'a str,
    pub amount_minor: Option<i64>,
    pub capture_id: Option<&'a str>,
    /// Since when nobody knows its result.
    pub age_secs: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Question<'a> {
    operation: &'a str,
    request_key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capture_id: Option<&'a str>,
    age_seconds: i64,
}

impl Asked<'_> {
    /// The `effect` field of the reconcile input: which operation the shop wants to know about.
    pub fn question(&self) -> Value {
        json!(Question {
            operation: self.operation,
            request_key: self.key,
            amount_minor: self.amount_minor,
            capture_id: self.capture_id,
            age_seconds: self.age_secs,
        })
    }
}

/// What the provider's answer means for the operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    /// It took place, and the ledger has it.
    Done,
    /// It ended without effect and will not take place any more.
    Failed,
    /// The provider does not know it.
    NotExecuted,
    /// The provider still works on it.
    Pending,
    /// The answer does not say.
    Open,
}

/// A provider's direct answer about one operation.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Effect {
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    #[serde(deserialize_with = "lenient")]
    effect: Effect,
    #[serde(deserialize_with = "lenient")]
    status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    capture_pending: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    refunds: Option<Vec<Value>>,
    #[serde(deserialize_with = "lenient")]
    captures: Option<Vec<Value>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Listed {
    #[serde(deserialize_with = "lenient")]
    request_key: Option<String>,
    #[serde(deserialize_with = "lenient")]
    amount_minor: Option<i64>,
}

/// Whether the provider says that it does not know the operation, without a payment the ledger could record.
pub fn unknown_to_provider(asked: &Asked<'_>, answer: &Value) -> bool {
    let effect = view::<Answer>(answer).effect;
    effect.request_key.as_deref() == Some(asked.key) && effect.state.as_deref() == Some("none")
}

/// Whether the ledger alone already shows the end of the operation, for example because a notice of the provider was
/// faster than the question.
pub fn known(p: &Attempt, asked: &Asked<'_>) -> Option<Finding> {
    Some(by_state(p, asked)).filter(|found| matches!(found, Finding::Done | Finding::Failed))
}

/// Reads the provider's answer after the ledger admitted it. `p` is the payment as it stands now.
pub fn read(p: &Attempt, asked: &Asked<'_>, answer: &Value) -> Finding {
    let state = by_state(p, asked);
    if state == Finding::Done {
        return state;
    }
    let answer: Answer = view(answer);
    let direct = answer
        .effect
        .state
        .filter(|_| answer.effect.request_key.as_deref() == Some(asked.key));
    match direct.as_deref() {
        Some("pending") => return Finding::Pending,
        Some("failed") => return Finding::Failed,
        Some("none") => return Finding::NotExecuted,
        // A reader that started collecting did what it was asked; the card decides the rest.
        Some("confirmed") if asked.operation == "terminal_collect" => return Finding::Done,
        // Without its receipt the ledger cannot follow.
        Some(_) => return Finding::Open,
        None => {}
    }
    let working = answer.capture_pending == Some(true)
        || answer.status.as_deref() == Some("pending")
            && ["capture", "authorize"].contains(&asked.operation);
    if working {
        return Finding::Pending;
    }
    match asked.operation {
        "refund" => answer
            .refunds
            .map_or(Finding::Open, |all| absent(&all, asked, p)),
        "capture" if state == Finding::NotExecuted => {
            answer.captures.map_or(state, |all| absent(&all, asked, p))
        }
        _ => state,
    }
}

/// An operation that is missing in the provider's complete list did not take place, unless an entry without a request
/// key could be it.
fn absent(all: &[Value], asked: &Asked<'_>, p: &Attempt) -> Finding {
    let amount = asked.amount_minor.unwrap_or(p.amount);
    let ambiguous = all
        .iter()
        .map(view::<Listed>)
        .any(|entry| entry.request_key.is_none() && entry.amount_minor == Some(amount));
    if ambiguous {
        Finding::Open
    } else {
        Finding::NotExecuted
    }
}

fn by_state(p: &Attempt, asked: &Asked<'_>) -> Finding {
    let state = p.state.as_str();
    let paid = matches!(
        state,
        "captured" | "captured_late" | "partially_refunded" | "refunded"
    );
    let partly = state == "partially_captured";
    let ended = matches!(state, "cancelled" | "expired");
    match asked.operation {
        "authorize" | "terminal_collect" if paid || partly || state == "authorized" => {
            Finding::Done
        }
        // One capture of several is finished by the receipt that names its request key.
        "capture" if paid && asked.amount_minor.is_none_or(|n| n == p.amount) => Finding::Done,
        "authorize" | "terminal_collect" | "capture" if ended => Finding::Failed,
        "authorize" | "terminal_collect" | "capture" => Finding::NotExecuted,
        "void" if ended || settlements::closed(p) && partly => Finding::Done,
        "cancel" if ended => Finding::Done,
        "void" | "cancel" if paid => Finding::Failed,
        "cancel" if partly => Finding::Failed,
        "void" | "cancel" => Finding::NotExecuted,
        "create" if p.provider_order.is_some() => Finding::Done,
        _ => Finding::Open,
    }
}

/// What happens to the operation next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUp {
    Succeeded,
    Failed,
    /// Nothing happened, so it is not unclear any more and may be sent again with its key.
    SendAgain,
    /// The provider is asked again after this many seconds.
    Ask(i64),
    /// A person has to look at the provider's own records.
    Person,
}

/// The step after a question. `asks` counts the questions so far, `sends` how often the operation was sent.
pub fn next(
    finding: Finding,
    asked: &Asked<'_>,
    (asks, sends): (i32, i32),
    refused: bool,
) -> FollowUp {
    let age = asked.age_secs;
    let patience = if finding == Finding::Pending {
        PENDING_SECS
    } else {
        SILENT_SECS
    };
    match finding {
        Finding::Done => FollowUp::Succeeded,
        Finding::Failed => FollowUp::Failed,
        Finding::NotExecuted if refused => FollowUp::Failed,
        Finding::NotExecuted if age >= ON_ITS_WAY_SECS => {
            // The cashier starts the reader again, with the buyer in front of it.
            if sends < SENDS && asked.operation != "terminal_collect" {
                FollowUp::SendAgain
            } else {
                FollowUp::Failed
            }
        }
        _ if age >= patience => FollowUp::Person,
        _ => FollowUp::Ask(wait(asks).min(patience - age)),
    }
}

/// The wait after the `asks`-th question; before the first one it is the shortest.
pub fn wait(asks: i32) -> i64 {
    let index = usize::try_from(asks).unwrap_or(0).min(WAITS.len() - 1);
    WAITS[index]
}
