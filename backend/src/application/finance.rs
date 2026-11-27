use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::budget::{BudgetConversion, TransactionKind};
use crate::domain::finance::{
    BudgetCategory, CategoryKind, FinanceRepository, FinanceRuleError, FinancialAccount,
    FinancialReport, FinancialReportFilters, FinancialTransaction, MonthOverview,
    RecurrenceFrequency, RecurringTransaction, SavingsGoal, TransactionDraft, TransactionFilters,
    TransactionPage, Workspace, currency, validate_color, validate_name,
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
        validate_transaction_draft(&draft)?;
        self.prepare_budget_conversion(user_id, &mut draft).await?;
        self.repository
            .create_transaction(user_id, &draft)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn update_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
        mut draft: TransactionDraft,
    ) -> Result<FinancialTransaction, FinanceError> {
        validate_transaction_draft(&draft)?;
        self.prepare_budget_conversion(user_id, &mut draft).await?;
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
        self.workspace(user_id).await?;
        self.repository
            .list_transactions(user_id, &filters)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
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

    pub async fn create_recurring_transaction(
        &self,
        user_id: Uuid,
        mut draft: TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> Result<RecurringTransaction, FinanceError> {
        validate_recurring_draft(&draft)?;
        self.prepare_budget_conversion(user_id, &mut draft).await?;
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
        self.prepare_budget_conversion(user_id, &mut prepared_draft)
            .await?;
        self.repository
            .update_recurring_transaction(user_id, recurring_id, &prepared_draft, frequency)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::NotFound)
    }

    async fn prepare_budget_conversion(
        &self,
        user_id: Uuid,
        draft: &mut TransactionDraft,
    ) -> Result<(), FinanceError> {
        let workspace = self.workspace(user_id).await?;
        let accounts = self
            .repository
            .list_accounts(user_id)
            .await
            .map_err(internal)?;
        let account = accounts
            .iter()
            .find(|account| account.id == draft.account_id)
            .ok_or(FinanceError::InvalidInput)?;
        let conversion = BudgetConversion::calculate(
            draft.amount_minor,
            draft.kind,
            &account.currency,
            &workspace.base_currency,
            draft.budget_exchange_rate_scaled,
        )
        .map_err(|_| FinanceError::InvalidInput)?;
        draft.budget_amount_minor = conversion.budget_amount_minor;
        draft.budget_exchange_rate_scaled = conversion.exchange_rate_scaled;
        Ok(())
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

    pub async fn create_savings_goal(
        &self,
        user_id: Uuid,
        name: &str,
        category_id: Uuid,
        target_minor: i64,
        target_date: Option<NaiveDate>,
    ) -> Result<SavingsGoal, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        if target_minor <= 0 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .create_savings_goal(user_id, &name, category_id, target_minor, target_date)
            .await
            .map_err(internal)?
            .ok_or(FinanceError::InvalidInput)
    }

    pub async fn update_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        name: &str,
        category_id: Uuid,
        target_minor: i64,
        target_date: Option<NaiveDate>,
    ) -> Result<SavingsGoal, FinanceError> {
        let name = validate_name(name).map_err(invalid_rule)?;
        if target_minor <= 0 {
            return Err(FinanceError::InvalidInput);
        }
        self.workspace(user_id).await?;
        self.repository
            .update_savings_goal(
                user_id,
                goal_id,
                &name,
                category_id,
                target_minor,
                target_date,
            )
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

fn validate_transaction_draft(draft: &TransactionDraft) -> Result<(), FinanceError> {
    if draft.amount_minor <= 0 || draft.note.chars().count() > 500 {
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

        async fn create_savings_goal(
            &self,
            _user_id: Uuid,
            _name: &str,
            _category_id: Uuid,
            _target_minor: i64,
            _target_date: Option<NaiveDate>,
        ) -> anyhow::Result<Option<SavingsGoal>> {
            Ok(None)
        }

        async fn update_savings_goal(
            &self,
            _user_id: Uuid,
            _goal_id: Uuid,
            _name: &str,
            _category_id: Uuid,
            _target_minor: i64,
            _target_date: Option<NaiveDate>,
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
                    date_from: Some(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap()),
                    date_to: Some(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()),
                    page: 2,
                    page_size: 25,
                    sort_by: None,
                    sort_descending: false,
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
            date_from: Some(NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()),
            date_to: Some(NaiveDate::from_ymd_opt(2026, 11, 10).unwrap()),
            page: 1,
            page_size: 101,
            sort_by: None,
            sort_descending: false,
        };
        assert!(matches!(
            service.list_transactions(user, invalid).await,
            Err(FinanceError::InvalidInput)
        ));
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
