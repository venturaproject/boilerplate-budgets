use super::*;

pub(in crate::infrastructure::http) async fn get_month_overview(
    State(state): State<HttpState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<MonthQuery>,
) -> Result<Json<MonthOverviewResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "allocations:read").await?;
    state
        .finance
        .month_overview(user_id, query.month)
        .await
        .map(MonthOverviewResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn get_financial_report(
    State(state): State<HttpState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<FinancialReportQuery>,
) -> Result<Json<FinancialReportResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "reports:read").await?;
    state
        .finance
        .financial_report(
            user_id,
            FinancialReportFilters {
                date_from: query.date_from,
                date_to: query.date_to,
                account_id: query.account_id,
                category_id: query.category_id,
            },
        )
        .await
        .map(FinancialReportResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn list_savings_goals(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SavingsGoalResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:read").await?;
    state
        .finance
        .savings_goals(user_id)
        .await
        .map(|goals| Json(goals.into_iter().map(SavingsGoalResponse::from).collect()))
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn create_savings_goal(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<SaveSavingsGoal>,
) -> Result<(StatusCode, Json<SavingsGoalResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:write").await?;
    let goal = state
        .finance
        .create_savings_goal(
            user_id,
            &input.name,
            input.category_id,
            input.target_minor,
            input.target_date,
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((StatusCode::CREATED, Json(SavingsGoalResponse::from(goal))))
}

pub(in crate::infrastructure::http) async fn update_savings_goal(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<SaveSavingsGoal>,
) -> Result<Json<SavingsGoalResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:write").await?;
    state
        .finance
        .update_savings_goal(
            user_id,
            id,
            &input.name,
            input.category_id,
            input.target_minor,
            input.target_date,
        )
        .await
        .map(SavingsGoalResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn delete_savings_goal(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "categories:write").await?;
    state
        .finance
        .delete_savings_goal(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}
