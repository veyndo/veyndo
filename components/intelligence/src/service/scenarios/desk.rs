//! Where a simulated role sits: its credential, its shop context and the requests it sends through the shop's front door.
use crate::domain::actors::roles::Role;
use crate::ports::{AgentHost, DoorAnswer, DoorRequest, ShopDoor};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;
use veyndo_core::document::{lenient, lenient_list, view};
use veyndo_core::{RequestContext, Result, State, economic_time};
use veyndo_identity::service::simulated_members::{self as members, Assignment};

/// The name of the credential that only reads orders, so that the run sees what a step changed.
const READER: &str = "reader";

/// How often a request is sent while the shop is too busy to take it.
const ATTEMPTS: usize = 2;

/// The shop a run plays in.
pub struct Shop {
    /// The private sandbox.
    pub tenant: String,
    /// The sales channel.
    pub channel: String,
    /// The language of the simulated people.
    pub locale: String,
    /// The currency code.
    pub currency: String,
    /// The number of decimal places of the currency.
    pub scale: u8,
}

/// One request of a step, without its credentials.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    /// `http`, `mcp` or `eis`.
    pub via: String,
    /// The route, tool or verb.
    pub name: String,
    /// The status the shop answered with.
    pub status: u16,
}

/// The shop did not do what was asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    /// The status the shop answered with.
    pub status: u16,
    /// What it said.
    pub detail: String,
}

impl Problem {
    /// An answer that lacks what the next request needs.
    pub fn missing(what: &str) -> Self {
        Self {
            status: 0,
            detail: format!("The shop's answer has no {what}"),
        }
    }

    /// Whether the answer leaves open what the shop did.
    pub fn tells_nothing(&self) -> bool {
        self.status == 0 || self.status >= 500
    }

    /// Whether the shop turned the caller away because of who it is.
    pub fn denies_access(&self) -> bool {
        matches!(self.status, 401 | 403)
    }
}

/// What a request led to.
pub type Answer = std::result::Result<Value, Problem>;

/// The credentials of a run and its way into the shop.
pub struct Desk<'a> {
    state: State,
    door: Box<dyn ShopDoor>,
    shop: &'a Shop,
    run: &'a str,
    keys: BTreeMap<&'static str, String>,
    calls: Vec<Call>,
    attempts: usize,
}

