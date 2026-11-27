use std::sync::Arc;

use anyhow::Context;
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::auth::{
    AccessPermission, AccessRole, Account, AuthRepository, CreateAccountError, Role,
    UpdateAccountError, UserActivityPage,
};

pub const SESSION_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

pub trait PasswordService: Send + Sync {
    fn hash(&self, password: &str) -> anyhow::Result<String>;
    fn verify(&self, password: &str, encoded_hash: &str) -> bool;
}

pub trait SessionTokenGenerator: Send + Sync {
    fn generate(&self) -> String;
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("unauthenticated")]
    Unauthenticated,
    #[error("forbidden")]
    Forbidden,
    #[error("invalid_input")]
    InvalidInput,
    #[error("account_conflict")]
    Conflict,
    #[error("account_not_found")]
    NotFound,
    #[error("internal_error")]
    Internal(#[source] anyhow::Error),
}

impl AuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "invalid_credentials",
            Self::Forbidden => "forbidden",
            Self::InvalidInput => "invalid_input",
            Self::Conflict => "account_conflict",
            Self::NotFound => "account_not_found",
            Self::Internal(_) => "internal_error",
        }
    }
}

pub struct LoginSession {
    pub account: Account,
    pub raw_token: String,
}

pub struct AuthService {
    repository: Arc<dyn AuthRepository>,
    passwords: Arc<dyn PasswordService>,
    tokens: Arc<dyn SessionTokenGenerator>,
}

impl AuthService {
    pub fn new(
        repository: Arc<dyn AuthRepository>,
        passwords: Arc<dyn PasswordService>,
        tokens: Arc<dyn SessionTokenGenerator>,
    ) -> Self {
        Self {
            repository,
            passwords,
            tokens,
        }
    }

    pub async fn login(&self, email: &str, password: &str) -> Result<LoginSession, AuthError> {
        let email = normalize_email(email).ok_or(AuthError::Unauthenticated)?;
        let credentials = self
            .repository
            .find_by_email(&email)
            .await
            .map_err(internal)?
            .filter(|record| record.account.active)
            .ok_or(AuthError::Unauthenticated)?;
        if !self.passwords.verify(password, &credentials.password_hash) {
            return Err(AuthError::Unauthenticated);
        }
        let raw_token = self.tokens.generate();
        self.repository
            .store_session(
                &hash_token(&raw_token),
                credentials.account.id,
                Utc::now() + Duration::seconds(SESSION_TTL_SECONDS),
            )
            .await
            .map_err(internal)?;
        Ok(LoginSession {
            account: credentials.account,
            raw_token,
        })
    }

    pub async fn current_account(&self, raw_token: &str) -> Result<Account, AuthError> {
        self.repository
            .find_by_session(&hash_token(raw_token))
            .await
            .map_err(internal)?
            .ok_or(AuthError::Unauthenticated)
    }

    pub async fn logout(&self, raw_token: Option<&str>) -> Result<(), AuthError> {
        if let Some(token) = raw_token {
            self.repository
                .delete_session(&hash_token(token))
                .await
                .map_err(internal)?;
        }
        Ok(())
    }

    pub async fn list_accounts(&self, actor: &Account) -> Result<Vec<Account>, AuthError> {
        self.require_permission(actor, "users:read").await?;
        self.repository.list_accounts().await.map_err(internal)
    }

    pub async fn create_user(
        &self,
        actor: &Account,
        email: &str,
        display_name: &str,
        password: &str,
    ) -> Result<Account, AuthError> {
        self.require_permission(actor, "users:write").await?;
        let email = normalize_email(email).ok_or(AuthError::InvalidInput)?;
        let display_name = display_name.trim();
        if display_name.is_empty()
            || display_name.chars().count() > 120
            || password.chars().count() < 12
        {
            return Err(AuthError::InvalidInput);
        }
        let password_hash = self.passwords.hash(password).map_err(internal)?;
        self.repository
            .create_account(
                &email,
                display_name,
                &password_hash,
                Role::User,
                Some(actor.id),
            )
            .await
            .map_err(|error| match error {
                CreateAccountError::EmailConflict => AuthError::Conflict,
                CreateAccountError::Persistence => {
                    AuthError::Internal(anyhow::anyhow!("Account repository failed"))
                }
            })
    }

