use std::sync::Arc;

use thiserror::Error;
use uuid::Uuid;

use crate::domain::notifications::Notification;

#[async_trait::async_trait]
pub trait NotificationRepository: Send + Sync {
    async fn list_for_user(&self, user_id: Uuid) -> anyhow::Result<Vec<Notification>>;
    async fn mark_read(&self, user_id: Uuid, notification_id: Uuid) -> anyhow::Result<bool>;
    async fn mark_all_read(&self, user_id: Uuid) -> anyhow::Result<u64>;
    async fn delete(&self, user_id: Uuid, notification_id: Uuid) -> anyhow::Result<bool>;
    async fn delete_all(&self, user_id: Uuid) -> anyhow::Result<u64>;
}

#[derive(Debug, Error)]
pub enum NotificationError {
    #[error("not_found")]
    NotFound,
    #[error("internal_error")]
    Internal(#[source] anyhow::Error),
}

impl NotificationError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::Internal(_) => "internal_error",
        }
    }
}

pub struct NotificationService {
    repository: Arc<dyn NotificationRepository>,
}

impl NotificationService {
    pub fn new(repository: Arc<dyn NotificationRepository>) -> Self {
        Self { repository }
    }

    pub async fn list(&self, user_id: Uuid) -> Result<Vec<Notification>, NotificationError> {
        self.repository
            .list_for_user(user_id)
            .await
            .map_err(internal)
    }

    pub async fn mark_read(
        &self,
        user_id: Uuid,
        notification_id: Uuid,
    ) -> Result<(), NotificationError> {
        if self
            .repository
            .mark_read(user_id, notification_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(NotificationError::NotFound)
        }
    }

    pub async fn mark_all_read(&self, user_id: Uuid) -> Result<(), NotificationError> {
        self.repository
            .mark_all_read(user_id)
            .await
            .map(|_| ())
            .map_err(internal)
    }

    pub async fn delete(
        &self,
        user_id: Uuid,
        notification_id: Uuid,
    ) -> Result<(), NotificationError> {
        if self
            .repository
            .delete(user_id, notification_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(NotificationError::NotFound)
        }
    }

    pub async fn delete_all(&self, user_id: Uuid) -> Result<(), NotificationError> {
        self.repository
            .delete_all(user_id)
            .await
            .map(|_| ())
            .map_err(internal)
    }
}

fn internal(error: anyhow::Error) -> NotificationError {
    NotificationError::Internal(error)
}
