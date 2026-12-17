//! Review a format 4 source on stdin without exporting a ticket or installing.
use serde_json::{Value, json};
use std::env::var;
use veyndo_sdk::{Auth, Client, ClientOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scope = var("VEYNDO_SANDBOX")?;
    let client = Client::new(ClientOptions {
        base_url: var("VEYNDO_URL")?,
        tenant: Some(scope.clone()),
        auth: Some(Auth::PersonalSession(var("VEYNDO_SESSION")?)),
        ..ClientOptions::default()
    });
    let source: Value = serde_json::from_reader(std::io::stdin())?;
    let result = client
        .mcp()
        .call_raw("merchant.operations.package", json!({"source":source}))
        .await?;
    if result["format"] != 4 || result["target"]["scope"] != scope {
        return Err("Unexpected package or shop".into());
    }
    println!(
        "{}",
        json!({"reviewDigest":result["reviewDigest"],"ready":result["ready"],"lock":result["lock"],"gaps":result["gaps"]})
    );
    Ok(())
}
