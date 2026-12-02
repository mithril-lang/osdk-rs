use std::{
    collections::{BTreeMap, VecDeque},
    future::Future,
    sync::Arc,
    time::Duration,
};

use futures::{Stream, stream};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::{
    ActionResponse, AggregateObjectsRequest, ApplyActionBatchRequest, Error, ExecuteQueryRequest,
    FoundryError, ObjectSet, Ontology, OntologyInterfaceType, OntologyObjectType, Page, Pagination,
    QueryResponse, Result, SearchObjectsRequest, TokenProvider,
};

#[derive(Clone)]
pub struct FoundryClient {
    http: reqwest::Client,
    base_url: Url,
    token_provider: Arc<dyn TokenProvider>,
    retry: crate::RetryConfig,
}

pub struct FoundryClientBuilder {
    base_url: Result<Url>,
    token_provider: Arc<dyn TokenProvider>,
    retry: crate::RetryConfig,
    timeout: Duration,
}

impl FoundryClientBuilder {
    pub fn new(base_url: impl AsRef<str>, token_provider: impl TokenProvider + 'static) -> Self {
        Self {
            base_url: Url::parse(base_url.as_ref()).map_err(Error::Url),
            token_provider: Arc::new(token_provider),
            retry: crate::RetryConfig::default(),
            timeout: Duration::from_secs(60),
        }
    }

    pub fn with_retry(mut self, retry: crate::RetryConfig) -> Self {
        self.retry = retry;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn build(self) -> Result<FoundryClient> {
        let base_url = self.base_url?;
        let mut base_url_text = base_url.as_str().trim_end_matches('/').to_owned();
        base_url_text.push('/');
        Ok(FoundryClient {
            http: reqwest::Client::builder().timeout(self.timeout).build()?,
            base_url: Url::parse(&base_url_text)?,
            token_provider: self.token_provider,
            retry: self.retry,
        })
    }
}

impl FoundryClient {
    pub fn builder(
        base_url: impl AsRef<str>,
        token_provider: impl TokenProvider + 'static,
    ) -> FoundryClientBuilder {
        FoundryClientBuilder::new(base_url, token_provider)
    }

    fn url(&self, path: &str) -> Result<Url> {
        Ok(self.base_url.join(path.trim_start_matches('/'))?)
    }

    async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<T> {
        let url = self.url(path)?;
        let mut retries = 0;
        loop {
            let token = self.token_provider.token().await?;
            let mut request = self
                .http
                .request(method.clone(), url.clone())
                .bearer_auth(token)
                .header(
                    reqwest::header::USER_AGENT,
                    concat!("osdk-rs/", env!("CARGO_PKG_VERSION")),
                )
                .query(query);
            if let Some(body) = body {
                request = request.json(body);
            }
            let response = request.send().await?;
            let status = response.status();
            let retry_after = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            let bytes = response.bytes().await?;

            if (status == StatusCode::TOO_MANY_REQUESTS
                || status == StatusCode::SERVICE_UNAVAILABLE)
                && retries < self.retry.max_retries
            {
                let delay = retry_after
                    .map(Duration::from_secs)
                    .unwrap_or_else(|| self.backoff(retries));
                tracing::warn!(
                    %status,
                    attempt = retries + 1,
                    delay_ms = delay.as_millis(),
                    "retrying Foundry request"
                );
                tokio::time::sleep(delay).await;
                retries += 1;
                continue;
            }

            if !status.is_success() {
                if let Ok(error) = serde_json::from_slice::<FoundryError>(&bytes) {
                    return Err(Error::Api { status, error });
                }
                return Err(Error::Http {
                    status,
                    body: String::from_utf8_lossy(&bytes).into_owned(),
                });
            }
            return serde_json::from_slice(&bytes).map_err(Error::Decode);
        }
    }

    fn backoff(&self, attempt: u32) -> Duration {
        let multiplier = 1_u32.checked_shl(attempt).unwrap_or(u32::MAX);
        self.retry
            .initial_backoff
            .saturating_mul(multiplier)
            .min(self.retry.max_backoff)
    }

    fn page_query(pagination: &Pagination) -> Vec<(&'static str, String)> {
        let mut query = Vec::new();
        if let Some(size) = pagination.page_size {
            query.push(("pageSize", size.to_string()));
        }
        if let Some(token) = &pagination.page_token {
            query.push(("pageToken", token.clone()));
        }
        query
    }

