use std::{fs, path::PathBuf, process::Command};

use osdk_rs_gen::{CodegenOptions, format_with_rustfmt, generate_from_json};

const FIXTURE: &str = r#"{
  "apiName": "fixture",
  "objectTypes": [
    {
      "apiName": "ExampleObject",
      "primaryKey": "id",
      "properties": [
        {"apiName":"id","dataType":{"type":"string"}},
        {"apiName":"count","dataType":{"type":"integer"}},
        {"apiName":"amount","dataType":{"type":"decimal"},"nullable":true},
        {"apiName":"tags","dataType":{"type":"array","itemType":{"type":"string"}}},
        {"apiName":"newType","dataType":{"type":"futureType"}}
      ]
    }
  ],
  "actionTypes": [
    {"apiName":"CreateExample","parameters":[{"apiName":"name","dataType":{"type":"string"},"required":true}]}
  ],
  "queryTypes": [
    {"apiName":"FindExample","parameters":[{"apiName":"term","dataType":{"type":"string"},"required":true}]}
  ]
}"#;

#[test]
fn generates_deterministic_formatted_rust() {
    let options = CodegenOptions {
        ontology_api_name: "fixture".into(),
        ..Default::default()
    };
    let first = generate_from_json(FIXTURE, &options).unwrap();
    let second = generate_from_json(FIXTURE, &options).unwrap();
    assert_eq!(first, second);
    assert!(first.contains("pub struct ExampleObjectPrimaryKey(pub String)"));
    assert!(first.contains("pub amount: Option<rust_decimal::Decimal>"));
    assert!(first.contains("pub tags: Vec<String>"));
    assert!(first.contains("Unsupported Foundry type"));
    assert!(first.contains("pub async fn apply_create_example"));
    assert!(first.contains("pub async fn query_find_example"));
    assert!(first.contains("id_eq"));
    let formatted = format_with_rustfmt(&first).unwrap();
    assert!(formatted.contains("// @generated"));
}

#[test]
fn generated_code_compiles_as_a_crate() {
    let root = std::env::temp_dir().join(format!("osdk-rs-gen-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    let options = CodegenOptions {
        ontology_api_name: "fixture".into(),
        ..Default::default()
    };
    let generated = generate_from_json(FIXTURE, &options).unwrap();
    fs::write(
        root.join("src/generated.rs"),
        format!("pub mod generated {{ {generated} }}\n"),
    )
    .unwrap();
    fs::write(root.join("src/lib.rs"), "pub mod generated;\n").unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!(
            r#"[package]
name="generated-fixture"
version="0.0.0"
edition="2024"
[dependencies]
osdk-rs={{ path = {:?} }}
rust_decimal={{ version="1", features=["serde"] }}
serde={{ version="1", features=["derive"] }}
serde_json="1"
tokio={{ version="1", features=["macros","rt"] }}
"#,
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../osdk-rs")
        ),
    )
    .unwrap();
    let mut command = Command::new("cargo");
    command
        .args(["check", "--quiet"])
        .current_dir(&root)
        .env("CARGO_TARGET_DIR", root.join("target"));
    if let Ok(cargo_home) = std::env::var("CARGO_HOME") {
        command.env("CARGO_HOME", cargo_home);
    }
    if let Ok(rustup_home) = std::env::var("RUSTUP_HOME") {
        command.env("RUSTUP_HOME", rustup_home);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
