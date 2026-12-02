use serde::Deserialize;

/// A typed error returned in a Foundry API error envelope.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoundryError {
    pub error_code: String,
    pub error_name: String,
    pub error_instance_id: String,
    #[serde(default)]
    pub parameters: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Foundry API returned {status}: {error:?}")]
    Api {
        status: http::StatusCode,
        error: FoundryError,
    },
    #[error("Foundry API returned HTTP {status}: {body}")]
    Http {
        status: http::StatusCode,
        body: String,
    },
    #[error("HTTP request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("could not deserialize response: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
}

pub type Result<T> = std::result::Result<T, Error>;
