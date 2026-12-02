use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use osdk_rs_gen::{CodegenOptions, format_with_rustfmt, generate_from_json, oac};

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

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mithril")
}

fn conversion_for(name: &str, maker: bool) -> oac::Conversion {
    let suffix = if maker { "maker.json" } else { "ir.json" };
    let path = fixtures().join(format!("{name}.{suffix}"));
    let input = fs::read_to_string(path).unwrap();
    if maker {
        oac::from_maker_json(&input).unwrap()
    } else {
        oac::from_mithril_ir(&input).unwrap()
    }
}

#[test]
fn mithril_ir_fixtures_are_deterministic_and_compile() {
    let names = ["admission-v1", "deferred-work-v1", "org-objects-v1"];
    let root = std::env::temp_dir().join(format!("osdk-rs-oac-compile-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    let mut modules = String::new();
    for name in names {
        let conversion = conversion_for(name, false);
        assert!(!conversion.metadata.object_types.is_empty());
        assert!(!conversion.metadata.action_types.is_empty());
        if name == "admission-v1" {
            assert_eq!(conversion.metadata.link_types.len(), 5);
            assert!(
                conversion
                    .metadata
                    .link_types
                    .iter()
                    .any(|link| link.foreign_key_property.as_deref() == Some("admissionId"))
            );
        }
        let options = CodegenOptions::default();
        let first = oac::generate_with_warnings(&conversion, &options).unwrap();
        let second = oac::generate_with_warnings(&conversion, &options).unwrap();
        assert_eq!(first, second, "{name} output is deterministic");
        let formatted = format_with_rustfmt(&first).unwrap();
        let golden_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/{name}.rs"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            fs::create_dir_all(golden_path.parent().unwrap()).unwrap();
            fs::write(&golden_path, &formatted).unwrap();
        }
        assert_eq!(
            formatted,
            fs::read_to_string(golden_path).unwrap(),
            "{name} golden output"
        );
        let module = format!("mod {};", name.replace('-', "_"));
        fs::write(
            root.join(format!("src/{}.rs", name.replace('-', "_"))),
            format!("pub mod generated {{ {formatted} }}"),
        )
        .unwrap();
        modules.push_str(&module);
        modules.push('\n');
    }
    fs::write(root.join("src/lib.rs"), modules).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!(
            r#"[package]
name="generated-mithril"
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
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("CARGO_BUILD_JOBS", "2")
        .env("CARGO_PROFILE_DEV_DEBUG", "0");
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

#[test]
fn maker_json_fixtures_match_mithril_objects_and_actions() {
    for name in ["admission-v1", "deferred-work-v1", "org-objects-v1"] {
        let ir = conversion_for(name, false);
        let maker = conversion_for(name, true);
        assert_eq!(
            ir.metadata.object_types.len(),
            maker.metadata.object_types.len(),
            "{name} objects"
        );
        assert_eq!(
            ir.metadata.action_types.len(),
            maker.metadata.action_types.len(),
            "{name} actions"
        );
        assert_eq!(
            ir.metadata.link_types.len(),
            maker.metadata.link_types.len(),
            "{name} links"
        );
        let objects = maker
            .metadata
            .object_types
            .iter()
            .map(|object| object.api_name.as_str())
            .collect::<Vec<_>>();
        assert!(objects.iter().all(|name| {
            ir.metadata
                .object_types
                .iter()
                .any(|object| object.api_name == *name)
        }));
    }
}

#[test]
fn unknown_mithril_constructs_warn_without_panicking() {
    let input = r#"{
      "schemaVersion":"mithril-osdk-ir/1",
      "ontologyId":"test",
      "objectTypes":[{"apiName":"Thing","primaryKey":"id","properties":[
        {"apiName":"id","type":"string","required":true},
        {"apiName":"future","type":"futureConstruct","required":false}
      ],"implements":["Missing"]}],
      "interfaces":[],"valueTypes":[{"apiName":"Alias","type":"integer","array":false}],
      "sharedPropertyTypes":[],"links":[{"apiName":"unknown","cardinality":"future"}],
      "actions":[{"apiName":"unknown-action","objectType":"Missing"}]
    }"#;
    let conversion = oac::from_mithril_ir(input).unwrap();
    assert!(!conversion.warnings.is_empty());
    let generated = oac::generate_with_warnings(&conversion, &CodegenOptions::default()).unwrap();
    assert!(generated.contains("// unsupported:"));
    assert!(generated.contains("pub future: Option<Value>"));
    assert!(!generated.contains("pub async fn unknown"));
}

#[test]
fn mithril_directory_cli_preserves_each_ontology_name() {
    let root = std::env::temp_dir().join(format!("osdk-rs-oac-dir-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let output = root.join("generated.rs");
    let result = Command::new(env!("CARGO_BIN_EXE_osdk-rs-gen"))
        .arg("--from-mithril-ir")
        .arg(fixtures())
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let generated = fs::read_to_string(output).unwrap();
    for ontology in [
        "https://mithril.fund/ontology/admission-v1",
        "https://mithril.fund/ontology/deferred-work-v1",
        "https://mithril.fund/ontology/org-objects-v1",
    ] {
        assert!(generated.contains(ontology), "missing {ontology}");
    }
    assert!(!generated.contains("+https://mithril.fund/ontology/"));
}

#[test]
fn maker_cli_derives_ontology_name_from_filename() {
    let root = std::env::temp_dir().join(format!("osdk-rs-maker-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let output = root.join("generated.rs");
    let result = Command::new(env!("CARGO_BIN_EXE_osdk-rs-gen"))
        .arg("--from-maker-ir")
        .arg(fixtures().join("admission-v1.maker.json"))
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let generated = fs::read_to_string(output).unwrap();
    assert!(generated.contains("\"admission-v1\""));
    assert!(generated.contains(".apply_action(\n            \"admission-v1\""));
}

#[test]
fn maker_interfaces_and_value_types_follow_maker_shapes() {
    let maker = r#"{
      "ontology": {
        "objectTypes": {
          "Widget": {"objectType": {"apiName":"Widget","primaryKeys":["id"],
            "implementsInterfaces2":[{"interfaceTypeApiName":"Named","propertiesV2":{}}],
            "propertyTypes": {
              "id":{"apiName":"id","type":{"type":"string"}},
              "name":{"apiName":"name","type":{"type":"string"}}
            }}}
        },
        "interfaceTypes": {
          "Named": {"interfaceType": {"apiName":"Named","propertiesV3":{
            "name":{"type":"interfaceDefinedPropertyType","interfaceDefinedPropertyType":{
              "apiName":"name","type":{"type":"string"}
            }}
          }}}
        },
        "sharedPropertyTypes": {
          "Label": {"sharedPropertyType":{"apiName":"Label","type":{"type":"string"}}}
        },
        "linkTypes": {}, "actionTypes": {}
      },
      "valueTypes": {"valueTypes":[{"metadata":{"apiName":"Alias"},
        "versions":[{"version":"1.0.0","baseType":{"type":"integer"}}]}]}
    }"#;
    let conversion = oac::from_maker_json(maker).unwrap();
    assert_eq!(conversion.metadata.object_types[0].implements, ["Named"]);
    assert_eq!(
        conversion.metadata.interfaces[0].properties[0].api_name,
        "name"
    );
    assert_eq!(
        conversion.metadata.shared_property_types[0].api_name,
        "Label"
    );
    assert_eq!(conversion.metadata.value_types[0].api_name, "Alias");
    let generated = oac::generate_with_warnings(&conversion, &CodegenOptions::default()).unwrap();
    assert!(generated.contains("// Value type Alias maps to i32."));
}
