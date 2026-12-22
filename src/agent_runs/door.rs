//! The shop's front door for simulated roles: requests run through the complete HTTP router of this server, in a task of their own.
use crate::foundation::App;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde_json::Value;
use std::time::Duration;
use tower::ServiceExt;
use veyndo_core::{Error, PortFuture, Result, StatusCode, bad};
use veyndo_intelligence::ports::{DoorAnswer, DoorRequest, ShopDoor};

/// The longest a role waits for an answer.
const PATIENCE: Duration = Duration::from_secs(60);
/// The largest answer a role reads.
const LARGEST: usize = 4 * 1024 * 1024;

/// The router every network request passes, kept for the length of a run.
pub(crate) struct FrontDoor(Router);

impl FrontDoor {
    /// Opens the door of this server.
    pub(crate) fn open(a: &App) -> Self {
        Self(crate::routes::router(a.clone()))
    }
}

impl ShopDoor for FrontDoor {
    fn send(&self, request: DoorRequest) -> PortFuture<'_, DoorAnswer> {
        let router = self.0.clone();
        Box::pin(async move {
            let request = received(request)?;
            // A new task carries neither the run's database scope nor its lease nor its credentials.
            let answer = tokio::spawn(async move { answered(router, request).await });
            tokio::time::timeout(PATIENCE, answer)
                .await
                .map_err(|_| {
                    Error(
                        StatusCode::GATEWAY_TIMEOUT,
                        "The shop did not answer the simulated role in time".into(),
                    )
                })?
                .map_err(|_| {
                    Error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "The request of the simulated role broke off".into(),
                    )
                })?
        })
    }
}

/// The request as the server receives it from the network.
fn received(request: DoorRequest) -> Result<Request<Body>> {
    let mut built = Request::builder()
        .method(request.method)
        .uri(request.path)
        .header("accept", "application/json");
    for (name, value) in request.headers {
        built = built.header(name, value);
    }
    let body = match request.body {
        Some(body) => {
            built = built.header("content-type", "application/json");
            Body::from(body.to_string())
        }
        None => Body::empty(),
    };
    built
        .body(body)
        .map_err(|_| bad("Invalid request of a simulated role"))
}

async fn answered(router: Router, request: Request<Body>) -> Result<DoorAnswer> {
    let response = router
        .oneshot(request)
        .await
        .unwrap_or_else(|never| match never {});
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), LARGEST)
        .await
        .map_err(|_| bad("The shop's answer is too large for a simulated role"))?;
    Ok(DoorAnswer {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    tokio::task_local! { static RUN: &'static str; }

    async fn echo(request: Request<Body>) -> (axum::http::StatusCode, axum::Json<Value>) {
        let header = |name: &str| {
            request
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let seen = json!({
            "authorization": header("authorization"),
            "type": header("content-type"),
            "run": RUN.try_with(|run| *run).ok(),
        });
        (axum::http::StatusCode::CONFLICT, axum::Json(seen))
    }

    #[tokio::test]
    async fn a_request_carries_its_own_credentials_and_nothing_of_the_run() {
        let door = FrontDoor(Router::new().fallback(echo));
        let request = DoorRequest {
            method: "POST",
            path: "/anywhere".into(),
            headers: vec![("authorization", "Bearer role".into())],
            body: Some(json!({})),
        };
        let answer = RUN.scope("simulation", door.send(request)).await.unwrap();
        assert_eq!(answer.status, 409);
        assert_eq!(
            answer.body,
            json!({"authorization":"Bearer role","type":"application/json","run":null})
        );
    }
}
