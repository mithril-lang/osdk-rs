//! Deterministic code generation from Foundry metadata and Ontology-as-Code inputs.

#![forbid(unsafe_code)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod oac;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OntologyMetadata {
    #[serde(default)]
    pub api_name: String,
    #[serde(default)]
    pub ontology: BTreeMap<String, Value>,
    #[serde(default)]
    pub object_types: Vec<ObjectTypeMetadata>,
    #[serde(default)]
    pub action_types: Vec<ActionTypeMetadata>,
    #[serde(default)]
    pub link_types: Vec<LinkTypeMetadata>,
    #[serde(default)]
    pub interfaces: Vec<InterfaceMetadata>,
    #[serde(default)]
    pub shared_property_types: Vec<SharedPropertyMetadata>,
    #[serde(default)]
    pub value_types: Vec<ValueTypeMetadata>,
    #[serde(default)]
    pub query_types: Vec<QueryTypeMetadata>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTypeMetadata {
    pub api_name: String,
    #[serde(default)]
    pub primary_key: Option<String>,
    #[serde(default)]
    pub properties: Vec<PropertyMetadata>,
    #[serde(default)]
    pub implements: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyMetadata {
    pub api_name: String,
    #[serde(default)]
    pub data_type: Option<DataTypeMetadata>,
    #[serde(default)]
    pub nullable: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTypeMetadata {
    #[serde(rename = "type", default)]
    pub type_name: String,
    #[serde(default)]
    pub item_type: Option<Box<DataTypeMetadata>>,
    #[serde(default)]
    pub fields: Vec<StructFieldMetadata>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructFieldMetadata {
    pub api_name: String,
    #[serde(default)]
    pub data_type: Option<DataTypeMetadata>,
    #[serde(default)]
    pub nullable: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionTypeMetadata {
    pub api_name: String,
    #[serde(default)]
    pub parameters: Vec<ParameterMetadata>,
    #[serde(default)]
    pub ontology_api_name: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryTypeMetadata {
    pub api_name: String,
    #[serde(default)]
    pub parameters: Vec<ParameterMetadata>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkTypeMetadata {
    pub api_name: String,
    #[serde(default)]
    pub ontology_api_name: String,
    #[serde(default)]
    pub source_type: String,
    #[serde(default)]
    pub target_type: String,
    #[serde(default)]
    pub source_direction: String,
    #[serde(default)]
    pub target_direction: String,
    #[serde(default)]
    pub cardinality: String,
    #[serde(default)]
    pub foreign_key_property: Option<String>,
    #[serde(default)]
    pub foreign_key_object: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceMetadata {
    pub api_name: String,
    #[serde(default)]
    pub properties: Vec<PropertyMetadata>,
    #[serde(default)]
    pub extends: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedPropertyMetadata {
    pub api_name: String,
    #[serde(default)]
    pub data_type: Option<DataTypeMetadata>,
    #[serde(default)]
    pub nullable: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueTypeMetadata {
    pub api_name: String,
    #[serde(default)]
    pub data_type: Option<DataTypeMetadata>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterMetadata {
    pub api_name: String,
    #[serde(default)]
    pub data_type: Option<DataTypeMetadata>,
    #[serde(default)]
    pub required: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodegenOptions {
    pub ontology_api_name: String,
    #[serde(default)]
    pub object_types: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub queries: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read metadata: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid metadata JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("metadata names must be valid Rust identifiers: {0}")]
    InvalidIdentifier(String),
    #[error("unknown filter name: {0}")]
    UnknownFilter(String),
    #[error("invalid Ontology-as-Code input: {0}")]
    Oac(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn generate(metadata: &OntologyMetadata, options: &CodegenOptions) -> Result<String> {
    let object_filter = normalize_filter(&options.object_types)?;
    let action_filter = normalize_filter(&options.actions)?;
    let query_filter = normalize_filter(&options.queries)?;

    let mut output = String::from(
        "// @generated by osdk-rs-gen. Do not edit by hand.\n\
         #![allow(clippy::all)]\n\
         use std::collections::BTreeMap;\n\
         use osdk_rs::{Action, OntologyObject, Query, Value, WhereClause};\n\n",
    );

    let ontology_name = if options.ontology_api_name.is_empty() {
        metadata.api_name.as_str()
    } else {
        options.ontology_api_name.as_str()
    };
    writeln!(
        output,
        "pub const ONTOLOGY_API_NAME: &str = {};",
        rust_string(ontology_name)
    )
    .expect("writing to String cannot fail");

    let filtered_objects = metadata
        .object_types
        .iter()
        .filter(|object| object_filter.is_empty() || object_filter.contains(&object.api_name));
    let mut generated_names = BTreeMap::new();
    for object in filtered_objects {
        let generated_name = model_type_name(&object.api_name);
        if let Some(existing) = generated_names.insert(generated_name.clone(), &object.api_name) {
            return Err(Error::Oac(format!(
                "object types {existing} and {} both map to Rust type {generated_name}",
                object.api_name
            )));
        }
    }

    let mut object_types = metadata.object_types.iter().collect::<Vec<_>>();
    object_types.sort_by(|left, right| {
        model_type_name(&left.api_name).cmp(&model_type_name(&right.api_name))
    });
    for object in object_types {
        if !object_filter.is_empty() && !object_filter.contains(&object.api_name) {
            continue;
        }
        generate_object_type(&mut output, object)?;
    }

    let mut links = metadata.link_types.iter().collect::<Vec<_>>();
    links.sort_by(|left, right| left.api_name.cmp(&right.api_name));
    for link in links {
        if !object_filter.is_empty()
            && !object_filter.contains(&link.source_type)
            && !object_filter.contains(&link.target_type)
        {
            continue;
        }
        let ontology = if link.ontology_api_name.is_empty() {
            ontology_name
        } else {
            &link.ontology_api_name
        };
        generate_link(&mut output, ontology, link)?;
    }

    let mut actions = metadata.action_types.iter().collect::<Vec<_>>();
    actions.sort_by(|left, right| left.api_name.cmp(&right.api_name));
    for action in actions {
        if !action_filter.is_empty() && !action_filter.contains(&action.api_name) {
            continue;
        }
        let ontology = if action.ontology_api_name.is_empty() {
            ontology_name
        } else {
            &action.ontology_api_name
        };
        generate_action(&mut output, ontology, action)?;
    }

    let mut queries = metadata.query_types.iter().collect::<Vec<_>>();
    queries.sort_by(|left, right| left.api_name.cmp(&right.api_name));
    for query in queries {
        if !query_filter.is_empty() && !query_filter.contains(&query.api_name) {
            continue;
        }
        generate_query(&mut output, ontology_name, query)?;
    }

    Ok(output)
}

pub fn generate_from_json(input: &str, options: &CodegenOptions) -> Result<String> {
    let metadata: OntologyMetadata = serde_json::from_str(input)?;
    generate(&metadata, options)
}

pub fn format_with_rustfmt(source: &str) -> Result<String> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .expect("rustfmt stdin is piped")
        .write_all(source.as_bytes())?;
    let result = child.wait_with_output()?;
    if !result.status.success() {
        return Err(Error::Io(std::io::Error::other(
            String::from_utf8_lossy(&result.stderr).into_owned(),
        )));
    }
    String::from_utf8(result.stdout)
        .map_err(|error| Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error)))
}

/// Formats source deterministically with `rustfmt`.
pub fn format_source(source: &str) -> Result<String> {
    format_with_rustfmt(source)
}

pub fn write_module(output: &Path, source: &str) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output, source)?;
    Ok(())
}

fn normalize_filter(names: &[String]) -> Result<BTreeSet<String>> {
    if let Some(name) = names.iter().find(|name| name.is_empty()) {
        return Err(Error::InvalidIdentifier(name.clone()));
    }
    Ok(names.iter().cloned().collect())
}

fn generate_object_type(output: &mut String, object: &ObjectTypeMetadata) -> Result<()> {
    let generated_type_name = model_type_name(&object.api_name);
    let primary_key = object.primary_key.as_deref().unwrap_or("primaryKey");
    let primary_property = object
        .properties
        .iter()
        .find(|property| property.api_name == primary_key);
    let primary_type = primary_property
        .and_then(|property| property.data_type.as_ref())
        .map(type_name)
        .unwrap_or_else(|| "String".to_owned());

    writeln!(
        output,
        "#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]"
    )
    .expect("writing to String cannot fail");
    writeln!(output, "#[serde(transparent)]").expect("writing to String cannot fail");
    writeln!(
        output,
        "pub struct {generated_type_name}PrimaryKey(pub {primary_type});\n"
    )
    .expect("writing to String cannot fail");

    writeln!(
        output,
        "#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]"
    )
    .expect("writing to String cannot fail");
    writeln!(output, "pub struct {generated_type_name} {{").expect("writing to String cannot fail");
    let mut properties = object.properties.iter().collect::<Vec<_>>();
    properties.sort_by(|left, right| left.api_name.cmp(&right.api_name));
    for property in properties {
        if property
            .data_type
            .as_ref()
            .is_some_and(|data_type| !known_data_type(data_type))
        {
            writeln!(
                output,
                "    // Unsupported Foundry type is represented as serde_json::Value."
            )
            .expect("writing to String cannot fail");
        }
        let field_type = if property.api_name == primary_key {
            format!("{generated_type_name}PrimaryKey")
        } else {
            property_type(property)
        };
        writeln!(
            output,
            "    #[serde(rename = {})]\n    pub {}: {},",
            rust_string(&property.api_name),
            rust_identifier(&snake_case(&property.api_name)),
            field_type
        )
        .expect("writing to String cannot fail");
    }
    output.push_str("}\n\n");

    writeln!(output, "impl OntologyObject for {generated_type_name} {{")
        .expect("writing to String cannot fail");
    writeln!(
        output,
        "    const API_NAME: &'static str = {};",
        rust_string(&object.api_name)
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "    type PrimaryKey = {}PrimaryKey;",
        generated_type_name
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "    fn primary_key(&self) -> &Self::PrimaryKey {{ &self.{} }}",
        rust_identifier(&snake_case(primary_key))
    )
    .expect("writing to String cannot fail");
    output.push_str("}\n\n");

    writeln!(output, "pub struct {generated_type_name}Where;")
        .expect("writing to String cannot fail");
    writeln!(output, "impl {generated_type_name}Where {{").expect("writing to String cannot fail");
    for property in &object.properties {
        let name = rust_identifier(&snake_case(&property.api_name));
        let api_name = rust_string(&property.api_name);
        for operation in ["eq", "gt", "lt", "gte", "lte", "contains", "starts_with"] {
            writeln!(
                output,
                "    pub fn {name}_{operation}(value: impl Into<Value>) -> WhereClause {{ WhereClause::{operation}({api_name}, value) }}"
            )
            .expect("writing to String cannot fail");
        }
        writeln!(
            output,
            "    pub fn {name}_is_null() -> WhereClause {{ WhereClause::is_null({api_name}) }}"
        )
        .expect("writing to String cannot fail");
        writeln!(
            output,
            "    pub fn {name}_contains_any_term(terms: Vec<String>) -> WhereClause {{ WhereClause::contains_any_term({api_name}, terms) }}"
        )
        .expect("writing to String cannot fail");
        writeln!(
            output,
            "    pub fn {name}_contains_all_terms(terms: Vec<String>) -> WhereClause {{ WhereClause::contains_all_terms({api_name}, terms) }}"
        )
        .expect("writing to String cannot fail");
    }
    output.push_str("}\n\n");
    Ok(())
}

fn generate_action(output: &mut String, ontology: &str, action: &ActionTypeMetadata) -> Result<()> {
    let type_name = model_type_name(&action.api_name);
    generate_parameters(output, &format!("{type_name}Params"), &action.parameters)?;
    writeln!(output, "impl Action for {type_name}Params {{")
        .expect("writing to String cannot fail");
    writeln!(
        output,
        "    const API_NAME: &'static str = {};",
        rust_string(&action.api_name)
    )
    .expect("writing to String cannot fail");
    output.push_str("    fn parameters(&self) -> BTreeMap<String, Value> {\n        serde_json::to_value(self).expect(\"action parameters serialize\").as_object().expect(\"action params object\").clone().into_iter().collect()\n    }\n}\n\n");
    writeln!(
        output,
        "pub async fn apply_{}<T: serde::de::DeserializeOwned>(client: &osdk_rs::FoundryClient, params: &{type_name}Params) -> osdk_rs::Result<T> {{",
        snake_case(&action.api_name)
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "    client.apply_action({}, {type_name}Params::API_NAME, params.parameters()).await",
        rust_string(ontology)
    )
    .expect("writing to String cannot fail");
    output.push_str("}\n\n");
    Ok(())
}

fn generate_link(output: &mut String, ontology: &str, link: &LinkTypeMetadata) -> Result<()> {
    let function_name = rust_identifier(&snake_case(&link.api_name));
    let target_type = model_type_name(&link.target_type);
    writeln!(
        output,
        "/// Load `{}` links from `{}` to `{}`.",
        link.api_name, link.source_type, link.target_type
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "pub async fn {function_name}(client: &osdk_rs::FoundryClient, primary_key: &str, pagination: osdk_rs::Pagination) -> osdk_rs::Result<osdk_rs::Page<{target_type}>> {{"
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "    client.list_linked_objects({}, {}, primary_key, {}, pagination).await",
        rust_string(ontology),
        rust_string(&link.source_type),
        rust_string(&link.api_name)
    )
    .expect("writing to String cannot fail");
    output.push_str("}\n\n");
    Ok(())
}

fn generate_query(output: &mut String, ontology: &str, query: &QueryTypeMetadata) -> Result<()> {
    let type_name = model_type_name(&query.api_name);
    generate_parameters(output, &format!("{type_name}Params"), &query.parameters)?;
    writeln!(output, "impl Query for {type_name}Params {{").expect("writing to String cannot fail");
    writeln!(
        output,
        "    const API_NAME: &'static str = {};",
        rust_string(&query.api_name)
    )
    .expect("writing to String cannot fail");
    output.push_str("    fn parameters(&self) -> BTreeMap<String, Value> {\n        serde_json::to_value(self).expect(\"query parameters serialize\").as_object().expect(\"query params object\").clone().into_iter().collect()\n    }\n}\n\n");
    writeln!(
        output,
        "pub async fn query_{}<T: serde::de::DeserializeOwned>(client: &osdk_rs::FoundryClient, params: &{type_name}Params) -> osdk_rs::Result<T> {{",
        snake_case(&query.api_name)
    )
    .expect("writing to String cannot fail");
    writeln!(
        output,
        "    client.execute_query({}, {type_name}Params::API_NAME, params.parameters()).await",
        rust_string(ontology)
    )
    .expect("writing to String cannot fail");
    output.push_str("}\n\n");
    Ok(())
}

fn generate_parameters(
    output: &mut String,
    type_name: &str,
    parameters: &[ParameterMetadata],
) -> Result<()> {
    writeln!(
        output,
        "#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]"
    )
    .expect("writing to String cannot fail");
    writeln!(output, "pub struct {type_name} {{").expect("writing to String cannot fail");
    let mut parameters = parameters.iter().collect::<Vec<_>>();
    parameters.sort_by(|left, right| left.api_name.cmp(&right.api_name));
    for parameter in parameters {
        writeln!(
            output,
            "    #[serde(rename = {})]\n    pub {}: {},",
            rust_string(&parameter.api_name),
            rust_identifier(&snake_case(&parameter.api_name)),
            data_type(parameter.data_type.as_ref(), !parameter.required)
        )
        .expect("writing to String cannot fail");
    }
    output.push_str("}\n\n");
    Ok(())
}

fn property_type(property: &PropertyMetadata) -> String {
    data_type(property.data_type.as_ref(), property.nullable)
}

fn data_type(data_type: Option<&DataTypeMetadata>, nullable: bool) -> String {
    let value = data_type
        .map(type_name)
        .unwrap_or_else(|| "Value".to_owned());
    if nullable {
        format!("Option<{value}>")
    } else {
        value
    }
}

pub fn type_name(data_type: &DataTypeMetadata) -> String {
    match data_type.type_name.as_str() {
        "string" | "date" | "timestamp" | "geohash" => "String".to_owned(),
        "integer" => "i32".to_owned(),
        "long" => "i64".to_owned(),
        "double" | "float" => "f64".to_owned(),
        "boolean" => "bool".to_owned(),
        "decimal" => "rust_decimal::Decimal".to_owned(),
        "geopoint" => "Value".to_owned(),
        "geoshape" => "Value".to_owned(),
        "attachment" => "String".to_owned(),
        "array" | "list" => format!(
            "Vec<{}>",
            data_type
                .item_type
                .as_deref()
                .map(type_name)
                .unwrap_or_else(|| "Value".to_owned())
        ),
        "struct" => "BTreeMap<String, Value>".to_owned(),
        _ => "Value".to_owned(),
    }
}

fn known_data_type(data_type: &DataTypeMetadata) -> bool {
    matches!(
        data_type.type_name.as_str(),
        "string"
            | "date"
            | "timestamp"
            | "geohash"
            | "integer"
            | "long"
            | "double"
            | "float"
            | "boolean"
            | "decimal"
            | "geopoint"
            | "geoshape"
            | "attachment"
            | "array"
            | "list"
            | "struct"
    )
}

pub(crate) fn model_type_name(value: &str) -> String {
    let name = pascal_case(value);
    if name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
    {
        name
    } else {
        format!("Type{name}")
    }
}

fn pascal_case(value: &str) -> String {
    value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn snake_case(value: &str) -> String {
    let mut output = String::new();
    let mut needs_separator = false;
    for (index, character) in value.chars().enumerate() {
        if !character.is_ascii_alphanumeric() {
            if !output.is_empty() {
                needs_separator = true;
            }
            continue;
        }
        if (character.is_ascii_uppercase() && index > 0 || needs_separator)
            && !output.ends_with('_')
        {
            output.push('_');
        }
        needs_separator = false;
        output.push(character.to_ascii_lowercase());
    }
    output
}

fn rust_identifier(value: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
        "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
        "gen",
    ];
    if KEYWORDS.contains(&value) {
        format!("r#{value}")
    } else {
        value.to_owned()
    }
}

fn rust_string(value: &str) -> String {
    serde_json::to_string(value).expect("strings serialize")
}
