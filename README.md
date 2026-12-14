# osdk-rs

<!-- ontology-document: doc-readme -->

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

## Generate from Ontology-as-Code (.mts)

`osdk-rs-gen` accepts both Maker JSON and Mithril's canonical IR. The
canonical IR can be a single `.ir.json` file or a directory containing every
`*.ir.json` file. A directory input generates the union of those ontologies.

Generate directly from an `@osdk/maker` module:

```sh
osdk-rs-gen \
  --from-mts ontology.mts \
  --ontology example-ontology \
  --output src/generated.rs
```

`--from-mts` first resolves `@osdk/maker` for the `.mts` project, then runs that
package's pinned Maker CLI with arguments passed directly, without a shell
string:

```sh
npx --yes --package @osdk/maker@0.94.0 -c '<resolve package CLI>'
node <resolved-maker-cli> -i <file.mts> -o <temporary-maker-json>
```

Node and npm must be installed. The `.mts` source must be able to resolve its
`@osdk/maker` import, for example from the project containing that dependency.
The command reports an error when `npx` is unavailable or Maker cannot resolve
the module.

Use saved Maker output when a Node toolchain is not available at generation
time, or when the JSON was produced in another build step:

```sh
osdk-rs-gen \
  --from-maker-ir ontology.maker.json \
  --ontology example-ontology \
  --output src/generated.rs
```

Generate from a Mithril canonical IR file:

```sh
osdk-rs-gen \
  --from-mithril-ir ontology.ir.json \
  --output src/generated.rs
```

Generate all canonical IR files in a directory:

```sh
osdk-rs-gen \
  --from-mithril-ir ontology/osdk \
  --output src/generated.rs
```

Maker JSON and Mithril IR are normalized into the same model as saved Foundry
metadata. Object and action property types use the existing Rust mappings.
When Maker JSON has no ontology API name, `--from-mts` and `--from-maker-ir`
use the input filename stem, such as `admission-v1` from
`admission-v1.maker.json`. Pass `--ontology` to override that fallback. Value
types map to their nearest scalar type. Maker and Mithril links are retained
and emitted as typed `list_linked_objects` helpers when both endpoints are
generated. Unsupported constructs generate `// unsupported: ...` comments and
warnings on stderr while generation continues. Output remains deterministic.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --workspace --no-deps
```

Mithril Ontology-as-Code IR, Maker JSON, and direct `.mts` generation are
supported in v0.2.0. The existing `--metadata` and `--url` Foundry inputs remain
available.

## License

Apache-2.0. API shapes are derived from publicly documented Foundry Platform
APIs and may follow Apache-2.0 Palantir SDK repositories. See `NOTICE`.