    pub async fn set_user_active(
        &self,
        actor: &Account,
        id: Uuid,
        active: bool,
    ) -> Result<(), AuthError> {
        self.require_permission(actor, "users:write").await?;
        if actor.id == id && !active {
            return Err(AuthError::InvalidInput);
        }
        if !active {
            let active_accounts = self
                .repository
                .list_accounts()
                .await
                .map_err(internal)?
                .into_iter()
                .filter(|account| account.active)
                .collect::<Vec<_>>();
            let mut active_managers = 0;
            for account in active_accounts {
                if self
                    .repository
                    .has_permission(account.id, "users:write")
                    .await
                    .map_err(internal)?
                {
                    active_managers += 1;
                }
            }
            if active_managers <= 1
                && self
                    .repository
                    .has_permission(id, "users:write")
                    .await
                    .map_err(internal)?
            {
                return Err(AuthError::InvalidInput);
            }
        }
        if !self
            .repository
            .set_active(id, active, actor.id)
            .await
            .map_err(internal)?
        {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    pub async fn update_user(
        &self,
        actor: &Account,
        id: Uuid,
        email: &str,
        display_name: &str,
    ) -> Result<Account, AuthError> {
        self.require_permission(actor, "users:write").await?;
        let email = normalize_email(email).ok_or(AuthError::InvalidInput)?;
        let display_name = display_name.trim();
        if display_name.is_empty() || display_name.chars().count() > 120 {
            return Err(AuthError::InvalidInput);
        }
        self.repository
            .update_account(id, &email, display_name, actor.id)
            .await
            .map_err(|error| match error {
                UpdateAccountError::EmailConflict => AuthError::Conflict,
                UpdateAccountError::Persistence => {
                    AuthError::Internal(anyhow::anyhow!("Account repository failed"))
                }
            })?
            .ok_or(AuthError::NotFound)
    }

    pub async fn change_password(
        &self,
        actor: &Account,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), AuthError> {
        if new_password.chars().count() < 12 || new_password == current_password {
            return Err(AuthError::InvalidInput);
        }
        let credentials = self
            .repository
            .find_by_email(&actor.email)
            .await
            .map_err(internal)?
            .filter(|record| record.account.active)
            .ok_or(AuthError::Unauthenticated)?;
        if !self
            .passwords
            .verify(current_password, &credentials.password_hash)
        {
            return Err(AuthError::Unauthenticated);
        }
        let new_hash = self.passwords.hash(new_password).map_err(internal)?;
        if !self
            .repository
            .change_password_hash(actor.id, &new_hash)
            .await
            .map_err(internal)?
        {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    pub async fn save_avatar(
        &self,
        account: &Account,
        content_type: &str,
        data: &[u8],
    ) -> Result<(), AuthError> {
        if account.role != Role::Admin {
            return Err(AuthError::Forbidden);
        }
        if !self
            .repository
            .save_avatar(account.id, content_type, data)
            .await
            .map_err(internal)?
        {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    pub async fn get_avatar(
        &self,
        account: &Account,
    ) -> Result<Option<(String, Vec<u8>)>, AuthError> {
        if account.role != Role::Admin {
            return Err(AuthError::Forbidden);
        }
        self.repository
            .get_avatar(account.id)
            .await
            .map_err(internal)
    }

    pub async fn get_user_avatar(
        &self,
        actor: &Account,
        user_id: Uuid,
    ) -> Result<Option<(String, Vec<u8>)>, AuthError> {
        self.require_permission(actor, "users:read").await?;
        self.repository.get_avatar(user_id).await.map_err(internal)
    }

    pub async fn list_roles(&self, actor: &Account) -> Result<Vec<AccessRole>, AuthError> {
        self.require_permission(actor, "roles:read").await?;
        self.repository.list_access_roles().await.map_err(internal)
    }

    pub async fn list_permissions(
        &self,
        actor: &Account,
    ) -> Result<Vec<AccessPermission>, AuthError> {
        self.require_permission(actor, "roles:read").await?;
        self.repository
            .list_access_permissions()
            .await
            .map_err(internal)
    }

    pub async fn create_role(
        &self,
        actor: &Account,
        name: &str,
        description: &str,
        permissions: &[String],
    ) -> Result<AccessRole, AuthError> {
        self.require_permission(actor, "roles:write").await?;
        let name = normalize_role_name(name).ok_or(AuthError::InvalidInput)?;
        let description = description.trim();
        if description.chars().count() > 250 {
            return Err(AuthError::InvalidInput);
        }
        if self
            .repository
            .list_access_roles()
            .await
            .map_err(internal)?
            .iter()
            .any(|role| role.name.eq_ignore_ascii_case(&name))
        {
            return Err(AuthError::Conflict);
        }
        self.validate_permissions(permissions).await?;
        self.repository
            .create_access_role(&name, description, permissions)
            .await
            .map_err(internal)
    }

    pub async fn update_role(
        &self,
        actor: &Account,
        id: Uuid,
        description: &str,
        permissions: &[String],
    ) -> Result<AccessRole, AuthError> {
        self.require_permission(actor, "roles:write").await?;
        let description = description.trim();
        if description.chars().count() > 250 {
            return Err(AuthError::InvalidInput);
        }
        self.validate_permissions(permissions).await?;
        self.repository
            .update_access_role(id, description, permissions, actor.id)
            .await
            .map_err(internal)?
            .ok_or(AuthError::NotFound)
    }

    pub async fn delete_role(&self, actor: &Account, id: Uuid) -> Result<(), AuthError> {
        self.require_permission(actor, "roles:write").await?;
        let role = self
            .repository
            .list_access_roles()
            .await
            .map_err(internal)?
            .into_iter()
            .find(|role| role.id == id)
            .ok_or(AuthError::NotFound)?;
        if role.system {
            return Err(AuthError::NotFound);
        }
        if role.user_count > 0 {
            return Err(AuthError::InvalidInput);
        }
        if !self
            .repository
            .delete_access_role(id)
            .await
            .map_err(internal)?
        {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    pub async fn get_user_roles(
        &self,
        actor: &Account,
        user_id: Uuid,
    ) -> Result<Vec<AccessRole>, AuthError> {
        self.require_permission(actor, "users:read").await?;
        if !self
            .repository
            .list_accounts()
            .await
            .map_err(internal)?
            .iter()
            .any(|account| account.id == user_id)
        {
            return Err(AuthError::NotFound);
        }
        self.repository
            .get_user_roles(user_id)
            .await
            .map_err(internal)
    }

    pub async fn list_user_activity(
        &self,
        actor: &Account,
        user_id: Uuid,
        page: u32,
        page_size: u32,
    ) -> Result<UserActivityPage, AuthError> {
        self.require_permission(actor, "users:read").await?;
        if page == 0 || !(10..=100).contains(&page_size) {
            return Err(AuthError::InvalidInput);
        }
        self.repository
            .list_user_activity(user_id, page, page_size)
            .await
            .map_err(internal)?
            .ok_or(AuthError::NotFound)
    }

    pub async fn set_user_roles(
        &self,
        actor: &Account,
        user_id: Uuid,
        role_ids: &[Uuid],
    ) -> Result<(), AuthError> {
        self.require_permission(actor, "users:write").await?;
        if actor.id == user_id {
            return Err(AuthError::InvalidInput);
        }
        if role_ids.is_empty() || role_ids.len() > 20 {
            return Err(AuthError::InvalidInput);
        }
        if role_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != role_ids.len()
        {
            return Err(AuthError::InvalidInput);
        }
        let available_roles = self
            .repository
            .list_access_roles()
            .await
            .map_err(internal)?;
        if role_ids
            .iter()
            .any(|role_id| !available_roles.iter().any(|role| role.id == *role_id))
        {
            return Err(AuthError::InvalidInput);
        }
        if !self
            .repository
            .set_user_roles(user_id, role_ids, actor.id)
            .await
            .map_err(internal)?
        {
            return Err(AuthError::NotFound);
        }
        Ok(())
    }

    async fn validate_permissions(&self, permissions: &[String]) -> Result<(), AuthError> {
        if permissions.len() > 100 {
            return Err(AuthError::InvalidInput);
        }
        let available = self
            .repository
            .list_access_permissions()
            .await
            .map_err(internal)?;
        if permissions
            .iter()
            .any(|permission| !available.iter().any(|item| item.name == *permission))
        {
            return Err(AuthError::InvalidInput);
        }
        Ok(())
    }

    async fn require_permission(&self, actor: &Account, permission: &str) -> Result<(), AuthError> {
        if self
            .repository
            .has_permission(actor.id, permission)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }

    pub async fn ensure_initial_admin(&self, email: &str, password: &str) -> anyhow::Result<()> {
        let email = normalize_email(email).context("Initial admin email is invalid")?;
        if self.repository.find_by_email(&email).await?.is_some() {
            return Ok(());
        }
        anyhow::ensure!(
            password.chars().count() >= 12,
            "Initial admin password must contain at least 12 characters"
        );
        let password_hash = self.passwords.hash(password)?;
        let display_name = email.split('@').next().unwrap_or("Admin");
        self.repository
            .create_account(&email, display_name, &password_hash, Role::Admin, None)
            .await
            .map_err(|_| anyhow::anyhow!("Could not create initial administrator"))?;
        Ok(())
    }
}

fn normalize_role_name(name: &str) -> Option<String> {
    let name = name.trim().to_ascii_uppercase();
    (!name.is_empty()
        && name.len() <= 60
        && name.chars().all(|character| {
            character.is_ascii_uppercase()
                || character.is_ascii_digit()
                || character == '_'
                || character == '-'
        }))
    .then_some(name)
}

fn normalize_email(email: &str) -> Option<String> {
    let email = email.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    (!local.is_empty()
        && !domain.is_empty()
        && !email.chars().any(char::is_whitespace)
        && email.len() <= 254)
        .then_some(email)
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn internal(error: anyhow::Error) -> AuthError {
    AuthError::Internal(error)
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use chrono::Utc;
    use uuid::Uuid;

    use crate::domain::auth::{
        AccessPermission, AccessRole, Account, AuthRepository, CreateAccountError,
        CredentialAccount, Role, UpdateAccountError, UserActivityPage,
    };

    use super::{AuthError, AuthService, PasswordService, SessionTokenGenerator, normalize_email};

    #[derive(Default)]
    struct InMemoryAuthRepository {
        users: Mutex<Vec<CredentialAccount>>,
        sessions: Mutex<HashMap<String, Account>>,
    }

    #[async_trait::async_trait]
    impl AuthRepository for InMemoryAuthRepository {
        async fn find_by_email(&self, email: &str) -> anyhow::Result<Option<CredentialAccount>> {
            Ok(self
                .users
                .lock()
                .unwrap()
                .iter()
                .find(|user| user.account.email == email)
                .cloned())
        }

        async fn find_by_session(&self, token_hash: &str) -> anyhow::Result<Option<Account>> {
            Ok(self.sessions.lock().unwrap().get(token_hash).cloned())
        }

        async fn store_session(
            &self,
            token_hash: &str,
            user_id: Uuid,
            _expires_at: chrono::DateTime<Utc>,
        ) -> anyhow::Result<()> {
            let account = self
                .users
                .lock()
                .unwrap()
                .iter()
                .find(|record| record.account.id == user_id)
                .map(|record| record.account.clone())
                .unwrap();
            self.sessions
                .lock()
                .unwrap()
                .insert(token_hash.to_owned(), account);
            Ok(())
        }

        async fn delete_session(&self, token_hash: &str) -> anyhow::Result<()> {
            self.sessions.lock().unwrap().remove(token_hash);
            Ok(())
        }

        async fn list_user_activity(
            &self,
            user_id: Uuid,
            page: u32,
            page_size: u32,
        ) -> anyhow::Result<Option<UserActivityPage>> {
            let user_exists = self
                .users
                .lock()
                .unwrap()
                .iter()
                .any(|record| record.account.id == user_id);
            Ok(user_exists.then_some(UserActivityPage {
                items: Vec::new(),
                total: 0,
                page,
                page_size,
            }))
        }

        async fn list_accounts(&self) -> anyhow::Result<Vec<Account>> {
            Ok(self
                .users
                .lock()
                .unwrap()
                .iter()
                .map(|record| record.account.clone())
                .collect())
        }

        async fn create_account(
            &self,
            _email: &str,
            _display_name: &str,
            _password_hash: &str,
            _role: Role,
            _actor_id: Option<Uuid>,
        ) -> Result<Account, CreateAccountError> {
            unreachable!("The login use case does not create accounts")
        }

        async fn set_active(
            &self,
            _id: Uuid,
            _active: bool,
            _actor_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn update_account(
            &self,
            id: Uuid,
            email: &str,
            display_name: &str,
            _actor_id: Uuid,
        ) -> Result<Option<Account>, UpdateAccountError> {
            let mut users = self.users.lock().unwrap();
            if users
                .iter()
                .any(|user| user.account.id != id && user.account.email == email)
            {
                return Err(UpdateAccountError::EmailConflict);
            }
            let Some(user) = users.iter_mut().find(|user| user.account.id == id) else {
                return Ok(None);
            };
            user.account.email = email.to_owned();
            user.account.display_name = display_name.to_owned();
            Ok(Some(user.account.clone()))
        }

        async fn change_password_hash(
            &self,
            id: Uuid,
            password_hash: &str,
        ) -> anyhow::Result<bool> {
            let mut users = self.users.lock().unwrap();
            let Some(user) = users.iter_mut().find(|record| record.account.id == id) else {
                return Ok(false);
            };
            user.password_hash = password_hash.to_owned();
            drop(users);
            self.sessions
                .lock()
                .unwrap()
                .retain(|_, account| account.id != id);
            Ok(true)
        }

        async fn save_avatar(
            &self,
            _id: Uuid,
            _content_type: &str,
            _data: &[u8],
        ) -> anyhow::Result<bool> {
            Ok(true)
        }

        async fn get_avatar(&self, _id: Uuid) -> anyhow::Result<Option<(String, Vec<u8>)>> {
            Ok(None)
        }

        async fn has_permission(&self, user_id: Uuid, _permission: &str) -> anyhow::Result<bool> {
            Ok(self
                .users
                .lock()
                .unwrap()
                .iter()
                .any(|record| record.account.id == user_id && record.account.role == Role::Admin))
        }

        async fn list_access_roles(&self) -> anyhow::Result<Vec<AccessRole>> {
            Ok(Vec::new())
        }

        async fn list_access_permissions(&self) -> anyhow::Result<Vec<AccessPermission>> {
            Ok(Vec::new())
        }

        async fn create_access_role(
            &self,
            _name: &str,
            _description: &str,
            _permissions: &[String],
        ) -> anyhow::Result<AccessRole> {
            unreachable!("Access-control repository is not used by these tests")
        }

        async fn update_access_role(
            &self,
            _id: Uuid,
            _description: &str,
            _permissions: &[String],
            _actor_id: Uuid,
        ) -> anyhow::Result<Option<AccessRole>> {
            Ok(None)
        }

        async fn delete_access_role(&self, _id: Uuid) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn get_user_roles(&self, _user_id: Uuid) -> anyhow::Result<Vec<AccessRole>> {
            Ok(Vec::new())
        }

        async fn set_user_roles(
            &self,
            _user_id: Uuid,
            _role_ids: &[Uuid],
            _actor_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }
    }

    struct TestPasswordService;

    impl PasswordService for TestPasswordService {
        fn hash(&self, password: &str) -> anyhow::Result<String> {
            Ok(format!("test:{password}"))
        }

        fn verify(&self, password: &str, encoded_hash: &str) -> bool {
            encoded_hash == format!("test:{password}")
        }
    }

    struct FixedTokenGenerator;

    impl SessionTokenGenerator for FixedTokenGenerator {
        fn generate(&self) -> String {
            "raw-session-token".to_owned()
        }
    }

    #[test]
    fn normalizes_and_validates_email_addresses() {
        assert_eq!(
            normalize_email("  ADMIN@EXAMPLE.COM "),
            Some("admin@example.com".into())
        );
        assert_eq!(
            normalize_email("admin@localhost"),
            Some("admin@localhost".into())
        );
        assert_eq!(normalize_email("missing-at.example.com"), None);
        assert_eq!(normalize_email("@example.com"), None);
        assert_eq!(
            normalize_email("person@localhost"),
            Some("person@localhost".into())
        );
    }

    #[tokio::test]
    async fn login_issues_a_session_and_keeps_only_its_hash_in_the_repository() {
        let account = Account {
            id: Uuid::new_v4(),
            email: "admin@localhost".into(),
            display_name: "admin".into(),
            role: Role::Admin,
            active: true,
            created_at: Utc::now(),
            roles: vec!["ADMIN".into()],
            permissions: vec![
                "users:read".into(),
                "users:write".into(),
                "roles:read".into(),
                "roles:write".into(),
            ],
        };
        let repository = std::sync::Arc::new(InMemoryAuthRepository::default());
        repository.users.lock().unwrap().push(CredentialAccount {
            account: account.clone(),
            password_hash: "test:correct-password".into(),
        });
        let service = AuthService::new(
            repository.clone(),
            std::sync::Arc::new(TestPasswordService),
            std::sync::Arc::new(FixedTokenGenerator),
        );

        let session = service
            .login("ADMIN@LOCALHOST", "correct-password")
            .await
            .unwrap();
        assert_eq!(session.account.id, account.id);
        assert_eq!(session.raw_token, "raw-session-token");
        assert_eq!(
            service
                .current_account(&session.raw_token)
                .await
                .unwrap()
                .id,
            account.id
        );
        assert!(
            !repository
                .sessions
                .lock()
                .unwrap()
                .contains_key(&session.raw_token)
        );
        assert!(matches!(
            service.login("admin@localhost", "wrong-password").await,
            Err(AuthError::Unauthenticated)
        ));
    }

    #[tokio::test]
    async fn standard_user_cannot_access_administration_without_granted_permissions() {
        let user = Account {
            id: Uuid::new_v4(),
            email: "user@localhost".into(),
            display_name: "user".into(),
            role: Role::User,
            active: true,
            created_at: Utc::now(),
            roles: vec!["USER".into()],
            permissions: vec![],
        };
        let repository = std::sync::Arc::new(InMemoryAuthRepository::default());
        repository.users.lock().unwrap().push(CredentialAccount {
            account: user.clone(),
            password_hash: "test:user-password".into(),
        });
        let service = AuthService::new(
            repository,
            std::sync::Arc::new(TestPasswordService),
            std::sync::Arc::new(FixedTokenGenerator),
        );

        assert!(matches!(
            service.list_accounts(&user).await,
            Err(AuthError::Forbidden)
        ));
        assert!(matches!(
            service.list_roles(&user).await,
            Err(AuthError::Forbidden)
        ));
    }

    #[tokio::test]
    async fn admin_can_update_user_name_and_email_with_normalization() {
        let admin = Account {
            id: Uuid::new_v4(),
            email: "admin@localhost".into(),
            display_name: "admin".into(),
            role: Role::Admin,
            active: true,
            created_at: Utc::now(),
            roles: vec!["ADMIN".into()],
            permissions: vec![
                "users:read".into(),
                "users:write".into(),
                "roles:read".into(),
                "roles:write".into(),
            ],
        };
        let target = Account {
            id: Uuid::new_v4(),
            email: "old@localhost".into(),
            display_name: "Old Name".into(),
            role: Role::User,
            active: true,
            created_at: Utc::now(),
            roles: vec!["USER".into()],
            permissions: vec![],
        };
        let repository = std::sync::Arc::new(InMemoryAuthRepository::default());
        repository.users.lock().unwrap().push(CredentialAccount {
            account: admin.clone(),
            password_hash: "test:admin-password".into(),
        });
        repository.users.lock().unwrap().push(CredentialAccount {
            account: target.clone(),
            password_hash: "test:password".into(),
        });
        let service = AuthService::new(
            repository,
            std::sync::Arc::new(TestPasswordService),
            std::sync::Arc::new(FixedTokenGenerator),
        );

        let updated = service
            .update_user(&admin, target.id, "  NEW@LOCALHOST ", " New Name ")
            .await
            .unwrap();
        assert_eq!(updated.email, "new@localhost");
        assert_eq!(updated.display_name, "New Name");
        assert!(matches!(
            service
                .update_user(&admin, target.id, "invalid-email", "Valid Name")
                .await,
            Err(AuthError::InvalidInput)
        ));
    }

    #[tokio::test]
    async fn changing_password_requires_current_password_and_revokes_sessions() {
        let account = Account {
            id: Uuid::new_v4(),
            email: "admin@localhost".into(),
            display_name: "admin".into(),
            role: Role::Admin,
            active: true,
            created_at: Utc::now(),
            roles: vec!["ADMIN".into()],
            permissions: vec![
                "users:read".into(),
                "users:write".into(),
                "roles:read".into(),
                "roles:write".into(),
            ],
        };
        let repository = std::sync::Arc::new(InMemoryAuthRepository::default());
        repository.users.lock().unwrap().push(CredentialAccount {
            account: account.clone(),
            password_hash: "test:correct-password".into(),
        });
        let service = AuthService::new(
            repository.clone(),
            std::sync::Arc::new(TestPasswordService),
            std::sync::Arc::new(FixedTokenGenerator),
        );
        let session = service
            .login("admin@localhost", "correct-password")
            .await
            .unwrap();

        assert!(matches!(
            service
                .change_password(&account, "wrong-password", "new-long-password")
                .await,
            Err(AuthError::Unauthenticated)
        ));
        service
            .change_password(&account, "correct-password", "new-long-password")
            .await
            .unwrap();

        assert!(repository.sessions.lock().unwrap().is_empty());
        assert!(matches!(
            service.current_account(&session.raw_token).await,
            Err(AuthError::Unauthenticated)
        ));
        assert!(
            service
                .login("admin@localhost", "new-long-password")
                .await
                .is_ok()
        );
    }
}
