use super::*;

pub(super) async fn list_notifications(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<NotificationResponse>>, NotificationApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| NotificationApiError::Auth(error.0))?;
    let notifications = state
        .notifications
        .list(account.id)
        .await
        .map_err(NotificationApiError::Notification)?;
    Ok(Json(
        notifications
            .into_iter()
            .map(NotificationResponse::from)
            .collect(),
    ))
}

pub(super) async fn mark_notification_read(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, NotificationApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| NotificationApiError::Auth(error.0))?;
    state
        .notifications
        .mark_read(account.id, id)
        .await
        .map_err(NotificationApiError::Notification)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn mark_all_notifications_read(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<StatusCode, NotificationApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| NotificationApiError::Auth(error.0))?;
    state
        .notifications
        .mark_all_read(account.id)
        .await
        .map_err(NotificationApiError::Notification)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_notification(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, NotificationApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| NotificationApiError::Auth(error.0))?;
    state
        .notifications
        .delete(account.id, id)
        .await
        .map_err(NotificationApiError::Notification)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_all_notifications(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<StatusCode, NotificationApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| NotificationApiError::Auth(error.0))?;
    state
        .notifications
        .delete_all(account.id)
        .await
        .map_err(NotificationApiError::Notification)?;
    Ok(StatusCode::NO_CONTENT)
}
