use std::{
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use clap::Parser;
use osdk_rs_gen::{CodegenOptions, format_with_rustfmt, generate_from_json, oac, write_module};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Generate Rust types from Foundry metadata or Ontology-as-Code"
)]
struct Cli {
    /// Saved full ontology metadata JSON.
    #[arg(long, conflicts_with = "url")]
    metadata: Option<PathBuf>,

    /// Maker JSON output generated from an Ontology-as-Code `.mts` module.
    #[arg(long, conflicts_with_all = ["metadata", "url", "from_mithril_ir", "from_mts"])]
    from_maker_ir: Option<PathBuf>,

    /// Mithril canonical IR file, or a directory containing `*.ir.json` files.
    #[arg(long, conflicts_with_all = ["metadata", "url", "from_maker_ir", "from_mts"])]
    from_mithril_ir: Option<PathBuf>,

    /// Ontology-as-Code `.mts` file. Runs the pinned Maker CLI through `npx`.
    #[arg(long, conflicts_with_all = ["metadata", "url", "from_maker_ir", "from_mithril_ir"])]
    from_mts: Option<PathBuf>,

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
    let options = CodegenOptions {
        ontology_api_name: cli.ontology.clone().unwrap_or_default(),
        object_types: cli.object_types.clone(),
        actions: cli.actions.clone(),
        queries: cli.queries.clone(),
    };
    let generated = if let Some(path) = cli.from_mithril_ir.as_deref() {
        generate_mithril_input(path, &options)?
    } else if let Some(path) = cli.from_maker_ir.as_deref() {
        let input = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        let mut conversion = oac::from_maker_json(&input).map_err(|error| error.to_string())?;
        apply_filename_ontology(path, &mut conversion);
        oac::print_warnings(path, &conversion.warnings);
        oac::generate_with_warnings(&conversion, &options).map_err(|error| error.to_string())?
    } else if let Some(path) = cli.from_mts.as_deref() {
        generate_mts(path, &options)?
    } else if let Some(path) = cli.metadata {
        let input = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        generate_from_json(&input, &options).map_err(|error| error.to_string())?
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
        generate_from_json(&body, &options).map_err(|error| error.to_string())?
    } else {
        return Err(
            "provide --metadata, --url, --from-maker-ir, --from-mithril-ir, or --from-mts"
                .to_owned(),
        );
    };
    let formatted = format_with_rustfmt(&generated).map_err(|error| error.to_string())?;
    write_module(&cli.output, &formatted).map_err(|error| error.to_string())?;
    println!("generated {}", cli.output.display());
    Ok(())
}

fn generate_mithril_input(path: &Path, options: &CodegenOptions) -> Result<String, String> {
    let mut files = if path.is_dir() {
        std::fs::read_dir(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|file| {
                file.file_name()
                    .is_some_and(|name| name.to_string_lossy().ends_with(".ir.json"))
            })
            .collect::<Vec<_>>()
    } else {
        vec![path.to_owned()]
    };
    files.sort();
    if files.is_empty() {
        return Err(format!("no *.ir.json files found in {}", path.display()));
    }
    let mut metadata = osdk_rs_gen::OntologyMetadata::default();
    let mut all_warnings = Vec::new();
    for file in files {
        let input = std::fs::read_to_string(&file)
            .map_err(|error| format!("could not read {}: {error}", file.display()))?;
        let conversion =
            oac::from_mithril_ir(&input).map_err(|error| format!("{}: {error}", file.display()))?;
        if metadata.api_name.is_empty() {
            metadata.api_name = conversion.metadata.api_name.clone();
        }
        metadata
            .object_types
            .extend(conversion.metadata.object_types);
        metadata
            .action_types
            .extend(conversion.metadata.action_types);
        metadata.link_types.extend(conversion.metadata.link_types);
        metadata.interfaces.extend(conversion.metadata.interfaces);
        metadata
            .shared_property_types
            .extend(conversion.metadata.shared_property_types);
        metadata.value_types.extend(conversion.metadata.value_types);
        all_warnings.extend(conversion.warnings);
    }
    oac::print_warnings(path, &all_warnings);
    oac::generate_with_warnings(
        &oac::Conversion {
            metadata,
            warnings: all_warnings,
        },
        options,
    )
    .map_err(|error| error.to_string())
}

fn generate_mts(path: &Path, options: &CodegenOptions) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("MTS input does not exist: {}", path.display()));
    }
    let source_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let resolved = Command::new("npx")
        .args([
            "--yes",
            "--package",
            "@osdk/maker@0.94.0",
            "-c",
            "node -e 'const p=require(\"node:path\"); console.log(p.join(p.dirname(require.resolve(\"@osdk/maker\")), \"../../bin/maker.mjs\"))'",
        ])
        .current_dir(source_dir)
        .output()
        .map_err(|error| {
            format!("could not run npx (node/npm are required for --from-mts): {error}")
        })?;
    if !resolved.status.success() {
        return Err(format!(
            "could not locate @osdk/maker for --from-mts; install @osdk/maker@0.94.0 in the .mts project or make it resolvable: {}",
            String::from_utf8_lossy(&resolved.stderr).trim()
        ));
    }
    let maker_cli = String::from_utf8_lossy(&resolved.stdout).trim().to_owned();
    if maker_cli.is_empty() {
        return Err("could not locate @osdk/maker CLI path for --from-mts".to_owned());
    }
    let temp = std::env::temp_dir().join(format!("osdk-rs-gen-{}-maker.json", std::process::id()));
    let output = Command::new("node")
        .arg(maker_cli)
        .arg("-i")
        .arg(path)
        .arg("-o")
        .arg(&temp)
        .output()
        .map_err(|error| {
            format!("could not run node with the resolved @osdk/maker CLI: {error}")
        })?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "@osdk/maker failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let input = std::fs::read_to_string(&temp)
        .map_err(|error| format!("Maker did not write {}: {error}", temp.display()))?;
    if let Err(error) = std::fs::remove_file(&temp) {
        if error.kind() != std::io::ErrorKind::NotFound {
            eprintln!(
                "osdk-rs-gen: warning: could not remove temporary Maker output {}: {error}",
                temp.display()
            );
        }
    }
    let mut conversion = oac::from_maker_json(&input).map_err(|error| error.to_string())?;
    apply_filename_ontology(path, &mut conversion);
    oac::print_warnings(path, &conversion.warnings);
    oac::generate_with_warnings(&conversion, options).map_err(|error| error.to_string())
}

fn apply_filename_ontology(path: &Path, conversion: &mut oac::Conversion) {
    if !conversion.metadata.api_name.is_empty() {
        return;
    }
    let Some(filename) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let name = filename
        .strip_suffix(".maker.json")
        .or_else(|| filename.strip_suffix(".mts"))
        .or_else(|| filename.strip_suffix(".ir.json"))
        .or_else(|| filename.strip_suffix(".json"))
        .unwrap_or(filename);
    conversion.metadata.api_name = name.to_owned();
    for action in &mut conversion.metadata.action_types {
        if action.ontology_api_name.is_empty() {
            action.ontology_api_name = name.to_owned();
        }
    }
    for link in &mut conversion.metadata.link_types {
        if link.ontology_api_name.is_empty() {
            link.ontology_api_name = name.to_owned();
        }
    }
}
