use super::*;

pub(in crate::infrastructure::http) async fn get_workspace(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<WorkspaceResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "workspace:read").await?;
    state
        .finance
        .workspace(user_id)
        .await
        .map(WorkspaceResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn list_categories(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CategoryResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:read").await?;
    state
        .finance
        .categories(user_id)
        .await
        .map(|items| Json(items.into_iter().map(CategoryResponse::from).collect()))
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn list_archived_categories(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CategoryResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:read").await?;
    state
        .finance
        .archived_categories(user_id)
        .await
        .map(|items| Json(items.into_iter().map(CategoryResponse::from).collect()))
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn create_category(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateCategory>,
) -> Result<(StatusCode, Json<CategoryResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:write").await?;
    let category = state
        .finance
        .create_category(
            user_id,
            &input.name,
            &input.kind,
            &input.color,
            input.parent_id,
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((StatusCode::CREATED, Json(CategoryResponse::from(category))))
}

pub(in crate::infrastructure::http) async fn update_category(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateCategory>,
) -> Result<Json<CategoryResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:write").await?;
    let category = state
        .finance
        .update_category(user_id, id, &input.name, &input.color)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(CategoryResponse::from(category)))
}

pub(in crate::infrastructure::http) async fn archive_category(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:archive").await?;
    state
        .finance
        .archive_category(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn restore_category(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:archive").await?;
    state
        .finance
        .restore_category(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn list_financial_accounts(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<FinancialAccountResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:read").await?;
    state
        .finance
        .accounts(user_id)
        .await
        .map(|items| {
            Json(
                items
                    .into_iter()
                    .map(FinancialAccountResponse::from)
                    .collect(),
            )
        })
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn list_archived_financial_accounts(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<FinancialAccountResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:read").await?;
    state
        .finance
        .archived_accounts(user_id)
        .await
        .map(|items| {
            Json(
                items
                    .into_iter()
                    .map(FinancialAccountResponse::from)
                    .collect(),
            )
        })
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn create_financial_account(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateFinancialAccount>,
) -> Result<(StatusCode, Json<FinancialAccountResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:write").await?;
    let financial_account = state
        .finance
        .create_account(
            user_id,
            &input.name,
            &input.currency,
            input.opening_balance_minor,
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((
        StatusCode::CREATED,
        Json(FinancialAccountResponse::from(financial_account)),
    ))
}

pub(in crate::infrastructure::http) async fn update_financial_account(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateFinancialAccount>,
) -> Result<Json<FinancialAccountResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:write").await?;
    let updated = state
        .finance
        .update_account(user_id, id, &input.name, input.opening_balance_minor)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(FinancialAccountResponse::from(updated)))
}

pub(in crate::infrastructure::http) async fn archive_financial_account(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:archive").await?;
    state
        .finance
        .archive_account(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn restore_financial_account(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "accounts:archive").await?;
    state
        .finance
        .restore_account(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}
