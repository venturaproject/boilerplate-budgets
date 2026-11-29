use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationPayload {
    pub name: Option<String>,
    pub note: Option<String>,
    pub kind: Option<String>,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    pub occurred_on: Option<String>,
    pub next_due_on: Option<String>,
    pub month: Option<String>,
    pub planned_minor: Option<i64>,
    pub threshold_minor: Option<i64>,
    pub percent_used: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: Uuid,
    pub workspace_id: Option<Uuid>,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub payload: NotificationPayload,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
}
