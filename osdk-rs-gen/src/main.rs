use std::{path::PathBuf, process::ExitCode};

use clap::Parser;
use osdk_rs_gen::{CodegenOptions, format_with_rustfmt, generate_from_json, write_module};

#[derive(Debug, Parser)]
#[command(version, about = "Generate Rust types from Foundry Ontology metadata")]
struct Cli {
    /// Saved full ontology metadata JSON.
    #[arg(long, conflicts_with = "url")]
    metadata: Option<PathBuf>,

    /// Foundry stack URL. Requires --token-env and --ontology.
    #[arg(long)]
    url: Option<String>,

    /// Environment variable containing a bearer token for live metadata.
    #[arg(long, requires = "url")]
    token_env: Option<String>,

    /// Ontology API name for live metadata and generated functions.
    #[arg(long)]
    ontology: Option<String>,

    /// Restrict output to these object type API names (repeatable).
    #[arg(long)]
    object_types: Vec<String>,

    /// Restrict output to these action API names (repeatable).
    #[arg(long)]
    actions: Vec<String>,

    /// Restrict output to these query API names (repeatable).
    #[arg(long)]
    queries: Vec<String>,

    /// Generated Rust file.
    #[arg(long, default_value = "src/generated.rs")]
    output: PathBuf,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("osdk-rs-gen: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    let input = if let Some(path) = cli.metadata {
        std::fs::read_to_string(path).map_err(|error| error.to_string())?
    } else if let Some(url) = cli.url {
        let token_env = cli
            .token_env
            .ok_or_else(|| "--token-env is required with --url".to_owned())?;
        let ontology = cli
            .ontology
            .as_deref()
            .ok_or_else(|| "--ontology is required with --url".to_owned())?;
        let token = std::env::var(&token_env)
            .map_err(|_| format!("environment variable {token_env} is not set"))?;
        let url = format!(
            "{}/api/v2/ontologies/{ontology}/fullMetadata",
            url.trim_end_matches('/')
        );
        let response = reqwest::Client::new()
            .get(url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        let status = response.status();
        let body = response.text().await.map_err(|error| error.to_string())?;
        if !status.is_success() {
            return Err(format!("metadata request returned HTTP {status}: {body}"));
        }
        body
    } else {
        return Err("provide either --metadata <file> or --url <stack-url>".to_owned());
    };

    let options = CodegenOptions {
        ontology_api_name: cli.ontology.unwrap_or_default(),
        object_types: cli.object_types,
        actions: cli.actions,
        queries: cli.queries,
    };
    let generated = generate_from_json(&input, &options).map_err(|error| error.to_string())?;
    let formatted = format_with_rustfmt(&generated).map_err(|error| error.to_string())?;
    write_module(&cli.output, &formatted).map_err(|error| error.to_string())?;
    println!("generated {}", cli.output.display());
    Ok(())
}
