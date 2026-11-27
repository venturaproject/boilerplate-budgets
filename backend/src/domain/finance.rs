use chrono::NaiveDate;
use uuid::Uuid;

use crate::domain::budget::{BudgetRuleError, Currency, TransactionKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub base_currency: Currency,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryKind {
    Income,
    Expense,
    Savings,
}

impl CategoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
            Self::Savings => "savings",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "income" => Some(Self::Income),
            "expense" => Some(Self::Expense),
            "savings" => Some(Self::Savings),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetCategory {
    pub id: Uuid,
    pub name: String,
    pub kind: CategoryKind,
    pub color: String,
    pub parent_id: Option<Uuid>,
    pub archived: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinancialAccount {
    pub id: Uuid,
    pub name: String,
    pub currency: Currency,
    pub opening_balance_minor: i64,
    pub current_balance_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetPlanLine {
    pub category: BudgetCategory,
    pub carryover_minor: i64,
    pub planned_minor: i64,
    pub spent_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavingsGoal {
    pub id: Uuid,
    pub name: String,
    pub category_id: Uuid,
    pub category_name: String,
    pub category_color: String,
    pub target_minor: i64,
    pub progress_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub currency: Currency,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinancialTransaction {
    pub id: Uuid,
    pub account_id: Uuid,
    pub account_name: String,
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub suggested_category_id: Option<Uuid>,
    pub suggested_category_name: Option<String>,
    pub kind: TransactionKind,
    pub amount_minor: i64,
    pub currency: Currency,
    pub budget_amount_minor: Option<i64>,
    pub budget_exchange_rate_scaled: Option<i64>,
    pub occurred_on: NaiveDate,
    pub note: String,
    pub transfer_account_id: Option<Uuid>,
    pub transfer_account_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransactionCreation {
    Created(Box<FinancialTransaction>),
    Duplicate,
    Rejected,
    PreviouslyImported,
    IdempotencyConflict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportTransactionOutcome {
    Imported,
    Duplicate,
    Invalid,
    IdempotencyConflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionDraft {
    pub account_id: Uuid,
    pub category_id: Option<Uuid>,
    pub kind: TransactionKind,
    pub amount_minor: i64,
    pub budget_amount_minor: Option<i64>,
    pub budget_exchange_rate_scaled: Option<i64>,
    pub occurred_on: NaiveDate,
    pub note: String,
    pub transfer_account_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetCurrencyContext {
    pub base_currency: Currency,
    pub account_currencies: Vec<(Uuid, Currency)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecurrenceFrequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl RecurrenceFrequency {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            "yearly" => Some(Self::Yearly),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecurringTransaction {
    pub id: Uuid,
    pub draft: TransactionDraft,
    pub frequency: RecurrenceFrequency,
    pub next_due_on: NaiveDate,
    pub paused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthOverview {
    pub month: NaiveDate,
    pub currency: Currency,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub planned_minor: i64,
    pub unconverted_transactions_count: i64,
    pub categories: Vec<BudgetPlanLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionFilters {
    pub month: NaiveDate,
    pub query: Option<String>,
    pub kind: Option<TransactionKind>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub unclassified_only: bool,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub page: u32,
    pub page_size: u32,
    pub sort_by: Option<TransactionSortField>,
    pub sort_descending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionSortField {
    Description,
    Account,
    Date,
    Amount,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionPage {
    pub items: Vec<FinancialTransaction>,
    pub total: i64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinancialReport {
    pub currency: Currency,
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub monthly: Vec<MonthlyReportLine>,
    pub categories: Vec<CategoryReportLine>,
    pub accounts: Vec<AccountReportLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthlyReportLine {
    pub month: NaiveDate,
    pub income_minor: i64,
    pub expense_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryReportLine {
    pub category_id: Uuid,
    pub category_name: String,
    pub kind: TransactionKind,
    pub amount_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountReportLine {
    pub account_id: Uuid,
    pub account_name: String,
    pub income_minor: i64,
    pub expense_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinancialReportFilters {
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
}

#[async_trait::async_trait]
pub trait FinanceRepository: Send + Sync {
    async fn workspace_for_user(&self, user_id: Uuid) -> anyhow::Result<Option<Workspace>>;
    async fn budget_currency_context(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Option<BudgetCurrencyContext>>;
    async fn list_categories(&self, user_id: Uuid) -> anyhow::Result<Vec<BudgetCategory>>;
    async fn create_category(
        &self,
        user_id: Uuid,
        name: &str,
        kind: CategoryKind,
        color: &str,
        parent_id: Option<Uuid>,
    ) -> anyhow::Result<Option<BudgetCategory>>;
    async fn update_category(
        &self,
        user_id: Uuid,
        category_id: Uuid,
        name: &str,
        color: &str,
    ) -> anyhow::Result<Option<BudgetCategory>>;
    async fn archive_category(&self, user_id: Uuid, category_id: Uuid) -> anyhow::Result<bool>;
    async fn list_archived_categories(&self, user_id: Uuid) -> anyhow::Result<Vec<BudgetCategory>>;
    async fn restore_category(&self, user_id: Uuid, category_id: Uuid) -> anyhow::Result<bool>;
    async fn list_accounts(&self, user_id: Uuid) -> anyhow::Result<Vec<FinancialAccount>>;
    async fn list_archived_accounts(&self, user_id: Uuid) -> anyhow::Result<Vec<FinancialAccount>>;
    async fn create_account(
        &self,
        user_id: Uuid,
        name: &str,
        currency: &Currency,
        opening_balance_minor: i64,
    ) -> anyhow::Result<Option<FinancialAccount>>;
    async fn update_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
        name: &str,
        opening_balance_minor: i64,
    ) -> anyhow::Result<Option<FinancialAccount>>;
    async fn archive_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
    ) -> anyhow::Result<Option<bool>>;
    async fn restore_account(&self, user_id: Uuid, account_id: Uuid) -> anyhow::Result<bool>;
    async fn month_overview(
        &self,
        user_id: Uuid,
        month: NaiveDate,
    ) -> anyhow::Result<Option<MonthOverview>>;
    async fn save_allocations(
        &self,
        user_id: Uuid,
        month: NaiveDate,
        allocations: &[(Uuid, i64)],
    ) -> anyhow::Result<bool>;
    async fn create_transaction(
        &self,
        user_id: Uuid,
        draft: &TransactionDraft,
    ) -> anyhow::Result<Option<FinancialTransaction>>;
    async fn create_import_transaction(
        &self,
        user_id: Uuid,
        idempotency_key: Uuid,
        draft: &TransactionDraft,
        request_hash: &str,
    ) -> anyhow::Result<ImportTransactionOutcome>;
    async fn find_duplicate_transactions(
        &self,
        user_id: Uuid,
        candidates: &[(u32, TransactionDraft)],
    ) -> anyhow::Result<Vec<u32>>;
    async fn update_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
        draft: &TransactionDraft,
    ) -> anyhow::Result<Option<FinancialTransaction>>;
    async fn delete_transaction(&self, user_id: Uuid, transaction_id: Uuid)
    -> anyhow::Result<bool>;
    async fn list_transactions(
        &self,
        user_id: Uuid,
        filters: &TransactionFilters,
    ) -> anyhow::Result<Option<TransactionPage>>;
    async fn financial_report(
        &self,
        user_id: Uuid,
        filters: &FinancialReportFilters,
    ) -> anyhow::Result<Option<FinancialReport>>;
    async fn list_recurring_transactions(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<RecurringTransaction>>;
    async fn create_recurring_transaction(
        &self,
        user_id: Uuid,
        draft: &TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> anyhow::Result<Option<RecurringTransaction>>;
    async fn update_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        draft: &TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> anyhow::Result<Option<RecurringTransaction>>;
    async fn set_recurring_paused(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        paused: bool,
    ) -> anyhow::Result<bool>;
    async fn process_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        skip: bool,
    ) -> anyhow::Result<Option<Option<FinancialTransaction>>>;
    async fn list_savings_goals(&self, user_id: Uuid) -> anyhow::Result<Vec<SavingsGoal>>;
    async fn create_savings_goal(
        &self,
        user_id: Uuid,
        name: &str,
        category_id: Uuid,
        target_minor: i64,
        target_date: Option<NaiveDate>,
    ) -> anyhow::Result<Option<SavingsGoal>>;
    async fn update_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        name: &str,
        category_id: Uuid,
        target_minor: i64,
        target_date: Option<NaiveDate>,
    ) -> anyhow::Result<Option<SavingsGoal>>;
    async fn delete_savings_goal(&self, user_id: Uuid, goal_id: Uuid) -> anyhow::Result<bool>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinanceRuleError {
    InvalidName,
    InvalidColor,
    InvalidCurrency,
}

impl From<BudgetRuleError> for FinanceRuleError {
    fn from(_: BudgetRuleError) -> Self {
        Self::InvalidCurrency
    }
}

pub fn validate_name(name: &str) -> Result<String, FinanceRuleError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(FinanceRuleError::InvalidName);
    }
    Ok(name.to_owned())
}

pub fn validate_color(color: &str) -> Result<String, FinanceRuleError> {
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(FinanceRuleError::InvalidColor);
    }
    Ok(color.to_ascii_lowercase())
}

pub fn currency(code: &str) -> Result<Currency, FinanceRuleError> {
    Currency::new(code.to_ascii_uppercase()).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_kinds_are_explicit_and_validated() {
        assert_eq!(CategoryKind::parse("income"), Some(CategoryKind::Income));
        assert_eq!(CategoryKind::parse("expense"), Some(CategoryKind::Expense));
        assert_eq!(CategoryKind::parse("savings"), Some(CategoryKind::Savings));
        assert_eq!(CategoryKind::parse("transfer"), None);
    }

    #[test]
    fn recurrence_frequencies_are_explicit_and_round_trip() {
        for frequency in [
            RecurrenceFrequency::Daily,
            RecurrenceFrequency::Weekly,
            RecurrenceFrequency::Monthly,
            RecurrenceFrequency::Yearly,
        ] {
            assert_eq!(
                RecurrenceFrequency::parse(frequency.as_str()),
                Some(frequency)
            );
        }
        assert_eq!(RecurrenceFrequency::parse("hourly"), None);
    }

    #[test]
    fn names_and_colors_are_normalized_and_bounded() {
        assert_eq!(validate_name("  Home  ").unwrap(), "Home");
        assert!(validate_name("  ").is_err());
        assert_eq!(validate_color("#A1b2C3").unwrap(), "#a1b2c3");
        assert!(validate_color("red").is_err());
    }

    #[test]
    fn currencies_are_normalized_and_limited_to_supported_two_decimal_codes() {
        assert_eq!(currency("eur").unwrap().code(), "EUR");
        assert_eq!(currency("usd").unwrap().code(), "USD");
        assert_eq!(currency("gbp").unwrap().code(), "GBP");
        assert_eq!(currency("chf").unwrap().code(), "CHF");
        assert!(currency("EURO").is_err());
        assert!(currency("JPY").is_err());
        assert!(currency("KWD").is_err());
    }
}
