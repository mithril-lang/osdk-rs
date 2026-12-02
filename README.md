# osdk-rs

**Unofficial and community-maintained. This project is not affiliated with or
endorsed by Palantir Technologies. "Palantir" and "Foundry" are their
trademarks.**

`osdk-rs` is an independent, asynchronous Rust client for the Foundry Platform
API and Ontology API v2. It provides a runtime client, generic JSON APIs, typed
traits, and `osdk-rs-gen`, a deterministic generator for Rust object, action,
and query models.

Palantir officially ships SDKs for TypeScript, Python, and Java. This project
does not use Palantir branding and is not a substitute for official support.
Use only infrastructure and credentials you are authorized to access.

## Workspace

- `osdk-rs`: `FoundryClient`, authentication providers, typed errors, retries,
  pagination streams, Ontology v2 routes, and typed model traits.
- `osdk-rs-gen`: The `osdk-rs-gen` CLI and library for generating Rust source
  from full ontology metadata JSON.

## Quick start

```rust,no_run
use osdk_rs::{FoundryClient, Pagination, Result, StaticTokenProvider};

# async fn example() -> Result<()> {
let client = FoundryClient::builder(
    "https://example.invalid",
    StaticTokenProvider::new(std::env::var("FOUNDRY_TOKEN").unwrap()),
)
.build()?;

let page = client
    .list_objects_untyped("ontology-api-name", "ExampleObject", Pagination::with_page_size(50))
    .await?;
println!("{}", page.data.len());
# Ok(())
# }
```

Confidential clients can use `OAuth2TokenProvider`. It requests the token from
`/multipass/api/oauth2/token`, caches it, and refreshes before expiry. Requests
retry `429` and `503` with exponential backoff and honor `Retry-After` seconds.

Pagination is available through concrete page methods and through streams:

```rust,no_run
# use futures::StreamExt;
# use osdk_rs::{FoundryClient, Result};
# async fn example(client: FoundryClient) -> Result<()> {
let mut objects = client.list_objects_stream::<serde_json::Value>(
    "ontology-api-name", "ExampleObject", 100,
);
while let Some(object) = objects.next().await {
    println!("{}", object?);
}
# Ok(())
# }
```

## Code generation

Generate from saved full ontology metadata:

```sh
osdk-rs-gen \
  --metadata ontology.json \
  --ontology example-ontology \
  --output src/generated.rs
```

Generate from the live Foundry endpoint with a token in an environment variable:

```sh
osdk-rs-gen \
  --url https://example.invalid \
  --token-env FOUNDRY_TOKEN \
  --ontology example-ontology \
  --output src/generated.rs
```

Use repeated `--object-types`, `--actions`, and `--queries` flags to narrow the
output. The generator sorts models and emits deterministic, rustfmt-formatted
source. It maps string, integer, long, double, boolean, date, timestamp,
decimal, geopoint, geoshape, attachment, array, and struct types. Unsupported
property types become `serde_json::Value` with a generated comment. Generated
decimal properties require the `rust_decimal` dependency in the consuming crate.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --workspace --no-deps
```

The Mithril Ontology-as-Code IR input is tracked as a future compatibility
extension and is not part of v0.1.0.

## License

Apache-2.0. API shapes are derived from publicly documented Foundry Platform
APIs and may follow Apache-2.0 Palantir SDK repositories. See `NOTICE`.

