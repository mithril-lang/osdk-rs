//! Normalization for Ontology-as-Code Maker JSON and Mithril canonical IR.

use std::{collections::BTreeMap, fmt::Write as _, path::Path};

use serde_json::Value;

use crate::{
    ActionTypeMetadata, DataTypeMetadata, Error, InterfaceMetadata, LinkTypeMetadata,
    ObjectTypeMetadata, OntologyMetadata, ParameterMetadata, PropertyMetadata, Result,
    SharedPropertyMetadata, ValueTypeMetadata,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Warning {
    pub pointer: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Conversion {
    pub metadata: OntologyMetadata,
    pub warnings: Vec<Warning>,
}

pub fn from_maker_json(input: &str) -> Result<Conversion> {
    let root: Value = serde_json::from_str(input)?;
    let mut conversion = Conversion {
        metadata: OntologyMetadata::default(),
        warnings: Vec::new(),
    };

    let ontology = root
        .get("ontology")
        .or_else(|| root.get("importedOntology"))
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Oac("Maker JSON has no ontology object".to_owned()))?;
    conversion.metadata.api_name = maker_api_name(&root).unwrap_or_default();
    let ontology_api_name = conversion.metadata.api_name.clone();

    for (key, entry) in sorted_entries(ontology.get("objectTypes")) {
        match maker_object(key, entry, &mut conversion.warnings) {
            Ok(object) => conversion.metadata.object_types.push(object),
            Err(message) => conversion.warn("objectTypes", key, message),
        }
    }
    for (key, entry) in sorted_entries(ontology.get("actionTypes")) {
        match maker_action(key, entry, &mut conversion.warnings) {
            Ok(mut action) => {
                action.ontology_api_name = ontology_api_name.clone();
                conversion.metadata.action_types.push(action);
            }
            Err(message) => conversion.warn("actionTypes", key, message),
        }
    }
    for (key, entry) in sorted_entries(ontology.get("linkTypes")) {
        match maker_link(key, entry, &mut conversion.warnings) {
            Ok(mut link) => {
                link.ontology_api_name = ontology_api_name.clone();
                conversion.metadata.link_types.push(link);
            }
            Err(message) => conversion.warn("linkTypes", key, message),
        }
    }
    for (key, entry) in sorted_entries(ontology.get("interfaceTypes")) {
        match maker_interface(key, entry, &mut conversion.warnings) {
            Ok(interface) => conversion.metadata.interfaces.push(interface),
            Err(message) => conversion.warn("interfaceTypes", key, message),
        }
    }
    for (key, entry) in sorted_entries(ontology.get("sharedPropertyTypes")) {
        match maker_shared_property(key, entry) {
            Ok(property) => conversion.metadata.shared_property_types.push(property),
            Err(message) => conversion.warn("sharedPropertyTypes", key, message),
        }
    }
    for value_type in root
        .get("valueTypes")
        .and_then(|value| value.get("valueTypes"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match maker_value_type("", value_type) {
            Ok(value_type) => conversion.metadata.value_types.push(value_type),
            Err(message) => conversion.warn("valueTypes", "", message),
        }
    }
    Ok(conversion)
}

pub fn from_mithril_ir(input: &str) -> Result<Conversion> {
    let root: Value = serde_json::from_str(input)?;
    if root.get("schemaVersion").and_then(Value::as_str) != Some("mithril-osdk-ir/1") {
        return Err(Error::Oac(
            "unsupported Mithril IR schema version, expected mithril-osdk-ir/1".to_owned(),
        ));
    }
    let mut conversion = Conversion {
        metadata: OntologyMetadata {
            api_name: root
                .get("ontologyId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            ..OntologyMetadata::default()
        },
        warnings: Vec::new(),
    };
    let shared = collect_shared(&root, &mut conversion.warnings);
    let values = collect_values(&root, &mut conversion.warnings);
    let interfaces = collect_interfaces(&root, &shared, &mut conversion.warnings);
    conversion.metadata.interfaces = interfaces
        .iter()
        .map(|(api_name, properties)| InterfaceMetadata {
            api_name: api_name.clone(),
            properties: properties
                .iter()
                .map(|property| PropertyMetadata {
                    api_name: property.api_name.clone(),
                    data_type: Some(scalar_data_type(&property.type_name, property.array)),
                    nullable: !property.required,
                    extra: BTreeMap::new(),
                })
                .collect(),
            extends: Vec::new(),
            extra: BTreeMap::new(),
        })
        .collect();
    conversion.metadata.shared_property_types = shared
        .iter()
        .map(|(api_name, property)| SharedPropertyMetadata {
            api_name: api_name.clone(),
            data_type: Some(scalar_data_type(&property.type_name, property.array)),
            nullable: true,
            extra: BTreeMap::new(),
        })
        .collect();
    conversion.metadata.value_types = values
        .iter()
        .map(|(api_name, value)| ValueTypeMetadata {
            api_name: api_name.clone(),
            data_type: Some(scalar_data_type(&value.type_name, value.array)),
            extra: BTreeMap::new(),
        })
        .collect();

    let mut objects = BTreeMap::new();
    for (index, object) in array(&root, "objectTypes").iter().enumerate() {
        let key = index.to_string();
        match ir_object(
            object,
            &shared,
            &values,
            &interfaces,
            &mut conversion.warnings,
        ) {
            Ok(object) => {
                if objects.insert(object.api_name.clone(), object).is_some() {
                    conversion.warn(
                        "objectTypes",
                        &key,
                        "duplicate object apiName was ignored".to_owned(),
                    );
                }
            }
            Err(message) => conversion.warn("objectTypes", &key, message),
        }
    }
    conversion.metadata.object_types = objects.into_values().collect();

    let mut generated_names = BTreeMap::<String, String>::new();
    for index in 0..conversion.metadata.object_types.len() {
        let api_name = conversion.metadata.object_types[index].api_name.clone();
        let generated_name = crate::model_type_name(&api_name);
        if let std::collections::btree_map::Entry::Vacant(entry) =
            generated_names.entry(generated_name.clone())
        {
            entry.insert(api_name.clone());
        } else {
            conversion.warnings.push(Warning {
                pointer: format!("/objectTypes/{api_name}"),
                message: format!(
                    "object type maps to Rust type {generated_name}, which is already used; it was ignored"
                ),
            });
        }
    }
    conversion.metadata.object_types.retain(|object| {
        generated_names.get(&crate::model_type_name(&object.api_name)) == Some(&object.api_name)
    });

    for (index, action) in array(&root, "actions").iter().enumerate() {
        match ir_action(
            action,
            &conversion.metadata.object_types,
            &values,
            &conversion.metadata.api_name,
            &mut conversion.warnings,
        ) {
            Ok(action) => conversion.metadata.action_types.push(action),
            Err(message) => conversion.warn("actions", &index.to_string(), message),
        }
    }
    for (index, link) in array(&root, "links").iter().enumerate() {
        match ir_link(link, &conversion.metadata.api_name) {
            Ok(link) => conversion.metadata.link_types.push(link),
            Err(message) => conversion.warn("links", &index.to_string(), message),
        }
    }
    Ok(conversion)
}

impl Conversion {
    fn warn(&mut self, section: &str, key: &str, message: String) {
        self.warnings.push(Warning {
            pointer: format!("/{section}/{key}"),
            message,
        });
    }
}

fn maker_api_name(root: &Value) -> Option<String> {
    root.get("ontology")
        .and_then(|value| value.get("apiName"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn maker_object(
    key: &str,
    entry: &Value,
    warnings: &mut Vec<Warning>,
) -> std::result::Result<ObjectTypeMetadata, String> {
    let object = entry.get("objectType").ok_or("entry has no objectType")?;
    let name = string_at(object, "apiName").unwrap_or(key).to_owned();
    let primary_key = object
        .get("primaryKeys")
        .and_then(Value::as_array)
        .and_then(|keys| keys.first())
        .and_then(Value::as_str)
        .map(str::to_owned);
    if object
        .get("primaryKeys")
        .and_then(Value::as_array)
        .is_some_and(|keys| keys.len() > 1)
    {
        warnings.push(Warning {
            pointer: format!("/objectTypes/{key}/primaryKeys"),
            message: "composite primary keys use the first property and warn".to_owned(),
        });
    }
    let mut properties = Vec::new();
    for (property_name, property) in sorted_entries(object.get("propertyTypes")) {
        let (type_name, item_type) = maker_type(property.get("type").unwrap_or(&Value::Null));
        let mut data_type = DataTypeMetadata {
            type_name: type_name.to_owned(),
            ..DataTypeMetadata::default()
        };
        data_type.item_type = item_type.map(Box::new);
        if type_name == "unknown" {
            warnings.push(Warning {
                pointer: format!("/objectTypes/{key}/propertyTypes/{property_name}"),
                message: "unknown Maker property type is represented as serde_json::Value"
                    .to_owned(),
            });
        }
        properties.push(PropertyMetadata {
            api_name: string_at(property, "apiName")
                .unwrap_or(property_name)
                .to_owned(),
            data_type: Some(data_type),
            nullable: Some(property_name) != primary_key.as_deref(),
            extra: BTreeMap::new(),
        });
    }
    Ok(ObjectTypeMetadata {
        api_name: name,
        primary_key,
        properties,
        implements: object
            .get("implementsInterfaces2")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|interface| string_at(interface, "interfaceTypeApiName"))
            .map(str::to_owned)
            .collect(),
        extra: BTreeMap::new(),
    })
}

fn maker_link(
    key: &str,
    entry: &Value,
    _warnings: &mut Vec<Warning>,
) -> std::result::Result<LinkTypeMetadata, String> {
    let link = entry.get("linkType").ok_or("entry has no linkType")?;
    let definition = link.get("definition").ok_or("linkType has no definition")?;
    let kind = string_at(definition, "type").ok_or("linkType definition has no type")?;
    let value = definition
        .get(kind)
        .ok_or("linkType definition has no details")?;
    let (
        source_type,
        target_type,
        source_direction,
        target_direction,
        cardinality,
        foreign_key_property,
    ) = match kind {
        "oneToMany" => {
            let mapping = value
                .get("oneSidePrimaryKeyToManySidePropertyMapping")
                .and_then(Value::as_array)
                .and_then(|items| items.first());
            let foreign_key_property = mapping
                .and_then(|item| item.get("to"))
                .and_then(|item| string_at(item, "apiName"))
                .map(str::to_owned);
            (
                string_at(value, "objectTypeRidOneSide")
                    .unwrap_or_default()
                    .to_owned(),
                string_at(value, "objectTypeRidManySide")
                    .unwrap_or_default()
                    .to_owned(),
                value
                    .get("oneToManyLinkMetadata")
                    .and_then(|m| string_at(m, "apiName"))
                    .unwrap_or_default()
                    .to_owned(),
                value
                    .get("manyToOneLinkMetadata")
                    .and_then(|m| string_at(m, "apiName"))
                    .unwrap_or_default()
                    .to_owned(),
                "one-to-many".to_owned(),
                foreign_key_property,
            )
        }
        _ => (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            kind.to_owned(),
            None,
        ),
    };
    Ok(LinkTypeMetadata {
        api_name: string_at(link, "id").unwrap_or(key).to_owned(),
        ontology_api_name: String::new(),
        source_type,
        target_type,
        source_direction,
        target_direction,
        cardinality,
        foreign_key_property,
        foreign_key_object: None,
        extra: BTreeMap::new(),
    })
}

fn maker_interface(
    key: &str,
    entry: &Value,
    warnings: &mut Vec<Warning>,
) -> std::result::Result<InterfaceMetadata, String> {
    let interface = entry
        .get("interfaceType")
        .ok_or("entry has no interfaceType")?;
    let name = string_at(interface, "apiName").unwrap_or(key).to_owned();
    let properties = interface
        .get("propertiesV3")
        .or_else(|| interface.get("propertiesV2"))
        .or_else(|| interface.get("properties"))
        .and_then(Value::as_object)
        .map(|values| {
            values.iter().map(|(property_name, property)| {
                let property = property
                    .get("interfaceDefinedPropertyType")
                    .or_else(|| property.get("interfaceSharedPropertyType"))
                    .or_else(|| property.get("valueType"))
                    .unwrap_or(property);
                let (type_name, item_type) = maker_type(property.get("type").unwrap_or(&Value::Null));
                if type_name == "unknown" {
                    warnings.push(Warning {
                        pointer: format!("/interfaceTypes/{key}/properties/{property_name}"),
                        message: "unknown Maker interface property type is represented as serde_json::Value".to_owned(),
                    });
                }
                let mut data_type = DataTypeMetadata { type_name: type_name.to_owned(), ..DataTypeMetadata::default() };
                data_type.item_type = item_type.map(Box::new);
                PropertyMetadata {
                    api_name: string_at(property, "apiName").unwrap_or(property_name).to_owned(),
                    data_type: Some(data_type),
                    nullable: true,
                    extra: BTreeMap::new(),
                }
            }).collect()
        })
        .unwrap_or_default();
    Ok(InterfaceMetadata {
        api_name: name,
        properties,
        extends: Vec::new(),
        extra: BTreeMap::new(),
    })
}

fn maker_shared_property(
    key: &str,
    entry: &Value,
) -> std::result::Result<SharedPropertyMetadata, String> {
    let property = entry.get("sharedPropertyType").unwrap_or(entry);
    let (type_name, item_type) = maker_type(property.get("type").unwrap_or(&Value::Null));
    let mut data_type = DataTypeMetadata {
        type_name: type_name.to_owned(),
        ..DataTypeMetadata::default()
    };
    data_type.item_type = item_type.map(Box::new);
    Ok(SharedPropertyMetadata {
        api_name: string_at(property, "apiName").unwrap_or(key).to_owned(),
        data_type: Some(data_type),
        nullable: true,
        extra: BTreeMap::new(),
    })
}

fn maker_value_type(key: &str, entry: &Value) -> std::result::Result<ValueTypeMetadata, String> {
    let value = entry.get("valueType").unwrap_or(entry);
    let metadata = value.get("metadata").unwrap_or(value);
    let base = value
        .get("versions")
        .and_then(Value::as_array)
        .and_then(|versions| versions.first())
        .and_then(|version| version.get("baseType"))
        .or_else(|| metadata.get("baseType"))
        .or_else(|| metadata.get("type"))
        .unwrap_or(&Value::Null);
    let (type_name, item_type) = maker_type(base);
    let mut data_type = DataTypeMetadata {
        type_name: type_name.to_owned(),
        ..DataTypeMetadata::default()
    };
    data_type.item_type = item_type.map(Box::new);
    Ok(ValueTypeMetadata {
        api_name: string_at(metadata, "apiName").unwrap_or(key).to_owned(),
        data_type: Some(data_type),
        extra: BTreeMap::new(),
    })
}

fn maker_action(
    key: &str,
    entry: &Value,
    warnings: &mut Vec<Warning>,
) -> std::result::Result<ActionTypeMetadata, String> {
    let action = entry.get("actionType").ok_or("entry has no actionType")?;
    let metadata = action.get("metadata").ok_or("entry has no metadata")?;
    let name = string_at(metadata, "apiName").unwrap_or(key).to_owned();
    let mut parameters = Vec::new();
    for (parameter_name, parameter) in sorted_entries(metadata.get("parameters")) {
        let (type_name, item_type) = maker_type(parameter.get("type").unwrap_or(&Value::Null));
        if type_name == "unknown" {
            warnings.push(Warning {
                pointer: format!("/actionTypes/{key}/parameters/{parameter_name}"),
                message: "unknown Maker parameter type is represented as serde_json::Value"
                    .to_owned(),
            });
        }
        let mut data_type = DataTypeMetadata {
            type_name: type_name.to_owned(),
            ..DataTypeMetadata::default()
        };
        data_type.item_type = item_type.map(Box::new);
        parameters.push(ParameterMetadata {
            api_name: string_at(parameter, "id")
                .unwrap_or(parameter_name)
                .to_owned(),
            data_type: Some(data_type),
            required: true,
        });
    }
    Ok(ActionTypeMetadata {
        api_name: camel_case(&name),
        ontology_api_name: String::new(),
        parameters,
        extra: BTreeMap::new(),
    })
}

fn maker_type(value: &Value) -> (&'static str, Option<DataTypeMetadata>) {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    match kind {
        "string" => ("string", None),
        "integer" => ("integer", None),
        "long" => ("long", None),
        "decimal" => ("decimal", None),
        "double" => ("double", None),
        "boolean" => ("boolean", None),
        "date" => ("date", None),
        "timestamp" => ("timestamp", None),
        "geopoint" => ("geopoint", None),
        "geoshape" => ("geoshape", None),
        "attachment" => ("attachment", None),
        "array" => {
            let item = value
                .get("array")
                .and_then(|value| value.get("items"))
                .map(|item| {
                    let (type_name, nested) = maker_type(item);
                    let mut data_type = DataTypeMetadata {
                        type_name: type_name.to_owned(),
                        ..DataTypeMetadata::default()
                    };
                    data_type.item_type = nested.map(Box::new);
                    data_type
                })
                .unwrap_or_default();
            ("array", Some(item))
        }
        "map" | "struct" => ("struct", None),
        _ if kind.contains("reference") || kind.contains("object") => ("object", None),
        _ => ("unknown", None),
    }
}

#[derive(Clone)]
struct IrShared {
    type_name: String,
    array: bool,
    value_type: Option<String>,
}

#[derive(Clone)]
struct IrValue {
    type_name: String,
    array: bool,
}

#[derive(Clone)]
struct IrInterfaceProperty {
    api_name: String,
    type_name: String,
    array: bool,
    required: bool,
}

fn collect_shared(root: &Value, warnings: &mut Vec<Warning>) -> BTreeMap<String, IrShared> {
    let mut result = BTreeMap::new();
    for (index, value) in array(root, "sharedPropertyTypes").iter().enumerate() {
        let Some(name) = string_at(value, "apiName") else {
            warnings.push(Warning {
                pointer: format!("/sharedPropertyTypes/{index}"),
                message: "shared property has no apiName and was ignored".to_owned(),
            });
            continue;
        };
        result.insert(
            name.to_owned(),
            IrShared {
                type_name: string_at(value, "type").unwrap_or("unknown").to_owned(),
                array: bool_at(value, "array"),
                value_type: string_at(value, "valueType").map(str::to_owned),
            },
        );
    }
    result
}

fn collect_values(root: &Value, warnings: &mut Vec<Warning>) -> BTreeMap<String, IrValue> {
    let mut result = BTreeMap::new();
    for (index, value) in array(root, "valueTypes").iter().enumerate() {
        let Some(name) = string_at(value, "apiName") else {
            warnings.push(Warning {
                pointer: format!("/valueTypes/{index}"),
                message: "value type has no apiName and was ignored".to_owned(),
            });
            continue;
        };
        result.insert(
            name.to_owned(),
            IrValue {
                type_name: string_at(value, "type").unwrap_or("unknown").to_owned(),
                array: bool_at(value, "array"),
            },
        );
    }
    result
}

fn collect_interfaces(
    root: &Value,
    shared: &BTreeMap<String, IrShared>,
    _warnings: &mut Vec<Warning>,
) -> BTreeMap<String, Vec<IrInterfaceProperty>> {
    let mut result = BTreeMap::new();
    for value in array(root, "interfaces") {
        let Some(name) = string_at(value, "apiName") else {
            continue;
        };
        let properties = array(value, "properties")
            .iter()
            .filter_map(|property| {
                let api_name = string_at(property, "apiName")?;
                let shared_name = string_at(property, "sharedPropertyType");
                let shared_value = shared_name.and_then(|name| shared.get(name));
                Some(IrInterfaceProperty {
                    api_name: api_name.to_owned(),
                    type_name: string_at(property, "type")
                        .or_else(|| shared_value.map(|value| value.type_name.as_str()))
                        .unwrap_or("unknown")
                        .to_owned(),
                    array: bool_at(property, "array")
                        || shared_value.is_some_and(|value| value.array),
                    required: bool_at(property, "required"),
                })
            })
            .collect();
        result.insert(name.to_owned(), properties);
    }
    result
}

fn ir_object(
    object: &Value,
    shared: &BTreeMap<String, IrShared>,
    values: &BTreeMap<String, IrValue>,
    interfaces: &BTreeMap<String, Vec<IrInterfaceProperty>>,
    warnings: &mut Vec<Warning>,
) -> std::result::Result<ObjectTypeMetadata, String> {
    let api_name = string_at(object, "apiName")
        .ok_or("object has no apiName")?
        .to_owned();
    let primary_key = string_at(object, "primaryKey").map(str::to_owned);
    let mut properties = BTreeMap::new();
    for (index, property) in array(object, "properties").iter().enumerate() {
        let Some(name) = string_at(property, "apiName") else {
            warnings.push(Warning {
                pointer: format!("/objectTypes/{api_name}/properties/{index}"),
                message: "property has no apiName and was ignored".to_owned(),
            });
            continue;
        };
        let data_type = ir_data_type(property, shared, values);
        let required = bool_at(property, "required") || Some(name) == primary_key.as_deref();
        let property_metadata = PropertyMetadata {
            api_name: name.to_owned(),
            data_type: Some(data_type),
            nullable: !required,
            extra: BTreeMap::new(),
        };
        properties
            .entry(name.to_owned())
            .and_modify(|existing| {
                let local = string_at(property, "iri")
                    .is_some_and(|iri| iri.contains(&format!("#{api_name}.")));
                if local {
                    *existing = property_metadata.clone();
                }
            })
            .or_insert(property_metadata);
    }
    for interface in array(object, "implements") {
        let Some(name) = interface.as_str() else {
            continue;
        };
        let Some(interface_properties) = interfaces.get(name) else {
            warnings.push(Warning {
                pointer: format!("/objectTypes/{api_name}/implements"),
                message: format!("interface {name} was not found"),
            });
            continue;
        };
        for property in interface_properties {
            properties
                .entry(property.api_name.clone())
                .or_insert(PropertyMetadata {
                    api_name: property.api_name.clone(),
                    data_type: Some(scalar_data_type(&property.type_name, property.array)),
                    nullable: !property.required,
                    extra: BTreeMap::new(),
                });
        }
    }
    Ok(ObjectTypeMetadata {
        api_name,
        primary_key,
        properties: properties.into_values().collect(),
        implements: array(object, "implements")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        extra: BTreeMap::new(),
    })
}

fn ir_link(link: &Value, ontology_api_name: &str) -> std::result::Result<LinkTypeMetadata, String> {
    Ok(LinkTypeMetadata {
        api_name: string_at(link, "apiName")
            .ok_or("link has no apiName")?
            .to_owned(),
        ontology_api_name: ontology_api_name.to_owned(),
        source_type: string_at(link, "objectType")
            .ok_or("link has no objectType")?
            .to_owned(),
        target_type: string_at(link, "targetType")
            .ok_or("link has no targetType")?
            .to_owned(),
        source_direction: string_at(link, "sourceDirection")
            .unwrap_or_default()
            .to_owned(),
        target_direction: string_at(link, "targetDirection")
            .unwrap_or_default()
            .to_owned(),
        cardinality: string_at(link, "cardinality")
            .unwrap_or_default()
            .to_owned(),
        foreign_key_property: string_at(link, "foreignKeyProperty").map(str::to_owned),
        foreign_key_object: string_at(link, "foreignKeyObject").map(str::to_owned),
        extra: BTreeMap::new(),
    })
}

fn ir_action(
    action: &Value,
    objects: &[ObjectTypeMetadata],
    values: &BTreeMap<String, IrValue>,
    ontology_api_name: &str,
    warnings: &mut Vec<Warning>,
) -> std::result::Result<ActionTypeMetadata, String> {
    let api_name = string_at(action, "apiName")
        .ok_or("action has no apiName")?
        .to_owned();
    let object_name = string_at(action, "objectType").ok_or("action has no objectType")?;
    let object = objects
        .iter()
        .find(|object| object.api_name == object_name)
        .ok_or_else(|| format!("action target {object_name} was not found"))?;
    let fixed = array(action, "fixed")
        .iter()
        .filter_map(|value| string_at(value, "property"))
        .collect::<Vec<_>>();
    let parameter_names = action
        .get("parameters")
        .and_then(Value::as_array)
        .map(|parameters| {
            parameters
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| {
            object
                .properties
                .iter()
                .map(|property| property.api_name.clone())
                .filter(|name| !fixed.iter().any(|fixed| fixed == name))
                .collect()
        });
    let mut parameters = Vec::new();
    for name in parameter_names {
        let Some(property) = object
            .properties
            .iter()
            .find(|property| property.api_name == name)
        else {
            warnings.push(Warning {
                pointer: format!("/actions/{api_name}/parameters"),
                message: format!("parameter {name} does not match an object property"),
            });
            continue;
        };
        let data_type = property
            .data_type
            .clone()
            .or_else(|| Some(scalar_data_type("unknown", false)));
        parameters.push(ParameterMetadata {
            api_name: name,
            data_type,
            required: !property.nullable,
        });
    }
    let _ = values;
    Ok(ActionTypeMetadata {
        api_name,
        ontology_api_name: ontology_api_name.to_owned(),
        parameters,
        extra: BTreeMap::new(),
    })
}

fn ir_data_type(
    property: &Value,
    shared: &BTreeMap<String, IrShared>,
    values: &BTreeMap<String, IrValue>,
) -> DataTypeMetadata {
    if let Some(shared_name) = string_at(property, "sharedPropertyType") {
        if let Some(shared_value) = shared.get(shared_name) {
            if let Some(value_name) = &shared_value.value_type {
                if let Some(value) = values.get(value_name) {
                    return scalar_data_type(&value.type_name, value.array || shared_value.array);
                }
            }
            return scalar_data_type(&shared_value.type_name, shared_value.array);
        }
    }
    if let Some(value_name) = string_at(property, "valueType") {
        if let Some(value) = values.get(value_name) {
            return scalar_data_type(&value.type_name, value.array || bool_at(property, "array"));
        }
    }
    scalar_data_type(
        string_at(property, "type").unwrap_or("unknown"),
        bool_at(property, "array"),
    )
}

fn scalar_data_type(type_name: &str, array: bool) -> DataTypeMetadata {
    if array {
        DataTypeMetadata {
            type_name: "array".to_owned(),
            item_type: Some(Box::new(scalar_data_type(type_name, false))),
            ..DataTypeMetadata::default()
        }
    } else {
        DataTypeMetadata {
            type_name: type_name.to_owned(),
            ..DataTypeMetadata::default()
        }
    }
}

pub fn generate_with_warnings(
    conversion: &Conversion,
    options: &crate::CodegenOptions,
) -> Result<String> {
    let mut metadata = conversion.metadata.clone();
    if !options.object_types.is_empty() {
        let selected = options
            .object_types
            .iter()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>();
        metadata
            .object_types
            .retain(|object| selected.contains(object.api_name.as_str()));
    }
    let known_objects = metadata
        .object_types
        .iter()
        .map(|object| object.api_name.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let mut warnings = conversion.warnings.clone();
    metadata.link_types.retain(|link| {
        let valid = known_objects.contains(link.source_type.as_str())
            && known_objects.contains(link.target_type.as_str())
            && link.source_type != link.target_type;
        if !valid {
            warnings.push(Warning {
                pointer: format!("/links/{}", link.api_name),
                message: format!(
                    "link endpoints {} -> {} could not be resolved in the generated object types",
                    link.source_type, link.target_type
                ),
            });
        }
        valid
    });
    let mut output = crate::generate(&metadata, options)?;
    for value_type in &metadata.value_types {
        let mapping = value_type
            .data_type
            .as_ref()
            .map(crate::type_name)
            .unwrap_or_else(|| "Value".to_owned());
        writeln!(
            output,
            "// Value type {} maps to {mapping}.",
            value_type.api_name
        )
        .expect("writing to String cannot fail");
    }
    if warnings.is_empty() {
        return Ok(output);
    }
    let mut notes = String::new();
    for warning in &warnings {
        writeln!(
            notes,
            "// unsupported: {}: {}",
            warning.pointer.replace(['\n', '\r'], " "),
            warning.message.replace(['\n', '\r'], " ")
        )
        .expect("writing to String cannot fail");
    }
    let marker = "pub const ONTOLOGY_API_NAME:";
    if let Some(index) = output.find(marker) {
        output.insert_str(index, &notes);
    }
    Ok(output)
}

pub fn print_warnings(path: &Path, warnings: &[Warning]) {
    for warning in warnings {
        eprintln!(
            "osdk-rs-gen: warning: {} {}: {}",
            path.display(),
            warning.pointer,
            warning.message
        );
    }
}

fn sorted_entries(value: Option<&Value>) -> Vec<(&str, &Value)> {
    let mut entries: Vec<(&str, &Value)> = value
        .and_then(Value::as_object)
        .map(|object| {
            object
                .iter()
                .map(|(key, value)| (key.as_str(), value))
                .collect()
        })
        .unwrap_or_default();
    entries.sort_by_key(|(key, _)| *key);
    entries
}

fn array<'a>(root: &'a Value, key: &str) -> &'a [Value] {
    root.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn string_at<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn bool_at(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn camel_case(value: &str) -> String {
    let mut output = String::new();
    let mut uppercase = false;
    for character in value.chars() {
        if character == '-' || character == '_' {
            uppercase = true;
        } else if uppercase {
            output.push(character.to_ascii_uppercase());
            uppercase = false;
        } else {
            output.push(character);
        }
    }
    output
}
