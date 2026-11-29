use chrono::{Datelike, Months, NaiveDate};
use sqlx::{PgPool, Postgres, Row, postgres::PgRow};
use uuid::Uuid;

use crate::domain::{
    budget::{Currency, TransactionKind},
    finance::{
        AccountBalanceThreshold, AccountReportLine, BudgetCategory, BudgetCurrencyContext,
        BudgetPlanLine, CategoryKind, CategoryReportLine, Debt, DebtDraft, FinanceRepository,
        FinancialAccount, FinancialAlertSettings, FinancialAlertSnapshot, FinancialReport,
        FinancialReportFilters, FinancialTransaction, ImportTransactionOutcome, MonthOverview,
        MonthlyReportLine, RecurrenceFrequency, RecurringTransaction, SavingsGoal,
        SavingsGoalDraft, TransactionClassificationRule, TransactionCreation, TransactionDraft,
        TransactionFilters, TransactionPage, TransactionSortField, Workspace,
    },
};

pub struct PostgresFinanceRepository {
    pool: PgPool,
}

impl PostgresFinanceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn lock_transaction_signature(
        tx: &mut sqlx::Transaction<'_, Postgres>,
        workspace_id: Uuid,
        draft: &TransactionDraft,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "SELECT pg_advisory_xact_lock(hashtextextended(jsonb_build_array($1::uuid,$2::date,$3::text,$4::uuid,$5::uuid,$6::uuid,$7::bigint,lower(btrim($8)))::text,0))",
        )
        .bind(workspace_id)
        .bind(draft.occurred_on)
        .bind(transaction_kind_str(draft.kind))
        .bind(draft.account_id)
        .bind(draft.category_id)
        .bind(draft.transfer_account_id)
        .bind(draft.amount_minor)
        .bind(&draft.note)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn replace_transaction_tags(
        tx: &mut sqlx::Transaction<'_, Postgres>,
        workspace_id: Uuid,
        transaction_id: Uuid,
        tags: &[String],
    ) -> anyhow::Result<()> {
        sqlx::query(
            "DELETE FROM transaction_tag_assignments WHERE workspace_id=$1 AND transaction_id=$2",
        )
        .bind(workspace_id)
        .bind(transaction_id)
        .execute(&mut **tx)
        .await?;
        for name in tags {
            let name = name.trim();
            let tag_id = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO transaction_tags(workspace_id,name) VALUES($1,$2) ON CONFLICT (workspace_id,(lower(btrim(name)))) DO UPDATE SET name=transaction_tags.name RETURNING id",
            )
            .bind(workspace_id)
            .bind(name)
            .fetch_one(&mut **tx)
            .await?;
            sqlx::query(
                "INSERT INTO transaction_tag_assignments(workspace_id,transaction_id,tag_id) VALUES($1,$2,$3) ON CONFLICT DO NOTHING",
            )
            .bind(workspace_id)
            .bind(transaction_id)
            .bind(tag_id)
            .execute(&mut **tx)
            .await?;
        }
        sqlx::query(
            "DELETE FROM transaction_tags tag WHERE tag.workspace_id=$1 AND NOT EXISTS(SELECT 1 FROM transaction_tag_assignments a WHERE a.workspace_id=tag.workspace_id AND a.tag_id=tag.id)",
        )
        .bind(workspace_id)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn load_transaction_tags(
        &self,
        transactions: &mut [FinancialTransaction],
    ) -> anyhow::Result<()> {
        if transactions.is_empty() {
            return Ok(());
        }
        let transaction_ids = transactions.iter().map(|item| item.id).collect::<Vec<_>>();
        let rows = sqlx::query(
            "SELECT a.transaction_id,t.name FROM transaction_tag_assignments a JOIN transaction_tags t ON t.id=a.tag_id AND t.workspace_id=a.workspace_id WHERE a.transaction_id=ANY($1) ORDER BY lower(t.name)",
        )
        .bind(transaction_ids)
        .fetch_all(&self.pool)
        .await?;
        let mut by_transaction = std::collections::HashMap::<Uuid, Vec<String>>::new();
        for row in rows {
            by_transaction
                .entry(row.try_get("transaction_id")?)
                .or_default()
                .push(row.try_get("name")?);
        }
        for item in transactions {
            item.tags = by_transaction.remove(&item.id).unwrap_or_default();
        }
        Ok(())
    }
}

impl PostgresFinanceRepository {
    async fn create_transaction_inner(
        &self,
        user_id: Uuid,
        draft: &TransactionDraft,
        idempotency: Option<(Uuid, &str)>,
    ) -> anyhow::Result<TransactionCreation> {
        let mut tx = self.pool.begin().await?;
        let source = sqlx::query(
            "SELECT a.workspace_id,a.currency,w.base_currency FROM workspace_memberships m JOIN financial_accounts a ON a.workspace_id=m.workspace_id JOIN workspaces w ON w.id=a.workspace_id WHERE m.user_id=$1 AND a.id=$2 AND a.archived_at IS NULL LIMIT 1",
        )
        .bind(user_id)
        .bind(draft.account_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(source) = source else {
            tx.rollback().await?;
            return Ok(TransactionCreation::Rejected);
        };
        let workspace_id: Uuid = source.try_get("workspace_id")?;
        if let Some((key, request_hash)) = idempotency {
            sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
                .bind(format!("{workspace_id}:import-key:{key}"))
                .execute(&mut *tx)
                .await?;
            if let Some(existing) = sqlx::query(
                "SELECT request_hash,result_status FROM transaction_import_idempotency WHERE workspace_id=$1 AND idempotency_key=$2",
            )
            .bind(workspace_id)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?
            {
                let existing_hash: String = existing.try_get("request_hash")?;
                let status: String = existing.try_get("result_status")?;
                tx.rollback().await?;
                return Ok(if existing_hash != request_hash {
                    TransactionCreation::IdempotencyConflict
                } else if status == "imported" {
                    TransactionCreation::PreviouslyImported
                } else {
                    TransactionCreation::Duplicate
                });
            }
        }
        let currency: String = source.try_get("currency")?;
        let currency = currency.trim().to_ascii_uppercase();
        let base_currency: String = source.try_get("base_currency")?;
        let base_currency = base_currency.trim().to_ascii_uppercase();
        if currency != base_currency && draft.budget_exchange_rate_scaled.is_none()
            || currency == base_currency
                && draft
                    .budget_exchange_rate_scaled
                    .is_some_and(|rate| rate != 100000000)
            || draft.kind == TransactionKind::Transfer
                && draft.budget_exchange_rate_scaled.is_some()
        {
            tx.rollback().await?;
            return Ok(TransactionCreation::Rejected);
        }
        match draft.kind {
            TransactionKind::Income | TransactionKind::Expense => {
                let expected = if draft.kind == TransactionKind::Income {
                    "income"
                } else {
                    "expense"
                };
                let valid = if let Some(category_id) = draft.category_id {
                    sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM budget_categories WHERE id=$1 AND workspace_id=$2 AND archived_at IS NULL AND (($3='income' AND kind='income') OR ($3='expense' AND kind IN ('expense','savings'))))",
                    )
                    .bind(category_id)
                    .bind(workspace_id)
                    .bind(expected)
                    .fetch_one(&mut *tx)
                    .await?
                } else {
                    true
                };
                if !valid || draft.transfer_account_id.is_some() {
                    tx.rollback().await?;
                    return Ok(TransactionCreation::Rejected);
                }
            }
            TransactionKind::Transfer => {
                let destination = sqlx::query(
                    "SELECT id,currency FROM financial_accounts WHERE id=$1 AND workspace_id=$2 AND archived_at IS NULL",
                )
                .bind(draft.transfer_account_id)
                .bind(workspace_id)
                .fetch_optional(&mut *tx)
                .await?;
                let Some(destination) = destination else {
                    tx.rollback().await?;
                    return Ok(TransactionCreation::Rejected);
                };
                let destination_id: Uuid = destination.try_get("id")?;
                let destination_currency: String = destination.try_get("currency")?;
                if destination_id == draft.account_id
                    || destination_currency.trim().to_ascii_uppercase() != currency
                    || draft.category_id.is_some()
                {
                    tx.rollback().await?;
                    return Ok(TransactionCreation::Rejected);
                }
            }
        }
        let kind = transaction_kind_str(draft.kind);
        Self::lock_transaction_signature(&mut tx, workspace_id, draft).await?;
        if let Some((key, request_hash)) = idempotency {
            let duplicate: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM transactions WHERE workspace_id=$1 AND occurred_on=$2 AND kind=$3 AND account_id=$4 AND category_id IS NOT DISTINCT FROM $5 AND transfer_account_id IS NOT DISTINCT FROM $6 AND amount_minor=$7 AND lower(btrim(note))=lower(btrim($8)))",
            )
            .bind(workspace_id)
            .bind(draft.occurred_on)
            .bind(kind)
            .bind(draft.account_id)
            .bind(draft.category_id)
            .bind(draft.transfer_account_id)
            .bind(draft.amount_minor)
            .bind(&draft.note)
            .fetch_one(&mut *tx)
            .await?;
            if duplicate {
                sqlx::query(
                    "INSERT INTO transaction_import_idempotency(workspace_id,idempotency_key,request_hash,result_status) VALUES($1,$2,$3,'duplicate')",
                )
                .bind(workspace_id)
                .bind(key)
                .bind(request_hash)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                return Ok(TransactionCreation::Duplicate);
            }
        }
        let row = sqlx::query(
            "INSERT INTO transactions(workspace_id,account_id,category_id,kind,amount_minor,currency,occurred_on,note,transfer_account_id,budget_amount_minor,budget_exchange_rate_scaled) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id",
        )
        .bind(workspace_id)
        .bind(draft.account_id)
        .bind(draft.category_id)
        .bind(kind)
        .bind(draft.amount_minor)
        .bind(&currency)
        .bind(draft.occurred_on)
        .bind(&draft.note)
        .bind(draft.transfer_account_id)
        .bind(draft.budget_amount_minor)
        .bind(draft.budget_exchange_rate_scaled)
        .fetch_one(&mut *tx)
        .await?;
        let id: Uuid = row.try_get("id")?;
        Self::replace_transaction_tags(&mut tx, workspace_id, id, &draft.tags).await?;
        if let Some((key, request_hash)) = idempotency {
            sqlx::query(
                "INSERT INTO transaction_import_idempotency(workspace_id,idempotency_key,request_hash,result_status) VALUES($1,$2,$3,'imported')",
            )
            .bind(workspace_id)
            .bind(key)
            .bind(request_hash)
            .execute(&mut *tx)
            .await?;
        }
        let row = sqlx::query(
            "SELECT t.id,t.account_id,a.name AS account_name,t.category_id,c.name AS category_name,NULL::UUID AS suggested_category_id,NULL::TEXT AS suggested_category_name,t.kind,t.amount_minor,t.currency,t.budget_amount_minor,t.budget_exchange_rate_scaled,t.occurred_on,t.note,t.transfer_account_id,d.name AS transfer_account_name FROM transactions t JOIN financial_accounts a ON a.id=t.account_id LEFT JOIN budget_categories c ON c.id=t.category_id LEFT JOIN financial_accounts d ON d.id=t.transfer_account_id WHERE t.id=$1",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let mut created = transaction_from_row(&row)?;
        let tag_rows = sqlx::query(
            "SELECT name FROM transaction_tag_assignments a JOIN transaction_tags t ON t.id=a.tag_id AND t.workspace_id=a.workspace_id WHERE a.workspace_id=$2 AND a.transaction_id=$1 ORDER BY lower(t.name)",
        )
        .bind(id)
        .bind(workspace_id)
        .fetch_all(&mut *tx)
        .await?;
        created.tags = tag_rows
            .iter()
            .map(|row| row.try_get("name"))
            .collect::<Result<Vec<String>, _>>()?;
        tx.commit().await?;
        Ok(TransactionCreation::Created(Box::new(created)))
    }
}