impl<'a> Desk<'a> {
    /// Gives every role its own credential for the time the run may still take.
    pub async fn open<H: AgentHost>(
        host: &H,
        starter: &RequestContext,
        shop: &'a Shop,
        run: &'a str,
        roles: &[Role],
        seconds: i64,
    ) -> Result<Desk<'a>> {
        let a: &State = host.models().core;
        let mut desk = Desk {
            state: a.clone(),
            door: host.door(),
            shop,
            run,
            keys: BTreeMap::new(),
            calls: Vec::new(),
            attempts: ATTEMPTS,
        };
        let staff = roles.iter().map(|role| (role.name(), role.rights()));
        let reader: (&'static str, Option<&'static [&'static str]>) =
            (READER, Some(&["orders.read"]));
        for (role, rights) in staff.chain([reader]) {
            let assignment = Assignment {
                run,
                role,
                rights,
                seconds,
            };
            match members::issue(a, starter, &shop.tenant, assignment).await {
                Ok(key) => desk.keys.insert(role, key),
                Err(error) => {
                    desk.close(a).await;
                    return Err(error);
                }
            };
        }
        Ok(desk)
    }

    /// Sends a request that often, a second apart, while the shop is too busy. A run that has all night gives way to the
    /// visitors of the shop instead of giving up.
    pub fn patient(mut self, attempts: usize) -> Self {
        self.attempts = attempts;
        self
    }

    /// Ends the credentials of this desk. Another worker that took the run over has its own, which stay.
    /// Should this fail, they expire shortly after the run.
    pub async fn close(&self, a: &State) {
        let keys = self.keys.values().map(String::as_str);
        if members::withdraw(a, &self.shop.tenant, self.run, keys)
            .await
            .is_err()
        {
            tracing::warn!(
                tenant = self.shop.tenant,
                run = self.run,
                "Simulated identities left to expire"
            );
        }
    }

    /// The shop the run plays in.
    pub fn shop(&self) -> &Shop {
        self.shop
    }

    /// The day and hour in the shop.
    pub async fn now(&self) -> std::result::Result<DateTime<Utc>, Problem> {
        economic_time::now(&self.state.db, &self.shop.tenant)
            .await
            .map_err(|_| Problem::missing("time"))
    }

    /// The requests since the last time somebody asked.
    pub fn take_calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.calls)
    }

    /// Reads through a published route.
    pub async fn get(&mut self, role: Role, path: &str, extra: &[(&'static str, &str)]) -> Answer {
        self.http(role.name(), "GET", path, None, extra).await
    }

    /// Writes through a published route.
    pub async fn post(
        &mut self,
        role: Role,
        path: &str,
        body: Value,
        extra: &[(&'static str, &str)],
    ) -> Answer {
        self.http(role.name(), "POST", path, Some(body), extra)
            .await
    }

    /// Replaces through a published route.
    pub async fn put(
        &mut self,
        role: Role,
        path: &str,
        body: Value,
        extra: &[(&'static str, &str)],
    ) -> Answer {
        self.http(role.name(), "PUT", path, Some(body), extra).await
    }

    /// Calls a tool of the shop's MCP server.
    pub async fn tool(&mut self, role: Role, name: &str, arguments: Value) -> Answer {
        let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":arguments}});
        let answer = self
            .send(role.name(), "POST", "/mcp", Some(body), &[])
            .await?;
        let outcome = tool_outcome(answer);
        self.record("mcp", name, &outcome);
        outcome
    }

    /// Asks the shop's execution interface.
    pub async fn ask(&mut self, role: Role, verb: &str, arguments: Value) -> Answer {
        let body = json!({"verb":verb,"args":arguments});
        let answer = self
            .send(
                role.name(),
                "POST",
                "/api/merchant/commerce/eis/query",
                Some(body),
                &[],
            )
            .await?;
        let outcome = http_outcome(answer);
        self.record("eis", verb, &outcome);
        outcome
    }

    /// Reads an order's obligations and accounts for the run itself; it is no step of a role.
    pub async fn projection(&self, order: &str) -> Answer {
        let path = format!("/api/merchant/orders/{order}/projection");
        http_outcome(self.send(READER, "GET", &path, None, &[]).await?)
    }

    async fn http(
        &mut self,
        who: &str,
        method: &'static str,
        path: &str,
        body: Option<Value>,
        extra: &[(&'static str, &str)],
    ) -> Answer {
        let outcome = http_outcome(self.send(who, method, path, body, extra).await?);
        self.record("http", &format!("{method} {path}"), &outcome);
        outcome
    }

    fn record(&mut self, via: &str, name: &str, outcome: &Answer) {
        self.calls.push(Call {
            via: via.into(),
            name: name.into(),
            status: outcome.as_ref().map_or_else(|p| p.status, |_| 200),
        });
    }

    /// Sends one request; a shop that is busy is asked again.
    async fn send(
        &self,
        who: &str,
        method: &'static str,
        path: &str,
        body: Option<Value>,
        extra: &[(&'static str, &str)],
    ) -> std::result::Result<DoorAnswer, Problem> {
        let key = self.keys.get(who).ok_or(Problem::missing("credential"))?;
        let mut headers = vec![
            ("authorization", format!("Bearer {key}")),
            ("x-tenant", self.shop.tenant.clone()),
            ("sw-sales-channel-id", self.shop.channel.clone()),
            ("x-commerce-locale", self.shop.locale.clone()),
            ("x-commerce-currency", self.shop.currency.clone()),
        ];
        for (name, value) in extra {
            headers.push((name, (*value).to_owned()));
        }
        for attempt in 1..=self.attempts {
            let request = DoorRequest {
                method,
                path: path.into(),
                headers: headers.clone(),
                body: body.clone(),
            };
            let answer = self.door.send(request).await.map_err(|error| Problem {
                status: error.0.as_u16(),
                detail: error.1.chars().take(300).collect(),
            })?;
            if attempt < self.attempts && matches!(answer.status, 429 | 503) {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            return Ok(answer);
        }
        Err(Problem {
            status: 503,
            detail: "The shop is busy".into(),
        })
    }
}

/// The errors of an answer in the shop's problem format.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Problems {
    #[serde(deserialize_with = "lenient_list")]
    errors: Vec<ProblemView>,
}

/// One error of an answer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProblemView {
    status: Value,
    #[serde(deserialize_with = "lenient")]
    detail: Option<String>,
}

fn problem(status: Option<u16>, body: &Value) -> Problem {
    let first = view::<Problems>(body).errors.into_iter().next();
    let stated = first.as_ref().and_then(|error| {
        error
            .status
            .as_u64()
            .or_else(|| error.status.as_str().and_then(|s| s.parse().ok()))
            .and_then(|status| u16::try_from(status).ok())
    });
    Problem {
        status: status.or(stated).unwrap_or(500),
        detail: first
            .and_then(|error| error.detail)
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect(),
    }
}

fn http_outcome(answer: DoorAnswer) -> Answer {
    if (200..300).contains(&answer.status) {
        Ok(answer.body)
    } else {
        Err(problem(Some(answer.status), &answer.body))
    }
}

/// The JSON-RPC envelope of a tool call.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Envelope {
    #[serde(deserialize_with = "lenient")]
    result: Option<ToolResult>,
    #[serde(deserialize_with = "lenient")]
    error: Option<RpcProblem>,
}

/// The result of a tool call.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ToolResult {
    structured_content: Value,
    #[serde(deserialize_with = "lenient")]
    is_error: Option<bool>,
}

/// A call the MCP server did not pass on to a tool.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RpcProblem {
    #[serde(deserialize_with = "lenient")]
    message: Option<String>,
}

fn tool_outcome(answer: DoorAnswer) -> Answer {
    let body = http_outcome(answer)?;
    let envelope: Envelope = view(&body);
    if let Some(error) = envelope.error {
        return Err(Problem {
            status: 400,
            detail: error
                .message
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect(),
        });
    }
    let result = envelope.result.ok_or(Problem::missing("tool result"))?;
    if result.is_error == Some(true) {
        return Err(problem(None, &result.structured_content));
    }
    Ok(result.structured_content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, body: Value) -> DoorAnswer {
        DoorAnswer { status, body }
    }

    #[test]
    fn a_refusal_keeps_the_status_and_the_words_of_the_shop() {
        let refused = http_outcome(answer(
            403,
            json!({"errors":[{"status":"403","detail":"Missing permission"}]}),
        ))
        .unwrap_err();
        assert!(refused.denies_access());
        assert_eq!(refused.detail, "Missing permission");
        assert_eq!(
            http_outcome(answer(502, Value::Null)).unwrap_err().status,
            502
        );
        assert_eq!(
            http_outcome(answer(200, json!({"id":1}))).unwrap(),
            json!({"id":1})
        );
    }

    #[test]
    fn a_tool_that_refuses_is_a_refusal_although_the_transport_answered_200() {
        let refused = tool_outcome(answer(
            200,
            json!({"jsonrpc":"2.0","id":1,"result":{"isError":true,"structuredContent":{"errors":[{"status":"409","detail":"Stale"}]}}}),
        ))
        .unwrap_err();
        assert_eq!((refused.status, refused.detail.as_str()), (409, "Stale"));
        let unknown = tool_outcome(answer(
            200,
            json!({"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"Unknown or unavailable tool"}}),
        ))
        .unwrap_err();
        assert_eq!(unknown.detail, "Unknown or unavailable tool");
        let done = tool_outcome(answer(
            200,
            json!({"jsonrpc":"2.0","id":1,"result":{"isError":false,"structuredContent":{"id":"r"}}}),
        ));
        assert_eq!(done.unwrap(), json!({"id":"r"}));
        assert!(tool_outcome(answer(200, Value::Null)).is_err());
    }
}
