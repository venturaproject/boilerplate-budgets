use chrono::{DateTime, Utc};
use uuid::Uuid;

pub const API_CLIENT_SCOPES: &[&str] = &[
    "workspace:read",
    "categories:read",
    "categories:write",
    "categories:archive",
    "accounts:read",
    "accounts:write",
    "accounts:archive",
    "transactions:read",
    "transactions:write",
    "transactions:delete",
    "allocations:read",
    "allocations:write",
    "recurring:read",
    "recurring:write",
    "recurring:process",
    "reports:read",
];

#[derive(Clone, Debug)]
pub struct ApiClient {
    pub id: Uuid,
    pub client_id: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug)]
pub struct ApiAccess {
    pub user_id: Uuid,
    pub scopes: Vec<String>,
}

#[async_trait::async_trait]
pub trait ApiClientRepository: Send + Sync {
    async fn list(&self, user_id: Uuid) -> anyhow::Result<Vec<ApiClient>>;
    async fn create(
        &self,
        user_id: Uuid,
        client_id: &str,
        name: &str,
        secret_hash: &str,
        scopes: &[String],
    ) -> anyhow::Result<ApiClient>;
    async fn revoke(&self, user_id: Uuid, id: Uuid) -> anyhow::Result<bool>;
    async fn issue_access_token(
        &self,
        client_id: &str,
        secret_hash: &str,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<Option<Vec<String>>>;
    async fn find_access(&self, token_hash: &str) -> anyhow::Result<Option<ApiAccess>>;
}
