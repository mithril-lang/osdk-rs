use std::{collections::BTreeMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use futures::StreamExt;
use osdk_rs::{
    AggregateObjectsRequest, ApplyActionBatchRequest, ApplyActionRequest, Error, FoundryClient,
    OAuth2TokenProvider, Pagination, RetryConfig, SearchObjectsRequest, StaticTokenProvider,
    TokenProvider, WhereClause,
};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path, query_param},
};

fn client(server: &MockServer) -> FoundryClient {
    FoundryClient::builder(server.uri(), StaticTokenProvider::new("test-token"))
        .build()
        .unwrap()
}

fn retry_client(server: &MockServer) -> FoundryClient {
    FoundryClient::builder(server.uri(), StaticTokenProvider::new("test-token"))
        .with_retry(RetryConfig {
            max_retries: 1,
            initial_backoff: Duration::from_millis(1),
            max_backoff: Duration::from_millis(2),
        })
        .build()
        .unwrap()
}

async fn page(server: &MockServer, route: &str, method_name: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .and(header("authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"apiName": method_name}],
            "nextPageToken": null
        })))
        .mount(server)
        .await;
}

#[tokio::test]
async fn lists_ontologies_and_follows_page_stream() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies"))
        .and(query_param("pageSize", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"apiName": "first"}], "nextPageToken": "next"
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies"))
        .and(query_param("pageToken", "next"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"apiName": "second"}], "nextPageToken": null
        })))
        .mount(&server)
        .await;
    let values = client(&server)
        .list_ontologies_stream(2)
        .map(|item| item.unwrap().api_name)
        .collect::<Vec<_>>()
        .await;
    assert_eq!(values, ["first", "second"]);
}

#[tokio::test]
async fn covers_metadata_and_type_routes() {
    let server = MockServer::start().await;
    page(&server, "/api/v2/ontologies/ont/objectTypes", "ObjectType").await;
    page(
        &server,
        "/api/v2/ontologies/ont/objectTypes/Obj/outgoingLinkTypes",
        "Link",
    )
    .await;
    page(
        &server,
        "/api/v2/ontologies/ont/interfaceTypes",
        "Interface",
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"ont"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/fullMetadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"ont"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/objectTypes/Obj"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"Obj"})))
        .mount(&server)
        .await;
    let client = client(&server);
    assert_eq!(client.get_ontology("ont").await.unwrap().api_name, "ont");
    assert!(client.get_ontology_full_metadata("ont").await.is_ok());
    assert_eq!(
        client
            .list_object_types("ont", Pagination::with_page_size(10))
            .await
            .unwrap()
            .data[0]
            .api_name,
        "ObjectType"
    );
    assert_eq!(
        client.get_object_type("ont", "Obj").await.unwrap().api_name,
        "Obj"
    );
    assert_eq!(
        client
            .list_outgoing_link_types("ont", "Obj", Pagination::default())
            .await
            .unwrap()
            .data
            .len(),
        1
    );
    assert_eq!(
        client
            .list_interface_types("ont", Pagination::default())
            .await
            .unwrap()
            .data[0]
            .api_name,
        "Interface"
    );
}

#[tokio::test]
async fn covers_object_search_aggregate_link_and_action_routes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/objects/Obj"))
        .and(query_param("pageSize", "10"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"id":1}],"nextPageToken":null})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/objects/Obj/one"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":1})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/objects/Obj/search"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"id":1}],"nextPageToken":null})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/objects/Obj/aggregate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"count":1})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/objects/Obj/loadLinks"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"id":2}],"nextPageToken":null})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/actions/Create/apply"))
        .and(body_json(
            json!({"parameters":{"name":"A"},"validateOnly":true}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"actionRid":"validate"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/actions/Create/apply"))
        .and(body_json(json!({"parameters":{"name":"A"}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"actionRid":"action"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/actions/Create/applyBatch"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{"actionRid":"batch"}])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v2/ontologies/ont/queries/Search/execute"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"value":1})))
        .mount(&server)
        .await;

    let client = client(&server);
    assert_eq!(
        client
            .list_objects::<Value>("ont", "Obj", Pagination::with_page_size(10))
            .await
            .unwrap()
            .data
            .len(),
        1
    );
    assert_eq!(
        client
            .get_object::<Value>("ont", "Obj", "one")
            .await
            .unwrap()["id"],
        1
    );
    let search = SearchObjectsRequest {
        where_clause: Some(WhereClause::and([
            WhereClause::eq("id", 1),
            WhereClause::not(WhereClause::is_null("name")),
        ])),
        ..Default::default()
    };
    assert!(
        client
            .search_objects::<Value>("ont", "Obj", &search)
            .await
            .is_ok()
    );
    let aggregate = AggregateObjectsRequest {
        aggregation: vec![json!({"type":"count"})],
        ..Default::default()
    };
    assert!(
        client
            .aggregate_objects::<Value>("ont", "Obj", &aggregate)
            .await
            .is_ok()
    );
    assert!(
        client
            .list_linked_objects::<Value>("ont", "Obj", "one", "Link", Pagination::default())
            .await
            .is_ok()
    );
    let parameters = BTreeMap::from([("name".to_owned(), json!("A"))]);
    assert_eq!(
        client
            .validate_action::<Value>("ont", "Create", parameters.clone())
            .await
            .unwrap()["actionRid"],
        "validate"
    );
    assert_eq!(
        client
            .apply_action_untyped("ont", "Create", parameters.clone())
            .await
            .unwrap()
            .action_rid,
        "action"
    );
    let batch = ApplyActionBatchRequest {
        requests: vec![ApplyActionRequest {
            parameters,
            validate_only: false,
        }],
    };
    assert!(
        client
            .apply_action_batch::<Value>("ont", "Create", &batch)
            .await
            .is_ok()
    );
    assert_eq!(
        client
            .execute_query_untyped("ont", "Search", BTreeMap::new())
            .await
            .unwrap()
            .value,
        1
    );
}

#[tokio::test]
async fn pagination_stream_requests_all_pages() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/objects/Obj"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"id":1}],"nextPageToken":"p2"})),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont/objects/Obj"))
        .and(query_param("pageToken", "p2"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"id":2}],"nextPageToken":null})),
        )
        .mount(&server)
        .await;
    let values = client(&server)
        .list_objects_stream::<Value>("ont", "Obj", 1)
        .collect::<Vec<_>>()
        .await;
    assert_eq!(values.len(), 2);
}

