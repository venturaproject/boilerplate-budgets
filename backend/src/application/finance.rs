use std::sync::Arc;

use chrono::{Datelike, Days, NaiveDate, Utc};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::budget::{BudgetConversion, TransactionKind};
use crate::domain::cash_flow::{CashFlowForecast, forecast_recurring_cash_flow};
use crate::domain::finance::{
    BudgetCategory, BudgetCurrencyContext, CategoryKind, Debt, DebtDraft, DebtPlan,
    FinanceRepository, FinanceRuleError, FinancialAccount, FinancialAlertSettings,
    FinancialAlertSnapshot, FinancialReport, FinancialReportFilters, FinancialTransaction,
    ImportTransactionOutcome, MonthOverview, RecurrenceFrequency, RecurringTransaction,
    SavingsGoal, SavingsGoalDraft, TransactionClassificationRule, TransactionDraft,
    TransactionFilters, TransactionPage, Workspace, calculate_financial_alerts, currency,
    project_debt_plan, validate_color, validate_name,
};

#[derive(Debug, Error)]
pub enum FinanceError {
    #[error("invalid_input")]
    InvalidInput,
    #[error("not_found")]
    NotFound,
    #[error("internal_error")]
    Internal(#[source] anyhow::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportTransactionStatus {
    Imported,
    Duplicate,
    Invalid,
    Failed,
}

impl ImportTransactionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Imported => "imported",
            Self::Duplicate => "duplicate",
            Self::Invalid => "invalid",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportTransactionResult {
    pub line: u32,
    pub status: ImportTransactionStatus,
}

const MAX_IMPORT_TRANSACTIONS: usize = 250;

impl FinanceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::NotFound => "not_found",
            Self::Internal(_) => "internal_error",
        }
    }
}

pub struct FinanceService {
    repository: Arc<dyn FinanceRepository>,
}

impl FinanceService {
    pub fn new(repository: Arc<dyn FinanceRepository>) -> Self {
        Self { repository }
    }

    pub async fn workspace(&self, user_id: Uuid) -> Result<Workspace, FinanceError> {
        self.repository
            .workspace_for_user(user_id)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn categories(&self, user_id: Uuid) -> Result<Vec<BudgetCategory>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_categories(user_id)
            .await
            .map_err(internal)
    }

    pub async fn archived_categories(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<BudgetCategory>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_archived_categories(user_id)
            .await
            .map_err(internal)
    }

    pub async fn restore_category(
        &self,
        user_id: Uuid,
        category_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if self
            .repository
            .restore_category(user_id, category_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(FinanceError::NotFound)
        }
    }

    pub async fn create_category(
        &self,
        user_id: Uuid,
        name: &str,
        kind: &str,
        color: &str,
        parent_id: Option<Uuid>,
    ) -> Result<BudgetCategory, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        let kind = CategoryKind::parse(kind).ok_or(FinanceError::InvalidInput)?;
        let color = validate_color(color).map_err(invalid_rule)?;
        self.workspace(user_id).await?;
        self.repository
            .create_category(user_id, &name, kind, &color, parent_id)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn update_category(
        &self,
        user_id: Uuid,
        category_id: Uuid,
        name: &str,
        color: &str,
    ) -> Result<BudgetCategory, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        let color = validate_color(color).map_err(invalid_rule)?;
        self.workspace(user_id).await?;
        self.repository
            .update_category(user_id, category_id, &name, &color)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn archive_category(
        &self,
        user_id: Uuid,
        category_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if self
            .repository
            .archive_category(user_id, category_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(FinanceError::NotFound)
        }
    }

    pub async fn archived_accounts(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<FinancialAccount>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_archived_accounts(user_id)
            .await
            .map_err(internal)
    }

