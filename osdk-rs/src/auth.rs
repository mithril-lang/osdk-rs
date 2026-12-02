use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::Result;

/// Supplies bearer tokens to a [`crate::FoundryClient`].
#[async_trait]
pub trait TokenProvider: Send + Sync {
    async fn token(&self) -> Result<String>;
}

#[derive(Clone)]
pub struct StaticTokenProvider {
    token: String,
}

impl StaticTokenProvider {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }
}

#[async_trait]
impl TokenProvider for StaticTokenProvider {
    async fn token(&self) -> Result<String> {
        Ok(self.token.clone())
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default = "default_expires_in")]
    expires_in: u64,
}

fn default_expires_in() -> u64 {
    3600
}

#[derive(Clone)]
struct CachedToken {
    value: String,
    expires_at: tokio::time::Instant,
}

/// OAuth2 confidential-client credentials with proactive token refresh.
#[derive(Clone)]
pub struct OAuth2TokenProvider {
    http: reqwest::Client,
    token_url: url::Url,
    client_id: String,
    client_secret: String,
    scopes: Vec<String>,
    refresh_margin: Duration,
    cached: Arc<Mutex<Option<CachedToken>>>,
}

impl OAuth2TokenProvider {
    pub fn new(
        stack_url: url::Url,
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
    ) -> Result<Self> {
        let token_url = stack_url.join("/multipass/api/oauth2/token")?;
        Ok(Self {
            http: reqwest::Client::new(),
            token_url,
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            scopes: Vec::new(),
            refresh_margin: Duration::from_secs(60),
            cached: Arc::new(Mutex::new(None)),
        })
    }

    pub fn with_scopes(mut self, scopes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.scopes = scopes.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_refresh_margin(mut self, margin: Duration) -> Self {
        self.refresh_margin = margin;
        self
    }

    async fn fetch(&self) -> Result<CachedToken> {
        let mut form = vec![
            ("grant_type", "client_credentials".to_owned()),
            ("client_id", self.client_id.clone()),
            ("client_secret", self.client_secret.clone()),
        ];
        if !self.scopes.is_empty() {
            form.push(("scope", self.scopes.join(" ")));
        }
        let response = self
            .http
            .post(self.token_url.clone())
            .form(&form)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await?;
        if !status.is_success() {
            return Err(crate::Error::Auth(format!(
                "token endpoint returned HTTP {status}: {body}"
            )));
        }
        let payload: TokenResponse = serde_json::from_str(&body)
            .map_err(|error| crate::Error::Auth(format!("invalid token response: {error}")))?;
        Ok(CachedToken {
            value: payload.access_token,
            expires_at: tokio::time::Instant::now() + Duration::from_secs(payload.expires_in),
        })
    }
}

#[async_trait]
impl TokenProvider for OAuth2TokenProvider {
    async fn token(&self) -> Result<String> {
        let mut guard = self.cached.lock().await;
        let cached_is_fresh = guard.as_ref().is_some_and(|token| {
            token.expires_at > tokio::time::Instant::now() + self.refresh_margin
        });
        if !cached_is_fresh {
            *guard = Some(self.fetch().await?);
        }
        Ok(guard.as_ref().expect("token was cached").value.clone())
    }
}