#[tokio::test]
async fn maps_foundry_error_envelope() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "errorCode":"NOT_FOUND", "errorName":"OntologyNotFound",
            "errorInstanceId":"instance", "parameters":{"rid":"ri.ontology"}
        })))
        .mount(&server)
        .await;
    match client(&server).get_ontology("ont").await.unwrap_err() {
        Error::Api { status, error } => {
            assert_eq!(status, 404);
            assert_eq!(error.error_name, "OntologyNotFound");
            assert_eq!(error.error_instance_id, "instance");
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[tokio::test]
async fn retries_429_and_503() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"retried"})))
        .mount(&server)
        .await;
    let retry = RetryConfig {
        max_retries: 2,
        initial_backoff: Duration::from_millis(1),
        max_backoff: Duration::from_millis(1),
    };
    let client = FoundryClient::builder(server.uri(), StaticTokenProvider::new("test-token"))
        .with_retry(retry)
        .build()
        .unwrap();
    assert_eq!(
        client.get_ontology("ont").await.unwrap().api_name,
        "retried"
    );
}

#[tokio::test]
async fn reissues_request_after_503() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"retried"})))
        .mount(&server)
        .await;
    assert_eq!(
        retry_client(&server)
            .get_ontology("ont")
            .await
            .unwrap()
            .api_name,
        "retried"
    );
}

#[derive(Clone)]
struct CountingProvider(Arc<std::sync::atomic::AtomicUsize>);

#[async_trait]
impl TokenProvider for CountingProvider {
    async fn token(&self) -> osdk_rs::Result<String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok("dynamic".into())
    }
}

#[tokio::test]
async fn bearer_provider_is_called_for_each_attempt() {
    let server = MockServer::start().await;
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    Mock::given(method("GET"))
        .and(path("/api/v2/ontologies/ont"))
        .and(header("authorization", "Bearer dynamic"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"apiName":"ont"})))
        .mount(&server)
        .await;
    let client = FoundryClient::builder(server.uri(), CountingProvider(calls.clone()))
        .build()
        .unwrap();
    client.get_ontology("ont").await.unwrap();
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn oauth_provider_caches_and_refreshes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/multipass/api/oauth2/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"access_token":"oauth","expires_in":3600})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let provider = OAuth2TokenProvider::new(server.uri().parse().unwrap(), "id", "secret")
        .unwrap()
        .with_refresh_margin(Duration::from_secs(1));
    assert_eq!(provider.token().await.unwrap(), "oauth");
    assert_eq!(provider.token().await.unwrap(), "oauth");
}

#[tokio::test]
async fn oauth_provider_refreshes_expired_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/multipass/api/oauth2/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"access_token":"short","expires_in":1})),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/multipass/api/oauth2/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"access_token":"refreshed","expires_in":3600})),
        )
        .mount(&server)
        .await;
    let provider = OAuth2TokenProvider::new(server.uri().parse().unwrap(), "id", "secret")
        .unwrap()
        .with_refresh_margin(Duration::from_secs(5));
    assert_eq!(provider.token().await.unwrap(), "short");
    assert_eq!(provider.token().await.unwrap(), "refreshed");
}
