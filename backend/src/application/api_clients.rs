use std::sync::Arc;

use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::api_client::{API_CLIENT_SCOPES, ApiAccess, ApiClient, ApiClientRepository};

pub const API_ACCESS_TTL_SECONDS: i64 = 3600;

pub trait ApiSecretGenerator: Send + Sync {
    fn generate(&self) -> String;
}

#[derive(Debug, Error)]
pub enum ApiClientError {
    #[error("invalid_input")]
    InvalidInput,
    #[error("not_found")]
    NotFound,
    #[error("unauthenticated")]
    Unauthenticated,
    #[error("internal_error")]
    Internal(#[source] anyhow::Error),
}

pub struct CreatedApiClient {
    pub client: ApiClient,
    pub secret: String,
}

pub struct IssuedApiToken {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub scopes: Vec<String>,
}

pub struct ApiClientService {
    repository: Arc<dyn ApiClientRepository>,
    secrets: Arc<dyn ApiSecretGenerator>,
}

impl ApiClientService {
    pub fn new(
        repository: Arc<dyn ApiClientRepository>,
        secrets: Arc<dyn ApiSecretGenerator>,
    ) -> Self {
        Self {
            repository,
            secrets,
        }
    }

    pub async fn list(&self, user_id: Uuid) -> Result<Vec<ApiClient>, ApiClientError> {
        self.repository.list(user_id).await.map_err(internal)
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        name: &str,
        scopes: Vec<String>,
    ) -> Result<CreatedApiClient, ApiClientError> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 100
            || scopes.is_empty()
            || scopes
                .iter()
                .any(|scope| !API_CLIENT_SCOPES.contains(&scope.as_str()))
            || scopes
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != scopes.len()
        {
            return Err(ApiClientError::InvalidInput);
        }
        let random_id = Uuid::new_v4().simple().to_string();
        let client_id = format!("cli_{}", &random_id[..16]);
        let secret = self.secrets.generate();
        let client = self
            .repository
            .create(user_id, &client_id, name, &hash(&secret), &scopes)
            .await
            .map_err(internal)?;
        Ok(CreatedApiClient { client, secret })
    }

    pub async fn revoke(&self, user_id: Uuid, id: Uuid) -> Result<(), ApiClientError> {
        if self
            .repository
            .revoke(user_id, id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(ApiClientError::NotFound)
        }
    }

    pub async fn issue_token(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> Result<IssuedApiToken, ApiClientError> {
        let access_token = self.secrets.generate();
        let scopes = self
            .repository
            .issue_access_token(
                client_id,
                &hash(client_secret),
                &hash(&access_token),
                Utc::now() + Duration::seconds(API_ACCESS_TTL_SECONDS),
            )
            .await
            .map_err(internal)?
            .ok_or(ApiClientError::Unauthenticated)?;
        Ok(IssuedApiToken {
            access_token,
            token_type: "Bearer",
            expires_in: API_ACCESS_TTL_SECONDS,
            scopes,
        })
    }

    pub async fn authenticate(&self, raw_token: &str) -> Result<ApiAccess, ApiClientError> {
        self.repository
            .find_access(&hash(raw_token))
            .await
            .map_err(internal)?
            .ok_or(ApiClientError::Unauthenticated)
    }
}

fn hash(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn internal(error: anyhow::Error) -> ApiClientError {
    ApiClientError::Internal(error)
}