    pub async fn accounts(&self, user_id: Uuid) -> Result<Vec<FinancialAccount>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_accounts(user_id)
            .await
            .map_err(internal)
    }

    pub async fn financial_alert_settings(
        &self,
        user_id: Uuid,
    ) -> Result<FinancialAlertSettings, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .financial_alert_settings(user_id)
            .await
            .map_err(internal)
    }

    pub async fn save_financial_alert_settings(
        &self,
        user_id: Uuid,
        settings: &FinancialAlertSettings,
    ) -> Result<(), FinanceError> {
        let unique_accounts: std::collections::HashSet<_> = settings
            .account_balance_thresholds
            .iter()
            .map(|threshold| threshold.account_id)
            .collect();
        if !(1..=100).contains(&settings.budget_warning_percent)
            || unique_accounts.len() != settings.account_balance_thresholds.len()
        {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        if !self
            .repository
            .save_financial_alert_settings(user_id, settings)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::InvalidInput);
        }
        Ok(())
    }

    pub async fn financial_alerts(
        &self,
        user_id: Uuid,
        month: NaiveDate,
    ) -> Result<FinancialAlertSnapshot, FinanceError> {
        if month.day() != 1 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        let overview = self
            .repository
            .month_overview(user_id, month)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)?;
        let accounts = self
            .repository
            .list_accounts(user_id)
            .await
            .map_err(internal)?;
        let settings = self
            .repository
            .financial_alert_settings(user_id)
            .await
            .map_err(internal)?;
        let snapshot = calculate_financial_alerts(&overview, &accounts, &settings)
            .ok_or(FinanceError::InvalidInput)?;
        self.repository
            .sync_financial_alert_notifications(user_id, month, &snapshot)
            .await
            .map_err(internal)?;
        Ok(snapshot)
    }

    pub async fn create_account(
        &self,
        user_id: Uuid,
        name: &str,
        currency_code: &str,
        opening_balance_minor: i64,
    ) -> Result<FinancialAccount, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        let currency = currency(currency_code).map_err(invalid_rule)?;
        self.workspace(user_id).await?;
        self.repository
            .create_account(user_id, &name, &currency, opening_balance_minor)
            .await
            .map_err(internal)
            .and_then(|account| account.ok_or(FinanceError::NotFound))
    }

    pub async fn update_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
        name: &str,
        opening_balance_minor: i64,
    ) -> Result<FinancialAccount, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        self.workspace(user_id).await?;
        self.repository
            .update_account(user_id, account_id, &name, opening_balance_minor)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn archive_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        match self
            .repository
            .archive_account(user_id, account_id)
            .await
            .map_err(internal)?
        {
            None => Err(FinanceError::NotFound),
            Some(false) => Err(FinanceError::InvalidInput),
            Some(true) => Ok(()),
        }
    }

    pub async fn restore_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if self
            .repository
            .restore_account(user_id, account_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(FinanceError::NotFound)
        }
    }

    pub async fn month_overview(
        &self,
        user_id: Uuid,
        month: NaiveDate,
    ) -> Result<MonthOverview, FinanceError> {
        if month.day() != 1 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .month_overview(user_id, month)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn save_allocations(
        &self,
        user_id: Uuid,
        month: NaiveDate,
        allocations: &[(Uuid, i64)],
    ) -> Result<(), FinanceError> {
        let unique_ids: std::collections::HashSet<_> =
            allocations.iter().map(|(id, _)| id).collect();
        if month.day() != 1
            || allocations.iter().any(|(_, amount)| *amount < 0)
            || unique_ids.len() != allocations.len()
        {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        if !self
            .repository
            .save_allocations(user_id, month, allocations)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::InvalidInput);
        }
        Ok(())
    }

    pub async fn create_transaction(
        &self,
        user_id: Uuid,
        mut draft: TransactionDraft,
    ) -> Result<FinancialTransaction, FinanceError> {
        normalize_transaction_tags(&mut draft)?;
        validate_transaction_draft(&draft)?;
        let context = self.budget_currency_context(user_id).await?;
        prepare_budget_conversion(&context, &mut draft)?;
        self.repository
            .create_transaction(user_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn find_import_duplicates(
        &self,
        user_id: Uuid,
        candidates: &[(u32, Uuid, TransactionDraft)],
    ) -> Result<Vec<u32>, FinanceError> {
        validate_import_request_candidates(candidates)?;
        let repository_candidates = candidates
            .iter()
            .map(|(line, _, draft)| (*line, draft.clone()))
            .collect::<Vec<_>>();
        validate_import_candidates(&repository_candidates)?;
        self.repository
            .find_duplicate_transactions(user_id, &repository_candidates)
            .await
            .map_err(internal)
    }

    pub async fn import_transactions(
        &self,
        user_id: Uuid,
        candidates: Vec<(u32, Uuid, TransactionDraft)>,
    ) -> Result<Vec<ImportTransactionResult>, FinanceError> {
        validate_import_request_candidates(&candidates)?;
        let repository_candidates = candidates
            .iter()
            .map(|(line, _, draft)| (*line, draft.clone()))
            .collect::<Vec<_>>();
        validate_import_candidates(&repository_candidates)?;
        let context = self.budget_currency_context(user_id).await?;
        let mut results = Vec::with_capacity(candidates.len());
        for (line, idempotency_key, mut draft) in candidates {
            if normalize_transaction_tags(&mut draft).is_err()
                || validate_transaction_draft(&draft).is_err()
                || prepare_budget_conversion(&context, &mut draft).is_err()
            {
                results.push(ImportTransactionResult {
                    line,
                    status: ImportTransactionStatus::Invalid,
                });
                continue;
            }
            let request_hash = import_request_hash(&draft);
            let status = match self
                .repository
                .create_import_transaction(user_id, idempotency_key, &draft, &request_hash)
                .await
            {
                Ok(ImportTransactionOutcome::Imported) => ImportTransactionStatus::Imported,
                Ok(ImportTransactionOutcome::Duplicate) => ImportTransactionStatus::Duplicate,
                Ok(ImportTransactionOutcome::Invalid) => ImportTransactionStatus::Invalid,
                Ok(ImportTransactionOutcome::IdempotencyConflict) => {
                    ImportTransactionStatus::Failed
                }
                Err(error) => {
                    tracing::error!(error = ?error, import_line = line, "Failed to persist imported transaction");
                    ImportTransactionStatus::Failed
                }
            };
            results.push(ImportTransactionResult { line, status });
        }
        Ok(results)
    }

    pub async fn update_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
        mut draft: TransactionDraft,
    ) -> Result<FinancialTransaction, FinanceError> {
        normalize_transaction_tags(&mut draft)?;
        validate_transaction_draft(&draft)?;
        let context = self.budget_currency_context(user_id).await?;
        prepare_budget_conversion(&context, &mut draft)?;
        self.repository
            .update_transaction(user_id, transaction_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn delete_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if !self
            .repository
            .delete_transaction(user_id, transaction_id)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::NotFound);
        }
        Ok(())
    }

    pub async fn list_transactions(
        &self,
        user_id: Uuid,
        mut filters: TransactionFilters,
    ) -> Result<TransactionPage, FinanceError> {
        if filters.month.day() != 1
            || filters.page == 0
            || filters.page_size == 0
            || filters.page_size > 100
            || filters
                .query
                .as_ref()
                .is_some_and(|query| query.chars().count() > 100)
        {
            return Err(FinanceError::InvalidInput);
        }
        let next_month = filters
            .month
            .checked_add_months(chrono::Months::new(1))
            .ok_or(FinanceError::InvalidInput)?;
        if filters.date_from.is_some_and(|date| date < filters.month)
            || filters.date_to.is_some_and(|date| date >= next_month)
            || matches!((filters.date_from, filters.date_to), (Some(from), Some(to)) if from > to)
        {
            return Err(FinanceError::InvalidInput);
        }
        filters.query = filters
            .query
            .take()
            .map(|query| query.trim().to_owned())
            .filter(|query| !query.is_empty());
        filters.tag = filters
            .tag
            .take()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty());
        if filters
            .tag
            .as_ref()
            .is_some_and(|tag| tag.chars().count() > 32)
        {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .list_transactions(user_id, &filters)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn set_transactions_reconciled(
        &self,
        user_id: Uuid,
        transaction_ids: &[Uuid],
        reconciled: bool,
    ) -> Result<(), FinanceError> {
        let unique_ids: std::collections::HashSet<_> = transaction_ids.iter().collect();
        if transaction_ids.is_empty()
            || transaction_ids.len() > MAX_IMPORT_TRANSACTIONS
            || unique_ids.len() != transaction_ids.len()
        {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        if !self
            .repository
            .set_transactions_reconciled(user_id, transaction_ids, reconciled)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::NotFound);
        }
        Ok(())
    }

    pub async fn classification_rules(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<TransactionClassificationRule>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_classification_rules(user_id)
            .await
            .map_err(internal)
    }

    pub async fn save_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Option<Uuid>,
        kind: TransactionKind,
        match_text: &str,
        category_id: Uuid,
        enabled: bool,
    ) -> Result<TransactionClassificationRule, FinanceError> {
        if kind == TransactionKind::Transfer {
            return Err(FinanceError::InvalidInput);
        }
        let match_text = match_text.trim();
        if match_text.is_empty() || match_text.chars().count() > 100 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .save_classification_rule(user_id, rule_id, kind, match_text, category_id, enabled)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn delete_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if !self
            .repository
            .delete_classification_rule(user_id, rule_id)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::NotFound);
        }
        Ok(())
    }

    pub async fn financial_report(
        &self,
        user_id: Uuid,
        filters: FinancialReportFilters,
    ) -> Result<FinancialReport, FinanceError> {
        let month_span = (filters.date_to.year() - filters.date_from.year()) * 12
            + filters.date_to.month() as i32
            - filters.date_from.month() as i32;
        if filters.date_from > filters.date_to || month_span >= 36 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .financial_report(user_id, &filters)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn recurring_transactions(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<RecurringTransaction>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_recurring_transactions(user_id)
            .await
            .map_err(internal)
    }

    pub async fn cash_flow_forecast(
        &self,
        user_id: Uuid,
        days: u32,
    ) -> Result<CashFlowForecast, FinanceError> {
        if !matches!(days, 30 | 60 | 90) {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        let accounts = self
            .repository
            .list_accounts(user_id)
            .await
            .map_err(internal)?;
        let recurring = self
            .repository
            .list_recurring_transactions(user_id)
            .await
            .map_err(internal)?;
        let from = Utc::now().date_naive();
        let through = from
            .checked_add_days(Days::new(days.into()))
            .ok_or(FinanceError::InvalidInput)?;
        forecast_recurring_cash_flow(&accounts, &recurring, from, through)
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn create_recurring_transaction(
        &self,
        user_id: Uuid,
        mut draft: TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> Result<RecurringTransaction, FinanceError> {
        validate_recurring_draft(&draft)?;
        let context = self.budget_currency_context(user_id).await?;
        prepare_budget_conversion(&context, &mut draft)?;
        self.repository
            .create_recurring_transaction(user_id, &draft, frequency)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn set_recurring_paused(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        paused: bool,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if self
            .repository
            .set_recurring_paused(user_id, recurring_id, paused)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(FinanceError::NotFound)
        }
    }

    pub async fn update_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        draft: &TransactionDraft,
        frequency: &str,
    ) -> Result<RecurringTransaction, FinanceError> {
        validate_recurring_draft(draft)?;
        let frequency = RecurrenceFrequency::parse(frequency).ok_or(FinanceError::InvalidInput)?;
        let mut prepared_draft = draft.clone();
        let context = self.budget_currency_context(user_id).await?;
        prepare_budget_conversion(&context, &mut prepared_draft)?;
        self.repository
            .update_recurring_transaction(user_id, recurring_id, &prepared_draft, frequency)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    async fn budget_currency_context(
        &self,
        user_id: Uuid,
    ) -> Result<BudgetCurrencyContext, FinanceError> {
        self.repository
            .budget_currency_context(user_id)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn process_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        skip: bool,
    ) -> Result<Option<FinancialTransaction>, FinanceError> {
        self.workspace(user_id).await?;
        let result = self
            .repository
            .process_recurring_transaction(user_id, recurring_id, skip)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)?;
        Ok(result)
    }

    pub async fn savings_goals(&self, user_id: Uuid) -> Result<Vec<SavingsGoal>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository
            .list_savings_goals(user_id)
            .await
            .map_err(internal)
    }

    pub async fn debts(&self, user_id: Uuid) -> Result<Vec<Debt>, FinanceError> {
        self.workspace(user_id).await?;
        self.repository.list_debts(user_id).await.map_err(internal)
    }

    pub async fn save_debt(
        &self,
        user_id: Uuid,
        debt_id: Option<Uuid>,
        mut draft: DebtDraft,
    ) -> Result<Debt, FinanceError> {
        draft.name = validate_name(&draft.name).map_err(|_| FinanceError::InvalidInput)?;
        if draft.balance_minor < 0
            || draft.minimum_payment_minor < 0
            || draft.monthly_rate_basis_points > 10_000
        {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .save_debt(user_id, debt_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn delete_debt(&self, user_id: Uuid, debt_id: Uuid) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if !self
            .repository
            .delete_debt(user_id, debt_id)
            .await
            .map_err(internal)?
        {
            return Err(FinanceError::NotFound);
        }
        Ok(())
    }

    pub async fn debt_plan(
        &self,
        user_id: Uuid,
        monthly_extra_minor: i64,
    ) -> Result<DebtPlan, FinanceError> {
        if monthly_extra_minor < 0 {
            return Err(FinanceError::InvalidInput);
        }
        let workspace = self.workspace(user_id).await?;
        let debts = self
            .repository
            .list_debts(user_id)
            .await
            .map_err(internal)?;
        if debts.is_empty() {
            return Ok(DebtPlan {
                currency: workspace.base_currency,
                scenarios: Vec::new(),
            });
        }
        project_debt_plan(&debts, monthly_extra_minor).ok_or(FinanceError::InvalidInput)
    }

    pub async fn create_savings_goal(
        &self,
        user_id: Uuid,
        mut draft: SavingsGoalDraft,
    ) -> Result<SavingsGoal, FinanceError> {
        draft.name = validate_name(&draft.name).map_err(invalid_rule)?;
        if draft.target_minor <= 0 || draft.monthly_contribution_minor < 0 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .create_savings_goal(user_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn update_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        mut draft: SavingsGoalDraft,
    ) -> Result<SavingsGoal, FinanceError> {
        draft.name = validate_name(&draft.name).map_err(invalid_rule)?;
        if draft.target_minor <= 0 || draft.monthly_contribution_minor < 0 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .update_savings_goal(user_id, goal_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    pub async fn delete_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
    ) -> Result<(), FinanceError> {
        self.workspace(user_id).await?;
        if self
            .repository
            .delete_savings_goal(user_id, goal_id)
            .await
            .map_err(internal)?
        {
            Ok(())
        } else {
            Err(FinanceError::NotFound)
        }
    }
}

fn prepare_budget_conversion(
    context: &BudgetCurrencyContext,
    draft: &mut TransactionDraft,
) -> Result<(), FinanceError> {
    let account_currency = context
        .account_currencies
        .iter()
        .find(|(account_id, _)| *account_id == draft.account_id)
        .map(|(_, currency)| currency)
        .ok_or(FinanceError::InvalidInput)?;
    let conversion = BudgetConversion::calculate(
        draft.amount_minor,
        draft.kind,
        account_currency,
        &context.base_currency,
        draft.budget_exchange_rate_scaled,
    )
    .map_err(|_| FinanceError::InvalidInput)?;
    draft.budget_amount_minor = conversion.budget_amount_minor;
    draft.budget_exchange_rate_scaled = conversion.exchange_rate_scaled;
    Ok(())
}

fn validate_transaction_draft(draft: &TransactionDraft) -> Result<(), FinanceError> {
    if draft.amount_minor <= 0
        || draft.note.chars().count() > 500
        || draft.tags.len() > 10
        || draft.tags.iter().any(|tag| {
            let length = tag.chars().count();
            length == 0 || length > 32 || tag.trim() != tag
        })
    {
        return Err(FinanceError::InvalidInput);
    }
    let kind_is_valid = match draft.kind {
        TransactionKind::Income | TransactionKind::Expense => draft.transfer_account_id.is_none(),
        TransactionKind::Transfer => {
            draft.category_id.is_none()
                && draft
                    .transfer_account_id
                    .is_some_and(|id| id != draft.account_id)
        }
    };
    if !kind_is_valid {
        return Err(FinanceError::InvalidInput);
    }
    Ok(())
}

fn normalize_transaction_tags(draft: &mut TransactionDraft) -> Result<(), FinanceError> {
    let mut seen = std::collections::HashSet::new();
    let mut tags = Vec::with_capacity(draft.tags.len());
    for value in &draft.tags {
        let tag = value.trim();
        let key = tag.to_lowercase();
        if tag.is_empty() || tag.chars().count() > 32 {
            return Err(FinanceError::InvalidInput);
        }
        if seen.insert(key) {
            tags.push(tag.to_owned());
        }
    }
    if tags.len() > 10 {
        return Err(FinanceError::InvalidInput);
    }
    draft.tags = tags;
    Ok(())
}

fn validate_import_candidates(candidates: &[(u32, TransactionDraft)]) -> Result<(), FinanceError> {
    if candidates.is_empty() || candidates.len() > MAX_IMPORT_TRANSACTIONS {
        return Err(FinanceError::InvalidInput);
    }
    let mut lines = std::collections::HashSet::with_capacity(candidates.len());
    if candidates
        .iter()
        .any(|(line, _)| *line == 0 || *line > i32::MAX as u32 || !lines.insert(*line))
    {
        return Err(FinanceError::InvalidInput);
    }
    Ok(())
}

fn validate_import_request_candidates(
    candidates: &[(u32, Uuid, TransactionDraft)],
) -> Result<(), FinanceError> {
    let repository_candidates = candidates
        .iter()
        .map(|(line, _, draft)| (*line, draft.clone()))
        .collect::<Vec<_>>();
    validate_import_candidates(&repository_candidates)?;
    let mut keys = std::collections::HashSet::with_capacity(candidates.len());
    if candidates.iter().any(|(_, key, _)| !keys.insert(*key)) {
        return Err(FinanceError::InvalidInput);
    }
    Ok(())
}

fn transaction_kind_key(kind: TransactionKind) -> &'static str {
    match kind {
        TransactionKind::Income => "income",
        TransactionKind::Expense => "expense",
        TransactionKind::Transfer => "transfer",
    }
}

fn import_request_hash(draft: &TransactionDraft) -> String {
    let parts = [
        draft.occurred_on.to_string(),
        transaction_kind_key(draft.kind).to_owned(),
        draft.account_id.to_string(),
        draft
            .category_id
            .map_or_else(String::new, |id| id.to_string()),
        draft
            .transfer_account_id
            .map_or_else(String::new, |id| id.to_string()),
        draft.amount_minor.to_string(),
        draft
            .budget_exchange_rate_scaled
            .map_or_else(String::new, |rate| rate.to_string()),
        draft.note.clone(),
    ];
    let mut digest = Sha256::new();
    for part in parts {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    hex::encode(digest.finalize())
}

fn validate_recurring_draft(draft: &TransactionDraft) -> Result<(), FinanceError> {
    validate_transaction_draft(draft)?;
    if draft.kind != TransactionKind::Transfer && draft.category_id.is_none() {
        return Err(FinanceError::InvalidInput);
    }
    Ok(())
}

fn invalid_rule(_: FinanceRuleError) -> FinanceError {
    FinanceError::InvalidInput
}

fn internal(error: anyhow::Error) -> FinanceError {
    FinanceError::Internal(error)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::domain::budget::Currency;

    #[derive(Default)]
    struct InMemoryFinanceRepository {
        workspaces: Mutex<Vec<(Uuid, Workspace)>>,
        categories: Mutex<Vec<(Uuid, BudgetCategory)>>,
        accounts: Mutex<Vec<(Uuid, FinancialAccount)>>,
    }

    #[async_trait::async_trait]
    impl FinanceRepository for InMemoryFinanceRepository {
        async fn workspace_for_user(&self, user_id: Uuid) -> anyhow::Result<Option<Workspace>> {
            Ok(self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.clone()))
        }

        async fn budget_currency_context(
            &self,
            user_id: Uuid,
        ) -> anyhow::Result<Option<BudgetCurrencyContext>> {
            let workspaces = self.workspaces.lock().unwrap();
            let Some((_, workspace)) = workspaces.iter().find(|(owner, _)| *owner == user_id)
            else {
                return Ok(None);
            };
            let workspace_id = workspace.id;
            let base_currency = workspace.base_currency.clone();
            drop(workspaces);
            let account_currencies = self
                .accounts
                .lock()
                .unwrap()
                .iter()
                .filter(|(owner, _)| *owner == workspace_id)
                .map(|(_, account)| (account.id, account.currency.clone()))
                .collect();
            Ok(Some(BudgetCurrencyContext {
                base_currency,
                account_currencies,
            }))
        }

        async fn list_categories(&self, user_id: Uuid) -> anyhow::Result<Vec<BudgetCategory>> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            Ok(self
                .categories
                .lock()
                .unwrap()
                .iter()
                .filter(|(workspace, _)| Some(*workspace) == workspace_id)
                .map(|(_, category)| category.clone())
                .collect())
        }

        async fn create_category(
            &self,
            user_id: Uuid,
            name: &str,
            kind: CategoryKind,
            color: &str,
            parent_id: Option<Uuid>,
        ) -> anyhow::Result<Option<BudgetCategory>> {
            let Some(workspace_id) = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id)
            else {
                return Ok(None);
            };
            let category = BudgetCategory {
                id: Uuid::new_v4(),
                name: name.to_owned(),
                kind,
                color: color.to_owned(),
                parent_id,
                archived: false,
            };
            self.categories
                .lock()
                .unwrap()
                .push((workspace_id, category.clone()));
            Ok(Some(category))
        }

        async fn update_category(
            &self,
            user_id: Uuid,
            category_id: Uuid,
            name: &str,
            color: &str,
        ) -> anyhow::Result<Option<BudgetCategory>> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            let mut categories = self.categories.lock().unwrap();
            let Some((_, category)) = categories.iter_mut().find(|(workspace, category)| {
                Some(*workspace) == workspace_id && category.id == category_id
            }) else {
                return Ok(None);
            };
            category.name = name.to_owned();
            category.color = color.to_owned();
            Ok(Some(category.clone()))
        }

        async fn archive_category(&self, user_id: Uuid, category_id: Uuid) -> anyhow::Result<bool> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            let mut categories = self.categories.lock().unwrap();
            let previous_len = categories.len();
            categories.retain(|(workspace, category)| {
                Some(*workspace) != workspace_id || category.id != category_id
            });
            Ok(categories.len() != previous_len)
        }

        async fn list_archived_categories(
            &self,
            _user_id: Uuid,
        ) -> anyhow::Result<Vec<BudgetCategory>> {
            Ok(Vec::new())
        }

        async fn restore_category(
            &self,
            _user_id: Uuid,
            _category_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn list_accounts(&self, user_id: Uuid) -> anyhow::Result<Vec<FinancialAccount>> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            Ok(self
                .accounts
                .lock()
                .unwrap()
                .iter()
                .filter(|(workspace, _)| Some(*workspace) == workspace_id)
                .map(|(_, account)| account.clone())
                .collect())
        }

        async fn list_archived_accounts(
            &self,
            _user_id: Uuid,
        ) -> anyhow::Result<Vec<FinancialAccount>> {
            Ok(Vec::new())
        }

        async fn create_account(
            &self,
            user_id: Uuid,
            name: &str,
            currency: &Currency,
            opening_balance_minor: i64,
        ) -> anyhow::Result<Option<FinancialAccount>> {
            let Some(workspace_id) = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id)
            else {
                return Ok(None);
            };
            let account = FinancialAccount {
                id: Uuid::new_v4(),
                name: name.to_owned(),
                currency: currency.clone(),
                opening_balance_minor,
                current_balance_minor: opening_balance_minor,
            };
            self.accounts
                .lock()
                .unwrap()
                .push((workspace_id, account.clone()));
            Ok(Some(account))
        }

        async fn update_account(
            &self,
            user_id: Uuid,
            account_id: Uuid,
            name: &str,
            opening_balance_minor: i64,
        ) -> anyhow::Result<Option<FinancialAccount>> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            let mut accounts = self.accounts.lock().unwrap();
            let Some((_, account)) = accounts.iter_mut().find(|(workspace, account)| {
                Some(*workspace) == workspace_id && account.id == account_id
            }) else {
                return Ok(None);
            };
            account.name = name.to_owned();
            account.opening_balance_minor = opening_balance_minor;
            account.current_balance_minor = opening_balance_minor;
            Ok(Some(account.clone()))
        }

        async fn archive_account(
            &self,
            user_id: Uuid,
            account_id: Uuid,
        ) -> anyhow::Result<Option<bool>> {
            let workspace_id = self
                .workspaces
                .lock()
                .unwrap()
                .iter()
                .find(|(owner, _)| *owner == user_id)
                .map(|(_, workspace)| workspace.id);
            let mut accounts = self.accounts.lock().unwrap();
            if !accounts.iter().any(|(workspace, account)| {
                Some(*workspace) == workspace_id && account.id == account_id
            }) {
                return Ok(None);
            }
            if accounts
                .iter()
                .filter(|(workspace, _)| Some(*workspace) == workspace_id)
                .count()
                <= 1
            {
                return Ok(Some(false));
            }
            accounts.retain(|(workspace, account)| {
                Some(*workspace) != workspace_id || account.id != account_id
            });
            Ok(Some(true))
        }

        async fn restore_account(&self, _user_id: Uuid, _account_id: Uuid) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn financial_alert_settings(
            &self,
            _user_id: Uuid,
        ) -> anyhow::Result<FinancialAlertSettings> {
            Ok(FinancialAlertSettings {
                budget_warning_percent: 80,
                account_balance_thresholds: Vec::new(),
            })
        }

        async fn save_financial_alert_settings(
            &self,
            _user_id: Uuid,
            _settings: &FinancialAlertSettings,
        ) -> anyhow::Result<bool> {
            Ok(true)
        }

        async fn sync_financial_alert_notifications(
            &self,
            _user_id: Uuid,
            _month: NaiveDate,
            _snapshot: &crate::domain::finance::FinancialAlertSnapshot,
        ) -> anyhow::Result<()> {
            Ok(())
        }

        async fn month_overview(
            &self,
            _user_id: Uuid,
            _month: NaiveDate,
        ) -> anyhow::Result<Option<MonthOverview>> {
            Ok(None)
        }

        async fn save_allocations(
            &self,
            _user_id: Uuid,
            _month: NaiveDate,
            _allocations: &[(Uuid, i64)],
        ) -> anyhow::Result<bool> {
            Ok(true)
        }

        async fn create_transaction(
            &self,
            _user_id: Uuid,
            _draft: &TransactionDraft,
        ) -> anyhow::Result<Option<FinancialTransaction>> {
            Ok(None)
        }

        async fn create_import_transaction(
            &self,
            _user_id: Uuid,
            _idempotency_key: Uuid,
            _draft: &TransactionDraft,
            _request_hash: &str,
        ) -> anyhow::Result<ImportTransactionOutcome> {
            Ok(ImportTransactionOutcome::Invalid)
        }

        async fn find_duplicate_transactions(
            &self,
            _user_id: Uuid,
            _candidates: &[(u32, TransactionDraft)],
        ) -> anyhow::Result<Vec<u32>> {
            Ok(Vec::new())
        }

        async fn update_transaction(
            &self,
            _user_id: Uuid,
            _transaction_id: Uuid,
            _draft: &TransactionDraft,
        ) -> anyhow::Result<Option<FinancialTransaction>> {
            Ok(None)
        }

        async fn delete_transaction(
            &self,
            _user_id: Uuid,
            _transaction_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn list_transactions(
            &self,
            _user_id: Uuid,
            filters: &TransactionFilters,
        ) -> anyhow::Result<Option<TransactionPage>> {
            Ok(Some(TransactionPage {
                items: Vec::new(),
                total: 0,
                page: filters.page,
                page_size: filters.page_size,
            }))
        }

        async fn set_transactions_reconciled(
            &self,
            _user_id: Uuid,
            _transaction_ids: &[Uuid],
            _reconciled: bool,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn list_classification_rules(
            &self,
            _user_id: Uuid,
        ) -> anyhow::Result<Vec<TransactionClassificationRule>> {
            Ok(Vec::new())
        }

        async fn save_classification_rule(
            &self,
            _user_id: Uuid,
            _rule_id: Option<Uuid>,
            _kind: TransactionKind,
            _match_text: &str,
            _category_id: Uuid,
            _enabled: bool,
        ) -> anyhow::Result<Option<TransactionClassificationRule>> {
            Ok(None)
        }

        async fn delete_classification_rule(
            &self,
            _user_id: Uuid,
            _rule_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn financial_report(
            &self,
            _user_id: Uuid,
            filters: &FinancialReportFilters,
        ) -> anyhow::Result<Option<FinancialReport>> {
            Ok(Some(FinancialReport {
                currency: Currency::new("EUR").unwrap(),
                date_from: filters.date_from,
                date_to: filters.date_to,
                income_minor: 0,
                expense_minor: 0,
                monthly: Vec::new(),
                categories: Vec::new(),
                accounts: Vec::new(),
            }))
        }

        async fn list_recurring_transactions(
            &self,
            _user_id: Uuid,
        ) -> anyhow::Result<Vec<RecurringTransaction>> {
            Ok(Vec::new())
        }

        async fn create_recurring_transaction(
            &self,
            _user_id: Uuid,
            _draft: &TransactionDraft,
            _frequency: RecurrenceFrequency,
        ) -> anyhow::Result<Option<RecurringTransaction>> {
            Ok(None)
        }

        async fn update_recurring_transaction(
            &self,
            _user_id: Uuid,
            _recurring_id: Uuid,
            _draft: &TransactionDraft,
            _frequency: RecurrenceFrequency,
        ) -> anyhow::Result<Option<RecurringTransaction>> {
            Ok(None)
        }

        async fn set_recurring_paused(
            &self,
            _user_id: Uuid,
            _recurring_id: Uuid,
            _paused: bool,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn process_recurring_transaction(
            &self,
            _user_id: Uuid,
            _recurring_id: Uuid,
            _skip: bool,
        ) -> anyhow::Result<Option<Option<FinancialTransaction>>> {
            Ok(None)
        }

        async fn list_savings_goals(&self, _user_id: Uuid) -> anyhow::Result<Vec<SavingsGoal>> {
            Ok(Vec::new())
        }

        async fn list_debts(&self, _user_id: Uuid) -> anyhow::Result<Vec<Debt>> {
            Ok(Vec::new())
        }

        async fn save_debt(
            &self,
            _user_id: Uuid,
            _debt_id: Option<Uuid>,
            _draft: &DebtDraft,
        ) -> anyhow::Result<Option<Debt>> {
            Ok(None)
        }

        async fn delete_debt(&self, _user_id: Uuid, _debt_id: Uuid) -> anyhow::Result<bool> {
            Ok(false)
        }

        async fn create_savings_goal(
            &self,
            _user_id: Uuid,
            _draft: &SavingsGoalDraft,
        ) -> anyhow::Result<Option<SavingsGoal>> {
            Ok(None)
        }

        async fn update_savings_goal(
            &self,
            _user_id: Uuid,
            _goal_id: Uuid,
            _draft: &SavingsGoalDraft,
        ) -> anyhow::Result<Option<SavingsGoal>> {
            Ok(None)
        }

        async fn delete_savings_goal(
            &self,
            _user_id: Uuid,
            _goal_id: Uuid,
        ) -> anyhow::Result<bool> {
            Ok(false)
        }
    }

    #[tokio::test]
    async fn category_and_account_creation_are_scoped_to_the_users_workspace() {
        let repository = Arc::new(InMemoryFinanceRepository::default());
        let user = Uuid::new_v4();
        let workspace = Workspace {
            id: Uuid::new_v4(),
            name: "Personal".into(),
            base_currency: Currency::new("EUR").unwrap(),
        };
        repository
            .workspaces
            .lock()
            .unwrap()
            .push((user, workspace.clone()));
        let service = FinanceService::new(repository.clone());

        let category = service
            .create_category(user, " Housing ", "expense", "#AABBCC", None)
            .await
            .unwrap();
        let account = service
            .create_account(user, "Current account", "eur", 12_500)
            .await
            .unwrap();

        assert_eq!(category.name, "Housing");
        assert_eq!(category.color, "#aabbcc");
        assert_eq!(account.currency.code(), "EUR");
        assert_eq!(service.categories(user).await.unwrap(), vec![category]);
        assert_eq!(service.accounts(user).await.unwrap(), vec![account.clone()]);
        let account = service
            .update_account(user, account.id, "Main", -2_500)
            .await
            .unwrap();
        assert_eq!(account.name, "Main");
        assert_eq!(account.opening_balance_minor, -2_500);
        assert_eq!(account.current_balance_minor, -2_500);
        assert!(matches!(
            service.categories(Uuid::new_v4()).await,
            Err(FinanceError::NotFound)
        ));
    }

    #[tokio::test]
    async fn invalid_finance_inputs_are_rejected_before_persistence() {
        let repository = Arc::new(InMemoryFinanceRepository::default());
        let user = Uuid::new_v4();
        repository.workspaces.lock().unwrap().push((
            user,
            Workspace {
                id: Uuid::new_v4(),
                name: "Personal".into(),
                base_currency: Currency::new("EUR").unwrap(),
            },
        ));
        let service = FinanceService::new(repository.clone());

        assert!(matches!(
            service
                .create_category(user, "Dining", "transfer", "#123456", None)
                .await,
            Err(FinanceError::InvalidInput)
        ));
        assert!(matches!(
            service.create_account(user, "Cash", "EURO", 0).await,
            Err(FinanceError::InvalidInput)
        ));
        assert!(repository.categories.lock().unwrap().is_empty());
        assert!(repository.accounts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn report_period_accepts_date_ranges_and_is_limited_to_36_months() {
        let service = FinanceService::new(Arc::new(InMemoryFinanceRepository::default()));
        let filters = |date_from, date_to| FinancialReportFilters {
            date_from,
            date_to,
            account_id: None,
            category_id: None,
        };
        let user_id = Uuid::new_v4();

        assert!(matches!(
            service
                .financial_report(
                    user_id,
                    filters(
                        NaiveDate::from_ymd_opt(2026, 1, 2).unwrap(),
                        NaiveDate::from_ymd_opt(2026, 2, 14).unwrap(),
                    ),
                )
                .await,
            Err(FinanceError::NotFound)
        ));
        assert!(matches!(
            service
                .financial_report(
                    user_id,
                    filters(
                        NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                        NaiveDate::from_ymd_opt(2029, 1, 1).unwrap(),
                    ),
                )
                .await,
            Err(FinanceError::InvalidInput)
        ));
        assert!(matches!(
            service
                .financial_report(
                    user_id,
                    filters(
                        NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
                        NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(),
                    ),
                )
                .await,
            Err(FinanceError::InvalidInput)
        ));
    }

    #[tokio::test]
    async fn transaction_filters_validate_month_range_and_page_size() {
        let repository = Arc::new(InMemoryFinanceRepository::default());
        let user = Uuid::new_v4();
        repository.workspaces.lock().unwrap().push((
            user,
            Workspace {
                id: Uuid::new_v4(),
                name: "Personal".into(),
                base_currency: Currency::new("EUR").unwrap(),
            },
        ));
        let service = FinanceService::new(repository);
        let month = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        let result = service
            .list_transactions(
                user,
                TransactionFilters {
                    month,
                    query: Some("  rent  ".into()),
                    kind: Some(TransactionKind::Expense),
                    account_id: None,
                    category_id: None,
                    unclassified_only: false,
                    unreconciled_only: false,
                    date_from: Some(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap()),
                    date_to: Some(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()),
                    page: 2,
                    page_size: 25,
                    sort_by: None,
                    sort_descending: false,
                    tag: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(result.page, 2);
        assert_eq!(result.total, 0);

        let invalid = TransactionFilters {
            month,
            query: None,
            kind: None,
            account_id: None,
            category_id: None,
            unclassified_only: false,
            unreconciled_only: false,
            date_from: Some(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()),
            date_to: Some(NaiveDate::from_ymd_opt(2026, 11, 10).unwrap()),
            page: 1,
            page_size: 101,
            sort_by: None,
            sort_descending: false,
            tag: None,
        };
        assert!(matches!(
            service.list_transactions(user, invalid).await,
            Err(FinanceError::InvalidInput)
        ));
    }

    #[tokio::test]
    async fn classification_rules_reject_empty_or_oversized_matches_and_transfers() {
        let service = FinanceService::new(Arc::new(InMemoryFinanceRepository::default()));
        let user = Uuid::new_v4();
        let category = Uuid::new_v4();
        let oversized = "x".repeat(101);
        for (kind, match_text) in [
            (TransactionKind::Expense, "  "),
            (TransactionKind::Expense, oversized.as_str()),
            (TransactionKind::Transfer, "wire"),
        ] {
            assert!(matches!(
                service
                    .save_classification_rule(user, None, kind, match_text, category, true)
                    .await,
                Err(FinanceError::InvalidInput)
            ));
        }
    }

    #[tokio::test]
    async fn cannot_archive_last_account_but_can_archive_an_account_when_another_remains() {
        let repository = Arc::new(InMemoryFinanceRepository::default());
        let user = Uuid::new_v4();
        repository.workspaces.lock().unwrap().push((
            user,
            Workspace {
                id: Uuid::new_v4(),
                name: "Personal".into(),
                base_currency: Currency::new("EUR").unwrap(),
            },
        ));
        let service = FinanceService::new(repository.clone());
        let first = service
            .create_account(user, "Everyday", "EUR", 0)
            .await
            .unwrap();
        assert!(matches!(
            service.archive_account(user, first.id).await,
            Err(FinanceError::InvalidInput)
        ));
        let second = service
            .create_account(user, "Savings", "EUR", 0)
            .await
            .unwrap();
        service.archive_account(user, first.id).await.unwrap();
        assert_eq!(service.accounts(user).await.unwrap(), vec![second]);
    }
}
