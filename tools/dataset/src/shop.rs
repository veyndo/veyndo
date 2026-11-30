//! The shop's lifecycle through Core's own HTTP APIs: operator login, operator shop creation, content-language settings, native B2B onboarding and storefront/Studio read checks.
use crate::load::Failure;
use reqwest::{Client, Method};
use serde_json::{Value, json};

pub struct Api {
    base: String,
    client: Client,
    pub token: String,
    pub user: String,
}

impl Api {
    /// Signs in with a personal operator account. The credentials come from the environment only.
    pub async fn login(base: &str, email: &str, password: &str) -> Result<Self, Failure> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()?;
        let base = base.trim_end_matches('/').to_string();
        let response = client
            .post(format!("{base}/api/auth/login"))
            .json(&json!({"email":email,"password":password}))
            .send()
            .await?;
        let status = response.status();
        let body: Value = response.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(format!(
                "Operator login failed: HTTP {status}: {}",
                body["errors"][0]["detail"]
                    .as_str()
                    .or(body["error"].as_str())
                    .unwrap_or("")
            )
            .into());
        }
        let token = body["token"]
            .as_str()
            .ok_or("Login returned no session token (second factor required?)")?
            .to_string();
        let user = body["user"]["id"].as_str().unwrap_or_default().to_string();
        Ok(Api {
            base,
            client,
            token,
            user,
        })
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        shop: Option<&str>,
        body: Option<&Value>,
    ) -> Result<(u16, Value), Failure> {
        let mut attempt = 0;
        loop {
            let mut req = self
                .client
                .request(method.clone(), format!("{}{path}", self.base))
                .bearer_auth(&self.token);
            if let Some(s) = shop {
                req = req.header("x-tenant", s);
            }
            if let Some(b) = body {
                req = req.json(b);
            }
            let response = req.send().await?;
            let status = response.status().as_u16();
            let value: Value = response.json().await.unwrap_or(Value::Null);
            // Only explicit admission refusals are retried; the request is idempotent by id/revision.
            if status == 429 && attempt < 30 {
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(100 * attempt)).await;
                continue;
            }
            return Ok((status, value));
        }
    }

    pub async fn ok(
        &self,
        method: Method,
        path: &str,
        shop: Option<&str>,
        body: Option<&Value>,
    ) -> Result<Value, Failure> {
        let (status, value) = self.call(method, path, shop, body).await?;
        if !(200..300).contains(&status) {
            return Err(format!("{path}: HTTP {status}: {value}").into());
        }
        Ok(value)
    }

    /// Creates an empty shop owned by the signed-in operator (no demo catalogue).
    pub async fn create_shop(&self, shop: &str, name: &str) -> Result<Value, Failure> {
        self.ok(
            Method::POST,
            "/api/platform/shops",
            None,
            Some(&json!({"id":shop,"name":name,"seedCatalog":false})),
        )
        .await
    }

    /// Enables every dataset content language through the merchant settings API, keeping the main language.
    pub async fn enable_locales(
        &self,
        shop: &str,
        locales: &[&str],
    ) -> Result<Vec<String>, Failure> {
        // The settings API answers {data, revision} and saves {data, revision} with a revision check.
        let config = self
            .ok(Method::GET, "/api/merchant/commerce", Some(shop), None)
            .await?;
        let mut data = config["data"].clone();
        let current: Vec<String> = data["locales"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let missing: Vec<&str> = locales
            .iter()
            .copied()
            .filter(|l| !current.iter().any(|c| c == l))
            .collect();
        if missing.is_empty() {
            return Ok(current);
        }
        let mut next = current.clone();
        next.extend(missing.iter().map(|s| s.to_string()));
        data["locales"] = json!(next);
        self.ok(
            Method::PUT,
            "/api/merchant/commerce",
            Some(shop),
            Some(&json!({"data": data, "revision": config["revision"]})),
        )
        .await?;
        Ok(next)
    }

    /// One company with its first unit and first buyer, then more buyers, through the native B2B commands.
    pub async fn b2b_company(
        &self,
        shop: &str,
        id: &str,
        name: &str,
        members: &[String],
    ) -> Result<String, Failure> {
        let Some((first, rest)) = members.split_first() else {
            return Err("Company needs a member".into());
        };
        let created = self.ok(Method::POST, "/api/b2b/company.create", Some(shop), Some(&json!({"id":id,"revision":0,"customerId":first,"data":{"name":{"en-GB":name},"active":true,"vatId":"","externalId":id}}))).await?;
        let unit = created["unitId"]
            .as_str()
            .ok_or("Company creation returned no unit")?
            .to_string();
        for customer in rest {
            self.ok(Method::POST, "/api/b2b/member.save", Some(shop), Some(&json!({"unitId":unit,"customerId":customer,"revision":0,"data":{"active":true,"permissions":["buy","lists"],"approvalAboveMinor":null}}))).await?;
        }
        Ok(unit)
    }
}
