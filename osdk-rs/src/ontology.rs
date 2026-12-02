use std::collections::BTreeMap;

use serde::{Serialize, de::DeserializeOwned};

use crate::{FoundryClient, Result};

/// Implemented by generated object models.
pub trait OntologyObject: DeserializeOwned + Serialize + Send + Sync {
    const API_NAME: &'static str;
    type PrimaryKey: Serialize + DeserializeOwned + Send + Sync;
    fn primary_key(&self) -> &Self::PrimaryKey;
}

/// Implemented by generated action parameter models.
pub trait Action: Serialize + Send + Sync {
    const API_NAME: &'static str;
    fn parameters(&self) -> BTreeMap<String, serde_json::Value>;
}

/// Implemented by generated query input models.
pub trait Query: Serialize + Send + Sync {
    const API_NAME: &'static str;
    fn parameters(&self) -> BTreeMap<String, serde_json::Value>;
}

#[derive(Clone)]
pub struct TypedOntologyClient {
    client: FoundryClient,
    ontology: String,
}

impl TypedOntologyClient {
    pub fn new(client: FoundryClient, ontology: impl Into<String>) -> Self {
        Self {
            client,
            ontology: ontology.into(),
        }
    }
}

pub trait TypedFoundryClient {
    fn call_action<A: Action>(
        &self,
        action: &A,
    ) -> impl Future<Output = Result<crate::ActionResponse>>;
    fn call_query<Q: Query>(&self, query: &Q)
    -> impl Future<Output = Result<crate::QueryResponse>>;
}

impl TypedFoundryClient for TypedOntologyClient {
    async fn call_action<A: Action>(&self, action: &A) -> Result<crate::ActionResponse> {
        self.client
            .apply_action::<crate::ActionResponse>(&self.ontology, A::API_NAME, action.parameters())
            .await
    }

    async fn call_query<Q: Query>(&self, query: &Q) -> Result<crate::QueryResponse> {
        self.client
            .execute_query::<crate::QueryResponse>(&self.ontology, Q::API_NAME, query.parameters())
            .await
    }
}
