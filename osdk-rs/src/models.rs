use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    #[serde(default)]
    pub data: Vec<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_page_token: Option<String>,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            next_page_token: None,
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Page<T> {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct PageFields<T> {
            #[serde(default = "Vec::new")]
            data: Vec<T>,
            #[serde(default = "Option::default")]
            next_page_token: Option<String>,
        }

        let fields = PageFields::<T>::deserialize(deserializer)?;
        Ok(Self {
            data: fields.data,
            next_page_token: fields.next_page_token,
        })
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Pagination {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_token: Option<String>,
}

impl Pagination {
    pub fn with_page_size(page_size: u32) -> Self {
        Self {
            page_size: Some(page_size),
            page_token: None,
        }
    }

    pub fn with_page_token(mut self, token: impl Into<String>) -> Self {
        self.page_token = Some(token.into());
        self
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ontology {
    pub api_name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub rid: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OntologyObjectType {
    pub api_name: String,
    #[serde(default)]
    pub primary_key: Option<String>,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OntologyInterfaceType {
    pub api_name: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectSet {
    #[serde(default)]
    pub object_type: Option<String>,
    #[serde(default)]
    pub primary_key: Option<Value>,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WhereClause {
    Eq(SinglePropertyFilter),
    Gt(SinglePropertyFilter),
    Lt(SinglePropertyFilter),
    Gte(SinglePropertyFilter),
    Lte(SinglePropertyFilter),
    IsNull(SinglePropertyFilter),
    Contains(SinglePropertyFilter),
    StartsWith(SinglePropertyFilter),
    ContainsAnyTerm(SinglePropertyFilter),
    ContainsAllTerms(SinglePropertyFilter),
    And { clauses: Vec<WhereClause> },
    Or { clauses: Vec<WhereClause> },
    Not { clause: Box<WhereClause> },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SinglePropertyFilter {
    pub property: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<Vec<String>>,
}

impl WhereClause {
    pub fn eq(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Eq(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn is_null(property: impl Into<String>) -> Self {
        Self::IsNull(SinglePropertyFilter {
            property: property.into(),
            value: None,
            terms: None,
        })
    }

    pub fn gt(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Gt(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn lt(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Lt(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn gte(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Gte(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn lte(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Lte(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn contains(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Contains(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn starts_with(property: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::StartsWith(SinglePropertyFilter {
            property: property.into(),
            value: Some(value.into()),
            terms: None,
        })
    }

    pub fn contains_any_term(property: impl Into<String>, terms: Vec<String>) -> Self {
        Self::ContainsAnyTerm(SinglePropertyFilter {
            property: property.into(),
            value: None,
            terms: Some(terms),
        })
    }

    pub fn contains_all_terms(property: impl Into<String>, terms: Vec<String>) -> Self {
        Self::ContainsAllTerms(SinglePropertyFilter {
            property: property.into(),
            value: None,
            terms: Some(terms),
        })
    }

    pub fn and(clauses: impl IntoIterator<Item = WhereClause>) -> Self {
        Self::And {
            clauses: clauses.into_iter().collect(),
        }
    }

    pub fn or(clauses: impl IntoIterator<Item = WhereClause>) -> Self {
        Self::Or {
            clauses: clauses.into_iter().collect(),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn not(clause: WhereClause) -> Self {
        Self::Not {
            clause: Box::new(clause),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchObjectsRequest {
    #[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<WhereClause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_by: Option<Value>,
    #[serde(flatten)]
    pub pagination: Pagination,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AggregateObjectsRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<WhereClause>,
    pub aggregation: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<Vec<Value>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplyActionRequest {
    pub parameters: BTreeMap<String, Value>,
    #[serde(default)]
    pub validate_only: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplyActionBatchRequest {
    pub requests: Vec<ApplyActionRequest>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteQueryRequest {
    pub parameters: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActionResponse {
    pub action_rid: String,
    #[serde(default)]
    pub edited_objects: Vec<Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueryResponse {
    #[serde(default)]
    pub value: Value,
}

#[derive(Clone, Debug)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_backoff: Duration::from_millis(200),
            max_backoff: Duration::from_secs(5),
        }
    }
}
