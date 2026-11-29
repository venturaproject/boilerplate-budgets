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
pub struct FinancialAlertSettings {
    pub budget_warning_percent: u8,
    pub account_balance_thresholds: Vec<AccountBalanceThreshold>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountBalanceThreshold {
    pub account_id: Uuid,
    pub threshold_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinancialAlertSnapshot {
    pub budget_warning_percent: u8,
    pub budget_alerts: Vec<BudgetThresholdAlert>,
    pub low_balance_alerts: Vec<AccountBalanceAlert>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetThresholdAlert {
    pub category_id: Uuid,
    pub category_name: String,
    pub color: String,
    pub planned_minor: i64,
    pub spent_minor: i64,
    pub percent_used: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountBalanceAlert {
    pub account_id: Uuid,
    pub account_name: String,
    pub currency: Currency,
    pub balance_minor: i64,
    pub threshold_minor: i64,
}

pub fn calculate_financial_alerts(
    overview: &MonthOverview,
    accounts: &[FinancialAccount],
    settings: &FinancialAlertSettings,
) -> Option<FinancialAlertSnapshot> {
    let mut budget_alerts = Vec::new();
    for line in &overview.categories {
        let planned_minor = line.carryover_minor.checked_add(line.planned_minor)?;
        if planned_minor <= 0
            || i128::from(line.spent_minor) * 100
                < i128::from(planned_minor) * i128::from(settings.budget_warning_percent)
        {
            continue;
        }
        let percent_used = (i128::from(line.spent_minor) * 100 / i128::from(planned_minor))
            .clamp(0, i128::from(u32::MAX)) as u32;
        budget_alerts.push(BudgetThresholdAlert {
            category_id: line.category.id,
            category_name: line.category.name.clone(),
            color: line.category.color.clone(),
            planned_minor,
            spent_minor: line.spent_minor,
            percent_used,
        });
    }
    budget_alerts.sort_by(|a, b| b.percent_used.cmp(&a.percent_used));

    let mut low_balance_alerts = Vec::new();
    for threshold in &settings.account_balance_thresholds {
        if let Some(account) = accounts.iter().find(|item| item.id == threshold.account_id)
            && account.current_balance_minor <= threshold.threshold_minor
        {
            low_balance_alerts.push(AccountBalanceAlert {
                account_id: account.id,
                account_name: account.name.clone(),
                currency: account.currency.clone(),
                balance_minor: account.current_balance_minor,
                threshold_minor: threshold.threshold_minor,
            });
        }
    }
    low_balance_alerts.sort_by(|a, b| a.account_name.cmp(&b.account_name));

    Some(FinancialAlertSnapshot {
        budget_warning_percent: settings.budget_warning_percent,
        budget_alerts,
        low_balance_alerts,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavingsGoal {
    pub id: Uuid,
    pub name: String,
    pub category_id: Uuid,
    pub category_name: String,
    pub category_color: String,
    pub target_minor: i64,
    pub monthly_contribution_minor: i64,
    pub progress_minor: i64,
    pub target_date: Option<NaiveDate>,
    pub currency: Currency,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavingsGoalDraft {
    pub name: String,
    pub category_id: Uuid,
    pub target_minor: i64,
    pub monthly_contribution_minor: i64,
    pub target_date: Option<NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Debt {
    pub id: Uuid,
    pub name: String,
    pub balance_minor: i64,
    pub monthly_rate_basis_points: u32,
    pub minimum_payment_minor: i64,
    pub due_date: Option<NaiveDate>,
    pub currency: Currency,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtDraft {
    pub name: String,
    pub balance_minor: i64,
    pub monthly_rate_basis_points: u32,
    pub minimum_payment_minor: i64,
    pub due_date: Option<NaiveDate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebtRepaymentStrategy {
    MinimumOnly,
    HighestRateFirst,
    LowestBalanceFirst,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtScenario {
    pub strategy: DebtRepaymentStrategy,
    pub debt_free_months: Option<u16>,
    pub total_interest_minor: i64,
    pub monthly_extra_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebtPlan {
    pub currency: Currency,
    pub scenarios: Vec<DebtScenario>,
}

pub fn project_debt_plan(debts: &[Debt], monthly_extra_minor: i64) -> Option<DebtPlan> {
    if monthly_extra_minor < 0
        || debts.iter().any(|debt| {
            debt.balance_minor < 0
                || debt.minimum_payment_minor < 0
                || debt.monthly_rate_basis_points > 10_000
        })
    {
        return None;
    }
    let currency = debts.first()?.currency.clone();
    if debts.iter().any(|debt| debt.currency != currency) {
        return None;
    }
    let strategies = [
        DebtRepaymentStrategy::MinimumOnly,
        DebtRepaymentStrategy::HighestRateFirst,
        DebtRepaymentStrategy::LowestBalanceFirst,
    ];
    let mut scenarios = Vec::with_capacity(strategies.len());
    for strategy in strategies {
        let extra = if strategy == DebtRepaymentStrategy::MinimumOnly {
            0
        } else {
            monthly_extra_minor
        };
        let mut balances = debts
            .iter()
            .map(|debt| debt.balance_minor)
            .collect::<Vec<_>>();
        let mut interest_total = 0_i64;
        let mut debt_free_months = balances.iter().all(|balance| *balance == 0).then_some(0);
        for month in 1..=120_u16 {
            if debt_free_months.is_some() {
                break;
            }
            for (index, debt) in debts.iter().enumerate() {
                let interest = (i128::from(balances[index])
                    * i128::from(debt.monthly_rate_basis_points)
                    + 5_000)
                    / 10_000;
                let interest = i64::try_from(interest).ok()?;
                balances[index] = balances[index].checked_add(interest)?;
                interest_total = interest_total.checked_add(interest)?;
            }
            let mut remaining_extra = extra;
            for (index, debt) in debts.iter().enumerate() {
                let payment = debt.minimum_payment_minor.min(balances[index]);
                balances[index] -= payment;
                remaining_extra =
                    remaining_extra.checked_add(debt.minimum_payment_minor - payment)?;
            }
            let mut order = (0..debts.len()).collect::<Vec<_>>();
            match strategy {
                DebtRepaymentStrategy::MinimumOnly => {}
                DebtRepaymentStrategy::HighestRateFirst => order.sort_by(|a, b| {
                    debts[*b]
                        .monthly_rate_basis_points
                        .cmp(&debts[*a].monthly_rate_basis_points)
                        .then_with(|| debts[*a].name.cmp(&debts[*b].name))
                }),
                DebtRepaymentStrategy::LowestBalanceFirst => {
                    order.sort_by_key(|index| (balances[*index], debts[*index].name.clone()))
                }
            }
            for index in order {
                let payment = remaining_extra.min(balances[index]);
                balances[index] -= payment;
                remaining_extra -= payment;
                if remaining_extra == 0 {
                    break;
                }
            }
            if balances.iter().all(|balance| *balance == 0) {
                debt_free_months = Some(month);
            }
        }
        scenarios.push(DebtScenario {
            strategy,
            debt_free_months,
            total_interest_minor: interest_total,
            monthly_extra_minor: extra,
        });
    }
    Some(DebtPlan {
        currency,
        scenarios,
    })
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
    pub tags: Vec<String>,
    pub reconciled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionClassificationRule {
    pub id: Uuid,
    pub kind: TransactionKind,
    pub match_text: String,
    pub category_id: Uuid,
    pub category_name: String,
    pub enabled: bool,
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
    pub tags: Vec<String>,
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
    pub tag: Option<String>,
    pub unclassified_only: bool,
    pub unreconciled_only: bool,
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
    async fn financial_alert_settings(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<FinancialAlertSettings>;
    async fn save_financial_alert_settings(
        &self,
        user_id: Uuid,
        settings: &FinancialAlertSettings,
    ) -> anyhow::Result<bool>;
    async fn sync_financial_alert_notifications(
        &self,
        user_id: Uuid,
        month: NaiveDate,
        snapshot: &FinancialAlertSnapshot,
    ) -> anyhow::Result<()>;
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
    async fn set_transactions_reconciled(
        &self,
        user_id: Uuid,
        transaction_ids: &[Uuid],
        reconciled: bool,
    ) -> anyhow::Result<bool>;
    async fn list_classification_rules(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<TransactionClassificationRule>>;
    async fn save_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Option<Uuid>,
        kind: TransactionKind,
        match_text: &str,
        category_id: Uuid,
        enabled: bool,
    ) -> anyhow::Result<Option<TransactionClassificationRule>>;
    async fn delete_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> anyhow::Result<bool>;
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
    async fn list_debts(&self, user_id: Uuid) -> anyhow::Result<Vec<Debt>>;
    async fn save_debt(
        &self,
        user_id: Uuid,
        debt_id: Option<Uuid>,
        draft: &DebtDraft,
    ) -> anyhow::Result<Option<Debt>>;
    async fn delete_debt(&self, user_id: Uuid, debt_id: Uuid) -> anyhow::Result<bool>;
    async fn create_savings_goal(
        &self,
        user_id: Uuid,
        draft: &SavingsGoalDraft,
    ) -> anyhow::Result<Option<SavingsGoal>>;
    async fn update_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        draft: &SavingsGoalDraft,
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

    #[test]
    fn financial_alerts_respect_percentage_and_account_thresholds() {
        let category_id = Uuid::new_v4();
        let account_id = Uuid::new_v4();
        let category = BudgetCategory {
            id: category_id,
            name: "Food".into(),
            kind: CategoryKind::Expense,
            color: "#123456".into(),
            parent_id: None,
            archived: false,
        };
        let overview = MonthOverview {
            month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            currency: Currency::new("EUR").unwrap(),
            income_minor: 0,
            expense_minor: 800,
            planned_minor: 1_000,
            unconverted_transactions_count: 0,
            categories: vec![BudgetPlanLine {
                category,
                carryover_minor: 0,
                planned_minor: 1_000,
                spent_minor: 800,
            }],
        };
        let accounts = [FinancialAccount {
            id: account_id,
            name: "Current".into(),
            currency: Currency::new("EUR").unwrap(),
            opening_balance_minor: 1_000,
            current_balance_minor: 200,
        }];
        let settings = FinancialAlertSettings {
            budget_warning_percent: 80,
            account_balance_thresholds: vec![AccountBalanceThreshold {
                account_id,
                threshold_minor: 250,
            }],
        };

        let alerts = calculate_financial_alerts(&overview, &accounts, &settings).unwrap();

        assert_eq!(alerts.budget_alerts.len(), 1);
        assert_eq!(alerts.budget_alerts[0].percent_used, 80);
        assert_eq!(alerts.low_balance_alerts.len(), 1);
        assert_eq!(alerts.low_balance_alerts[0].balance_minor, 200);
    }

    #[test]
    fn debt_scenarios_use_minor_units_and_respect_payment_priority() {
        let currency = Currency::new("EUR").unwrap();
        let debts = vec![
            Debt {
                id: Uuid::new_v4(),
                name: "High rate".into(),
                balance_minor: 10_000,
                monthly_rate_basis_points: 500,
                minimum_payment_minor: 1_000,
                due_date: None,
                currency: currency.clone(),
            },
            Debt {
                id: Uuid::new_v4(),
                name: "Small balance".into(),
                balance_minor: 5_000,
                monthly_rate_basis_points: 100,
                minimum_payment_minor: 1_000,
                due_date: None,
                currency,
            },
        ];
        let plan = project_debt_plan(&debts, 1_000).unwrap();
        assert_eq!(
            plan.scenarios[0].strategy,
            DebtRepaymentStrategy::MinimumOnly
        );
        assert_eq!(plan.scenarios[0].monthly_extra_minor, 0);
        assert!(plan.scenarios[1].total_interest_minor < plan.scenarios[2].total_interest_minor);
        assert!(plan.scenarios[1].debt_free_months.is_some());
    }

    #[test]
    fn debt_projection_rejects_mixed_currencies_and_negative_extra() {
        let debt = |currency: &str| Debt {
            id: Uuid::new_v4(),
            name: "Debt".into(),
            balance_minor: 1_000,
            monthly_rate_basis_points: 0,
            minimum_payment_minor: 100,
            due_date: None,
            currency: Currency::new(currency).unwrap(),
        };
        assert!(project_debt_plan(&[debt("EUR"), debt("USD")], 0).is_none());
        assert!(project_debt_plan(&[debt("EUR")], -1).is_none());
    }
}