    fn paginate<T, F, Fut>(fetcher: F) -> impl Stream<Item = Result<T>> + Send
    where
        T: Send + 'static,
        F: FnMut(Option<String>) -> Fut + Send + 'static,
        Fut: Future<Output = Result<Page<T>>> + Send,
    {
        struct State<T, F> {
            fetcher: F,
            token: Option<String>,
            items: VecDeque<T>,
            finished: bool,
        }

        stream::unfold(
            State {
                fetcher,
                token: None,
                items: VecDeque::new(),
                finished: false,
            },
            |mut state| async move {
                if let Some(item) = state.items.pop_front() {
                    return Some((Ok(item), state));
                }
                if state.finished {
                    return None;
                }
                match (state.fetcher)(state.token.take()).await {
                    Ok(page) => {
                        state.token = page.next_page_token;
                        state.finished = state.token.is_none();
                        state.items.extend(page.data);
                        state.items.pop_front().map(|item| (Ok(item), state))
                    }
                    Err(error) => {
                        state.finished = true;
                        Some((Err(error), state))
                    }
                }
            },
        )
    }

    fn action_body(parameters: BTreeMap<String, Value>) -> Value {
        serde_json::json!({ "parameters": parameters })
    }

    pub async fn list_ontologies(&self, pagination: Pagination) -> Result<Page<Ontology>> {
        self.send(
            Method::GET,
            "api/v2/ontologies",
            &Self::page_query(&pagination),
            None,
        )
        .await
    }

    pub fn list_ontologies_stream(
        &self,
        page_size: u32,
    ) -> impl Stream<Item = Result<Ontology>> + Send {
        let client = self.clone();
        Self::paginate(move |page_token| {
            let client = client.clone();
            async move {
                client
                    .list_ontologies(Pagination {
                        page_size: Some(page_size),
                        page_token,
                    })
                    .await
            }
        })
    }

