use std::sync::Arc;

mod api_clients;
mod auth;
mod finance;
mod notifications;

use api_clients::*;
use auth::*;
use finance::*;
use notifications::*;

use axum::{
    Json, Router,
    body::Body,
    extract::{Form, Multipart},
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    application::{
        api_clients::{ApiClientError, ApiClientService},
        auth::{AuthError, AuthService, SESSION_TTL_SECONDS},
        finance::{FinanceError, FinanceService},
        notifications::{NotificationError, NotificationService},
    },
    domain::{
        api_client::{API_CLIENT_SCOPES, ApiClient},
        auth::{AccessPermission, AccessRole, Account},
        budget::TransactionKind,
        finance::{
            BudgetCategory, Debt, DebtDraft, DebtPlan, DebtRepaymentStrategy, FinancialAccount,
            FinancialReport, FinancialReportFilters, FinancialTransaction, MonthOverview,
            RecurrenceFrequency, RecurringTransaction, SavingsGoal, SavingsGoalDraft,
            TransactionClassificationRule, TransactionDraft, TransactionFilters, TransactionPage,
            TransactionSortField, Workspace,
        },
        notifications::{Notification, NotificationPayload},
    },
};

const SESSION_COOKIE: &str = "budgets_session";
const MAX_AVATAR_BYTES: usize = 1024 * 1024;

#[derive(Clone)]
struct HttpState {
    auth: Arc<AuthService>,
    finance: Arc<FinanceService>,
    notifications: Arc<NotificationService>,
    api_clients: Arc<ApiClientService>,
    cookie_secure: bool,
}

#[derive(Deserialize)]
struct CreateApiClient {
    name: String,
    scopes: Vec<String>,
}

#[derive(Serialize)]
struct ApiClientResponse {
    id: Uuid,
    client_id: String,
    name: String,
    scopes: Vec<String>,
    active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<ApiClient> for ApiClientResponse {
    fn from(client: ApiClient) -> Self {
        Self {
            id: client.id,
            client_id: client.client_id,
            name: client.name,
            scopes: client.scopes,
            active: client.active,
            created_at: client.created_at,
            last_used_at: client.last_used_at,
        }
    }
}

#[derive(Deserialize)]
struct IssueApiToken {
    grant_type: String,
    client_id: String,
    client_secret: String,
}

#[derive(Serialize)]
struct ApiTokenResponse {
    access_token: String,
    token_type: &'static str,
    expires_in: i64,
    scopes: Vec<String>,
}

struct ApiError(AuthError);

enum FinanceApiError {
    Auth(AuthError),
    ApiClient(ApiClientError),
    Finance(FinanceError),
}

impl From<ApiClientError> for FinanceApiError {
    fn from(error: ApiClientError) -> Self {
        Self::ApiClient(error)
    }
}

enum NotificationApiError {
    Auth(AuthError),
    Notification(NotificationError),
}

impl IntoResponse for NotificationApiError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::Auth(error) => (status_for(&error), error.code()),
            Self::Notification(error) => {
                let status = match &error {
                    NotificationError::NotFound => StatusCode::NOT_FOUND,
                    NotificationError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
                };
                (status, error.code())
            }
        };
        (status, Json(json!({ "error": code }))).into_response()
    }
}

impl IntoResponse for FinanceApiError {
    fn into_response(self) -> Response {
        let code = match &self {
            Self::Auth(error) => error.code(),
            Self::ApiClient(error) => match error {
                ApiClientError::Unauthenticated => "unauthenticated",
                ApiClientError::InvalidInput => "invalid_input",
                ApiClientError::NotFound => "not_found",
                ApiClientError::Internal(_) => "internal_error",
            },
            Self::Finance(error) => error.code(),
        };
        let (status, code) = match self {
            Self::Auth(error) => (status_for(&error), code),
            Self::ApiClient(error) => {
                let status = match error {
                    ApiClientError::Unauthenticated => StatusCode::UNAUTHORIZED,
                    ApiClientError::InvalidInput => StatusCode::BAD_REQUEST,
                    ApiClientError::NotFound => StatusCode::NOT_FOUND,
                    ApiClientError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
                };
                (status, code)
            }
            Self::Finance(error) => {
                let status = match &error {
                    FinanceError::InvalidInput => StatusCode::BAD_REQUEST,
                    FinanceError::NotFound => StatusCode::NOT_FOUND,
                    FinanceError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
                };
                (status, code)
            }
        };
        (status, Json(json!({ "error": code }))).into_response()
    }
}

