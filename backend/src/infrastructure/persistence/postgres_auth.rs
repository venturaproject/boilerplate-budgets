use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::auth::{
    AccessPermission, AccessRole, Account, AuthRepository, CreateAccountError, CredentialAccount,
    Role, UpdateAccountError, UserActivityEvent, UserActivityPage,
};

pub struct PostgresAuthRepository {
    pool: PgPool,
}

impl PostgresAuthRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl AuthRepository for PostgresAuthRepository {
    async fn save_avatar(&self, id: Uuid, content_type: &str, data: &[u8]) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE app_users SET avatar_content_type=$2,avatar_data=$3 WHERE id=$1 AND role='admin' AND active=TRUE",
        )
        .bind(id)
        .bind(content_type)
        .bind(data)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn get_avatar(&self, id: Uuid) -> anyhow::Result<Option<(String, Vec<u8>)>> {
        let row = sqlx::query(
            "SELECT avatar_content_type,avatar_data FROM app_users WHERE id=$1 AND avatar_data IS NOT NULL",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok((
                row.try_get("avatar_content_type")?,
                row.try_get("avatar_data")?,
            ))
        })
        .transpose()
    }

    async fn find_by_email(&self, email: &str) -> anyhow::Result<Option<CredentialAccount>> {
        let row = sqlx::query(
            "SELECT u.id,u.email,u.display_name,u.password_hash,u.role,u.active,u.created_at,COALESCE(ARRAY(SELECT DISTINCT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=u.id ORDER BY r.name),ARRAY[]::TEXT[]) AS roles,COALESCE(ARRAY(SELECT DISTINCT rp.permission_name FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id ORDER BY rp.permission_name),ARRAY[]::TEXT[]) AS permissions FROM app_users u WHERE u.email=$1",
        ).bind(email).fetch_optional(&self.pool).await?;
        row.map(|row| {
            let account = account_from_row(&row)?;
            Ok(CredentialAccount {
                account,
                password_hash: row.try_get("password_hash")?,
            })
        })
        .transpose()
    }

    async fn find_by_session(&self, token_hash: &str) -> anyhow::Result<Option<Account>> {
        let row = sqlx::query(
            "SELECT u.id,u.email,u.display_name,u.role,u.active,u.created_at,COALESCE(ARRAY(SELECT DISTINCT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=u.id ORDER BY r.name),ARRAY[]::TEXT[]) AS roles,COALESCE(ARRAY(SELECT DISTINCT rp.permission_name FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id ORDER BY rp.permission_name),ARRAY[]::TEXT[]) AS permissions FROM app_sessions s JOIN app_users u ON u.id=s.user_id WHERE s.token_hash=$1 AND s.expires_at>now() AND u.active=TRUE",
        ).bind(token_hash).fetch_optional(&self.pool).await?;
        row.map(|row| account_from_row(&row)).transpose()
    }

    async fn store_session(
        &self,
        token_hash: &str,
        user_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        let mut transaction = self.pool.begin().await?;
        sqlx::query("INSERT INTO app_sessions(token_hash,user_id,expires_at) VALUES($1,$2,$3)")
            .bind(token_hash)
            .bind(user_id)
            .bind(expires_at)
            .execute(&mut *transaction)
            .await?;
        insert_user_activity(
            &mut transaction,
            user_id,
            Some(user_id),
            "session_started",
            serde_json::json!({}),
        )
        .await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn delete_session(&self, token_hash: &str) -> anyhow::Result<()> {
        let mut transaction = self.pool.begin().await?;
        let user_id: Option<Uuid> =
            sqlx::query_scalar("DELETE FROM app_sessions WHERE token_hash=$1 RETURNING user_id")
                .bind(token_hash)
                .fetch_optional(&mut *transaction)
                .await?;
        if let Some(user_id) = user_id {
            insert_user_activity(
                &mut transaction,
                user_id,
                Some(user_id),
                "session_ended",
                serde_json::json!({}),
            )
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    async fn list_user_activity(
        &self,
        user_id: Uuid,
        page: u32,
        page_size: u32,
    ) -> anyhow::Result<Option<UserActivityPage>> {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM app_users WHERE id=$1)")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;
        if !exists {
            return Ok(None);
        }
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::BIGINT FROM app_user_activity_events WHERE target_user_id=$1",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        let offset = i64::from(page - 1) * i64::from(page_size);
        let rows = sqlx::query(
            "SELECT e.id,e.event_type,e.details,e.created_at,actor.display_name AS actor_display_name,actor.email AS actor_email FROM app_user_activity_events e LEFT JOIN app_users actor ON actor.id=e.actor_user_id WHERE e.target_user_id=$1 ORDER BY e.created_at DESC,e.id DESC LIMIT $2 OFFSET $3",
        )
        .bind(user_id)
        .bind(i64::from(page_size))
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        let items = rows
            .iter()
            .map(|row| {
                Ok(UserActivityEvent {
                    id: row.try_get("id")?,
                    event_type: row.try_get("event_type")?,
                    actor_display_name: row.try_get("actor_display_name")?,
                    actor_email: row.try_get("actor_email")?,
                    details: row.try_get("details")?,
                    created_at: row.try_get("created_at")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Some(UserActivityPage {
            items,
            total,
            page,
            page_size,
        }))
    }

    async fn list_accounts(&self) -> anyhow::Result<Vec<Account>> {
        sqlx::query("SELECT u.id,u.email,u.display_name,u.role,u.active,u.created_at,COALESCE(ARRAY(SELECT DISTINCT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=u.id ORDER BY r.name),ARRAY[]::TEXT[]) AS roles,COALESCE(ARRAY(SELECT DISTINCT rp.permission_name FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id ORDER BY rp.permission_name),ARRAY[]::TEXT[]) AS permissions FROM app_users u ORDER BY u.created_at DESC")
            .fetch_all(&self.pool).await?.iter().map(account_from_row).collect()
    }

    async fn create_account(
        &self,
        email: &str,
        display_name: &str,
        password_hash: &str,
        role: Role,
        actor_id: Option<Uuid>,
    ) -> Result<Account, CreateAccountError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| CreateAccountError::Persistence)?;
        let row = sqlx::query(
            "INSERT INTO app_users(email,display_name,password_hash,role) VALUES($1,$2,$3,$4) RETURNING id,email,display_name,role,active,created_at",
        )
        .bind(email)
        .bind(display_name)
        .bind(password_hash)
        .bind(role.as_str())
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                CreateAccountError::EmailConflict
            } else {
                CreateAccountError::Persistence
            }
        })?;
        let user_id: Uuid = row
            .try_get("id")
            .map_err(|_| CreateAccountError::Persistence)?;
        let workspace =
            sqlx::query("INSERT INTO workspaces(name,owner_user_id) VALUES($1,$2) RETURNING id")
                .bind(format!("{display_name} — personal"))
                .bind(user_id)
                .fetch_one(&mut *transaction)
                .await
                .map_err(|_| CreateAccountError::Persistence)?;
        let workspace_id: Uuid = workspace
            .try_get("id")
            .map_err(|_| CreateAccountError::Persistence)?;
        sqlx::query(
            "INSERT INTO workspace_memberships(workspace_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(workspace_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|_| CreateAccountError::Persistence)?;
        sqlx::query(
            "INSERT INTO financial_accounts(workspace_id,name,currency) VALUES($1,'Everyday account','EUR')",
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .map_err(|_| CreateAccountError::Persistence)?;
        sqlx::query(
            "INSERT INTO budget_categories(workspace_id,name,kind,color) VALUES ($1,'Income','income','#2f9e72'),($1,'Housing','expense','#8b7cf6'),($1,'Food','expense','#f59e0b'),($1,'Transport','expense','#3b82f6')",
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
            .await
            .map_err(|_| CreateAccountError::Persistence)?;
        sqlx::query(
            "INSERT INTO app_user_roles(user_id,role_id) SELECT $1,id FROM app_roles WHERE name=$2",
        )
        .bind(user_id)
        .bind(role.as_str().to_ascii_uppercase())
        .execute(&mut *transaction)
        .await
        .map_err(|_| CreateAccountError::Persistence)?;
        insert_user_activity(
            &mut transaction,
            user_id,
            actor_id,
            "user_created",
            serde_json::json!({}),
        )
        .await
        .map_err(|_| CreateAccountError::Persistence)?;
        transaction
            .commit()
            .await
            .map_err(|_| CreateAccountError::Persistence)?;
        sqlx::query(
            "SELECT u.id,u.email,u.display_name,u.role,u.active,u.created_at,ARRAY(SELECT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=u.id ORDER BY r.name) AS roles,ARRAY(SELECT DISTINCT rp.permission_name FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id ORDER BY rp.permission_name) AS permissions FROM app_users u WHERE u.id=$1",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| CreateAccountError::Persistence)
        .and_then(|row| account_from_row(&row).map_err(|_| CreateAccountError::Persistence))
    }

    async fn set_active(&self, id: Uuid, active: bool, actor_id: Uuid) -> anyhow::Result<bool> {
        let mut transaction = self.pool.begin().await?;
        let previous_active: Option<bool> =
            sqlx::query_scalar("SELECT active FROM app_users WHERE id=$1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *transaction)
                .await?;
        let Some(previous_active) = previous_active else {
            transaction.commit().await?;
            return Ok(false);
        };
        if previous_active == active {
            transaction.commit().await?;
            return Ok(true);
        }
        sqlx::query("UPDATE app_users SET active=$2 WHERE id=$1")
            .bind(id)
            .bind(active)
            .execute(&mut *transaction)
            .await?;
        insert_user_activity(
            &mut transaction,
            id,
            Some(actor_id),
            if active {
                "user_activated"
            } else {
                "user_deactivated"
            },
            serde_json::json!({}),
        )
        .await?;
        if !active {
            sqlx::query("UPDATE app_api_clients SET active=FALSE WHERE user_id=$1")
                .bind(id)
                .execute(&mut *transaction)
                .await?;
            sqlx::query(
                "DELETE FROM app_api_access_tokens WHERE client_id IN (SELECT id FROM app_api_clients WHERE user_id=$1)",
            )
            .bind(id)
            .execute(&mut *transaction)
            .await?;
            let revoked_sessions = sqlx::query("DELETE FROM app_sessions WHERE user_id=$1")
                .bind(id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
            if revoked_sessions > 0 {
                insert_user_activity(
                    &mut transaction,
                    id,
                    Some(actor_id),
                    "sessions_revoked",
                    serde_json::json!({
                        "count": revoked_sessions,
                        "reason": "user_deactivated"
                    }),
                )
                .await?;
            }
        }
        transaction.commit().await?;
        Ok(true)
    }

    async fn update_account(
        &self,
        id: Uuid,
        email: &str,
        display_name: &str,
        actor_id: Uuid,
    ) -> Result<Option<Account>, UpdateAccountError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .map_err(|_| UpdateAccountError::Persistence)?;
        let previous =
            sqlx::query("SELECT email,display_name FROM app_users WHERE id=$1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|_| UpdateAccountError::Persistence)?;
        let Some(previous) = previous else {
            transaction
                .rollback()
                .await
                .map_err(|_| UpdateAccountError::Persistence)?;
            return Ok(None);
        };
        let previous_email: String = previous
            .try_get("email")
            .map_err(|_| UpdateAccountError::Persistence)?;
        let previous_name: String = previous
            .try_get("display_name")
            .map_err(|_| UpdateAccountError::Persistence)?;
        let row = sqlx::query(
            "UPDATE app_users u SET email=$2,display_name=$3 WHERE id=$1 RETURNING id,email,display_name,role,active,created_at,ARRAY(SELECT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=u.id ORDER BY r.name) AS roles,ARRAY(SELECT DISTINCT rp.permission_name FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id ORDER BY rp.permission_name) AS permissions",
        )
        .bind(id)
        .bind(email)
        .bind(display_name)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                UpdateAccountError::EmailConflict
            } else {
                UpdateAccountError::Persistence
            }
        })?;
        let Some(row) = row else {
            transaction
                .rollback()
                .await
                .map_err(|_| UpdateAccountError::Persistence)?;
            return Ok(None);
        };
        let account = account_from_row(&row).map_err(|_| UpdateAccountError::Persistence)?;
        let mut changed_fields = Vec::new();
        if previous_email != email {
            changed_fields.push("email");
        }
        if previous_name != display_name {
            changed_fields.push("display_name");
        }
        if !changed_fields.is_empty() {
            insert_user_activity(
                &mut transaction,
                id,
                Some(actor_id),
                "user_profile_updated",
                serde_json::json!({ "changed_fields": changed_fields }),
            )
            .await
            .map_err(|_| UpdateAccountError::Persistence)?;
        }
        transaction
            .commit()
            .await
            .map_err(|_| UpdateAccountError::Persistence)?;
        Ok(Some(account))
    }

    async fn change_password_hash(&self, id: Uuid, password_hash: &str) -> anyhow::Result<bool> {
        let mut transaction = self.pool.begin().await?;
        let result =
            sqlx::query("UPDATE app_users SET password_hash=$2 WHERE id=$1 AND active=TRUE")
                .bind(id)
                .bind(password_hash)
                .execute(&mut *transaction)
                .await?;
        if result.rows_affected() == 1 {
            let revoked_sessions = sqlx::query("DELETE FROM app_sessions WHERE user_id=$1")
                .bind(id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
            insert_user_activity(
                &mut transaction,
                id,
                Some(id),
                "password_changed",
                serde_json::json!({}),
            )
            .await?;
            if revoked_sessions > 0 {
                insert_user_activity(
                    &mut transaction,
                    id,
                    Some(id),
                    "sessions_revoked",
                    serde_json::json!({
                        "count": revoked_sessions,
                        "reason": "password_changed"
                    }),
                )
                .await?;
            }
            transaction.commit().await?;
            Ok(true)
        } else {
            transaction.rollback().await?;
            Ok(false)
        }
    }

    async fn has_permission(&self, user_id: Uuid, permission: &str) -> anyhow::Result<bool> {
        let allowed: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=$1 AND (rp.permission_name=$2 OR ($2='users:read' AND rp.permission_name='users:write') OR ($2='roles:read' AND rp.permission_name='roles:write')))",
        )
        .bind(user_id)
        .bind(permission)
        .fetch_one(&self.pool)
        .await?;
        Ok(allowed)
    }

    async fn list_access_roles(&self) -> anyhow::Result<Vec<AccessRole>> {
        let rows = sqlx::query(
            "SELECT r.id,r.name,r.description,r.system,COUNT(DISTINCT ur.user_id)::BIGINT AS user_count,COALESCE(array_agg(DISTINCT rp.permission_name) FILTER (WHERE rp.permission_name IS NOT NULL),ARRAY[]::TEXT[]) AS permissions FROM app_roles r LEFT JOIN app_user_roles ur ON ur.role_id=r.id LEFT JOIN app_role_permissions rp ON rp.role_id=r.id GROUP BY r.id ORDER BY r.system DESC,r.name",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(access_role_from_row).collect()
    }

    async fn list_access_permissions(&self) -> anyhow::Result<Vec<AccessPermission>> {
        let rows = sqlx::query(
            "SELECT name,description,group_name FROM app_permissions ORDER BY group_name,name",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(AccessPermission {
                    name: row.try_get("name")?,
                    description: row.try_get("description")?,
                    group_name: row.try_get("group_name")?,
                })
            })
            .collect()
    }

    async fn create_access_role(
        &self,
        name: &str,
        description: &str,
        permissions: &[String],
    ) -> anyhow::Result<AccessRole> {
        let mut transaction = self.pool.begin().await?;
        let row = sqlx::query("INSERT INTO app_roles(name,description) VALUES($1,$2) RETURNING id")
            .bind(name)
            .bind(description)
            .fetch_one(&mut *transaction)
            .await?;
        let id: Uuid = row.try_get("id")?;
        for permission in permissions {
            sqlx::query("INSERT INTO app_role_permissions(role_id,permission_name) VALUES($1,$2)")
                .bind(id)
                .bind(permission)
                .execute(&mut *transaction)
                .await?;
        }
        sqlx::query(
            "UPDATE app_users u SET role=CASE WHEN EXISTS(SELECT 1 FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=u.id AND rp.permission_name IN ('users:read','users:write','roles:read','roles:write')) THEN 'admin' ELSE 'user' END WHERE u.id IN (SELECT user_id FROM app_user_roles WHERE role_id=$1)",
        )
        .bind(id)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        fetch_access_role(&self.pool, id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Created role disappeared"))
    }

    async fn update_access_role(
        &self,
        id: Uuid,
        description: &str,
        permissions: &[String],
        actor_id: Uuid,
    ) -> anyhow::Result<Option<AccessRole>> {
        let mut transaction = self.pool.begin().await?;
        let role_name: Option<String> = sqlx::query_scalar(
            "SELECT name FROM app_roles WHERE id=$1 AND system=FALSE FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await?;
        let Some(role_name) = role_name else {
            transaction.rollback().await?;
            return Ok(None);
        };
        let previous_permissions: Vec<String> = sqlx::query_scalar(
            "SELECT permission_name FROM app_role_permissions WHERE role_id=$1 ORDER BY permission_name",
        )
        .bind(id)
        .fetch_all(&mut *transaction)
        .await?;
        sqlx::query("UPDATE app_roles SET description=$2 WHERE id=$1")
            .bind(id)
            .bind(description)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("DELETE FROM app_role_permissions WHERE role_id=$1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        for permission in permissions {
            sqlx::query("INSERT INTO app_role_permissions(role_id,permission_name) VALUES($1,$2)")
                .bind(id)
                .bind(permission)
                .execute(&mut *transaction)
                .await?;
        }
        let mut current_permissions = permissions.to_vec();
        current_permissions.sort();
        if previous_permissions != current_permissions {
            let user_ids: Vec<Uuid> =
                sqlx::query_scalar("SELECT user_id FROM app_user_roles WHERE role_id=$1")
                    .bind(id)
                    .fetch_all(&mut *transaction)
                    .await?;
            for user_id in user_ids {
                insert_user_activity(
                    &mut transaction,
                    user_id,
                    Some(actor_id),
                    "role_permissions_changed",
                    serde_json::json!({
                        "role": &role_name,
                        "permissions_before": &previous_permissions,
                        "permissions_after": &current_permissions
                    }),
                )
                .await?;
            }
        }
        transaction.commit().await?;
        fetch_access_role(&self.pool, id).await
    }

    async fn delete_access_role(&self, id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "DELETE FROM app_roles WHERE id=$1 AND system=FALSE AND NOT EXISTS(SELECT 1 FROM app_user_roles WHERE role_id=$1)",
        )
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn get_user_roles(&self, user_id: Uuid) -> anyhow::Result<Vec<AccessRole>> {
        let rows = sqlx::query(
            "SELECT r.id,r.name,r.description,r.system,COUNT(DISTINCT ur.user_id)::BIGINT AS user_count,COALESCE(array_agg(DISTINCT rp.permission_name) FILTER (WHERE rp.permission_name IS NOT NULL),ARRAY[]::TEXT[]) AS permissions FROM app_user_roles selected JOIN app_roles r ON r.id=selected.role_id LEFT JOIN app_user_roles ur ON ur.role_id=r.id LEFT JOIN app_role_permissions rp ON rp.role_id=r.id WHERE selected.user_id=$1 GROUP BY r.id ORDER BY r.system DESC,r.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(access_role_from_row).collect()
    }

    async fn set_user_roles(
        &self,
        user_id: Uuid,
        role_ids: &[Uuid],
        actor_id: Uuid,
    ) -> anyhow::Result<bool> {
        let mut transaction = self.pool.begin().await?;
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM app_users WHERE id=$1)")
            .bind(user_id)
            .fetch_one(&mut *transaction)
            .await?;
        if !exists {
            transaction.rollback().await?;
            return Ok(false);
        }
        let role_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*)::BIGINT FROM app_roles WHERE id=ANY($1)")
                .bind(role_ids)
                .fetch_one(&mut *transaction)
                .await?;
        if role_count != role_ids.len() as i64 {
            transaction.rollback().await?;
            anyhow::bail!("Unknown role id");
        }
        let roles_before: Vec<String> = sqlx::query_scalar(
            "SELECT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=$1 ORDER BY r.name",
        )
        .bind(user_id)
        .fetch_all(&mut *transaction)
        .await?;
        sqlx::query("DELETE FROM app_user_roles WHERE user_id=$1")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        for role_id in role_ids {
            sqlx::query("INSERT INTO app_user_roles(user_id,role_id) VALUES($1,$2)")
                .bind(user_id)
                .bind(role_id)
                .execute(&mut *transaction)
                .await?;
        }
        let admin_access: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM app_user_roles ur JOIN app_role_permissions rp ON rp.role_id=ur.role_id WHERE ur.user_id=$1 AND rp.permission_name IN ('users:read','users:write','roles:read','roles:write'))",
        )
        .bind(user_id)
        .fetch_one(&mut *transaction)
        .await?;
        sqlx::query("UPDATE app_users SET role=$2 WHERE id=$1")
            .bind(user_id)
            .bind(if admin_access { "admin" } else { "user" })
            .execute(&mut *transaction)
            .await?;
        let roles_after: Vec<String> = sqlx::query_scalar(
            "SELECT r.name FROM app_user_roles ur JOIN app_roles r ON r.id=ur.role_id WHERE ur.user_id=$1 ORDER BY r.name",
        )
        .bind(user_id)
        .fetch_all(&mut *transaction)
        .await?;
        if roles_before != roles_after {
            insert_user_activity(
                &mut transaction,
                user_id,
                Some(actor_id),
                "roles_changed",
                serde_json::json!({
                    "roles_before": roles_before,
                    "roles_after": roles_after
                }),
            )
            .await?;
        }
        transaction.commit().await?;
        Ok(true)
    }
}