    pub async fn get_ontology(&self, ontology: &str) -> Result<Ontology> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}"),
            &[],
            None,
        )
        .await
    }

    pub async fn get_ontology_full_metadata(&self, ontology: &str) -> Result<Value> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/fullMetadata"),
            &[],
            None,
        )
        .await
    }

    pub async fn list_object_types(
        &self,
        ontology: &str,
        pagination: Pagination,
    ) -> Result<Page<OntologyObjectType>> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/objectTypes"),
            &Self::page_query(&pagination),
            None,
        )
        .await
    }

    pub fn list_object_types_stream(
        &self,
        ontology: impl Into<String>,
        page_size: u32,
    ) -> impl Stream<Item = Result<OntologyObjectType>> + Send {
        let client = self.clone();
        let ontology = ontology.into();
        Self::paginate(move |page_token| {
            let client = client.clone();
            let ontology = ontology.clone();
            async move {
                client
                    .list_object_types(
                        &ontology,
                        Pagination {
                            page_size: Some(page_size),
                            page_token,
                        },
                    )
                    .await
            }
        })
    }

    pub async fn get_object_type(
        &self,
        ontology: &str,
        object_type: &str,
    ) -> Result<OntologyObjectType> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/objectTypes/{object_type}"),
            &[],
            None,
        )
        .await
    }

    pub async fn list_outgoing_link_types(
        &self,
        ontology: &str,
        object_type: &str,
        pagination: Pagination,
    ) -> Result<Page<Value>> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/objectTypes/{object_type}/outgoingLinkTypes"),
            &Self::page_query(&pagination),
            None,
        )
        .await
    }

    pub async fn list_objects<T: DeserializeOwned>(
        &self,
        ontology: &str,
        object_type: &str,
        pagination: Pagination,
    ) -> Result<Page<T>> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/objects/{object_type}"),
            &Self::page_query(&pagination),
            None,
        )
        .await
    }

    pub fn list_objects_stream<T: DeserializeOwned + Send + 'static>(
        &self,
        ontology: impl Into<String>,
        object_type: impl Into<String>,
        page_size: u32,
    ) -> impl Stream<Item = Result<T>> + Send {
        let client = self.clone();
        let ontology = ontology.into();
        let object_type = object_type.into();
        Self::paginate(move |page_token| {
            let client = client.clone();
            let ontology = ontology.clone();
            let object_type = object_type.clone();
            async move {
                client
                    .list_objects(
                        &ontology,
                        &object_type,
                        Pagination {
                            page_size: Some(page_size),
                            page_token,
                        },
                    )
                    .await
            }
        })
    }

    pub async fn get_object<T: DeserializeOwned>(
        &self,
        ontology: &str,
        object_type: &str,
        primary_key: &str,
    ) -> Result<T> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/objects/{object_type}/{primary_key}"),
            &[],
            None,
        )
        .await
    }

    pub async fn search_objects<T: DeserializeOwned>(
        &self,
        ontology: &str,
        object_type: &str,
        request: &SearchObjectsRequest,
    ) -> Result<Page<T>> {
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/objects/{object_type}/search"),
            &[],
            Some(&serde_json::to_value(request)?),
        )
        .await
    }

    pub async fn aggregate_objects<T: DeserializeOwned>(
        &self,
        ontology: &str,
        object_type: &str,
        request: &AggregateObjectsRequest,
    ) -> Result<T> {
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/objects/{object_type}/aggregate"),
            &[],
            Some(&serde_json::to_value(request)?),
        )
        .await
    }

    pub async fn list_linked_objects<T: DeserializeOwned>(
        &self,
        ontology: &str,
        object_type: &str,
        primary_key: &str,
        link_type: &str,
        pagination: Pagination,
    ) -> Result<Page<T>> {
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/objects/{object_type}/loadLinks"),
            &[],
            Some(&serde_json::json!({
                "links": [link_type],
                "primaryKeys": [primary_key],
                "pageSize": pagination.page_size,
                "pageToken": pagination.page_token,
            })),
        )
        .await
    }

    pub async fn apply_action<T: DeserializeOwned>(
        &self,
        ontology: &str,
        action_type: &str,
        parameters: BTreeMap<String, Value>,
    ) -> Result<T> {
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/actions/{action_type}/apply"),
            &[],
            Some(&Self::action_body(parameters)),
        )
        .await
    }

    pub async fn validate_action<T: DeserializeOwned>(
        &self,
        ontology: &str,
        action_type: &str,
        parameters: BTreeMap<String, Value>,
    ) -> Result<T> {
        let mut body = Self::action_body(parameters);
        body["validateOnly"] = Value::Bool(true);
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/actions/{action_type}/apply"),
            &[],
            Some(&body),
        )
        .await
    }

    pub async fn apply_action_batch<T: DeserializeOwned>(
        &self,
        ontology: &str,
        action_type: &str,
        request: &ApplyActionBatchRequest,
    ) -> Result<T> {
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/actions/{action_type}/applyBatch"),
            &[],
            Some(&serde_json::to_value(request)?),
        )
        .await
    }

    pub async fn execute_query<T: DeserializeOwned>(
        &self,
        ontology: &str,
        query_api_name: &str,
        parameters: BTreeMap<String, Value>,
    ) -> Result<T> {
        let request = ExecuteQueryRequest { parameters };
        self.send(
            Method::POST,
            &format!("api/v2/ontologies/{ontology}/queries/{query_api_name}/execute"),
            &[],
            Some(&serde_json::to_value(request)?),
        )
        .await
    }

    pub async fn list_interface_types(
        &self,
        ontology: &str,
        pagination: Pagination,
    ) -> Result<Page<OntologyInterfaceType>> {
        self.send(
            Method::GET,
            &format!("api/v2/ontologies/{ontology}/interfaceTypes"),
            &Self::page_query(&pagination),
            None,
        )
        .await
    }

    pub fn list_interface_types_stream(
        &self,
        ontology: impl Into<String>,
        page_size: u32,
    ) -> impl Stream<Item = Result<OntologyInterfaceType>> + Send {
        let client = self.clone();
        let ontology = ontology.into();
        Self::paginate(move |page_token| {
            let client = client.clone();
            let ontology = ontology.clone();
            async move {
                client
                    .list_interface_types(
                        &ontology,
                        Pagination {
                            page_size: Some(page_size),
                            page_token,
                        },
                    )
                    .await
            }
        })
    }

    pub async fn list_objects_untyped(
        &self,
        ontology: &str,
        object_type: &str,
        pagination: Pagination,
    ) -> Result<Page<ObjectSet>> {
        self.list_objects(ontology, object_type, pagination).await
    }

    /// Lists all objects as a paginated stream of JSON values.
    pub fn list_objects_value_stream(
        &self,
        ontology: impl Into<String>,
        object_type: impl Into<String>,
        page_size: u32,
    ) -> impl Stream<Item = Result<Value>> + Send {
        self.list_objects_stream(ontology, object_type, page_size)
    }

    pub async fn get_object_untyped(
        &self,
        ontology: &str,
        object_type: &str,
        primary_key: &str,
    ) -> Result<ObjectSet> {
        self.get_object(ontology, object_type, primary_key).await
    }
}

impl FoundryClient {
    pub async fn search_objects_untyped(
        &self,
        ontology: &str,
        object_type: &str,
        request: &SearchObjectsRequest,
    ) -> Result<Page<ObjectSet>> {
        self.search_objects(ontology, object_type, request).await
    }

    pub async fn apply_action_untyped(
        &self,
        ontology: &str,
        action_type: &str,
        parameters: BTreeMap<String, Value>,
    ) -> Result<ActionResponse> {
        self.apply_action(ontology, action_type, parameters).await
    }

    pub async fn execute_query_untyped(
        &self,
        ontology: &str,
        query_api_name: &str,
        parameters: BTreeMap<String, Value>,
    ) -> Result<QueryResponse> {
        self.execute_query(ontology, query_api_name, parameters)
            .await
    }
}
