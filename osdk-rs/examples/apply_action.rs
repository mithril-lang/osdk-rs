//! Validate and apply an action.
//!
//! Run with FOUNDRY_STACK_URL and FOUNDRY_TOKEN environment variables set to
//! infrastructure you are authorized to access. The names below are fictional.

use std::collections::BTreeMap;

use osdk_rs::{FoundryClient, Result, StaticTokenProvider, Value};

#[tokio::main]
async fn main() -> Result<()> {
    let stack_url = std::env::var("FOUNDRY_STACK_URL").expect("FOUNDRY_STACK_URL must be set");
    let token = std::env::var("FOUNDRY_TOKEN").expect("FOUNDRY_TOKEN must be set");
    let client = FoundryClient::builder(stack_url, StaticTokenProvider::new(token)).build()?;
    let mut parameters = BTreeMap::new();
    parameters.insert("name".to_owned(), Value::String("Example".to_owned()));

    client
        .validate_action::<Value>("example-ontology", "CreateExample", parameters.clone())
        .await?;
    let response = client
        .apply_action_untyped("example-ontology", "CreateExample", parameters)
        .await?;
    println!("action {} completed", response.action_rid);
    Ok(())
}
