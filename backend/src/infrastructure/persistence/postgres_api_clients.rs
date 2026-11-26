use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::api_client::{ApiAccess, ApiClient, ApiClientRepository};

pub struct PostgresApiClientRepository {
    pool: PgPool,
}

impl PostgresApiClientRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl ApiClientRepository for PostgresApiClientRepository {
    async fn list(&self, user_id: Uuid) -> anyhow::Result<Vec<ApiClient>> {
        sqlx::query(
            "SELECT id,client_id,name,scopes,active,created_at,last_used_at FROM app_api_clients WHERE user_id=$1 ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(client_from_row)
        .collect()
    }

    async fn create(
        &self,
        user_id: Uuid,
        client_id: &str,
        name: &str,
        secret_hash: &str,
        scopes: &[String],
    ) -> anyhow::Result<ApiClient> {
        let row = sqlx::query(
            "INSERT INTO app_api_clients(client_id,name,secret_hash,user_id,scopes) SELECT $1,$2,$3,$4,$5 WHERE EXISTS(SELECT 1 FROM app_users WHERE id=$4 AND active=TRUE) RETURNING id,client_id,name,scopes,active,created_at,last_used_at",
        )
        .bind(client_id)
        .bind(name)
        .bind(secret_hash)
        .bind(user_id)
        .bind(scopes)
        .fetch_one(&self.pool)
        .await?;
        client_from_row(&row)
    }

    async fn revoke(&self, user_id: Uuid, id: Uuid) -> anyhow::Result<bool> {
        let mut transaction = self.pool.begin().await?;
        let result = sqlx::query(
            "UPDATE app_api_clients SET active=FALSE WHERE id=$1 AND user_id=$2 AND active=TRUE",
        )
        .bind(id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
        if result.rows_affected() == 1 {
            sqlx::query("DELETE FROM app_api_access_tokens WHERE client_id=$1")
                .bind(id)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(result.rows_affected() == 1)
    }

    async fn issue_access_token(
        &self,
        client_id: &str,
        secret_hash: &str,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<Option<Vec<String>>> {
        let mut transaction = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT id,scopes FROM app_api_clients WHERE client_id=$1 AND secret_hash=$2 AND active=TRUE AND EXISTS(SELECT 1 FROM app_users WHERE id=user_id AND active=TRUE) FOR UPDATE",
        )
        .bind(client_id)
        .bind(secret_hash)
        .fetch_optional(&mut *transaction)
        .await?;
        let Some(row) = row else {
            transaction.rollback().await?;
            return Ok(None);
        };
        let id: Uuid = row.try_get("id")?;
        let scopes: Vec<String> = row.try_get("scopes")?;
        sqlx::query("DELETE FROM app_api_access_tokens WHERE client_id=$1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT INTO app_api_access_tokens(token_hash,client_id,scopes,expires_at) VALUES($1,$2,$3,$4)",
        )
        .bind(token_hash)
        .bind(id)
        .bind(&scopes)
        .bind(expires_at)
        .execute(&mut *transaction)
        .await?;
        sqlx::query("UPDATE app_api_clients SET last_used_at=now() WHERE id=$1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(Some(scopes))
    }

    async fn find_access(&self, token_hash: &str) -> anyhow::Result<Option<ApiAccess>> {
        let row = sqlx::query(
            "SELECT c.user_id,t.scopes FROM app_api_access_tokens t JOIN app_api_clients c ON c.id=t.client_id JOIN app_users u ON u.id=c.user_id WHERE t.token_hash=$1 AND t.expires_at>now() AND c.active=TRUE AND u.active=TRUE",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(ApiAccess {
                user_id: row.try_get("user_id")?,
                scopes: row.try_get("scopes")?,
            })
        })
        .transpose()
    }
}

fn client_from_row(row: &sqlx::postgres::PgRow) -> anyhow::Result<ApiClient> {
    Ok(ApiClient {
        id: row.try_get("id")?,
        client_id: row.try_get("client_id")?,
        name: row.try_get("name")?,
        scopes: row.try_get("scopes")?,
        active: row.try_get("active")?,
        created_at: row.try_get("created_at")?,
        last_used_at: row.try_get("last_used_at")?,
    })
}
