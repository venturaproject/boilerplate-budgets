use super::*;

pub(super) async fn list_api_clients(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ApiClientResponse>>, FinanceApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| FinanceApiError::Auth(error.0))?;
    let clients = state.api_clients.list(account.id).await?;
    Ok(Json(
        clients.into_iter().map(ApiClientResponse::from).collect(),
    ))
}

pub(super) async fn list_api_client_scopes(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<&'static str>>, FinanceApiError> {
    authenticated_account(&state, &headers)
        .await
        .map_err(|error| FinanceApiError::Auth(error.0))?;
    Ok(Json(API_CLIENT_SCOPES.to_vec()))
}

pub(super) async fn create_api_client(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateApiClient>,
) -> Result<(StatusCode, Json<serde_json::Value>), FinanceApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| FinanceApiError::Auth(error.0))?;
    let created = state
        .api_clients
        .create(account.id, &input.name, input.scopes)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "client": ApiClientResponse::from(created.client),
            "secret": created.secret
        })),
    ))
}

pub(super) async fn revoke_api_client(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let account = authenticated_account(&state, &headers)
        .await
        .map_err(|error| FinanceApiError::Auth(error.0))?;
    state.api_clients.revoke(account.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn issue_api_token(
    State(state): State<HttpState>,
    Form(input): Form<IssueApiToken>,
) -> Result<Json<ApiTokenResponse>, FinanceApiError> {
    if input.grant_type != "client_credentials" {
        return Err(FinanceApiError::ApiClient(ApiClientError::InvalidInput));
    }
    let token = state
        .api_clients
        .issue_token(&input.client_id, &input.client_secret)
        .await?;
    Ok(Json(ApiTokenResponse {
        access_token: token.access_token,
        token_type: token.token_type,
        expires_in: token.expires_in,
        scopes: token.scopes,
    }))
}
