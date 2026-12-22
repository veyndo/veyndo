//! Independent Rust standard-app service; no provider code executes in commerce request workers.
//! `connectors --health` ends with success only while the service in the same container answers.
use veyndo_connectors::StartError;

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("--health") {
        std::process::exit(i32::from(!veyndo_connectors::serving().await));
    }
    if let Err(error) = veyndo_connectors::run().await {
        let reason = match error {
            StartError::Invalid(reason) => reason,
            _ => {
                "the database does not answer or lacks the connector tables; run the commerce setup first"
            }
        };
        eprintln!("Connector service does not start: {reason}");
        std::process::exit(1);
    }
}