#[derive(Serialize)]
struct NotificationPayloadResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occurred_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_due_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    month: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    planned_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    threshold_minor: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent_used: Option<u32>,
}

impl From<NotificationPayload> for NotificationPayloadResponse {
    fn from(payload: NotificationPayload) -> Self {
        Self {
            name: payload.name,
            note: payload.note,
            kind: payload.kind,
            amount_minor: payload.amount_minor,
            currency: payload.currency,
            occurred_on: payload.occurred_on,
            next_due_on: payload.next_due_on,
            month: payload.month,
            planned_minor: payload.planned_minor,
            threshold_minor: payload.threshold_minor,
            percent_used: payload.percent_used,
        }
    }
}

#[derive(Serialize)]
struct NotificationResponse {
    id: Uuid,
    workspace_id: Option<Uuid>,
    event_type: String,
    entity_type: String,
    entity_id: Uuid,
    payload: NotificationPayloadResponse,
    created_at: chrono::DateTime<chrono::Utc>,
    read_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<Notification> for NotificationResponse {
    fn from(item: Notification) -> Self {
        Self {
            id: item.id,
            workspace_id: item.workspace_id,
            event_type: item.event_type,
            entity_type: item.entity_type,
            entity_id: item.entity_id,
            payload: item.payload.into(),
            created_at: item.created_at,
            read_at: item.read_at,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (status_for(&self.0), Json(json!({ "error": self.0.code() }))).into_response()
    }
}

#[derive(Serialize)]
struct AccountResponse {
    id: Uuid,
    email: String,
    display_name: String,
    role: &'static str,
    active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    roles: Vec<String>,
    permissions: Vec<String>,
}

#[derive(Serialize)]
struct UserActivityEventResponse {
    id: Uuid,
    event_type: String,
    actor_display_name: Option<String>,
    actor_email: Option<String>,
    details: serde_json::Value,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize)]
struct UserActivityPageResponse {
    items: Vec<UserActivityEventResponse>,
    total: i64,
    page: u32,
    page_size: u32,
}

impl From<Account> for AccountResponse {
    fn from(account: Account) -> Self {
        Self {
            id: account.id,
            email: account.email,
            display_name: account.display_name,
            role: account.role.as_str(),
            active: account.active,
            created_at: account.created_at,
            roles: account.roles,
            permissions: account.permissions,
        }
    }
}

#[derive(Serialize)]
struct AccessRoleResponse {
    id: Uuid,
    name: String,
    description: String,
    system: bool,
    user_count: i64,
    permissions: Vec<String>,
}

impl From<AccessRole> for AccessRoleResponse {
    fn from(role: AccessRole) -> Self {
        Self {
            id: role.id,
            name: role.name,
            description: role.description,
            system: role.system,
            user_count: role.user_count,
            permissions: role.permissions,
        }
    }
}

#[derive(Serialize)]
struct AccessPermissionResponse {
    name: String,
    description: String,
    group_name: String,
}

impl From<AccessPermission> for AccessPermissionResponse {
    fn from(permission: AccessPermission) -> Self {
        Self {
            name: permission.name,
            description: permission.description,
            group_name: permission.group_name,
        }
    }
}

#[derive(Deserialize)]
struct AccessRoleInput {
    name: String,
    description: String,
    permissions: Vec<String>,
}

#[derive(Deserialize)]
struct AccessRoleUpdate {
    description: String,
    permissions: Vec<String>,
}

#[derive(Deserialize)]
struct UserRolesInput {
    role_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct CreateUser {
    email: String,
    display_name: String,
    password: String,
}

#[derive(Deserialize)]
struct SetActive {
    active: bool,
}

#[derive(Deserialize)]
struct UpdateUser {
    email: String,
    display_name: String,
}

#[derive(Deserialize)]
struct ChangePassword {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
struct CreateCategory {
    name: String,
    kind: String,
    color: String,
    parent_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct UpdateCategory {
    name: String,
    color: String,
}

#[derive(Deserialize)]
struct SaveSavingsGoal {
    name: String,
    category_id: Uuid,
    target_minor: i64,
    #[serde(default)]
    monthly_contribution_minor: i64,
    target_date: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct SaveDebtInput {
    name: String,
    balance_minor: i64,
    monthly_rate_basis_points: u32,
    minimum_payment_minor: i64,
    due_date: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct DebtPlanQuery {
    monthly_extra_minor: i64,
}

#[derive(Serialize)]
struct DebtResponse {
    id: Uuid,
    name: String,
    balance_minor: i64,
    monthly_rate_basis_points: u32,
    minimum_payment_minor: i64,
    due_date: Option<NaiveDate>,
    currency: String,
}

impl From<Debt> for DebtResponse {
    fn from(debt: Debt) -> Self {
        Self {
            id: debt.id,
            name: debt.name,
            balance_minor: debt.balance_minor,
            monthly_rate_basis_points: debt.monthly_rate_basis_points,
            minimum_payment_minor: debt.minimum_payment_minor,
            due_date: debt.due_date,
            currency: debt.currency.code().to_owned(),
        }
    }
}

#[derive(Serialize)]
struct DebtScenarioResponse {
    strategy: &'static str,
    debt_free_months: Option<u16>,
    total_interest_minor: i64,
    monthly_extra_minor: i64,
}

#[derive(Serialize)]
struct DebtPlanResponse {
    currency: String,
    scenarios: Vec<DebtScenarioResponse>,
}

impl From<DebtPlan> for DebtPlanResponse {
    fn from(plan: DebtPlan) -> Self {
        Self {
            currency: plan.currency.code().to_owned(),
            scenarios: plan
                .scenarios
                .into_iter()
                .map(|scenario| DebtScenarioResponse {
                    strategy: match scenario.strategy {
                        DebtRepaymentStrategy::MinimumOnly => "minimum_only",
                        DebtRepaymentStrategy::HighestRateFirst => "highest_rate_first",
                        DebtRepaymentStrategy::LowestBalanceFirst => "lowest_balance_first",
                    },
                    debt_free_months: scenario.debt_free_months,
                    total_interest_minor: scenario.total_interest_minor,
                    monthly_extra_minor: scenario.monthly_extra_minor,
                })
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct CreateFinancialAccount {
    name: String,
    currency: String,
    opening_balance_minor: i64,
}

#[derive(Deserialize)]
struct UpdateFinancialAccount {
    name: String,
    opening_balance_minor: i64,
}

#[derive(Deserialize)]
struct MonthQuery {
    month: NaiveDate,
}

#[derive(Deserialize)]
struct FinancialReportQuery {
    date_from: NaiveDate,
    date_to: NaiveDate,
    account_id: Option<Uuid>,
    category_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct TransactionListQuery {
    month: NaiveDate,
    query: Option<String>,
    kind: Option<String>,
    account_id: Option<Uuid>,
    category_id: Option<Uuid>,
    tag: Option<String>,
    unclassified: Option<bool>,
    unreconciled: Option<bool>,
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
    page: Option<u32>,
    page_size: Option<u32>,
    sort_by: Option<String>,
    sort_order: Option<String>,
}

#[derive(Deserialize)]
struct ClassificationRuleInput {
    kind: String,
    match_text: String,
    category_id: Uuid,
    enabled: Option<bool>,
}

#[derive(Deserialize)]
struct SaveAllocations {
    month: NaiveDate,
    allocations: Vec<AllocationInput>,
}

#[derive(Deserialize)]
struct AllocationInput {
    category_id: Uuid,
    planned_minor: i64,
}

#[derive(Deserialize)]
struct CreateTransaction {
    account_id: Uuid,
    category_id: Option<Uuid>,
    kind: String,
    amount_minor: i64,
    #[serde(default)]
    budget_exchange_rate_scaled: Option<i64>,
    occurred_on: NaiveDate,
    note: String,
    transfer_account_id: Option<Uuid>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct ImportTransactionsInput {
    transactions: Vec<ImportTransactionInput>,
}

#[derive(Deserialize)]
struct ImportTransactionInput {
    line: u32,
    idempotency_key: Uuid,
    account_id: Uuid,
    category_id: Option<Uuid>,
    kind: String,
    amount_minor: i64,
    #[serde(default)]
    budget_exchange_rate_scaled: Option<i64>,
    occurred_on: NaiveDate,
    note: String,
    transfer_account_id: Option<Uuid>,
}

#[derive(Serialize)]
struct ImportTransactionResultResponse {
    line: u32,
    status: String,
}

#[derive(Deserialize)]
struct CreateRecurringTransaction {
    account_id: Uuid,
    category_id: Option<Uuid>,
    kind: String,
    amount_minor: i64,
    #[serde(default)]
    budget_exchange_rate_scaled: Option<i64>,
    occurred_on: NaiveDate,
    note: String,
    transfer_account_id: Option<Uuid>,
    frequency: String,
}

#[derive(Deserialize)]
struct UpdateRecurringTransaction {
    paused: bool,
}

#[derive(Serialize)]
struct RecurringTransactionResponse {
    id: Uuid,
    account_id: Uuid,
    category_id: Option<Uuid>,
    kind: &'static str,
    amount_minor: i64,
    budget_exchange_rate_scaled: Option<i64>,
    note: String,
    transfer_account_id: Option<Uuid>,
    frequency: &'static str,
    next_due_on: NaiveDate,
    paused: bool,
}

impl From<RecurringTransaction> for RecurringTransactionResponse {
    fn from(item: RecurringTransaction) -> Self {
        Self {
            id: item.id,
            account_id: item.draft.account_id,
            category_id: item.draft.category_id,
            kind: match item.draft.kind {
                TransactionKind::Income => "income",
                TransactionKind::Expense => "expense",
                TransactionKind::Transfer => "transfer",
            },
            amount_minor: item.draft.amount_minor,
            budget_exchange_rate_scaled: item.draft.budget_exchange_rate_scaled,
            note: item.draft.note,
            transfer_account_id: item.draft.transfer_account_id,
            frequency: item.frequency.as_str(),
            next_due_on: item.next_due_on,
            paused: item.paused,
        }
    }
}

#[derive(Serialize)]
struct BudgetPlanLineResponse {
    category: CategoryResponse,
    carryover_minor: i64,
    planned_minor: i64,
    spent_minor: i64,
}

#[derive(Serialize)]
struct SavingsGoalResponse {
    id: Uuid,
    name: String,
    category_id: Uuid,
    category_name: String,
    category_color: String,
    target_minor: i64,
    monthly_contribution_minor: i64,
    progress_minor: i64,
    target_date: Option<NaiveDate>,
    currency: String,
}

impl From<SavingsGoal> for SavingsGoalResponse {
    fn from(goal: SavingsGoal) -> Self {
        Self {
            id: goal.id,
            name: goal.name,
            category_id: goal.category_id,
            category_name: goal.category_name,
            category_color: goal.category_color,
            target_minor: goal.target_minor,
            monthly_contribution_minor: goal.monthly_contribution_minor,
            progress_minor: goal.progress_minor,
            target_date: goal.target_date,
            currency: goal.currency.code().to_owned(),
        }
    }
}

#[derive(Serialize)]
struct TransactionResponse {
    id: Uuid,
    account_id: Uuid,
    account_name: String,
    category_id: Option<Uuid>,
    category_name: Option<String>,
    suggested_category_id: Option<Uuid>,
    suggested_category_name: Option<String>,
    kind: &'static str,
    amount_minor: i64,
    currency: String,
    budget_amount_minor: Option<i64>,
    budget_exchange_rate_scaled: Option<i64>,
    occurred_on: NaiveDate,
    note: String,
    transfer_account_id: Option<Uuid>,
    transfer_account_name: Option<String>,
    tags: Vec<String>,
    reconciled: bool,
}

impl From<FinancialTransaction> for TransactionResponse {
    fn from(item: FinancialTransaction) -> Self {
        Self {
            id: item.id,
            account_id: item.account_id,
            account_name: item.account_name,
            category_id: item.category_id,
            category_name: item.category_name,
            suggested_category_id: item.suggested_category_id,
            suggested_category_name: item.suggested_category_name,
            kind: match item.kind {
                TransactionKind::Income => "income",
                TransactionKind::Expense => "expense",
                TransactionKind::Transfer => "transfer",
            },
            amount_minor: item.amount_minor,
            currency: item.currency.code().to_owned(),
            budget_amount_minor: item.budget_amount_minor,
            budget_exchange_rate_scaled: item.budget_exchange_rate_scaled,
            occurred_on: item.occurred_on,
            note: item.note,
            transfer_account_id: item.transfer_account_id,
            transfer_account_name: item.transfer_account_name,
            tags: item.tags,
            reconciled: item.reconciled,
        }
    }
}

#[derive(Serialize)]
struct MonthOverviewResponse {
    month: NaiveDate,
    currency: String,
    income_minor: i64,
    expense_minor: i64,
    planned_minor: i64,
    unconverted_transactions_count: i64,
    categories: Vec<BudgetPlanLineResponse>,
}

#[derive(Serialize)]
struct TransactionPageResponse {
    items: Vec<TransactionResponse>,
    total: i64,
    page: u32,
    page_size: u32,
    total_pages: u32,
}

#[derive(Serialize)]
struct FinancialReportResponse {
    currency: String,
    date_from: NaiveDate,
    date_to: NaiveDate,
    income_minor: i64,
    expense_minor: i64,
    monthly: Vec<MonthlyReportResponse>,
    categories: Vec<CategoryReportResponse>,
    accounts: Vec<AccountReportResponse>,
}

#[derive(Serialize)]
struct MonthlyReportResponse {
    month: NaiveDate,
    income_minor: i64,
    expense_minor: i64,
}

#[derive(Serialize)]
struct CategoryReportResponse {
    category_id: Uuid,
    category_name: String,
    kind: &'static str,
    amount_minor: i64,
}

#[derive(Serialize)]
struct AccountReportResponse {
    account_id: Uuid,
    account_name: String,
    income_minor: i64,
    expense_minor: i64,
}

impl From<FinancialReport> for FinancialReportResponse {
    fn from(report: FinancialReport) -> Self {
        Self {
            currency: report.currency.code().to_owned(),
            date_from: report.date_from,
            date_to: report.date_to,
            income_minor: report.income_minor,
            expense_minor: report.expense_minor,
            monthly: report
                .monthly
                .into_iter()
                .map(|line| MonthlyReportResponse {
                    month: line.month,
                    income_minor: line.income_minor,
                    expense_minor: line.expense_minor,
                })
                .collect(),
            categories: report
                .categories
                .into_iter()
                .map(|line| CategoryReportResponse {
                    category_id: line.category_id,
                    category_name: line.category_name,
                    kind: match line.kind {
                        TransactionKind::Income => "income",
                        TransactionKind::Expense => "expense",
                        TransactionKind::Transfer => "transfer",
                    },
                    amount_minor: line.amount_minor,
                })
                .collect(),
            accounts: report
                .accounts
                .into_iter()
                .map(|line| AccountReportResponse {
                    account_id: line.account_id,
                    account_name: line.account_name,
                    income_minor: line.income_minor,
                    expense_minor: line.expense_minor,
                })
                .collect(),
        }
    }
}

impl From<TransactionPage> for TransactionPageResponse {
    fn from(page: TransactionPage) -> Self {
        Self {
            total_pages: u32::try_from(
                page.total / i64::from(page.page_size)
                    + i64::from(page.total % i64::from(page.page_size) != 0),
            )
            .unwrap_or(u32::MAX),
            items: page
                .items
                .into_iter()
                .map(TransactionResponse::from)
                .collect(),
            total: page.total,
            page: page.page,
            page_size: page.page_size,
        }
    }
}

impl From<MonthOverview> for MonthOverviewResponse {
    fn from(item: MonthOverview) -> Self {
        Self {
            month: item.month,
            currency: item.currency.code().to_owned(),
            income_minor: item.income_minor,
            expense_minor: item.expense_minor,
            planned_minor: item.planned_minor,
            unconverted_transactions_count: item.unconverted_transactions_count,
            categories: item
                .categories
                .into_iter()
                .map(|line| BudgetPlanLineResponse {
                    category: CategoryResponse::from(line.category),
                    carryover_minor: line.carryover_minor,
                    planned_minor: line.planned_minor,
                    spent_minor: line.spent_minor,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct WorkspaceResponse {
    id: Uuid,
    name: String,
    base_currency: String,
}

impl From<Workspace> for WorkspaceResponse {
    fn from(workspace: Workspace) -> Self {
        Self {
            id: workspace.id,
            name: workspace.name,
            base_currency: workspace.base_currency.code().to_owned(),
        }
    }
}

#[derive(Serialize)]
struct CategoryResponse {
    id: Uuid,
    name: String,
    kind: &'static str,
    color: String,
    parent_id: Option<Uuid>,
    archived: bool,
}

impl From<BudgetCategory> for CategoryResponse {
    fn from(category: BudgetCategory) -> Self {
        Self {
            id: category.id,
            name: category.name,
            kind: category.kind.as_str(),
            color: category.color,
            parent_id: category.parent_id,
            archived: category.archived,
        }
    }
}

#[derive(Serialize)]
struct ClassificationRuleResponse {
    id: Uuid,
    kind: &'static str,
    match_text: String,
    category_id: Uuid,
    category_name: String,
    enabled: bool,
}

impl From<TransactionClassificationRule> for ClassificationRuleResponse {
    fn from(rule: TransactionClassificationRule) -> Self {
        Self {
            id: rule.id,
            kind: match rule.kind {
                TransactionKind::Income => "income",
                TransactionKind::Expense => "expense",
                TransactionKind::Transfer => "transfer",
            },
            match_text: rule.match_text,
            category_id: rule.category_id,
            category_name: rule.category_name,
            enabled: rule.enabled,
        }
    }
}

#[derive(Serialize)]
struct FinancialAccountResponse {
    id: Uuid,
    name: String,
    currency: String,
    opening_balance_minor: i64,
    current_balance_minor: i64,
}

impl From<FinancialAccount> for FinancialAccountResponse {
    fn from(account: FinancialAccount) -> Self {
        Self {
            id: account.id,
            name: account.name,
            currency: account.currency.code().to_owned(),
            opening_balance_minor: account.opening_balance_minor,
            current_balance_minor: account.current_balance_minor,
        }
    }
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn authenticated_account(
    state: &HttpState,
    headers: &HeaderMap,
) -> Result<Account, ApiError> {
    let token = session_token(headers).ok_or(ApiError(AuthError::Unauthenticated))?;
    state.auth.current_account(token).await.map_err(ApiError)
}

async fn finance_user(
    state: &HttpState,
    headers: &HeaderMap,
    required_scope: &str,
) -> Result<Uuid, FinanceApiError> {
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        let value = value
            .to_str()
            .map_err(|_| FinanceApiError::ApiClient(ApiClientError::Unauthenticated))?;
        let token = value
            .strip_prefix("Bearer ")
            .filter(|token| !token.is_empty())
            .ok_or(FinanceApiError::ApiClient(ApiClientError::Unauthenticated))?;
        let access = state.api_clients.authenticate(token).await?;
        if !access.scopes.iter().any(|scope| scope == required_scope) {
            return Err(FinanceApiError::Auth(AuthError::Forbidden));
        }
        return Ok(access.user_id);
    }
    authenticated_account(state, headers)
        .await
        .map(|account| account.id)
        .map_err(|error| FinanceApiError::Auth(error.0))
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|entry| {
            let (name, value) = entry.trim().split_once('=')?;
            (name == SESSION_COOKIE).then_some(value)
        })
}

fn status_for(error: &AuthError) -> StatusCode {
    match error {
        AuthError::Unauthenticated => StatusCode::UNAUTHORIZED,
        AuthError::Forbidden => StatusCode::FORBIDDEN,
        AuthError::InvalidInput => StatusCode::BAD_REQUEST,
        AuthError::Conflict => StatusCode::CONFLICT,
        AuthError::NotFound => StatusCode::NOT_FOUND,
        AuthError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn set_session_cookie(response: &mut Response, token: &str, secure: bool) {
    let secure_attribute = if secure { "; Secure" } else { "" };
    if let Ok(value) = HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECONDS}{secure_attribute}"
    )) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
}

fn clear_session_cookie(response: &mut Response, secure: bool) {
    let secure_attribute = if secure { "; Secure" } else { "" };
    if let Ok(value) = HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure_attribute}"
    )) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
}

pub fn router(
    auth: Arc<AuthService>,
    finance: Arc<FinanceService>,
    notifications: Arc<NotificationService>,
    api_clients: Arc<ApiClientService>,
    cookie_secure: bool,
) -> Router {
    let state = HttpState {
        auth,
        finance,
        notifications,
        api_clients,
        cookie_secure,
    };
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/password", post(change_password))
        .route("/api/v1/oauth/token", post(issue_api_token))
        .route(
            "/api/v1/api-clients",
            get(list_api_clients).post(create_api_client),
        )
        .route("/api/v1/api-clients/scopes", get(list_api_client_scopes))
        .route(
            "/api/v1/api-clients/{id}",
            axum::routing::delete(revoke_api_client),
        )
        .route("/api/v1/auth/avatar", get(get_avatar).post(upload_avatar))
        .route(
            "/api/v1/notifications",
            get(list_notifications).delete(delete_all_notifications),
        )
        .route(
            "/api/v1/notifications/{id}",
            axum::routing::delete(delete_notification),
        )
        .route(
            "/api/v1/notifications/{id}/read",
            axum::routing::patch(mark_notification_read),
        )
        .route(
            "/api/v1/notifications/read-all",
            axum::routing::patch(mark_all_notifications_read),
        )
        .route("/api/v1/workspace", get(get_workspace))
        .route(
            "/api/v1/finance/categories",
            get(list_categories).post(create_category),
        )
        .route(
            "/api/v1/finance/categories/archived",
            get(list_archived_categories),
        )
        .route(
            "/api/v1/finance/categories/{id}",
            axum::routing::patch(update_category).delete(archive_category),
        )
        .route(
            "/api/v1/finance/categories/{id}/restore",
            axum::routing::post(restore_category),
        )
        .route(
            "/api/v1/finance/accounts",
            get(list_financial_accounts).post(create_financial_account),
        )
        .route(
            "/api/v1/finance/accounts/archived",
            get(list_archived_financial_accounts),
        )
        .route(
            "/api/v1/finance/accounts/{id}",
            axum::routing::patch(update_financial_account).delete(archive_financial_account),
        )
        .route(
            "/api/v1/finance/accounts/{id}/restore",
            axum::routing::post(restore_financial_account),
        )
        .route("/api/v1/finance/month", get(get_month_overview))
        .route(
            "/api/v1/finance/alert-settings",
            get(get_financial_alert_settings).put(save_financial_alert_settings),
        )
        .route("/api/v1/finance/alerts", get(get_financial_alerts))
        .route(
            "/api/v1/finance/savings-goals",
            get(list_savings_goals).post(create_savings_goal),
        )
        .route(
            "/api/v1/finance/savings-goals/{id}",
            axum::routing::patch(update_savings_goal).delete(delete_savings_goal),
        )
        .route("/api/v1/finance/reports", get(get_financial_report))
        .route("/api/v1/finance/debts", get(list_debts).post(save_debt))
        .route(
            "/api/v1/finance/debts/{id}",
            axum::routing::put(save_debt).delete(delete_debt),
        )
        .route("/api/v1/finance/debt-plan", get(get_debt_plan))
        .route("/api/v1/finance/cash-flow", get(get_cash_flow_forecast))
        .route("/api/v1/finance/allocations", post(save_budget_allocations))
        .route(
            "/api/v1/finance/classification-rules",
            get(list_classification_rules).post(create_classification_rule),
        )
        .route(
            "/api/v1/finance/classification-rules/{id}",
            axum::routing::patch(update_classification_rule).delete(delete_classification_rule),
        )
        .route(
            "/api/v1/finance/transactions",
            get(list_financial_transactions).post(create_transaction),
        )
        .route(
            "/api/v1/finance/transactions/import",
            post(import_transactions),
        )
        .route(
            "/api/v1/finance/transactions/import/duplicates",
            post(find_import_duplicates),
        )
        .route(
            "/api/v1/finance/transactions/reconciliation",
            post(set_transactions_reconciled),
        )
        .route(
            "/api/v1/finance/transactions/{id}/reconciliation",
            axum::routing::patch(set_transaction_reconciled),
        )
        .route(
            "/api/v1/finance/transactions/{id}",
            axum::routing::patch(update_transaction).delete(delete_transaction),
        )
        .route(
            "/api/v1/finance/recurring",
            get(list_recurring_transactions).post(create_recurring_transaction),
        )
        .route(
            "/api/v1/finance/recurring/{id}",
            axum::routing::patch(set_recurring_paused).put(update_recurring_transaction),
        )
        .route(
            "/api/v1/finance/recurring/{id}/{action}",
            post(process_recurring_transaction),
        )
        .route("/api/v1/admin/users", get(list_users).post(create_user))
        .route("/api/v1/admin/roles", get(list_roles).post(create_role))
        .route("/api/v1/admin/permissions", get(list_permissions))
        .route(
            "/api/v1/admin/roles/{id}",
            axum::routing::patch(update_role).delete(delete_role),
        )
        .route(
            "/api/v1/admin/users/{id}/roles",
            get(get_user_roles).put(set_user_roles),
        )
        .route("/api/v1/admin/users/{id}/activity", get(get_user_activity))
        .route("/api/v1/admin/users/{id}/avatar", get(get_user_avatar))
        .route(
            "/api/v1/admin/users/{id}",
            axum::routing::patch(update_user),
        )
        .route(
            "/api/v1/admin/users/{id}/active",
            axum::routing::patch(set_user_active),
        )
        .with_state(state)
}

#[cfg(test)]
mod avatar_tests {
    use super::detect_avatar_type;

    #[test]
    fn accepts_only_supported_avatar_signatures() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\0\0\0\0\0";
        assert_eq!(detect_avatar_type(png), Some("image/png"));
        assert_eq!(
            detect_avatar_type(b"\xff\xd8\xffimage-data\xff\xd9"),
            Some("image/jpeg")
        );
        assert_eq!(
            detect_avatar_type(b"RIFF\0\0\0\0WEBPdata"),
            Some("image/webp")
        );
        assert_eq!(detect_avatar_type(b"not an image"), None);
        assert_eq!(detect_avatar_type(b"\x89PNG"), None);
    }
}
