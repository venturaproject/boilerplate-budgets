use super::*;
use crate::domain::cash_flow::CashFlowForecast;

#[derive(Deserialize)]
pub(in crate::infrastructure::http) struct CashFlowQuery {
    days: u32,
}

#[derive(Serialize)]
pub(in crate::infrastructure::http) struct CashFlowForecastResponse {
    from: NaiveDate,
    through: NaiveDate,
    accounts: Vec<CashFlowAccountResponse>,
    occurrences: Vec<CashFlowOccurrenceResponse>,
}

#[derive(Serialize)]
struct CashFlowAccountResponse {
    account_id: Uuid,
    account_name: String,
    currency: String,
    current_balance_minor: i64,
    projected_balance_minor: i64,
    lowest_balance_minor: i64,
    lowest_balance_on: NaiveDate,
}

#[derive(Serialize)]
struct CashFlowOccurrenceResponse {
    recurring_id: Uuid,
    due_on: NaiveDate,
    note: String,
    kind: &'static str,
    account_id: Uuid,
    transfer_account_id: Option<Uuid>,
    amount_minor: i64,
}

impl From<CashFlowForecast> for CashFlowForecastResponse {
    fn from(forecast: CashFlowForecast) -> Self {
        Self {
            from: forecast.from,
            through: forecast.through,
            accounts: forecast
                .accounts
                .into_iter()
                .map(|account| CashFlowAccountResponse {
                    account_id: account.account_id,
                    account_name: account.account_name,
                    currency: account.currency,
                    current_balance_minor: account.current_balance_minor,
                    projected_balance_minor: account.projected_balance_minor,
                    lowest_balance_minor: account.lowest_balance_minor,
                    lowest_balance_on: account.lowest_balance_on,
                })
                .collect(),
            occurrences: forecast
                .occurrences
                .into_iter()
                .map(|item| CashFlowOccurrenceResponse {
                    recurring_id: item.recurring_id,
                    due_on: item.due_on,
                    note: item.note,
                    kind: match item.kind {
                        TransactionKind::Income => "income",
                        TransactionKind::Expense => "expense",
                        TransactionKind::Transfer => "transfer",
                    },
                    account_id: item.account_id,
                    transfer_account_id: item.transfer_account_id,
                    amount_minor: item.amount_minor,
                })
                .collect(),
        }
    }
}

pub(in crate::infrastructure::http) async fn get_cash_flow_forecast(
    State(state): State<HttpState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<CashFlowQuery>,
) -> Result<Json<CashFlowForecastResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:read").await?;
    state
        .finance
        .cash_flow_forecast(user_id, query.days)
        .await
        .map(CashFlowForecastResponse::from)
        .map(Json)
        .map_err(FinanceApiError::Finance)
}