async fn insert_user_activity(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    target_user_id: Uuid,
    actor_user_id: Option<Uuid>,
    event_type: &str,
    details: serde_json::Value,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO app_user_activity_events(target_user_id,actor_user_id,event_type,details) VALUES($1,$2,$3,$4)",
    )
    .bind(target_user_id)
    .bind(actor_user_id)
    .bind(event_type)
    .bind(details)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn fetch_access_role(pool: &PgPool, id: Uuid) -> anyhow::Result<Option<AccessRole>> {
    let row = sqlx::query(
        "SELECT r.id,r.name,r.description,r.system,COUNT(DISTINCT ur.user_id)::BIGINT AS user_count,COALESCE(array_agg(DISTINCT rp.permission_name) FILTER (WHERE rp.permission_name IS NOT NULL),ARRAY[]::TEXT[]) AS permissions FROM app_roles r LEFT JOIN app_user_roles ur ON ur.role_id=r.id LEFT JOIN app_role_permissions rp ON rp.role_id=r.id WHERE r.id=$1 GROUP BY r.id",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(access_role_from_row).transpose()
}

fn access_role_from_row(row: &sqlx::postgres::PgRow) -> anyhow::Result<AccessRole> {
    Ok(AccessRole {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        system: row.try_get("system")?,
        user_count: row.try_get("user_count")?,
        permissions: row.try_get("permissions")?,
    })
}

fn account_from_row(row: &sqlx::postgres::PgRow) -> anyhow::Result<Account> {
    let role: String = row.try_get("role")?;
    let role = match role.as_str() {
        "admin" => Role::Admin,
        "user" => Role::User,
        _ => anyhow::bail!("Unknown account role in database"),
    };
    Ok(Account {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        role,
        active: row.try_get("active")?,
        created_at: row.try_get("created_at")?,
        roles: row.try_get("roles")?,
        permissions: row.try_get("permissions")?,
    })
}