#[async_trait::async_trait]
impl FinanceRepository for PostgresFinanceRepository {
    async fn workspace_for_user(&self, user_id: Uuid) -> anyhow::Result<Option<Workspace>> {
        let row = sqlx::query(
            "SELECT w.id,w.name,w.base_currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id WHERE m.user_id=$1 ORDER BY (m.role='owner') DESC,m.created_at LIMIT 1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(workspace_from_row).transpose()
    }

    async fn budget_currency_context(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Option<BudgetCurrencyContext>> {
        let rows = sqlx::query(
            "SELECT w.base_currency,a.id AS account_id,a.currency AS account_currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id LEFT JOIN financial_accounts a ON a.workspace_id=w.id AND a.archived_at IS NULL WHERE m.user_id=$1 ORDER BY (m.role='owner') DESC,m.created_at,a.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let base_currency = Currency::new(
            first
                .try_get::<String, _>("base_currency")?
                .trim()
                .to_ascii_uppercase(),
        )
        .map_err(|_| anyhow::anyhow!("Invalid workspace currency in database"))?;
        let mut account_currencies = Vec::with_capacity(rows.len());
        for row in rows {
            if let Some(account_id) = row.try_get::<Option<Uuid>, _>("account_id")? {
                let currency = Currency::new(
                    row.try_get::<String, _>("account_currency")?
                        .trim()
                        .to_ascii_uppercase(),
                )
                .map_err(|_| anyhow::anyhow!("Invalid account currency in database"))?;
                account_currencies.push((account_id, currency));
            }
        }
        Ok(Some(BudgetCurrencyContext {
            base_currency,
            account_currencies,
        }))
    }

    async fn list_categories(&self, user_id: Uuid) -> anyhow::Result<Vec<BudgetCategory>> {
        sqlx::query(
            "SELECT c.id,c.name,c.kind,c.color,c.parent_id,(c.archived_at IS NOT NULL) AS archived FROM workspace_memberships m JOIN budget_categories c ON c.workspace_id=m.workspace_id WHERE m.user_id=$1 AND c.archived_at IS NULL ORDER BY c.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(category_from_row)
        .collect()
    }

    async fn create_category(
        &self,
        user_id: Uuid,
        name: &str,
        kind: CategoryKind,
        color: &str,
        parent_id: Option<Uuid>,
    ) -> anyhow::Result<Option<BudgetCategory>> {
        let row = sqlx::query(
            "INSERT INTO budget_categories(workspace_id,name,kind,color,parent_id) SELECT m.workspace_id,$2,$3,$4,$5 FROM workspace_memberships m WHERE m.user_id=$1 AND ($5::uuid IS NULL OR EXISTS(SELECT 1 FROM budget_categories p WHERE p.id=$5 AND p.workspace_id=m.workspace_id AND p.archived_at IS NULL)) RETURNING id,name,kind,color,parent_id,FALSE AS archived",
        )
        .bind(user_id)
        .bind(name)
        .bind(kind.as_str())
        .bind(color)
        .bind(parent_id)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(category_from_row).transpose()
    }

    async fn update_category(
        &self,
        user_id: Uuid,
        category_id: Uuid,
        name: &str,
        color: &str,
    ) -> anyhow::Result<Option<BudgetCategory>> {
        let row = sqlx::query(
            "UPDATE budget_categories c SET name=$3,color=$4 FROM workspace_memberships m WHERE m.workspace_id=c.workspace_id AND m.user_id=$1 AND c.id=$2 AND c.archived_at IS NULL RETURNING c.id,c.name,c.kind,c.color,c.parent_id,FALSE AS archived",
        )
        .bind(user_id)
        .bind(category_id)
        .bind(name)
        .bind(color)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(category_from_row).transpose()
    }

    async fn archive_category(&self, user_id: Uuid, category_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE budget_categories c SET archived_at=now() FROM workspace_memberships m WHERE m.workspace_id=c.workspace_id AND m.user_id=$1 AND c.id=$2 AND c.archived_at IS NULL",
        )
        .bind(user_id)
        .bind(category_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn list_archived_categories(&self, user_id: Uuid) -> anyhow::Result<Vec<BudgetCategory>> {
        sqlx::query(
            "SELECT c.id,c.name,c.kind,c.color,c.parent_id,TRUE AS archived FROM workspace_memberships m JOIN budget_categories c ON c.workspace_id=m.workspace_id WHERE m.user_id=$1 AND c.archived_at IS NOT NULL ORDER BY c.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(category_from_row)
        .collect()
    }

    async fn restore_category(&self, user_id: Uuid, category_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE budget_categories c SET archived_at=NULL FROM workspace_memberships m WHERE m.workspace_id=c.workspace_id AND m.user_id=$1 AND c.id=$2 AND c.archived_at IS NOT NULL",
        )
        .bind(user_id)
        .bind(category_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn list_accounts(&self, user_id: Uuid) -> anyhow::Result<Vec<FinancialAccount>> {
        sqlx::query(
            "SELECT a.id,a.name,a.currency,a.opening_balance_minor,(a.opening_balance_minor+COALESCE((SELECT SUM(CASE WHEN t.kind='income' THEN t.amount_minor ELSE -t.amount_minor END) FROM transactions t WHERE t.account_id=a.id),0)+COALESCE((SELECT SUM(t.amount_minor) FROM transactions t WHERE t.transfer_account_id=a.id),0))::BIGINT AS current_balance_minor FROM workspace_memberships m JOIN financial_accounts a ON a.workspace_id=m.workspace_id WHERE m.user_id=$1 AND a.archived_at IS NULL ORDER BY a.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(account_from_row)
        .collect()
    }

    async fn list_archived_accounts(&self, user_id: Uuid) -> anyhow::Result<Vec<FinancialAccount>> {
        sqlx::query(
            "SELECT a.id,a.name,a.currency,a.opening_balance_minor,(a.opening_balance_minor+COALESCE((SELECT SUM(CASE WHEN t.kind='income' THEN t.amount_minor ELSE -t.amount_minor END) FROM transactions t WHERE t.account_id=a.id),0)+COALESCE((SELECT SUM(t.amount_minor) FROM transactions t WHERE t.transfer_account_id=a.id),0))::BIGINT AS current_balance_minor FROM workspace_memberships m JOIN financial_accounts a ON a.workspace_id=m.workspace_id WHERE m.user_id=$1 AND a.archived_at IS NOT NULL ORDER BY a.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(account_from_row)
        .collect()
    }

    async fn create_account(
        &self,
        user_id: Uuid,
        name: &str,
        currency: &Currency,
        opening_balance_minor: i64,
    ) -> anyhow::Result<Option<FinancialAccount>> {
        let row = sqlx::query(
            "INSERT INTO financial_accounts(workspace_id,name,currency,opening_balance_minor) SELECT m.workspace_id,$2,$3,$4 FROM workspace_memberships m WHERE m.user_id=$1 RETURNING id,name,currency,opening_balance_minor,opening_balance_minor AS current_balance_minor",
        )
        .bind(user_id)
        .bind(name)
        .bind(currency.code())
        .bind(opening_balance_minor)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn update_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
        name: &str,
        opening_balance_minor: i64,
    ) -> anyhow::Result<Option<FinancialAccount>> {
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query(
            "UPDATE financial_accounts a SET name=$3,opening_balance_minor=$4 FROM workspace_memberships m WHERE a.workspace_id=m.workspace_id AND m.user_id=$1 AND a.id=$2 AND a.archived_at IS NULL",
        )
        .bind(user_id)
        .bind(account_id)
        .bind(name)
        .bind(opening_balance_minor)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(None);
        }
        let row = sqlx::query(
            "SELECT a.id,a.name,a.currency,a.opening_balance_minor,(a.opening_balance_minor+COALESCE((SELECT SUM(CASE WHEN t.kind='income' THEN t.amount_minor ELSE -t.amount_minor END) FROM transactions t WHERE t.account_id=a.id),0)+COALESCE((SELECT SUM(t.amount_minor) FROM transactions t WHERE t.transfer_account_id=a.id),0))::BIGINT AS current_balance_minor FROM financial_accounts a WHERE a.id=$1",
        )
        .bind(account_id)
        .fetch_one(&mut *tx)
        .await?;
        let account = account_from_row(&row)?;
        tx.commit().await?;
        Ok(Some(account))
    }

    async fn archive_account(
        &self,
        user_id: Uuid,
        account_id: Uuid,
    ) -> anyhow::Result<Option<bool>> {
        let mut tx = self.pool.begin().await?;
        let active_ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT a.id FROM workspace_memberships m JOIN financial_accounts target ON target.workspace_id=m.workspace_id JOIN financial_accounts a ON a.workspace_id=target.workspace_id WHERE m.user_id=$1 AND target.id=$2 AND target.archived_at IS NULL AND a.archived_at IS NULL ORDER BY a.id FOR UPDATE OF a",
        )
        .bind(user_id)
        .bind(account_id)
        .fetch_all(&mut *tx)
        .await?;
        if !active_ids.contains(&account_id) {
            tx.rollback().await?;
            return Ok(None);
        }
        if active_ids.len() <= 1 {
            tx.rollback().await?;
            return Ok(Some(false));
        }
        let result = sqlx::query(
            "UPDATE financial_accounts a SET archived_at=now() FROM workspace_memberships m WHERE a.workspace_id=m.workspace_id AND m.user_id=$1 AND a.id=$2 AND a.archived_at IS NULL",
        )
        .bind(user_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(None);
        }
        tx.commit().await?;
        Ok(Some(true))
    }

    async fn restore_account(&self, user_id: Uuid, account_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE financial_accounts a SET archived_at=NULL FROM workspace_memberships m WHERE m.workspace_id=a.workspace_id AND m.user_id=$1 AND a.id=$2 AND a.archived_at IS NOT NULL",
        )
        .bind(user_id)
        .bind(account_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn financial_alert_settings(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<FinancialAlertSettings> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(FinancialAlertSettings {
                budget_warning_percent: 80,
                account_balance_thresholds: Vec::new(),
            });
        };
        let budget_warning_percent = sqlx::query_scalar::<_, i16>(
            "SELECT budget_warning_percent FROM financial_alert_settings WHERE workspace_id=$1",
        )
        .bind(workspace.id)
        .fetch_optional(&self.pool)
        .await?
        .unwrap_or(80) as u8;
        let rows = sqlx::query(
            "SELECT account_id,threshold_minor FROM account_balance_alert_thresholds WHERE workspace_id=$1 ORDER BY account_id",
        )
        .bind(workspace.id)
        .fetch_all(&self.pool)
        .await?;
        let account_balance_thresholds = rows
            .into_iter()
            .map(|row| {
                Ok(AccountBalanceThreshold {
                    account_id: row.try_get("account_id")?,
                    threshold_minor: row.try_get("threshold_minor")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(FinancialAlertSettings {
            budget_warning_percent,
            account_balance_thresholds,
        })
    }

    async fn save_financial_alert_settings(
        &self,
        user_id: Uuid,
        settings: &FinancialAlertSettings,
    ) -> anyhow::Result<bool> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(false);
        };
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO financial_alert_settings(workspace_id,budget_warning_percent) VALUES($1,$2) ON CONFLICT(workspace_id) DO UPDATE SET budget_warning_percent=EXCLUDED.budget_warning_percent,updated_at=now()",
        )
        .bind(workspace.id)
        .bind(i16::from(settings.budget_warning_percent))
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM account_balance_alert_thresholds WHERE workspace_id=$1")
            .bind(workspace.id)
            .execute(&mut *tx)
            .await?;
        for threshold in &settings.account_balance_thresholds {
            let result = sqlx::query(
                "INSERT INTO account_balance_alert_thresholds(workspace_id,account_id,threshold_minor) SELECT $1,id,$3 FROM financial_accounts WHERE workspace_id=$1 AND id=$2 ON CONFLICT(workspace_id,account_id) DO UPDATE SET threshold_minor=EXCLUDED.threshold_minor",
            )
            .bind(workspace.id)
            .bind(threshold.account_id)
            .bind(threshold.threshold_minor)
            .execute(&mut *tx)
            .await?;
            if result.rows_affected() != 1 {
                tx.rollback().await?;
                return Ok(false);
            }
        }
        tx.commit().await?;
        Ok(true)
    }

    async fn sync_financial_alert_notifications(
        &self,
        user_id: Uuid,
        month: NaiveDate,
        snapshot: &FinancialAlertSnapshot,
    ) -> anyhow::Result<()> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(());
        };
        let mut tx = self.pool.begin().await?;
        let budget_ids = snapshot
            .budget_alerts
            .iter()
            .map(|alert| alert.category_id)
            .collect::<Vec<_>>();
        let account_ids = snapshot
            .low_balance_alerts
            .iter()
            .map(|alert| alert.account_id)
            .collect::<Vec<_>>();

        for alert in &snapshot.budget_alerts {
            let transitioned = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO financial_alert_states(workspace_id,alert_type,entity_id,month,is_active) VALUES($1,'budget_threshold',$2,$3,TRUE) ON CONFLICT(workspace_id,alert_type,entity_id,month) DO UPDATE SET is_active=TRUE,updated_at=now() WHERE financial_alert_states.is_active=FALSE RETURNING entity_id",
            )
            .bind(workspace.id)
            .bind(alert.category_id)
            .bind(month)
            .fetch_optional(&mut *tx)
            .await?
            .is_some();
            if transitioned {
                let payload = serde_json::json!({
                    "name": alert.category_name,
                    "month": month.to_string(),
                    "amount_minor": alert.spent_minor,
                    "planned_minor": alert.planned_minor,
                    "percent_used": alert.percent_used,
                    "currency": workspace.base_currency.code(),
                });
                sqlx::query(
                    "INSERT INTO notifications(recipient_user_id,workspace_id,event_type,entity_type,entity_id,payload) SELECT user_id,$1,'financial_alert.budget_threshold','financial_alert',$2,$3 FROM workspace_memberships WHERE workspace_id=$1",
                )
                .bind(workspace.id)
                .bind(alert.category_id)
                .bind(payload)
                .execute(&mut *tx)
                .await?;
            }
        }

        for alert in &snapshot.low_balance_alerts {
            let transitioned = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO financial_alert_states(workspace_id,alert_type,entity_id,month,is_active) VALUES($1,'low_balance',$2,$3,TRUE) ON CONFLICT(workspace_id,alert_type,entity_id,month) DO UPDATE SET is_active=TRUE,updated_at=now() WHERE financial_alert_states.is_active=FALSE RETURNING entity_id",
            )
            .bind(workspace.id)
            .bind(alert.account_id)
            .bind(month)
            .fetch_optional(&mut *tx)
            .await?
            .is_some();
            if transitioned {
                let payload = serde_json::json!({
                    "name": alert.account_name,
                    "month": month.to_string(),
                    "amount_minor": alert.balance_minor,
                    "currency": alert.currency.code(),
                    "threshold_minor": alert.threshold_minor,
                });
                sqlx::query(
                    "INSERT INTO notifications(recipient_user_id,workspace_id,event_type,entity_type,entity_id,payload) SELECT user_id,$1,'financial_alert.low_balance','financial_alert',$2,$3 FROM workspace_memberships WHERE workspace_id=$1",
                )
                .bind(workspace.id)
                .bind(alert.account_id)
                .bind(payload)
                .execute(&mut *tx)
                .await?;
            }
        }

        sqlx::query(
            "UPDATE financial_alert_states SET is_active=FALSE,updated_at=now() WHERE workspace_id=$1 AND month=$2 AND is_active=TRUE AND ((alert_type='budget_threshold' AND NOT(entity_id=ANY($3))) OR (alert_type='low_balance' AND NOT(entity_id=ANY($4))))",
        )
        .bind(workspace.id)
        .bind(month)
        .bind(budget_ids)
        .bind(account_ids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn month_overview(
        &self,
        user_id: Uuid,
        month: NaiveDate,
    ) -> anyhow::Result<Option<MonthOverview>> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(None);
        };
        let next_month = month
            .checked_add_months(Months::new(1))
            .ok_or_else(|| anyhow::anyhow!("Month is out of range"))?;
        let period_id: Uuid = sqlx::query_scalar(
            "INSERT INTO budget_periods(workspace_id,month,currency) VALUES($1,$2,$3) ON CONFLICT(workspace_id,month) DO UPDATE SET currency=EXCLUDED.currency RETURNING id",
        )
        .bind(workspace.id)
        .bind(month)
        .bind(workspace.base_currency.code())
        .fetch_one(&self.pool)
        .await?;
        let rows = sqlx::query(
            "SELECT c.id,c.name,c.kind,c.color,c.parent_id,(c.archived_at IS NOT NULL) AS archived,COALESCE(carry.carryover_minor,0)::BIGINT AS carryover_minor,COALESCE(a.planned_minor,0)::BIGINT AS planned_minor,COALESCE(s.spent_minor,0)::BIGINT AS spent_minor FROM budget_categories c LEFT JOIN budget_allocations a ON a.category_id=c.id AND a.period_id=$2 LEFT JOIN LATERAL (SELECT COALESCE((SELECT SUM(previous_allocations.planned_minor) FROM budget_allocations previous_allocations JOIN budget_periods previous_period ON previous_period.id=previous_allocations.period_id WHERE previous_allocations.category_id=c.id AND previous_period.month<$3),0)::BIGINT-COALESCE((SELECT SUM(previous_transactions.budget_amount_minor) FROM transactions previous_transactions WHERE previous_transactions.category_id=c.id AND previous_transactions.kind='expense' AND previous_transactions.occurred_on<$3),0)::BIGINT AS carryover_minor) carry ON TRUE LEFT JOIN LATERAL (SELECT SUM(t.budget_amount_minor) AS spent_minor FROM transactions t WHERE t.category_id=c.id AND t.kind='expense' AND t.occurred_on >= $3 AND t.occurred_on < $4) s ON TRUE WHERE c.workspace_id=$1 AND (c.archived_at IS NULL OR COALESCE(a.planned_minor,0)<>0 OR COALESCE(s.spent_minor,0)<>0 OR COALESCE(carry.carryover_minor,0)<>0) AND c.kind IN ('expense','savings') ORDER BY c.name",
        )
        .bind(workspace.id)
        .bind(period_id)
        .bind(month)
        .bind(next_month)
        .fetch_all(&self.pool)
        .await?;
        let categories = rows
            .iter()
            .map(|row| {
                Ok(BudgetPlanLine {
                    category: category_from_row(row)?,
                    carryover_minor: row.try_get("carryover_minor")?,
                    planned_minor: row.try_get("planned_minor")?,
                    spent_minor: row.try_get("spent_minor")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let income_minor =
            sum_transactions(&self.pool, workspace.id, "income", month, next_month).await?;
        let expense_minor =
            sum_transactions(&self.pool, workspace.id, "expense", month, next_month).await?;
        let planned_minor = categories
            .iter()
            .try_fold(0_i64, |sum, line| sum.checked_add(line.planned_minor))
            .ok_or_else(|| anyhow::anyhow!("Budget allocation total overflow"))?;
        let unconverted_transactions_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM transactions WHERE workspace_id=$1 AND kind IN ('income','expense') AND budget_amount_minor IS NULL",
        )
        .bind(workspace.id)
        .fetch_one(&self.pool)
        .await?;
        Ok(Some(MonthOverview {
            month,
            currency: workspace.base_currency,
            income_minor,
            expense_minor,
            planned_minor,
            unconverted_transactions_count,
            categories,
        }))
    }

    async fn save_allocations(
        &self,
        user_id: Uuid,
        month: NaiveDate,
        allocations: &[(Uuid, i64)],
    ) -> anyhow::Result<bool> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(false);
        };
        let mut tx = self.pool.begin().await?;
        let period_id: Uuid = sqlx::query_scalar(
            "INSERT INTO budget_periods(workspace_id,month,currency) VALUES($1,$2,$3) ON CONFLICT(workspace_id,month) DO UPDATE SET currency=EXCLUDED.currency RETURNING id",
        )
        .bind(workspace.id)
        .bind(month)
        .bind(workspace.base_currency.code())
        .fetch_one(&mut *tx)
        .await?;
        let ids: Vec<Uuid> = allocations.iter().map(|(id, _)| *id).collect();
        let valid_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM budget_categories WHERE workspace_id=$1 AND archived_at IS NULL AND kind IN ('expense','savings') AND id=ANY($2)",
        )
        .bind(workspace.id)
        .bind(&ids)
        .fetch_one(&mut *tx)
        .await?;
        if valid_count != ids.len() as i64 {
            tx.rollback().await?;
            return Ok(false);
        }
        sqlx::query(
            "DELETE FROM budget_allocations a USING budget_categories c WHERE a.period_id=$1 AND c.id=a.category_id AND c.archived_at IS NULL",
        )
            .bind(period_id)
            .execute(&mut *tx)
            .await?;
        for (category_id, amount) in allocations {
            sqlx::query("INSERT INTO budget_allocations(period_id,category_id,planned_minor) VALUES($1,$2,$3)")
                .bind(period_id)
                .bind(category_id)
                .bind(amount)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO notifications(recipient_user_id,workspace_id,event_type,entity_type,entity_id,payload) SELECT m.user_id,w.id,'budget.allocations_saved','budget_period',$2,jsonb_build_object('month',$3::text,'currency',w.base_currency) FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id WHERE m.workspace_id=$1",
        )
        .bind(workspace.id)
        .bind(period_id)
        .bind(month)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn create_transaction(
        &self,
        user_id: Uuid,
        draft: &TransactionDraft,
    ) -> anyhow::Result<Option<FinancialTransaction>> {
        match self.create_transaction_inner(user_id, draft, None).await? {
            TransactionCreation::Created(transaction) => Ok(Some(*transaction)),
            TransactionCreation::Duplicate
            | TransactionCreation::Rejected
            | TransactionCreation::PreviouslyImported
            | TransactionCreation::IdempotencyConflict => Ok(None),
        }
    }

    async fn create_import_transaction(
        &self,
        user_id: Uuid,
        idempotency_key: Uuid,
        draft: &TransactionDraft,
        request_hash: &str,
    ) -> anyhow::Result<ImportTransactionOutcome> {
        match self
            .create_transaction_inner(user_id, draft, Some((idempotency_key, request_hash)))
            .await?
        {
            TransactionCreation::Created(_) | TransactionCreation::PreviouslyImported => {
                Ok(ImportTransactionOutcome::Imported)
            }
            TransactionCreation::Duplicate => Ok(ImportTransactionOutcome::Duplicate),
            TransactionCreation::Rejected => Ok(ImportTransactionOutcome::Invalid),
            TransactionCreation::IdempotencyConflict => {
                Ok(ImportTransactionOutcome::IdempotencyConflict)
            }
        }
    }

    async fn find_duplicate_transactions(
        &self,
        user_id: Uuid,
        candidates: &[(u32, TransactionDraft)],
    ) -> anyhow::Result<Vec<u32>> {
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let lines: Vec<i32> = candidates.iter().map(|(line, _)| *line as i32).collect();
        let dates: Vec<NaiveDate> = candidates
            .iter()
            .map(|(_, draft)| draft.occurred_on)
            .collect();
        let kinds: Vec<&str> = candidates
            .iter()
            .map(|(_, draft)| transaction_kind_str(draft.kind))
            .collect();
        let account_ids: Vec<Uuid> = candidates
            .iter()
            .map(|(_, draft)| draft.account_id)
            .collect();
        let category_ids: Vec<Option<Uuid>> = candidates
            .iter()
            .map(|(_, draft)| draft.category_id)
            .collect();
        let transfer_account_ids: Vec<Option<Uuid>> = candidates
            .iter()
            .map(|(_, draft)| draft.transfer_account_id)
            .collect();
        let amounts: Vec<i64> = candidates
            .iter()
            .map(|(_, draft)| draft.amount_minor)
            .collect();
        let notes: Vec<&str> = candidates
            .iter()
            .map(|(_, draft)| draft.note.as_str())
            .collect();
        let rows = sqlx::query(
            "SELECT candidate.line, EXISTS(SELECT 1 FROM transactions t JOIN workspace_memberships m ON m.workspace_id=t.workspace_id WHERE m.user_id=$1 AND t.occurred_on=candidate.occurred_on AND t.kind=candidate.kind AND t.account_id=candidate.account_id AND t.category_id IS NOT DISTINCT FROM candidate.category_id AND t.transfer_account_id IS NOT DISTINCT FROM candidate.transfer_account_id AND t.amount_minor=candidate.amount_minor AND lower(btrim(t.note))=lower(btrim(candidate.note))) AS duplicate FROM unnest($2::int[],$3::date[],$4::text[],$5::uuid[],$6::uuid[],$7::uuid[],$8::bigint[],$9::text[]) AS candidate(line,occurred_on,kind,account_id,category_id,transfer_account_id,amount_minor,note)",
        )
        .bind(user_id)
        .bind(lines)
        .bind(dates)
        .bind(kinds)
        .bind(account_ids)
        .bind(category_ids)
        .bind(transfer_account_ids)
        .bind(amounts)
        .bind(notes)
        .fetch_all(&self.pool)
        .await?;
        let mut duplicates = Vec::new();
        for row in rows {
            if row.try_get::<bool, _>("duplicate")? {
                duplicates.push(row.try_get::<i32, _>("line")? as u32);
            }
        }
        Ok(duplicates)
    }

    async fn update_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
        draft: &TransactionDraft,
    ) -> anyhow::Result<Option<FinancialTransaction>> {
        let mut tx = self.pool.begin().await?;
        let workspace_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT t.workspace_id,w.base_currency FROM transactions t JOIN workspace_memberships m ON m.workspace_id=t.workspace_id JOIN workspaces w ON w.id=t.workspace_id WHERE t.id=$1 AND m.user_id=$2",
        )
        .bind(transaction_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(workspace_id) = workspace_id else {
            tx.rollback().await?;
            return Ok(None);
        };
        let base_currency =
            sqlx::query_scalar::<_, String>("SELECT base_currency FROM workspaces WHERE id=$1")
                .bind(workspace_id)
                .fetch_one(&mut *tx)
                .await?
                .trim()
                .to_ascii_uppercase();
        let account_currency = sqlx::query_scalar::<_, String>(
            "SELECT currency FROM financial_accounts WHERE id=$1 AND workspace_id=$2 AND archived_at IS NULL",
        )
        .bind(draft.account_id)
        .bind(workspace_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(account_currency) = account_currency else {
            tx.rollback().await?;
            return Ok(None);
        };
        let account_currency = account_currency.trim().to_ascii_uppercase();
        if account_currency != base_currency && draft.budget_exchange_rate_scaled.is_none()
            || account_currency == base_currency
                && draft
                    .budget_exchange_rate_scaled
                    .is_some_and(|rate| rate != 100000000)
            || draft.kind == TransactionKind::Transfer
                && draft.budget_exchange_rate_scaled.is_some()
        {
            tx.rollback().await?;
            return Ok(None);
        }

        match draft.kind {
            TransactionKind::Income | TransactionKind::Expense => {
                let expected = if draft.kind == TransactionKind::Income {
                    "income"
                } else {
                    "expense"
                };
                let valid = if let Some(category_id) = draft.category_id {
                    sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM budget_categories WHERE id=$1 AND workspace_id=$2 AND archived_at IS NULL AND (($3='income' AND kind='income') OR ($3='expense' AND kind IN ('expense','savings'))))",
                    )
                    .bind(category_id)
                    .bind(workspace_id)
                    .bind(expected)
                    .fetch_one(&mut *tx)
                    .await?
                } else {
                    true
                };
                if !valid || draft.transfer_account_id.is_some() {
                    tx.rollback().await?;
                    return Ok(None);
                }
            }
            TransactionKind::Transfer => {
                let destination = sqlx::query(
                    "SELECT id,currency FROM financial_accounts WHERE id=$1 AND workspace_id=$2 AND archived_at IS NULL",
                )
                .bind(draft.transfer_account_id)
                .bind(workspace_id)
                .fetch_optional(&mut *tx)
                .await?;
                let Some(destination) = destination else {
                    tx.rollback().await?;
                    return Ok(None);
                };
                let destination_id: Uuid = destination.try_get("id")?;
                let destination_currency: String = destination.try_get("currency")?;
                if destination_id == draft.account_id
                    || destination_currency.trim().to_ascii_uppercase() != account_currency
                    || draft.category_id.is_some()
                {
                    tx.rollback().await?;
                    return Ok(None);
                }
            }
        }
        Self::lock_transaction_signature(&mut tx, workspace_id, draft).await?;
        let result = sqlx::query(
            "UPDATE transactions t SET account_id=$3,category_id=$4,kind=$5,amount_minor=$6,currency=$7,occurred_on=$8,note=$9,transfer_account_id=$10,budget_amount_minor=$11,budget_exchange_rate_scaled=$12,reconciled=FALSE WHERE t.id=$1 AND t.workspace_id=$2",
        )
        .bind(transaction_id)
        .bind(workspace_id)
        .bind(draft.account_id)
        .bind(draft.category_id)
        .bind(transaction_kind_str(draft.kind))
        .bind(draft.amount_minor)
        .bind(&account_currency)
        .bind(draft.occurred_on)
        .bind(&draft.note)
        .bind(draft.transfer_account_id)
        .bind(draft.budget_amount_minor)
        .bind(draft.budget_exchange_rate_scaled)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(None);
        }
        Self::replace_transaction_tags(&mut tx, workspace_id, transaction_id, &draft.tags).await?;
        let row = Self::transaction_row(&mut tx, transaction_id).await?;
        let mut updated = transaction_from_row(&row)?;
        let tag_rows = sqlx::query(
            "SELECT name FROM transaction_tag_assignments a JOIN transaction_tags t ON t.id=a.tag_id AND t.workspace_id=a.workspace_id WHERE a.workspace_id=$2 AND a.transaction_id=$1 ORDER BY lower(t.name)",
        )
        .bind(transaction_id)
        .bind(workspace_id)
        .fetch_all(&mut *tx)
        .await?;
        updated.tags = tag_rows
            .iter()
            .map(|row| row.try_get("name"))
            .collect::<Result<Vec<String>, _>>()?;
        tx.commit().await?;
        Ok(Some(updated))
    }

    async fn delete_transaction(
        &self,
        user_id: Uuid,
        transaction_id: Uuid,
    ) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "DELETE FROM transactions t USING workspace_memberships m WHERE t.workspace_id=m.workspace_id AND m.user_id=$1 AND t.id=$2",
        )
        .bind(user_id)
        .bind(transaction_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn list_transactions(
        &self,
        user_id: Uuid,
        filters: &TransactionFilters,
    ) -> anyhow::Result<Option<TransactionPage>> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(None);
        };
        let next_month = filters
            .month
            .checked_add_months(Months::new(1))
            .ok_or_else(|| anyhow::anyhow!("Month is out of range"))?;
        let kind = filters.kind.map(transaction_kind_str);
        let search = filters
            .query
            .as_ref()
            .map(|query| format!("%{}%", query.replace('%', "\\%").replace('_', "\\_")));
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::BIGINT FROM transactions t JOIN financial_accounts a ON a.id=t.account_id LEFT JOIN budget_categories c ON c.id=t.category_id LEFT JOIN financial_accounts d ON d.id=t.transfer_account_id WHERE t.workspace_id=$1 AND t.occurred_on >= $2 AND t.occurred_on < $3 AND ($4::text IS NULL OR t.kind=$4) AND ($5::uuid IS NULL OR t.account_id=$5 OR t.transfer_account_id=$5) AND ($6::uuid IS NULL OR t.category_id=$6) AND ($7::date IS NULL OR t.occurred_on >= $7) AND ($8::date IS NULL OR t.occurred_on <= $8) AND ($9::text IS NULL OR t.note ILIKE $9 OR c.name ILIKE $9 OR a.name ILIKE $9 OR d.name ILIKE $9) AND (NOT $10::BOOLEAN OR (t.category_id IS NULL AND t.kind IN ('income','expense'))) AND ($11::text IS NULL OR EXISTS(SELECT 1 FROM transaction_tag_assignments ta JOIN transaction_tags tag ON tag.id=ta.tag_id AND tag.workspace_id=ta.workspace_id WHERE ta.workspace_id=t.workspace_id AND ta.transaction_id=t.id AND lower(btrim(tag.name))=lower(btrim($11)))) AND (NOT $12::BOOLEAN OR t.reconciled=FALSE)",
        )
        .bind(workspace.id)
        .bind(filters.month)
        .bind(next_month)
        .bind(kind)
        .bind(filters.account_id)
        .bind(filters.category_id)
        .bind(filters.date_from)
        .bind(filters.date_to)
        .bind(&search)
        .bind(filters.unclassified_only)
        .bind(&filters.tag)
        .bind(filters.unreconciled_only)
        .fetch_one(&self.pool)
        .await?;
        let offset = i64::from(filters.page - 1) * i64::from(filters.page_size);
        let order_by = match filters.sort_by {
            Some(TransactionSortField::Description) => "LOWER(COALESCE(t.note,c.name,''))",
            Some(TransactionSortField::Account) => "LOWER(a.name)",
            Some(TransactionSortField::Date) => "t.occurred_on",
            Some(TransactionSortField::Amount) => "t.amount_minor",
            None => "t.occurred_on",
        };
        let direction = if filters.sort_descending {
            "DESC"
        } else {
            "ASC"
        };
        let order_clause = if filters.sort_by.is_some() {
            format!("{order_by} {direction},t.occurred_on DESC,t.created_at DESC,t.id")
        } else {
            "t.occurred_on DESC,t.created_at DESC,t.id".to_owned()
        };
        let sql = format!(
            "SELECT t.id,t.account_id,a.name AS account_name,t.category_id,c.name AS category_name,suggested.category_id AS suggested_category_id,suggested.category_name AS suggested_category_name,t.kind,t.amount_minor,t.currency,t.budget_amount_minor,t.budget_exchange_rate_scaled,t.occurred_on,t.note,t.transfer_account_id,d.name AS transfer_account_name FROM transactions t JOIN financial_accounts a ON a.id=t.account_id LEFT JOIN budget_categories c ON c.id=t.category_id LEFT JOIN financial_accounts d ON d.id=t.transfer_account_id LEFT JOIN LATERAL (SELECT h.category_id,candidate.name AS category_name FROM transactions h JOIN budget_categories candidate ON candidate.id=h.category_id AND candidate.archived_at IS NULL WHERE h.workspace_id=t.workspace_id AND h.kind=t.kind AND h.category_id IS NOT NULL AND t.category_id IS NULL AND t.kind IN ('income','expense') AND btrim(t.note)<>'' AND lower(btrim(h.note))=lower(btrim(t.note)) AND (SELECT COUNT(DISTINCT h2.category_id) FROM transactions h2 JOIN budget_categories c2 ON c2.id=h2.category_id AND c2.archived_at IS NULL WHERE h2.workspace_id=t.workspace_id AND h2.kind=t.kind AND lower(btrim(h2.note))=lower(btrim(t.note)))=1 ORDER BY h.occurred_on DESC,h.created_at DESC LIMIT 1) suggested ON TRUE WHERE t.workspace_id=$1 AND t.occurred_on >= $2 AND t.occurred_on < $3 AND ($4::text IS NULL OR t.kind=$4) AND ($5::uuid IS NULL OR t.account_id=$5 OR t.transfer_account_id=$5) AND ($6::uuid IS NULL OR t.category_id=$6) AND ($7::date IS NULL OR t.occurred_on >= $7) AND ($8::date IS NULL OR t.occurred_on <= $8) AND ($9::text IS NULL OR t.note ILIKE $9 OR c.name ILIKE $9 OR a.name ILIKE $9 OR d.name ILIKE $9) AND (NOT $10::BOOLEAN OR (t.category_id IS NULL AND t.kind IN ('income','expense'))) AND ($11::text IS NULL OR EXISTS(SELECT 1 FROM transaction_tag_assignments ta JOIN transaction_tags tag ON tag.id=ta.tag_id AND tag.workspace_id=ta.workspace_id WHERE ta.workspace_id=t.workspace_id AND ta.transaction_id=t.id AND lower(btrim(tag.name))=lower(btrim($11)))) AND (NOT $12::BOOLEAN OR t.reconciled=FALSE) ORDER BY {order_clause} LIMIT $13 OFFSET $14"
        );
        // `order_clause` is built only from closed, static enum/value allowlists above;
        // all user-provided values remain bound parameters.
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(workspace.id)
            .bind(filters.month)
            .bind(next_month)
            .bind(kind)
            .bind(filters.account_id)
            .bind(filters.category_id)
            .bind(filters.date_from)
            .bind(filters.date_to)
            .bind(&search)
            .bind(filters.unclassified_only)
            .bind(&filters.tag)
            .bind(filters.unreconciled_only)
            .bind(i64::from(filters.page_size))
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;
        let mut items = rows
            .iter()
            .map(transaction_from_row)
            .collect::<anyhow::Result<Vec<_>>>()?;
        self.load_transaction_tags(&mut items).await?;
        let transaction_ids = items.iter().map(|item| item.id).collect::<Vec<_>>();
        if !transaction_ids.is_empty() {
            let rows = sqlx::query(
                "SELECT id,reconciled FROM transactions WHERE workspace_id=$1 AND id=ANY($2)",
            )
            .bind(workspace.id)
            .bind(&transaction_ids)
            .fetch_all(&self.pool)
            .await?;
            let statuses = rows
                .iter()
                .map(|row| {
                    Ok((
                        row.try_get::<Uuid, _>("id")?,
                        row.try_get::<bool, _>("reconciled")?,
                    ))
                })
                .collect::<anyhow::Result<std::collections::HashMap<_, _>>>()?;
            for item in &mut items {
                item.reconciled = statuses.get(&item.id).copied().unwrap_or(false);
            }
        }
        if items.iter().any(|item| {
            item.category_id.is_none()
                && matches!(
                    item.kind,
                    TransactionKind::Income | TransactionKind::Expense
                )
        }) {
            let rules = sqlx::query(
                "SELECT r.id,r.kind,r.match_text,r.category_id,c.name AS category_name,r.enabled FROM transaction_classification_rules r JOIN budget_categories c ON c.id=r.category_id AND c.archived_at IS NULL WHERE r.workspace_id=$1 AND r.enabled ORDER BY length(btrim(r.match_text)) DESC",
            )
            .bind(workspace.id)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(classification_rule_from_row)
            .collect::<anyhow::Result<Vec<_>>>()?;
            for item in &mut items {
                if item.category_id.is_some()
                    || !matches!(
                        item.kind,
                        TransactionKind::Income | TransactionKind::Expense
                    )
                {
                    continue;
                }
                let note = item.note.to_lowercase();
                let matching = rules
                    .iter()
                    .filter(|rule| {
                        rule.kind == item.kind
                            && note.contains(&rule.match_text.trim().to_lowercase())
                    })
                    .collect::<Vec<_>>();
                if !matching.is_empty() {
                    let category_ids = matching
                        .iter()
                        .map(|rule| rule.category_id)
                        .collect::<std::collections::HashSet<_>>();
                    if category_ids.len() == 1 {
                        let rule = matching[0];
                        item.suggested_category_id = Some(rule.category_id);
                        item.suggested_category_name = Some(rule.category_name.clone());
                    } else {
                        item.suggested_category_id = None;
                        item.suggested_category_name = None;
                    }
                }
            }
        }
        Ok(Some(TransactionPage {
            items,
            total: count,
            page: filters.page,
            page_size: filters.page_size,
        }))
    }

    async fn set_transactions_reconciled(
        &self,
        user_id: Uuid,
        transaction_ids: &[Uuid],
        reconciled: bool,
    ) -> anyhow::Result<bool> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(false);
        };
        let mut tx = self.pool.begin().await?;
        let updated = sqlx::query_scalar::<_, Uuid>(
            "UPDATE transactions SET reconciled=$3 WHERE workspace_id=$1 AND id=ANY($2) RETURNING id",
        )
        .bind(workspace.id)
        .bind(transaction_ids)
        .bind(reconciled)
        .fetch_all(&mut *tx)
        .await?;
        if updated.len() != transaction_ids.len() {
            tx.rollback().await?;
            return Ok(false);
        }
        tx.commit().await?;
        Ok(true)
    }

    async fn list_classification_rules(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<TransactionClassificationRule>> {
        let rows = sqlx::query(
            "SELECT r.id,r.kind,r.match_text,r.category_id,c.name AS category_name,r.enabled FROM transaction_classification_rules r JOIN workspace_memberships m ON m.workspace_id=r.workspace_id JOIN budget_categories c ON c.id=r.category_id WHERE m.user_id=$1 ORDER BY r.enabled DESC,r.kind,lower(r.match_text),r.id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(classification_rule_from_row).collect()
    }

    async fn save_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Option<Uuid>,
        kind: TransactionKind,
        match_text: &str,
        category_id: Uuid,
        enabled: bool,
    ) -> anyhow::Result<Option<TransactionClassificationRule>> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(None);
        };
        if kind == TransactionKind::Transfer {
            return Ok(None);
        }
        let row = if let Some(rule_id) = rule_id {
            sqlx::query(
                "UPDATE transaction_classification_rules r SET kind=$3,match_text=$4,category_id=$5,enabled=$6,updated_at=now() WHERE r.id=$1 AND r.workspace_id=$2 AND EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$5 AND c.workspace_id=$2 AND c.archived_at IS NULL AND (($3='income' AND c.kind='income') OR ($3='expense' AND c.kind IN ('expense','savings')))) AND NOT EXISTS(SELECT 1 FROM transaction_classification_rules other WHERE other.workspace_id=$2 AND other.id<>r.id AND other.kind=$3 AND lower(btrim(other.match_text))=lower(btrim($4))) RETURNING r.id,r.kind,r.match_text,r.category_id,r.enabled",
            )
            .bind(rule_id)
            .bind(workspace.id)
            .bind(transaction_kind_str(kind))
            .bind(match_text)
            .bind(category_id)
            .bind(enabled)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query(
                "INSERT INTO transaction_classification_rules(workspace_id,kind,match_text,category_id,enabled) SELECT $1,$2,$3,$4,$5 WHERE EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$4 AND c.workspace_id=$1 AND c.archived_at IS NULL AND (($2='income' AND c.kind='income') OR ($2='expense' AND c.kind IN ('expense','savings')))) AND NOT EXISTS(SELECT 1 FROM transaction_classification_rules other WHERE other.workspace_id=$1 AND other.kind=$2 AND lower(btrim(other.match_text))=lower(btrim($3))) ON CONFLICT DO NOTHING RETURNING id,kind,match_text,category_id,enabled",
            )
            .bind(workspace.id)
            .bind(transaction_kind_str(kind))
            .bind(match_text)
            .bind(category_id)
            .bind(enabled)
            .fetch_optional(&self.pool)
            .await?
        };
        let Some(row) = row else {
            return Ok(None);
        };
        let id: Uuid = row.try_get("id")?;
        let category_name: String = sqlx::query_scalar(
            "SELECT name FROM budget_categories WHERE id=$1 AND workspace_id=$2",
        )
        .bind(category_id)
        .bind(workspace.id)
        .fetch_one(&self.pool)
        .await?;
        Ok(Some(TransactionClassificationRule {
            id,
            kind,
            match_text: row.try_get("match_text")?,
            category_id,
            category_name,
            enabled,
        }))
    }

    async fn delete_classification_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "DELETE FROM transaction_classification_rules r USING workspace_memberships m WHERE r.workspace_id=m.workspace_id AND m.user_id=$1 AND r.id=$2",
        )
        .bind(user_id)
        .bind(rule_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn financial_report(
        &self,
        user_id: Uuid,
        filters: &FinancialReportFilters,
    ) -> anyhow::Result<Option<FinancialReport>> {
        let Some(workspace) = self.workspace_for_user(user_id).await? else {
            return Ok(None);
        };
        let first_month = filters
            .date_from
            .with_day(1)
            .ok_or_else(|| anyhow::anyhow!("Report start date is out of range"))?;
        let last_month = filters
            .date_to
            .with_day(1)
            .ok_or_else(|| anyhow::anyhow!("Report end date is out of range"))?;

        let monthly_rows = sqlx::query(
            "SELECT series.month::date AS month, COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='income'),0)::BIGINT AS income_minor, COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='expense'),0)::BIGINT AS expense_minor FROM generate_series($2::date,$3::date,interval '1 month') AS series(month) LEFT JOIN transactions t ON t.workspace_id=$1 AND t.occurred_on>=series.month AND t.occurred_on<series.month+interval '1 month' AND t.occurred_on >= $4 AND t.occurred_on <= $5 AND t.kind IN ('income','expense') AND ($6::uuid IS NULL OR t.account_id=$6) AND ($7::uuid IS NULL OR t.category_id=$7) GROUP BY series.month ORDER BY series.month",
        )
        .bind(workspace.id)
        .bind(first_month)
        .bind(last_month)
        .bind(filters.date_from)
        .bind(filters.date_to)
        .bind(filters.account_id)
        .bind(filters.category_id)
        .fetch_all(&self.pool)
        .await?;
        let monthly = monthly_rows
            .iter()
            .map(|row| {
                Ok(MonthlyReportLine {
                    month: row.try_get("month")?,
                    income_minor: row.try_get("income_minor")?,
                    expense_minor: row.try_get("expense_minor")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let category_rows = sqlx::query(
            "SELECT c.id AS category_id,c.name AS category_name,t.kind,COALESCE(SUM(t.budget_amount_minor),0)::BIGINT AS amount_minor FROM transactions t JOIN budget_categories c ON c.id=t.category_id WHERE t.workspace_id=$1 AND t.occurred_on >= $2 AND t.occurred_on <= $3 AND t.kind IN ('income','expense') AND ($4::uuid IS NULL OR t.account_id=$4) AND ($5::uuid IS NULL OR t.category_id=$5) GROUP BY c.id,c.name,t.kind ORDER BY amount_minor DESC,c.name",
        )
        .bind(workspace.id)
        .bind(filters.date_from)
        .bind(filters.date_to)
        .bind(filters.account_id)
        .bind(filters.category_id)
        .fetch_all(&self.pool)
        .await?;
        let categories = category_rows
            .iter()
            .map(|row| {
                let kind: String = row.try_get("kind")?;
                Ok(CategoryReportLine {
                    category_id: row.try_get("category_id")?,
                    category_name: row.try_get("category_name")?,
                    kind: parse_transaction_kind(&kind)?,
                    amount_minor: row.try_get("amount_minor")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let account_rows = sqlx::query(
            "SELECT a.id AS account_id,a.name AS account_name,COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='income'),0)::BIGINT AS income_minor,COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='expense'),0)::BIGINT AS expense_minor FROM transactions t JOIN financial_accounts a ON a.id=t.account_id WHERE t.workspace_id=$1 AND t.occurred_on >= $2 AND t.occurred_on <= $3 AND t.kind IN ('income','expense') AND ($4::uuid IS NULL OR t.account_id=$4) AND ($5::uuid IS NULL OR t.category_id=$5) GROUP BY a.id,a.name ORDER BY (COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='income'),0)+COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='expense'),0)) DESC,a.name",
        )
        .bind(workspace.id)
        .bind(filters.date_from)
        .bind(filters.date_to)
        .bind(filters.account_id)
        .bind(filters.category_id)
        .fetch_all(&self.pool)
        .await?;
        let accounts = account_rows
            .iter()
            .map(|row| {
                Ok(AccountReportLine {
                    account_id: row.try_get("account_id")?,
                    account_name: row.try_get("account_name")?,
                    income_minor: row.try_get("income_minor")?,
                    expense_minor: row.try_get("expense_minor")?,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        Ok(Some(FinancialReport {
            currency: workspace.base_currency,
            date_from: filters.date_from,
            date_to: filters.date_to,
            income_minor: monthly.iter().map(|line| line.income_minor).sum(),
            expense_minor: monthly.iter().map(|line| line.expense_minor).sum(),
            monthly,
            categories,
            accounts,
        }))
    }

    async fn list_recurring_transactions(
        &self,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<RecurringTransaction>> {
        sqlx::query(
            "SELECT r.id,r.account_id,r.category_id,r.kind,r.amount_minor,r.budget_amount_minor,r.budget_exchange_rate_scaled,r.note,r.transfer_account_id,r.frequency,r.next_due_on,r.paused FROM recurring_transactions r JOIN workspace_memberships m ON m.workspace_id=r.workspace_id WHERE m.user_id=$1 ORDER BY r.next_due_on,r.created_at",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(recurring_from_row)
        .collect()
    }

    async fn create_recurring_transaction(
        &self,
        user_id: Uuid,
        draft: &TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> anyhow::Result<Option<RecurringTransaction>> {
        let row = sqlx::query(
            "INSERT INTO recurring_transactions(workspace_id,account_id,category_id,kind,amount_minor,budget_amount_minor,note,transfer_account_id,frequency,next_due_on,budget_exchange_rate_scaled) SELECT m.workspace_id,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11 FROM workspace_memberships m JOIN financial_accounts a ON a.workspace_id=m.workspace_id AND a.id=$2 AND a.archived_at IS NULL JOIN workspaces w ON w.id=m.workspace_id WHERE m.user_id=$1 AND (($4='transfer' AND $6::BIGINT IS NULL) OR ($4 IN ('income','expense') AND $6 IS NOT NULL)) AND (($4='transfer' AND $3::uuid IS NULL AND EXISTS(SELECT 1 FROM financial_accounts d WHERE d.id=$8 AND d.workspace_id=m.workspace_id AND d.id<>$2 AND d.archived_at IS NULL AND d.currency=a.currency)) OR ($4='income' AND $8::uuid IS NULL AND EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$3 AND c.workspace_id=m.workspace_id AND c.archived_at IS NULL AND c.kind='income')) OR ($4='expense' AND $8::uuid IS NULL AND EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$3 AND c.workspace_id=m.workspace_id AND c.archived_at IS NULL AND c.kind IN ('expense','savings')))) RETURNING id,account_id,category_id,kind,amount_minor,budget_amount_minor,budget_exchange_rate_scaled,note,transfer_account_id,frequency,next_due_on,paused",
        )
        .bind(user_id)
        .bind(draft.account_id)
        .bind(draft.category_id)
        .bind(transaction_kind_str(draft.kind))
        .bind(draft.amount_minor)
        .bind(draft.budget_amount_minor)
        .bind(&draft.note)
        .bind(draft.transfer_account_id)
        .bind(frequency.as_str())
        .bind(draft.occurred_on)
        .bind(draft.budget_exchange_rate_scaled)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(recurring_from_row).transpose()
    }

    async fn update_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        draft: &TransactionDraft,
        frequency: RecurrenceFrequency,
    ) -> anyhow::Result<Option<RecurringTransaction>> {
        let row = sqlx::query(
            "UPDATE recurring_transactions r SET account_id=$3,category_id=$4,kind=$5,amount_minor=$6,budget_amount_minor=$7,note=$8,transfer_account_id=$9,frequency=$10,next_due_on=$11,budget_exchange_rate_scaled=$12 FROM workspace_memberships m JOIN financial_accounts a ON a.workspace_id=m.workspace_id AND a.id=$3 AND a.archived_at IS NULL JOIN workspaces w ON w.id=m.workspace_id WHERE r.workspace_id=m.workspace_id AND m.user_id=$1 AND r.id=$2 AND (($5='transfer' AND $7::BIGINT IS NULL) OR ($5 IN ('income','expense') AND $7 IS NOT NULL)) AND (($5='transfer' AND $4::uuid IS NULL AND EXISTS(SELECT 1 FROM financial_accounts d WHERE d.id=$9 AND d.workspace_id=m.workspace_id AND d.id<>$3 AND d.archived_at IS NULL AND d.currency=a.currency)) OR ($5='income' AND $9::uuid IS NULL AND EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$4 AND c.workspace_id=m.workspace_id AND c.archived_at IS NULL AND c.kind='income')) OR ($5='expense' AND $9::uuid IS NULL AND EXISTS(SELECT 1 FROM budget_categories c WHERE c.id=$4 AND c.workspace_id=m.workspace_id AND c.archived_at IS NULL AND c.kind IN ('expense','savings')))) RETURNING r.id,r.account_id,r.category_id,r.kind,r.amount_minor,r.budget_amount_minor,r.budget_exchange_rate_scaled,r.note,r.transfer_account_id,r.frequency,r.next_due_on,r.paused",
        )
        .bind(user_id)
        .bind(recurring_id)
        .bind(draft.account_id)
        .bind(draft.category_id)
        .bind(transaction_kind_str(draft.kind))
        .bind(draft.amount_minor)
        .bind(draft.budget_amount_minor)
        .bind(&draft.note)
        .bind(draft.transfer_account_id)
        .bind(frequency.as_str())
        .bind(draft.occurred_on)
        .bind(draft.budget_exchange_rate_scaled)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(recurring_from_row).transpose()
    }

    async fn set_recurring_paused(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        paused: bool,
    ) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "UPDATE recurring_transactions r SET paused=$3 FROM workspace_memberships m WHERE r.id=$1 AND r.workspace_id=m.workspace_id AND m.user_id=$2",
        )
        .bind(recurring_id)
        .bind(user_id)
        .bind(paused)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn process_recurring_transaction(
        &self,
        user_id: Uuid,
        recurring_id: Uuid,
        skip: bool,
    ) -> anyhow::Result<Option<Option<FinancialTransaction>>> {
        let mut tx = self.pool.begin().await?;
        let rule = sqlx::query(
            "SELECT r.id,r.paused,r.workspace_id,r.next_due_on,r.kind,r.account_id,r.category_id,r.transfer_account_id,r.amount_minor,r.note FROM recurring_transactions r JOIN workspace_memberships m ON m.workspace_id=r.workspace_id WHERE m.user_id=$1 AND r.id=$2 FOR UPDATE OF r",
        )
        .bind(user_id)
        .bind(recurring_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(rule) = rule else {
            tx.rollback().await?;
            return Ok(None);
        };
        if rule.try_get::<bool, _>("paused")? {
            tx.rollback().await?;
            return Ok(None);
        }
        if skip {
            sqlx::query(
                "UPDATE recurring_transactions SET next_due_on=CASE frequency WHEN 'daily' THEN next_due_on+1 WHEN 'weekly' THEN next_due_on+7 WHEN 'monthly' THEN (next_due_on+INTERVAL '1 month')::date WHEN 'yearly' THEN (next_due_on+INTERVAL '1 year')::date END WHERE id=$1",
            )
            .bind(recurring_id)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(Some(None));
        }
        let recurring_kind = match rule.try_get::<String, _>("kind")?.as_str() {
            "income" => TransactionKind::Income,
            "expense" => TransactionKind::Expense,
            "transfer" => TransactionKind::Transfer,
            _ => anyhow::bail!("Invalid recurring transaction kind in database"),
        };
        let recurring_draft = TransactionDraft {
            account_id: rule.try_get("account_id")?,
            category_id: rule.try_get("category_id")?,
            kind: recurring_kind,
            amount_minor: rule.try_get("amount_minor")?,
            budget_amount_minor: None,
            budget_exchange_rate_scaled: None,
            occurred_on: rule.try_get("next_due_on")?,
            note: rule.try_get("note")?,
            transfer_account_id: rule.try_get("transfer_account_id")?,
            tags: Vec::new(),
        };
        Self::lock_transaction_signature(&mut tx, rule.try_get("workspace_id")?, &recurring_draft)
            .await?;
        let inserted = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO transactions(workspace_id,account_id,category_id,kind,amount_minor,currency,occurred_on,note,transfer_account_id,budget_amount_minor,budget_exchange_rate_scaled) SELECT r.workspace_id,r.account_id,r.category_id,r.kind,r.amount_minor,a.currency,r.next_due_on,r.note,r.transfer_account_id,r.budget_amount_minor,r.budget_exchange_rate_scaled FROM recurring_transactions r JOIN financial_accounts a ON a.id=r.account_id AND a.archived_at IS NULL LEFT JOIN budget_categories c ON c.id=r.category_id WHERE r.id=$1 AND NOT r.paused AND r.next_due_on<=CURRENT_DATE AND ((r.kind='transfer' AND EXISTS(SELECT 1 FROM financial_accounts d WHERE d.id=r.transfer_account_id AND d.workspace_id=r.workspace_id AND d.archived_at IS NULL AND d.currency=a.currency)) OR (r.kind='income' AND r.budget_amount_minor IS NOT NULL AND c.archived_at IS NULL AND c.kind='income') OR (r.kind='expense' AND r.budget_amount_minor IS NOT NULL AND c.archived_at IS NULL AND c.kind IN ('expense','savings'))) RETURNING id",
        )
        .bind(recurring_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(transaction_id) = inserted else {
            tx.rollback().await?;
            return Ok(None);
        };
        sqlx::query(
            "UPDATE recurring_transactions SET next_due_on=CASE frequency WHEN 'daily' THEN next_due_on+1 WHEN 'weekly' THEN next_due_on+7 WHEN 'monthly' THEN (next_due_on+INTERVAL '1 month')::date WHEN 'yearly' THEN (next_due_on+INTERVAL '1 year')::date END WHERE id=$1",
        )
        .bind(recurring_id)
        .execute(&mut *tx)
        .await?;
        let row = Self::transaction_row(&mut tx, transaction_id).await?;
        let transaction = transaction_from_row(&row)?;
        tx.commit().await?;
        Ok(Some(Some(transaction)))
    }

    async fn list_savings_goals(&self, user_id: Uuid) -> anyhow::Result<Vec<SavingsGoal>> {
        sqlx::query(
            "SELECT g.id,g.name,g.category_id,c.name AS category_name,c.color AS category_color,g.target_minor,g.monthly_contribution_minor,COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='expense'),0)::BIGINT AS progress_minor,g.target_date,w.base_currency AS currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN savings_goals g ON g.workspace_id=w.id JOIN budget_categories c ON c.id=g.category_id LEFT JOIN transactions t ON t.workspace_id=w.id AND t.category_id=g.category_id WHERE m.user_id=$1 GROUP BY g.id,c.id,w.id ORDER BY g.target_date NULLS LAST,g.name",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(savings_goal_from_row)
        .collect()
    }

    async fn list_debts(&self, user_id: Uuid) -> anyhow::Result<Vec<Debt>> {
        sqlx::query(
            "SELECT d.id,d.name,d.balance_minor,d.monthly_rate_basis_points,d.minimum_payment_minor,d.due_date,w.base_currency AS currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN financial_debts d ON d.workspace_id=w.id WHERE m.user_id=$1 ORDER BY d.name,d.id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?
        .iter()
        .map(debt_from_row)
        .collect()
    }

    async fn save_debt(
        &self,
        user_id: Uuid,
        debt_id: Option<Uuid>,
        draft: &DebtDraft,
    ) -> anyhow::Result<Option<Debt>> {
        let id = if let Some(debt_id) = debt_id {
            sqlx::query_scalar::<_, Uuid>(
                "UPDATE financial_debts d SET name=$3,balance_minor=$4,monthly_rate_basis_points=$5,minimum_payment_minor=$6,due_date=$7,updated_at=NOW() FROM workspace_memberships m WHERE d.workspace_id=m.workspace_id AND m.user_id=$1 AND d.id=$2 RETURNING d.id",
            )
            .bind(user_id)
            .bind(debt_id)
            .bind(&draft.name)
            .bind(draft.balance_minor)
            .bind(draft.monthly_rate_basis_points as i32)
            .bind(draft.minimum_payment_minor)
            .bind(draft.due_date)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO financial_debts(workspace_id,name,balance_minor,monthly_rate_basis_points,minimum_payment_minor,due_date) SELECT m.workspace_id,$2,$3,$4,$5,$6 FROM workspace_memberships m WHERE m.user_id=$1 RETURNING id",
            )
            .bind(user_id)
            .bind(&draft.name)
            .bind(draft.balance_minor)
            .bind(draft.monthly_rate_basis_points as i32)
            .bind(draft.minimum_payment_minor)
            .bind(draft.due_date)
            .fetch_optional(&self.pool)
            .await?
        };
        match id {
            Some(id) => {
                let row = sqlx::query(
                    "SELECT d.id,d.name,d.balance_minor,d.monthly_rate_basis_points,d.minimum_payment_minor,d.due_date,w.base_currency AS currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN financial_debts d ON d.workspace_id=w.id WHERE m.user_id=$1 AND d.id=$2",
                )
                .bind(user_id)
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
                Ok(Some(debt_from_row(&row)?))
            }
            None => Ok(None),
        }
    }

    async fn delete_debt(&self, user_id: Uuid, debt_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "DELETE FROM financial_debts d USING workspace_memberships m WHERE d.workspace_id=m.workspace_id AND m.user_id=$1 AND d.id=$2",
        )
        .bind(user_id)
        .bind(debt_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn create_savings_goal(
        &self,
        user_id: Uuid,
        draft: &SavingsGoalDraft,
    ) -> anyhow::Result<Option<SavingsGoal>> {
        let id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO savings_goals(workspace_id,name,category_id,target_minor,monthly_contribution_minor,target_date) SELECT m.workspace_id,$2,c.id,$4,$5,$6 FROM workspace_memberships m JOIN budget_categories c ON c.workspace_id=m.workspace_id AND c.id=$3 AND c.kind='savings' AND c.archived_at IS NULL WHERE m.user_id=$1 AND NOT EXISTS(SELECT 1 FROM savings_goals g WHERE g.workspace_id=m.workspace_id AND g.category_id=c.id) RETURNING id",
        )
        .bind(user_id)
        .bind(&draft.name)
        .bind(draft.category_id)
        .bind(draft.target_minor)
        .bind(draft.monthly_contribution_minor)
        .bind(draft.target_date)
        .fetch_optional(&self.pool)
        .await?;
        match id {
            Some(id) => savings_goal_row(&self.pool, user_id, id).await,
            None => Ok(None),
        }
    }

    async fn update_savings_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        draft: &SavingsGoalDraft,
    ) -> anyhow::Result<Option<SavingsGoal>> {
        let id = sqlx::query_scalar::<_, Uuid>(
            "UPDATE savings_goals g SET name=$3,category_id=c.id,target_minor=$5,monthly_contribution_minor=$6,target_date=$7 FROM workspace_memberships m JOIN budget_categories c ON c.workspace_id=m.workspace_id AND c.id=$4 AND c.kind='savings' AND c.archived_at IS NULL WHERE g.workspace_id=m.workspace_id AND m.user_id=$1 AND g.id=$2 AND NOT EXISTS(SELECT 1 FROM savings_goals other WHERE other.workspace_id=g.workspace_id AND other.category_id=c.id AND other.id<>g.id) RETURNING g.id",
        )
        .bind(user_id)
        .bind(goal_id)
        .bind(&draft.name)
        .bind(draft.category_id)
        .bind(draft.target_minor)
        .bind(draft.monthly_contribution_minor)
        .bind(draft.target_date)
        .fetch_optional(&self.pool)
        .await?;
        match id {
            Some(id) => savings_goal_row(&self.pool, user_id, id).await,
            None => Ok(None),
        }
    }

    async fn delete_savings_goal(&self, user_id: Uuid, goal_id: Uuid) -> anyhow::Result<bool> {
        let result = sqlx::query(
            "DELETE FROM savings_goals g USING workspace_memberships m WHERE g.workspace_id=m.workspace_id AND m.user_id=$1 AND g.id=$2",
        )
        .bind(user_id)
        .bind(goal_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }
}

impl PostgresFinanceRepository {
    async fn transaction_row(
        tx: &mut sqlx::Transaction<'_, Postgres>,
        id: Uuid,
    ) -> anyhow::Result<PgRow> {
        Ok(sqlx::query(
        "SELECT t.id,t.account_id,a.name AS account_name,t.category_id,c.name AS category_name,NULL::UUID AS suggested_category_id,NULL::TEXT AS suggested_category_name,t.kind,t.amount_minor,t.currency,t.budget_amount_minor,t.budget_exchange_rate_scaled,t.occurred_on,t.note,t.transfer_account_id,d.name AS transfer_account_name FROM transactions t JOIN financial_accounts a ON a.id=t.account_id LEFT JOIN budget_categories c ON c.id=t.category_id LEFT JOIN financial_accounts d ON d.id=t.transfer_account_id WHERE t.id=$1",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await?)
    }
}

async fn sum_transactions(
    pool: &PgPool,
    workspace_id: Uuid,
    kind: &str,
    month: NaiveDate,
    next_month: NaiveDate,
) -> anyhow::Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(SUM(budget_amount_minor),0)::BIGINT FROM transactions WHERE workspace_id=$1 AND kind=$2 AND occurred_on >= $3 AND occurred_on < $4",
    )
    .bind(workspace_id)
    .bind(kind)
    .bind(month)
    .bind(next_month)
    .fetch_one(pool)
    .await?)
}

async fn savings_goal_row(
    pool: &PgPool,
    user_id: Uuid,
    goal_id: Uuid,
) -> anyhow::Result<Option<SavingsGoal>> {
    let row = sqlx::query(
        "SELECT g.id,g.name,g.category_id,c.name AS category_name,c.color AS category_color,g.target_minor,g.monthly_contribution_minor,COALESCE(SUM(t.budget_amount_minor) FILTER (WHERE t.kind='expense'),0)::BIGINT AS progress_minor,g.target_date,w.base_currency AS currency FROM workspace_memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN savings_goals g ON g.workspace_id=w.id JOIN budget_categories c ON c.id=g.category_id LEFT JOIN transactions t ON t.workspace_id=w.id AND t.category_id=g.category_id WHERE m.user_id=$1 AND g.id=$2 GROUP BY g.id,c.id,w.id",
    )
    .bind(user_id)
    .bind(goal_id)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(savings_goal_from_row).transpose()
}

fn savings_goal_from_row(row: &PgRow) -> anyhow::Result<SavingsGoal> {
    Ok(SavingsGoal {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        category_id: row.try_get("category_id")?,
        category_name: row.try_get("category_name")?,
        category_color: row.try_get("category_color")?,
        target_minor: row.try_get("target_minor")?,
        monthly_contribution_minor: row.try_get("monthly_contribution_minor")?,
        progress_minor: row.try_get("progress_minor")?,
        target_date: row.try_get("target_date")?,
        currency: Currency::new(
            row.try_get::<String, _>("currency")?
                .trim()
                .to_ascii_uppercase(),
        )
        .map_err(|_| anyhow::anyhow!("Invalid workspace currency in database"))?,
    })
}

fn debt_from_row(row: &PgRow) -> anyhow::Result<Debt> {
    Ok(Debt {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        balance_minor: row.try_get("balance_minor")?,
        monthly_rate_basis_points: row.try_get::<i32, _>("monthly_rate_basis_points")? as u32,
        minimum_payment_minor: row.try_get("minimum_payment_minor")?,
        due_date: row.try_get("due_date")?,
        currency: Currency::new(
            row.try_get::<String, _>("currency")?
                .trim()
                .to_ascii_uppercase(),
        )
        .map_err(|_| anyhow::anyhow!("Invalid workspace currency in database"))?,
    })
}

fn transaction_kind_str(kind: TransactionKind) -> &'static str {
    match kind {
        TransactionKind::Income => "income",
        TransactionKind::Expense => "expense",
        TransactionKind::Transfer => "transfer",
    }
}

fn parse_transaction_kind(kind: &str) -> anyhow::Result<TransactionKind> {
    match kind {
        "income" => Ok(TransactionKind::Income),
        "expense" => Ok(TransactionKind::Expense),
        "transfer" => Ok(TransactionKind::Transfer),
        _ => anyhow::bail!("Invalid transaction kind in database"),
    }
}

fn recurring_from_row(row: &PgRow) -> anyhow::Result<RecurringTransaction> {
    let kind = row.try_get::<String, _>("kind")?;
    let kind = match kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => anyhow::bail!("Invalid recurring transaction kind in database"),
    };
    let frequency = row.try_get::<String, _>("frequency")?;
    let frequency = RecurrenceFrequency::parse(&frequency)
        .ok_or_else(|| anyhow::anyhow!("Invalid recurrence frequency in database"))?;
    let next_due_on: NaiveDate = row.try_get("next_due_on")?;
    Ok(RecurringTransaction {
        id: row.try_get("id")?,
        draft: TransactionDraft {
            account_id: row.try_get("account_id")?,
            category_id: row.try_get("category_id")?,
            kind,
            amount_minor: row.try_get("amount_minor")?,
            budget_amount_minor: row.try_get("budget_amount_minor")?,
            budget_exchange_rate_scaled: row.try_get("budget_exchange_rate_scaled")?,
            occurred_on: next_due_on,
            note: row.try_get("note")?,
            transfer_account_id: row.try_get("transfer_account_id")?,
            tags: Vec::new(),
        },
        frequency,
        next_due_on,
        paused: row.try_get("paused")?,
    })
}

fn transaction_from_row(row: &PgRow) -> anyhow::Result<FinancialTransaction> {
    let kind: String = row.try_get("kind")?;
    let kind = match kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => anyhow::bail!("Invalid transaction kind in database"),
    };
    let currency: String = row.try_get("currency")?;
    Ok(FinancialTransaction {
        id: row.try_get("id")?,
        account_id: row.try_get("account_id")?,
        account_name: row.try_get("account_name")?,
        category_id: row.try_get("category_id")?,
        category_name: row.try_get("category_name")?,
        suggested_category_id: row.try_get("suggested_category_id")?,
        suggested_category_name: row.try_get("suggested_category_name")?,
        kind,
        amount_minor: row.try_get("amount_minor")?,
        budget_amount_minor: row.try_get("budget_amount_minor")?,
        budget_exchange_rate_scaled: row.try_get("budget_exchange_rate_scaled")?,
        currency: Currency::new(currency.trim().to_ascii_uppercase())
            .map_err(|_| anyhow::anyhow!("Invalid transaction currency in database"))?,
        occurred_on: row.try_get("occurred_on")?,
        note: row.try_get("note")?,
        transfer_account_id: row.try_get("transfer_account_id")?,
        transfer_account_name: row.try_get("transfer_account_name")?,
        tags: Vec::new(),
        reconciled: row.try_get("reconciled").unwrap_or(false),
    })
}

fn classification_rule_from_row(row: &PgRow) -> anyhow::Result<TransactionClassificationRule> {
    let kind: String = row.try_get("kind")?;
    let kind = match kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        _ => anyhow::bail!("Invalid classification rule kind in database"),
    };
    Ok(TransactionClassificationRule {
        id: row.try_get("id")?,
        kind,
        match_text: row.try_get("match_text")?,
        category_id: row.try_get("category_id")?,
        category_name: row.try_get("category_name")?,
        enabled: row.try_get("enabled")?,
    })
}

fn workspace_from_row(row: &PgRow) -> anyhow::Result<Workspace> {
    Ok(Workspace {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        base_currency: Currency::new(
            row.try_get::<String, _>("base_currency")?
                .trim()
                .to_ascii_uppercase(),
        )
        .map_err(|_| anyhow::anyhow!("Invalid workspace currency in database"))?,
    })
}

fn category_from_row(row: &PgRow) -> anyhow::Result<BudgetCategory> {
    let kind: String = row.try_get("kind")?;
    Ok(BudgetCategory {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        kind: CategoryKind::parse(&kind)
            .ok_or_else(|| anyhow::anyhow!("Invalid category kind in database"))?,
        color: row.try_get("color")?,
        parent_id: row.try_get("parent_id")?,
        archived: row.try_get("archived")?,
    })
}

fn account_from_row(row: &PgRow) -> anyhow::Result<FinancialAccount> {
    Ok(FinancialAccount {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        currency: Currency::new(
            row.try_get::<String, _>("currency")?
                .trim()
                .to_ascii_uppercase(),
        )
        .map_err(|_| anyhow::anyhow!("Invalid account currency in database"))?,
        opening_balance_minor: row.try_get("opening_balance_minor")?,
        current_balance_minor: row.try_get("current_balance_minor")?,
    })
}
