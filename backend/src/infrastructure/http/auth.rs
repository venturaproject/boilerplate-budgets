use super::*;

pub(super) async fn login(
    State(state): State<HttpState>,
    Json(input): Json<Credentials>,
) -> Result<Response, ApiError> {
    let login = state
        .auth
        .login(&input.email, &input.password)
        .await
        .map_err(ApiError)?;
    let mut response = Json(AccountResponse::from(login.account)).into_response();
    set_session_cookie(&mut response, &login.raw_token, state.cookie_secure);
    Ok(response)
}

pub(super) async fn me(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<AccountResponse>, ApiError> {
    let account = authenticated_account(&state, &headers).await?;
    Ok(Json(AccountResponse::from(account)))
}

pub(super) async fn logout(State(state): State<HttpState>, headers: HeaderMap) -> Response {
    let token = session_token(&headers);
    if let Err(error) = state.auth.logout(token).await {
        tracing::warn!(error = ?error, "Failed to delete auth session");
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    clear_session_cookie(&mut response, state.cookie_secure);
    response
}

pub(super) async fn list_users(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AccountResponse>>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let accounts = state.auth.list_accounts(&actor).await.map_err(ApiError)?;
    Ok(Json(
        accounts.into_iter().map(AccountResponse::from).collect(),
    ))
}

pub(super) async fn create_user(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateUser>,
) -> Result<(StatusCode, Json<AccountResponse>), ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let created = state
        .auth
        .create_user(&actor, &input.email, &input.display_name, &input.password)
        .await
        .map_err(ApiError)?;
    Ok((StatusCode::CREATED, Json(AccountResponse::from(created))))
}

pub(super) async fn set_user_active(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<SetActive>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    state
        .auth
        .set_user_active(&actor, id, input.active)
        .await
        .map_err(ApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn update_user(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateUser>,
) -> Result<Json<AccountResponse>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let updated = state
        .auth
        .update_user(&actor, id, &input.email, &input.display_name)
        .await
        .map_err(ApiError)?;
    Ok(Json(AccountResponse::from(updated)))
}

pub(super) async fn list_roles(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AccessRoleResponse>>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let roles = state.auth.list_roles(&actor).await.map_err(ApiError)?;
    Ok(Json(
        roles.into_iter().map(AccessRoleResponse::from).collect(),
    ))
}

pub(super) async fn list_permissions(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AccessPermissionResponse>>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let permissions = state
        .auth
        .list_permissions(&actor)
        .await
        .map_err(ApiError)?;
    Ok(Json(
        permissions
            .into_iter()
            .map(AccessPermissionResponse::from)
            .collect(),
    ))
}

pub(super) async fn create_role(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<AccessRoleInput>,
) -> Result<(StatusCode, Json<AccessRoleResponse>), ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let role = state
        .auth
        .create_role(&actor, &input.name, &input.description, &input.permissions)
        .await
        .map_err(ApiError)?;
    Ok((StatusCode::CREATED, Json(AccessRoleResponse::from(role))))
}

pub(super) async fn update_role(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<AccessRoleUpdate>,
) -> Result<Json<AccessRoleResponse>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let role = state
        .auth
        .update_role(&actor, id, &input.description, &input.permissions)
        .await
        .map_err(ApiError)?;
    Ok(Json(AccessRoleResponse::from(role)))
}

pub(super) async fn delete_role(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    state.auth.delete_role(&actor, id).await.map_err(ApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn get_user_roles(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AccessRoleResponse>>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let roles = state
        .auth
        .get_user_roles(&actor, id)
        .await
        .map_err(ApiError)?;
    Ok(Json(
        roles.into_iter().map(AccessRoleResponse::from).collect(),
    ))
}

#[derive(Deserialize)]
pub(super) struct UserActivityQuery {
    page: Option<u32>,
    page_size: Option<u32>,
}

pub(super) async fn get_user_activity(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<UserActivityQuery>,
) -> Result<Json<UserActivityPageResponse>, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let page = state
        .auth
        .list_user_activity(
            &actor,
            id,
            query.page.unwrap_or(1),
            query.page_size.unwrap_or(20),
        )
        .await
        .map_err(ApiError)?;
    Ok(Json(UserActivityPageResponse {
        items: page
            .items
            .into_iter()
            .map(|event| UserActivityEventResponse {
                id: event.id,
                event_type: event.event_type,
                actor_display_name: event.actor_display_name,
                actor_email: event.actor_email,
                details: event.details,
                created_at: event.created_at,
            })
            .collect(),
        total: page.total,
        page: page.page,
        page_size: page.page_size,
    }))
}

pub(super) async fn set_user_roles(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<UserRolesInput>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    state
        .auth
        .set_user_roles(&actor, id, &input.role_ids)
        .await
        .map_err(ApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn change_password(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<ChangePassword>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    state
        .auth
        .change_password(&actor, &input.current_password, &input.new_password)
        .await
        .map_err(ApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn get_avatar(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let account = authenticated_account(&state, &headers).await?;
    let (content_type, bytes) = state
        .auth
        .get_avatar(&account)
        .await
        .map_err(ApiError)?
        .ok_or(ApiError(AuthError::NotFound))?;
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| {
            ApiError(AuthError::Internal(anyhow::anyhow!(
                "invalid avatar response"
            )))
        })
}

pub(super) async fn get_user_avatar(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let actor = authenticated_account(&state, &headers).await?;
    let (content_type, bytes) = state
        .auth
        .get_user_avatar(&actor, id)
        .await
        .map_err(ApiError)?
        .ok_or(ApiError(AuthError::NotFound))?;
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| {
            ApiError(AuthError::Internal(anyhow::anyhow!(
                "invalid avatar response"
            )))
        })
}

pub(super) async fn upload_avatar(
    State(state): State<HttpState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<StatusCode, ApiError> {
    if let (Some(origin), Some(host)) = (
        headers
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok()),
        headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok()),
    ) {
        let origin_host = origin
            .split_once("://")
            .map(|(_, rest)| rest.split('/').next().unwrap_or_default());
        if origin_host != Some(host) {
            return Err(ApiError(AuthError::Forbidden));
        }
    }
    let account = authenticated_account(&state, &headers).await?;
    let mut avatar = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError(AuthError::InvalidInput))?
    {
        if field.name() != Some("avatar") || avatar.is_some() {
            return Err(ApiError(AuthError::InvalidInput));
        }
        let claimed_type = field.content_type().unwrap_or_default().to_owned();
        let bytes = field
            .bytes()
            .await
            .map_err(|_| ApiError(AuthError::InvalidInput))?;
        if bytes.len() > MAX_AVATAR_BYTES {
            return Err(ApiError(AuthError::InvalidInput));
        }
        let content_type = detect_avatar_type(&bytes).ok_or(ApiError(AuthError::InvalidInput))?;
        if claimed_type != content_type {
            return Err(ApiError(AuthError::InvalidInput));
        }
        avatar = Some((content_type, bytes));
    }
    let (content_type, bytes) = avatar.ok_or(ApiError(AuthError::InvalidInput))?;
    state
        .auth
        .save_avatar(&account, content_type, &bytes)
        .await
        .map_err(ApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn detect_avatar_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && bytes.len() >= 33
        && bytes.get(12..16) == Some(b"IHDR")
    {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") && bytes.ends_with(b"\xff\xd9") {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}
