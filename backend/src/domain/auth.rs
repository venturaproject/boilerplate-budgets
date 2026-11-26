use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    User,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::User => "user",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateAccountError {
    EmailConflict,
    Persistence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAccountError {
    EmailConflict,
    Persistence,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: Role,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CredentialAccount {
    pub account: Account,
    pub password_hash: String,
}

#[derive(Clone, Debug)]
pub struct AccessRole {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub system: bool,
    pub user_count: i64,
    pub permissions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct AccessPermission {
    pub name: String,
    pub description: String,
    pub group_name: String,
}

#[async_trait]
pub trait AuthRepository: Send + Sync {
    async fn find_by_email(&self, email: &str) -> anyhow::Result<Option<CredentialAccount>>;
    async fn find_by_session(&self, token_hash: &str) -> anyhow::Result<Option<Account>>;
    async fn store_session(
        &self,
        token_hash: &str,
        user_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()>;
    async fn delete_session(&self, token_hash: &str) -> anyhow::Result<()>;
    async fn list_accounts(&self) -> anyhow::Result<Vec<Account>>;
    async fn create_account(
        &self,
        email: &str,
        display_name: &str,
        password_hash: &str,
        role: Role,
    ) -> Result<Account, CreateAccountError>;
    async fn update_account(
        &self,
        id: Uuid,
        email: &str,
        display_name: &str,
    ) -> Result<Option<Account>, UpdateAccountError>;
    async fn set_active(&self, id: Uuid, active: bool) -> anyhow::Result<bool>;
    async fn delete_user_sessions(&self, id: Uuid) -> anyhow::Result<()>;
    async fn change_password_hash(&self, id: Uuid, password_hash: &str) -> anyhow::Result<bool>;
    async fn save_avatar(&self, id: Uuid, content_type: &str, data: &[u8]) -> anyhow::Result<bool>;
    async fn get_avatar(&self, id: Uuid) -> anyhow::Result<Option<(String, Vec<u8>)>>;
    async fn has_permission(&self, user_id: Uuid, permission: &str) -> anyhow::Result<bool>;
    async fn list_access_roles(&self) -> anyhow::Result<Vec<AccessRole>>;
    async fn list_access_permissions(&self) -> anyhow::Result<Vec<AccessPermission>>;
    async fn create_access_role(
        &self,
        name: &str,
        description: &str,
        permissions: &[String],
    ) -> anyhow::Result<AccessRole>;
    async fn update_access_role(
        &self,
        id: Uuid,
        description: &str,
        permissions: &[String],
    ) -> anyhow::Result<Option<AccessRole>>;
    async fn delete_access_role(&self, id: Uuid) -> anyhow::Result<bool>;
    async fn get_user_roles(&self, user_id: Uuid) -> anyhow::Result<Vec<AccessRole>>;
    async fn set_user_roles(&self, user_id: Uuid, role_ids: &[Uuid]) -> anyhow::Result<bool>;
}
