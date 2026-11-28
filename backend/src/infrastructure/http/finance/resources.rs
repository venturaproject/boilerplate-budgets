use super::*;
use crate::domain::finance::{
    AccountBalanceThreshold, FinancialAlertSettings, FinancialAlertSnapshot,
};

#[derive(Deserialize)]
pub(in crate::infrastructure::http) struct SaveFinancialAlertSettings {
    budget_warning_percent: u8,
    account_balance_thresholds: Vec<AccountBalanceThresholdInput>,
}

#[derive(Deserialize)]
pub(in crate::infrastructure::http) struct AccountBalanceThresholdInput {
    account_id: Uuid,
    threshold_minor: i64,
}

#[derive(Serialize)]
pub(in crate::infrastructure::http) struct FinancialAlertSettingsResponse {
    budget_warning_percent: u8,
    account_balance_thresholds: Vec<AccountBalanceThresholdResponse>,
}

#[derive(Serialize)]
pub(in crate::infrastructure::http) struct AccountBalanceThresholdResponse {
    account_id: Uuid,
    threshold_minor: i64,
}

impl From<FinancialAlertSettings> for FinancialAlertSettingsResponse {
    fn from(settings: FinancialAlertSettings) -> Self {
        Self {
            budget_warning_percent: settings.budget_warning_percent,
            account_balance_thresholds: settings
                .account_balance_thresholds
                .into_iter()
                .map(|threshold| AccountBalanceThresholdResponse {
                    account_id: threshold.account_id,
                    threshold_minor: threshold.threshold_minor,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub(in crate::infrastructure::http) struct FinancialAlertSnapshotResponse {
    budget_warning_percent: u8,
    budget_alerts: Vec<BudgetThresholdAlertResponse>,
    low_balance_alerts: Vec<AccountBalanceAlertResponse>,
}

#[derive(Serialize)]
struct BudgetThresholdAlertResponse {
    category_id: Uuid,
    category_name: String,
    color: String,
    planned_minor: i64,
    spent_minor: i64,
    percent_used: u32,
}

#[derive(Serialize)]
struct AccountBalanceAlertResponse {
    account_id: Uuid,
    account_name: String,
    currency: String,
    balance_minor: i64,
    threshold_minor: i64,
}

impl From<FinancialAlertSnapshot> for FinancialAlertSnapshotResponse {
    fn from(snapshot: FinancialAlertSnapshot) -> Self {
        Self {
            budget_warning_percent: snapshot.budget_warning_percent,
            budget_alerts: snapshot
                .budget_alerts
                .into_iter()
                .map(|alert| BudgetThresholdAlertResponse {
                    category_id: alert.category_id,
                    category_name: alert.category_name,
                    color: alert.color,
                    planned_minor: alert.planned_minor,
                    spent_minor: alert.spent_minor,
                    percent_used: alert.percent_used,
                })
                .collect(),
            low_balance_alerts: snapshot
                .low_balance_alerts
                .into_iter()
                .map(|alert| AccountBalanceAlertResponse {
                    account_id: alert.account_id,
                    account_name: alert.account_name,
                    currency: alert.currency.code().to_owned(),
                    balance_minor: alert.balance_minor,
                    threshold_minor: alert.threshold_minor,
                })
                .collect(),
        }
    }
}

pub(in crate::infrastructure::http) async fn get_financial_alerts(
    State(state): State<HttpState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<MonthQuery>,
) -> Result<Json<FinancialAlertSnapshotResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "allocations:read").await?;
    state
        .finance
        .financial_alerts(user_id, query.month)
        .await
        .map(FinancialAlertSnapshotResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn get_financial_alert_settings(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<FinancialAlertSettingsResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "allocations:read").await?;
    state
        .finance
        .financial_alert_settings(user_id)
        .await
        .map(FinancialAlertSettingsResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn save_financial_alert_settings(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<SaveFinancialAlertSettings>,
) -> Result<Json<FinancialAlertSettingsResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "allocations:write").await?;
    let settings = FinancialAlertSettings {
        budget_warning_percent: input.budget_warning_percent,
        account_balance_thresholds: input
            .account_balance_thresholds
            .into_iter()
            .map(|threshold| AccountBalanceThreshold {
                account_id: threshold.account_id,
                threshold_minor: threshold.threshold_minor,
            })
            .collect(),
    };
    state
        .finance
        .save_financial_alert_settings(user_id, &settings)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(settings.into()))
}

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
