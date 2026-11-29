use sqlx::{PgPool, Row, postgres::PgRow};
use uuid::Uuid;

use crate::{
    application::notifications::NotificationRepository,
    domain::notifications::{Notification, NotificationPayload},
};

pub struct PostgresNotificationRepository {
    pool: PgPool,
}

impl PostgresNotificationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl NotificationRepository for PostgresNotificationRepository {
    async fn list_for_user(&self, user_id: Uuid) -> anyhow::Result<Vec<Notification>> {
        sqlx::query(
            "SELECT id,workspace_id,event_type,entity_type,entity_id,payload,created_at,read_at FROM notifications WHERE recipient_user_id=$1 ORDER BY created_at DESC LIMIT 100",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(notification_from_row)
        .collect()
    }

    async fn mark_read(&self, user_id: Uuid, notification_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE notifications SET read_at=COALESCE(read_at,now()) WHERE recipient_user_id=$1 AND id=$2",
        )
        .bind(user_id)
        .bind(notification_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn mark_all_read(&self, user_id: Uuid) -> anyhow::Result<u64> {
        let result = sqlx::query(
            "UPDATE notifications SET read_at=now() WHERE recipient_user_id=$1 AND read_at IS NULL",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    async fn delete(&self, user_id: Uuid, notification_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query("DELETE FROM notifications WHERE recipient_user_id=$1 AND id=$2")
            .bind(user_id)
            .bind(notification_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete_all(&self, user_id: Uuid) -> anyhow::Result<u64> {
        let result = sqlx::query("DELETE FROM notifications WHERE recipient_user_id=$1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
}

fn notification_from_row(row: &PgRow) -> anyhow::Result<Notification> {
    let payload: serde_json::Value = row.try_get("payload")?;
    Ok(Notification {
        id: row.try_get("id")?,
        workspace_id: row.try_get("workspace_id")?,
        event_type: row.try_get("event_type")?,
        entity_type: row.try_get("entity_type")?,
        entity_id: row.try_get("entity_id")?,
        payload: NotificationPayload {
            name: payload_string(&payload, "name"),
            note: payload_string(&payload, "note"),
            kind: payload_string(&payload, "kind"),
            amount_minor: payload
                .get("amount_minor")
                .and_then(serde_json::Value::as_i64),
            currency: payload_string(&payload, "currency"),
            occurred_on: payload_string(&payload, "occurred_on"),
            next_due_on: payload_string(&payload, "next_due_on"),
            month: payload_string(&payload, "month"),
            planned_minor: payload
                .get("planned_minor")
                .and_then(serde_json::Value::as_i64),
            threshold_minor: payload
                .get("threshold_minor")
                .and_then(serde_json::Value::as_i64),
            percent_used: payload
                .get("percent_used")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u32::try_from(value).ok()),
        },
        created_at: row.try_get("created_at")?,
        read_at: row.try_get("read_at")?,
    })
}

fn payload_string(payload: &serde_json::Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}
