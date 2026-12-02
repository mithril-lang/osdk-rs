//! List object instances from an ontology.
//!
//! Run with FOUNDRY_STACK_URL and FOUNDRY_TOKEN environment variables set to
//! infrastructure you are authorized to access. The names below are fictional.

use osdk_rs::{FoundryClient, Pagination, Result, StaticTokenProvider};

#[tokio::main]
async fn main() -> Result<()> {
    let stack_url = std::env::var("FOUNDRY_STACK_URL").expect("FOUNDRY_STACK_URL must be set");
    let token = std::env::var("FOUNDRY_TOKEN").expect("FOUNDRY_TOKEN must be set");
    let client = FoundryClient::builder(stack_url, StaticTokenProvider::new(token)).build()?;

    let page = client
        .list_objects_untyped(
            "example-ontology",
            "ExampleObject",
            Pagination::with_page_size(50),
        )
        .await?;
    for object in page.data {
        println!("{}", serde_json::to_string_pretty(&object)?);
    }
    Ok(())
}
