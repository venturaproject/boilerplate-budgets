use boilerplate_budgets::{
    application::notifications::NotificationRepository,
    domain::{
        budget::{Currency, TransactionKind},
        finance::{
            AccountBalanceAlert, BudgetThresholdAlert, DebtDraft, FinanceRepository,
            FinancialAlertSnapshot, FinancialReportFilters, ImportTransactionOutcome,
            RecurrenceFrequency, SavingsGoalDraft, TransactionDraft, TransactionFilters,
            TransactionSortField,
        },
    },
    infrastructure::persistence::postgres_finance::PostgresFinanceRepository,
    infrastructure::persistence::postgres_notifications::PostgresNotificationRepository,
};
use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

async fn create_user_workspace(pool: &PgPool, label: &str) -> (Uuid, Uuid) {
    let user_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO app_users(id,email,display_name,password_hash,role) VALUES($1,$2,$3,'test','user')",
    )
    .bind(user_id)
    .bind(format!("{label}-{}@integration.test", Uuid::new_v4()))
    .bind(label)
    .execute(pool)
    .await
    .unwrap();
    let workspace_id: Uuid = sqlx::query_scalar(
        "INSERT INTO workspaces(name,base_currency,owner_user_id) VALUES($1,'EUR',$2) RETURNING id",
    )
    .bind(format!("{label} workspace"))
    .bind(user_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO workspace_memberships(workspace_id,user_id,role) VALUES($1,$2,'owner')",
    )
    .bind(workspace_id)
    .bind(user_id)
    .execute(pool)
    .await
    .unwrap();
    (user_id, workspace_id)
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn savings_goals_track_category_contributions_and_are_workspace_scoped(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "goal").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-goal").await;
    let savings = repository
        .create_category(user_id, "Holiday", crate_kind("savings"), "#8844cc", None)
        .await
        .unwrap()
        .unwrap();
    let account = repository
        .create_account(user_id, "Savings", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let goal = repository
        .create_savings_goal(
            user_id,
            &SavingsGoalDraft {
                name: "Trip".into(),
                category_id: savings.id,
                target_minor: 200_000,
                monthly_contribution_minor: 10_000,
                target_date: Some(NaiveDate::from_ymd_opt(2027, 6, 1).unwrap()),
            },
        )
        .await
        .unwrap()
        .unwrap();
    repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(savings.id),
                kind: TransactionKind::Expense,
                amount_minor: 25_000,
                budget_amount_minor: Some(25_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap(),
                note: "Savings contribution".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap();

    let goals = repository.list_savings_goals(user_id).await.unwrap();
    assert_eq!(goals.len(), 1);
    assert_eq!(goals[0].id, goal.id);
    assert_eq!(goals[0].progress_minor, 25_000);
    assert_eq!(goals[0].monthly_contribution_minor, 10_000);
    assert_eq!(goals[0].currency.code(), "EUR");
    assert!(
        repository
            .list_savings_goals(other_user_id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        repository
            .create_savings_goal(
                other_user_id,
                &SavingsGoalDraft {
                    name: "Unauthorized".into(),
                    category_id: savings.id,
                    target_minor: 10_000,
                    monthly_contribution_minor: 0,
                    target_date: None,
                },
            )
            .await
            .unwrap()
            .is_none()
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn financial_alert_notifications_are_deduplicated_and_reactivate_after_resolution(
    pool: PgPool,
) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let notifications = PostgresNotificationRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "financial-alert").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-alert").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let category = repository
        .create_category(user_id, "Dining", crate_kind("expense"), "#558866", None)
        .await
        .unwrap()
        .unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    let active = FinancialAlertSnapshot {
        budget_warning_percent: 80,
        budget_alerts: vec![BudgetThresholdAlert {
            category_id: category.id,
            category_name: category.name,
            color: category.color,
            planned_minor: 10_000,
            spent_minor: 8_500,
            percent_used: 85,
        }],
        low_balance_alerts: vec![AccountBalanceAlert {
            account_id: account.id,
            account_name: account.name,
            currency: account.currency,
            balance_minor: 5_000,
            threshold_minor: 10_000,
        }],
    };
    let resolved = FinancialAlertSnapshot {
        budget_warning_percent: 80,
        budget_alerts: Vec::new(),
        low_balance_alerts: Vec::new(),
    };

    repository
        .sync_financial_alert_notifications(user_id, month, &active)
        .await
        .unwrap();
    repository
        .sync_financial_alert_notifications(user_id, month, &active)
        .await
        .unwrap();
    let count_alerts = |items: &[boilerplate_budgets::domain::notifications::Notification]| {
        items
            .iter()
            .filter(|notice| notice.event_type.starts_with("financial_alert."))
            .count()
    };
    assert_eq!(
        count_alerts(&notifications.list_for_user(user_id).await.unwrap()),
        2
    );
    assert_eq!(
        count_alerts(&notifications.list_for_user(other_user_id).await.unwrap()),
        0
    );

    repository
        .sync_financial_alert_notifications(user_id, month, &resolved)
        .await
        .unwrap();
    repository
        .sync_financial_alert_notifications(user_id, month, &active)
        .await
        .unwrap();
    let notices = notifications.list_for_user(user_id).await.unwrap();
    assert_eq!(count_alerts(&notices), 4);
    assert_eq!(
        notices
            .iter()
            .filter(|notice| notice.event_type == "financial_alert.budget_threshold")
            .count(),
        2
    );
    assert_eq!(
        notices
            .iter()
            .filter(|notice| notice.event_type == "financial_alert.low_balance")
            .count(),
        2
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn unclassified_transactions_are_listed_and_suggestions_are_reviewable(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "unclassified").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let groceries = repository
        .create_category(user_id, "Groceries", crate_kind("expense"), "#558866", None)
        .await
        .unwrap()
        .unwrap();
    let other_expense = repository
        .create_category(user_id, "Household", crate_kind("expense"), "#667788", None)
        .await
        .unwrap()
        .unwrap();
    let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
    let categorized = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(groceries.id),
                kind: TransactionKind::Expense,
                amount_minor: 2_500,
                budget_amount_minor: Some(2_500),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: date,
                note: "Market purchase".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let pending = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: None,
                kind: TransactionKind::Expense,
                amount_minor: 3_000,
                budget_amount_minor: Some(3_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: date,
                note: "  market purchase ".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let filters = TransactionFilters {
        month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
        query: None,
        kind: None,
        account_id: None,
        category_id: None,
        unclassified_only: true,
        unreconciled_only: false,
        date_from: None,
        date_to: None,
        page: 1,
        page_size: 25,
        sort_by: None,
        sort_descending: false,
        tag: None,
    };
    let inbox = repository
        .list_transactions(user_id, &filters)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(inbox.total, 1);
    assert_eq!(inbox.items[0].id, pending.id);
    assert_eq!(inbox.items[0].suggested_category_id, Some(groceries.id));
    assert_eq!(
        inbox.items[0].suggested_category_name.as_deref(),
        Some("Groceries")
    );

    let conflicted = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(other_expense.id),
                kind: TransactionKind::Expense,
                amount_minor: 1_500,
                budget_amount_minor: Some(1_500),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: date,
                note: "Market purchase".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let inbox = repository
        .list_transactions(user_id, &filters)
        .await
        .unwrap()
        .unwrap();
    let pending = inbox
        .items
        .iter()
        .find(|item| item.id == pending.id)
        .unwrap();
    assert_eq!(pending.suggested_category_id, None);
    assert_eq!(conflicted.suggested_category_id, None);

    let mut classified = pending.clone();
    classified.category_id = Some(groceries.id);
    let saved = repository
        .update_transaction(
            user_id,
            pending.id,
            &TransactionDraft {
                account_id: account.id,
                category_id: classified.category_id,
                kind: TransactionKind::Expense,
                amount_minor: pending.amount_minor,
                budget_amount_minor: Some(pending.amount_minor),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: pending.occurred_on,
                note: pending.note.clone(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.category_id, Some(groceries.id));
    assert_eq!(
        repository
            .list_transactions(user_id, &filters)
            .await
            .unwrap()
            .unwrap()
            .total,
        0
    );
    assert_ne!(categorized.id, saved.id);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn classification_rules_suggest_only_unambiguous_workspace_categories(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "rules").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-rules").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let groceries = repository
        .create_category(user_id, "Groceries", crate_kind("expense"), "#558866", None)
        .await
        .unwrap()
        .unwrap();
    let transport = repository
        .create_category(user_id, "Transport", crate_kind("expense"), "#667788", None)
        .await
        .unwrap()
        .unwrap();
    repository
        .save_classification_rule(
            user_id,
            None,
            TransactionKind::Expense,
            "market",
            groceries.id,
            true,
        )
        .await
        .unwrap()
        .unwrap();
    let pending = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: None,
                kind: TransactionKind::Expense,
                amount_minor: 3_000,
                budget_amount_minor: Some(3_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 8).unwrap(),
                note: "CARD MARKET CENTRAL".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let filters = TransactionFilters {
        month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
        query: None,
        kind: None,
        account_id: None,
        category_id: None,
        unclassified_only: true,
        unreconciled_only: false,
        date_from: None,
        date_to: None,
        page: 1,
        page_size: 25,
        sort_by: None,
        sort_descending: false,
        tag: None,
    };
    let inbox = repository
        .list_transactions(user_id, &filters)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(inbox.items[0].id, pending.id);
    assert_eq!(inbox.items[0].suggested_category_id, Some(groceries.id));
    assert!(
        repository
            .list_classification_rules(other_user_id)
            .await
            .unwrap()
            .is_empty()
    );

    repository
        .save_classification_rule(
            user_id,
            None,
            TransactionKind::Expense,
            "central",
            transport.id,
            true,
        )
        .await
        .unwrap()
        .unwrap();
    let inbox = repository
        .list_transactions(user_id, &filters)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(inbox.items[0].suggested_category_id, None);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn month_overview_carries_positive_and_negative_category_balances_forward(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "carryover").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let overspent = repository
        .create_category(user_id, "Overspent", crate_kind("expense"), "#aa3344", None)
        .await
        .unwrap()
        .unwrap();
    let underspent = repository
        .create_category(
            user_id,
            "Underspent",
            crate_kind("expense"),
            "#33aa44",
            None,
        )
        .await
        .unwrap()
        .unwrap();
    let october = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let november = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    assert!(
        repository
            .save_allocations(
                user_id,
                october,
                &[(overspent.id, 10_000), (underspent.id, 9_000)],
            )
            .await
            .unwrap()
    );
    for (category_id, amount_minor, note) in [
        (overspent.id, 12_000, "overspent in October"),
        (underspent.id, 6_000, "underspent in October"),
    ] {
        repository
            .create_transaction(
                user_id,
                &TransactionDraft {
                    account_id: account.id,
                    category_id: Some(category_id),
                    kind: TransactionKind::Expense,
                    amount_minor,
                    budget_amount_minor: Some(amount_minor),
                    budget_exchange_rate_scaled: Some(100_000_000),
                    occurred_on: NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
                    note: note.into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                },
            )
            .await
            .unwrap()
            .unwrap();
    }
    assert!(
        repository
            .save_allocations(
                user_id,
                november,
                &[(overspent.id, 5_000), (underspent.id, 2_000)],
            )
            .await
            .unwrap()
    );
    repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(overspent.id),
                kind: TransactionKind::Expense,
                amount_minor: 1_000,
                budget_amount_minor: Some(1_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap(),
                note: "November expense".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let overview = repository
        .month_overview(user_id, november)
        .await
        .unwrap()
        .unwrap();
    let overspent_line = overview
        .categories
        .iter()
        .find(|line| line.category.id == overspent.id)
        .unwrap();
    assert_eq!(overspent_line.carryover_minor, -2_000);
    assert_eq!(overspent_line.planned_minor, 5_000);
    assert_eq!(overspent_line.spent_minor, 1_000);
    let underspent_line = overview
        .categories
        .iter()
        .find(|line| line.category.id == underspent.id)
        .unwrap();
    assert_eq!(underspent_line.carryover_minor, 3_000);
    assert_eq!(underspent_line.planned_minor, 2_000);
    assert_eq!(underspent_line.spent_minor, 0);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn finance_repository_scopes_persists_filters_and_recalculates_balances(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, workspace_id) = create_user_workspace(&pool, "primary").await;
    let (other_user_id, other_workspace_id) = create_user_workspace(&pool, "other").await;
    let eur = Currency::new("EUR").unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    let first_date = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
    let second_date = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();

    let main = repository
        .create_account(user_id, "Daily", &eur, 10_000)
        .await
        .unwrap()
        .unwrap();
    let destination = repository
        .create_account(user_id, "Reserve", &eur, 0)
        .await
        .unwrap()
        .unwrap();
    let foreign_account = repository
        .create_account(other_user_id, "Private", &eur, 0)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(workspace_id, other_workspace_id);

    let rent = repository
        .create_category(user_id, "Rent", crate_kind("expense"), "#123456", None)
        .await
        .unwrap()
        .unwrap();
    let renamed_rent = repository
        .update_category(user_id, rent.id, "Housing", "#abcdef")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(renamed_rent.name, "Housing");
    assert_eq!(renamed_rent.color, "#abcdef");
    assert!(
        repository
            .update_category(other_user_id, rent.id, "Unauthorized", "#000000")
            .await
            .unwrap()
            .is_none()
    );
    let food = repository
        .create_category(user_id, "Food", crate_kind("expense"), "#654321", None)
        .await
        .unwrap()
        .unwrap();
    let income = repository
        .create_category(user_id, "Salary", crate_kind("income"), "#228866", None)
        .await
        .unwrap()
        .unwrap();
    let foreign_category = repository
        .create_category(
            other_user_id,
            "Private expense",
            crate_kind("expense"),
            "#111111",
            None,
        )
        .await
        .unwrap()
        .unwrap();

    let salary = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: main.id,
                category_id: Some(income.id),
                kind: TransactionKind::Income,
                amount_minor: 100_000,
                budget_amount_minor: Some(100_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: first_date,
                note: "Monthly salary".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let rent_tx = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: main.id,
                category_id: Some(rent.id),
                kind: TransactionKind::Expense,
                amount_minor: 15_000,
                budget_amount_minor: Some(15_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: first_date,
                note: "Rent payment".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: main.id,
                category_id: Some(food.id),
                kind: TransactionKind::Expense,
                amount_minor: 2_000,
                budget_amount_minor: Some(2_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: second_date,
                note: "Groceries".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    let transfer = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: main.id,
                category_id: None,
                kind: TransactionKind::Transfer,
                amount_minor: 5_000,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: None,
                occurred_on: second_date,
                note: "Move to reserve".into(),
                transfer_account_id: Some(destination.id),
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert!(
        repository
            .create_transaction(
                user_id,
                &TransactionDraft {
                    account_id: foreign_account.id,
                    category_id: Some(foreign_category.id),
                    kind: TransactionKind::Expense,
                    amount_minor: 500,
                    budget_amount_minor: Some(500),
                    budget_exchange_rate_scaled: Some(100_000_000),
                    occurred_on: first_date,
                    note: "cross-workspace".into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                },
            )
            .await
            .unwrap()
            .is_none()
    );

    let plan = repository
        .month_overview(user_id, month)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(plan.income_minor, 100_000);
    assert_eq!(plan.expense_minor, 17_000);
    let rent_line = plan
        .categories
        .iter()
        .find(|line| line.category.id == rent.id)
        .unwrap();
    assert_eq!(rent_line.spent_minor, 15_000);

    assert!(
        repository
            .save_allocations(user_id, month, &[(rent.id, 20_000), (food.id, 5_000)])
            .await
            .unwrap()
    );
    assert!(
        !repository
            .save_allocations(user_id, month, &[(foreign_category.id, 1_000)])
            .await
            .unwrap()
    );
    assert!(repository.archive_category(user_id, food.id).await.unwrap());
    assert!(
        repository
            .save_allocations(user_id, month, &[(rent.id, 22_000)])
            .await
            .unwrap()
    );
    let plan = repository
        .month_overview(user_id, month)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(plan.planned_minor, 27_000);
    assert_eq!(
        plan.categories
            .iter()
            .find(|line| line.category.id == food.id)
            .unwrap()
            .planned_minor,
        5_000
    );
    assert!(repository.restore_category(user_id, food.id).await.unwrap());

    let filtered = repository
        .list_transactions(
            user_id,
            &TransactionFilters {
                month,
                query: Some("rent".into()),
                kind: Some(TransactionKind::Expense),
                account_id: Some(main.id),
                category_id: Some(rent.id),
                unclassified_only: false,
                unreconciled_only: false,
                date_from: Some(first_date),
                date_to: Some(first_date),
                page: 1,
                page_size: 10,
                sort_by: None,
                sort_descending: false,
                tag: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0].id, rent_tx.id);

    let sorted = repository
        .list_transactions(
            user_id,
            &TransactionFilters {
                month,
                query: None,
                kind: None,
                account_id: None,
                category_id: None,
                unclassified_only: false,
                unreconciled_only: false,
                date_from: None,
                date_to: None,
                page: 1,
                page_size: 10,
                sort_by: Some(TransactionSortField::Amount),
                sort_descending: false,
                tag: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        sorted
            .items
            .iter()
            .map(|item| item.amount_minor)
            .collect::<Vec<_>>(),
        vec![2_000, 5_000, 15_000, 100_000]
    );

    let page = repository
        .list_transactions(
            user_id,
            &TransactionFilters {
                month,
                query: None,
                kind: Some(TransactionKind::Expense),
                account_id: None,
                category_id: None,
                unclassified_only: false,
                unreconciled_only: false,
                date_from: None,
                date_to: None,
                page: 1,
                page_size: 1,
                sort_by: None,
                sort_descending: false,
                tag: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.items.len(), 1);

    let updated = repository
        .update_transaction(
            user_id,
            rent_tx.id,
            &TransactionDraft {
                account_id: main.id,
                category_id: Some(rent.id),
                kind: TransactionKind::Expense,
                amount_minor: 18_000,
                budget_amount_minor: Some(18_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: second_date,
                note: "Updated rent".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.amount_minor, 18_000);
    assert!(
        repository
            .update_transaction(
                other_user_id,
                rent_tx.id,
                &TransactionDraft {
                    account_id: foreign_account.id,
                    category_id: Some(foreign_category.id),
                    kind: TransactionKind::Expense,
                    amount_minor: 1,
                    budget_amount_minor: Some(1),
                    budget_exchange_rate_scaled: Some(100_000_000),
                    occurred_on: second_date,
                    note: "unauthorized".into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                },
            )
            .await
            .unwrap()
            .is_none()
    );

    let balances = repository.list_accounts(user_id).await.unwrap();
    assert_eq!(
        balances
            .iter()
            .find(|account| account.id == main.id)
            .unwrap()
            .current_balance_minor,
        85_000
    );
    assert_eq!(
        balances
            .iter()
            .find(|account| account.id == destination.id)
            .unwrap()
            .current_balance_minor,
        5_000
    );

    assert_eq!(
        repository.archive_account(user_id, main.id).await.unwrap(),
        Some(true)
    );
    assert!(
        repository
            .list_archived_accounts(user_id)
            .await
            .unwrap()
            .iter()
            .any(|account| account.id == main.id)
    );
    assert!(
        repository
            .create_transaction(
                user_id,
                &TransactionDraft {
                    account_id: main.id,
                    category_id: Some(rent.id),
                    kind: TransactionKind::Expense,
                    amount_minor: 100,
                    budget_amount_minor: Some(100),
                    budget_exchange_rate_scaled: Some(100_000_000),
                    occurred_on: second_date,
                    note: "archived account".into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                },
            )
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        repository
            .archive_account(user_id, destination.id)
            .await
            .unwrap(),
        Some(false)
    );
    assert!(repository.archive_category(user_id, food.id).await.unwrap());
    assert!(
        !repository
            .archive_category(other_user_id, food.id)
            .await
            .unwrap()
    );
    assert!(
        repository
            .list_archived_categories(user_id)
            .await
            .unwrap()
            .iter()
            .any(|category| category.id == food.id && category.archived)
    );
    assert!(
        repository
            .list_categories(user_id)
            .await
            .unwrap()
            .iter()
            .all(|category| category.id != food.id)
    );
    assert!(
        repository
            .month_overview(user_id, month)
            .await
            .unwrap()
            .unwrap()
            .categories
            .iter()
            .any(|line| line.category.id == food.id && line.spent_minor == 2_000)
    );
    assert!(
        repository
            .create_transaction(
                user_id,
                &TransactionDraft {
                    account_id: destination.id,
                    category_id: Some(food.id),
                    kind: TransactionKind::Expense,
                    amount_minor: 100,
                    budget_amount_minor: Some(100),
                    budget_exchange_rate_scaled: Some(100_000_000),
                    occurred_on: second_date,
                    note: "archived category".into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                }
            )
            .await
            .unwrap()
            .is_none()
    );
    let historical = repository
        .list_transactions(
            user_id,
            &TransactionFilters {
                month,
                query: Some("Groceries".into()),
                kind: None,
                account_id: None,
                category_id: None,
                unclassified_only: false,
                unreconciled_only: false,
                date_from: None,
                date_to: None,
                page: 1,
                page_size: 10,
                sort_by: None,
                sort_descending: false,
                tag: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(historical.total, 1);
    assert_eq!(historical.items[0].category_name.as_deref(), Some("Food"));
    assert!(
        !repository
            .restore_category(other_user_id, food.id)
            .await
            .unwrap()
    );
    assert!(repository.restore_category(user_id, food.id).await.unwrap());
    assert!(
        repository
            .list_categories(user_id)
            .await
            .unwrap()
            .iter()
            .any(|category| category.id == food.id && !category.archived)
    );
    assert!(
        !repository
            .restore_account(other_user_id, main.id)
            .await
            .unwrap()
    );
    assert!(repository.restore_account(user_id, main.id).await.unwrap());
    assert!(
        repository
            .list_accounts(user_id)
            .await
            .unwrap()
            .iter()
            .any(|account| account.id == main.id)
    );
    assert!(
        repository
            .list_transactions(
                other_user_id,
                &TransactionFilters {
                    month,
                    query: None,
                    kind: None,
                    account_id: None,
                    category_id: None,
                    unclassified_only: false,
                    unreconciled_only: false,
                    date_from: None,
                    date_to: None,
                    page: 1,
                    page_size: 25,
                    sort_by: None,
                    sort_descending: false,
                    tag: None,
                },
            )
            .await
            .unwrap()
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        !repository
            .delete_transaction(other_user_id, salary.id)
            .await
            .unwrap()
    );
    assert!(
        repository
            .delete_transaction(user_id, salary.id)
            .await
            .unwrap()
    );
    assert!(
        repository
            .delete_transaction(user_id, rent_tx.id)
            .await
            .unwrap()
    );
    assert!(
        repository
            .delete_transaction(user_id, transfer.id)
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn recurring_occurrences_are_recorded_or_skipped_and_advance_once(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let notifications = PostgresNotificationRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "recurring").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let category = repository
        .create_category(user_id, "Rent", crate_kind("expense"), "#123456", None)
        .await
        .unwrap()
        .unwrap();
    let due = chrono::Utc::now().date_naive() - chrono::Days::new(1);
    let rule = repository
        .create_recurring_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 95_000,
                budget_amount_minor: Some(95_000),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: due,
                note: "Monthly rent".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
            RecurrenceFrequency::Monthly,
        )
        .await
        .unwrap()
        .unwrap();

    let updated_rule = repository
        .update_recurring_transaction(
            user_id,
            rule.id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 96_500,
                budget_amount_minor: Some(96_500),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: due,
                note: "Monthly rent updated".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
            RecurrenceFrequency::Monthly,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated_rule.draft.amount_minor, 96_500);
    assert_eq!(updated_rule.draft.note, "Monthly rent updated");

    assert!(
        repository
            .set_recurring_paused(user_id, rule.id, true)
            .await
            .unwrap()
    );
    assert!(
        notifications
            .list_for_user(user_id)
            .await
            .unwrap()
            .iter()
            .any(|notice| notice.event_type == "recurring.updated" && notice.entity_id == rule.id)
    );
    assert!(
        repository
            .list_recurring_transactions(user_id)
            .await
            .unwrap()[0]
            .paused
    );
    assert!(
        repository
            .process_recurring_transaction(user_id, rule.id, false)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .process_recurring_transaction(user_id, rule.id, true)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        repository
            .list_recurring_transactions(user_id)
            .await
            .unwrap()[0]
            .next_due_on,
        due
    );
    assert!(
        !repository
            .set_recurring_paused(Uuid::new_v4(), rule.id, false)
            .await
            .unwrap()
    );
    assert!(
        repository
            .set_recurring_paused(user_id, rule.id, false)
            .await
            .unwrap()
    );

    let recorded = repository
        .process_recurring_transaction(user_id, rule.id, false)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(recorded.occurred_on, due);
    assert_eq!(recorded.amount_minor, 96_500);
    assert_eq!(
        repository
            .list_recurring_transactions(user_id)
            .await
            .unwrap()[0]
            .next_due_on,
        due + chrono::Months::new(1)
    );

    assert!(
        repository
            .process_recurring_transaction(user_id, rule.id, true)
            .await
            .unwrap()
            .unwrap()
            .is_none()
    );
    assert_eq!(
        repository
            .list_recurring_transactions(user_id)
            .await
            .unwrap()[0]
            .next_due_on,
        (due + chrono::Months::new(1)) + chrono::Months::new(1)
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn entity_events_create_persistent_notifications_for_all_workspace_members(pool: PgPool) {
    let finance = PostgresFinanceRepository::new(pool.clone());
    let notifications = PostgresNotificationRepository::new(pool.clone());
    let (owner_id, workspace_id) = create_user_workspace(&pool, "notification-owner").await;
    let (member_id, _) = create_user_workspace(&pool, "notification-member").await;
    sqlx::query(
        "INSERT INTO workspace_memberships(workspace_id,user_id,role) VALUES($1,$2,'member')",
    )
    .bind(workspace_id)
    .bind(member_id)
    .execute(&pool)
    .await
    .unwrap();

    let category = finance
        .create_category(owner_id, "Food", crate_kind("expense"), "#123456", None)
        .await
        .unwrap()
        .unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    finance
        .save_allocations(owner_id, month, &[(category.id, 10_000)])
        .await
        .unwrap();
    let currency = Currency::new("EUR").unwrap();
    let account = finance
        .create_account(owner_id, "Daily", &currency, 0)
        .await
        .unwrap()
        .unwrap();
    let draft = TransactionDraft {
        account_id: account.id,
        category_id: Some(category.id),
        kind: TransactionKind::Expense,
        amount_minor: 1_000,
        budget_amount_minor: Some(1_000),
        budget_exchange_rate_scaled: Some(100_000_000),
        occurred_on: NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
        note: "Lunch".to_owned(),
        transfer_account_id: None,
        tags: Vec::new(),
    };
    let transaction = finance
        .create_transaction(owner_id, &draft)
        .await
        .unwrap()
        .unwrap();
    let mut updated_draft = draft;
    updated_draft.amount_minor = 1_200;
    updated_draft.budget_amount_minor = Some(1_200);
    finance
        .update_transaction(owner_id, transaction.id, &updated_draft)
        .await
        .unwrap();
    let report = finance
        .financial_report(
            owner_id,
            &FinancialReportFilters {
                date_from: NaiveDate::from_ymd_opt(2026, 10, 10).unwrap(),
                date_to: NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
                account_id: Some(account.id),
                category_id: Some(category.id),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(report.expense_minor, 1_200);
    assert_eq!(report.income_minor, 0);
    assert_eq!(report.monthly.len(), 2);
    assert_eq!(report.monthly[0].expense_minor, 0);
    assert_eq!(report.monthly[1].expense_minor, 1_200);
    assert_eq!(report.categories.len(), 1);
    assert_eq!(report.accounts.len(), 1);
    finance
        .delete_transaction(owner_id, transaction.id)
        .await
        .unwrap();

    for recipient_id in [owner_id, member_id] {
        let inbox = notifications.list_for_user(recipient_id).await.unwrap();
        assert!(inbox.iter().any(
            |notice| notice.event_type == "category.created" && notice.entity_id == category.id
        ));
        assert!(
            inbox
                .iter()
                .any(|notice| notice.event_type == "budget.allocations_saved")
        );
        assert!(
            inbox
                .iter()
                .any(|notice| notice.event_type == "financial_account.created")
        );
        assert!(
            inbox
                .iter()
                .any(|notice| notice.event_type == "transaction.created")
        );
        assert!(
            inbox
                .iter()
                .any(|notice| notice.event_type == "transaction.updated")
        );
        assert!(
            inbox
                .iter()
                .any(|notice| notice.event_type == "transaction.deleted")
        );
    }

    let inbox = notifications.list_for_user(owner_id).await.unwrap();
    let event = inbox
        .iter()
        .find(|notice| notice.event_type == "category.created" && notice.entity_id == category.id)
        .unwrap();
    notifications.mark_read(owner_id, event.id).await.unwrap();
    assert!(
        notifications
            .list_for_user(owner_id)
            .await
            .unwrap()
            .iter()
            .find(|notice| notice.id == event.id)
            .unwrap()
            .read_at
            .is_some()
    );
    notifications.delete(owner_id, event.id).await.unwrap();
    assert!(
        notifications
            .list_for_user(owner_id)
            .await
            .unwrap()
            .iter()
            .all(|notice| notice.id != event.id)
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn foreign_currency_transactions_use_fixed_budget_conversion_and_preserve_account_currency(
    pool: PgPool,
) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, workspace_id) = create_user_workspace(&pool, "multi-currency").await;
    let category = repository
        .create_category(user_id, "Food", crate_kind("expense"), "#aa3344", None)
        .await
        .unwrap()
        .unwrap();
    let usd = repository
        .create_account(user_id, "USD account", &Currency::new("USD").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let eur = repository
        .create_account(user_id, "EUR account", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let month = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    assert!(
        repository
            .save_allocations(user_id, month, &[(category.id, 20_000)])
            .await
            .unwrap()
    );
    let missing_rate = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: usd.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 100,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: None,
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                note: "Missing rate rejected".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap();
    assert!(missing_rate.is_none());
    assert!(
        repository
            .create_transaction(
                user_id,
                &TransactionDraft {
                    account_id: usd.id,
                    category_id: None,
                    kind: TransactionKind::Transfer,
                    amount_minor: 100,
                    budget_amount_minor: None,
                    budget_exchange_rate_scaled: None,
                    occurred_on: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                    note: "Cross-currency transfer".into(),
                    transfer_account_id: Some(eur.id),
                    tags: Vec::new(),
                },
            )
            .await
            .unwrap()
            .is_none()
    );
    let movement = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: usd.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 10_000,
                budget_amount_minor: Some(10_800),
                budget_exchange_rate_scaled: Some(108_000_000),
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap(),
                note: "Foreign expense".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(movement.amount_minor, 10_000);
    assert_eq!(movement.currency.code(), "USD");
    assert_eq!(movement.budget_amount_minor, Some(10_800));
    assert_eq!(movement.budget_exchange_rate_scaled, Some(108_000_000));
    let duplicates = repository
        .find_duplicate_transactions(
            user_id,
            &[(
                12,
                TransactionDraft {
                    account_id: usd.id,
                    category_id: Some(category.id),
                    kind: TransactionKind::Expense,
                    amount_minor: 10_000,
                    budget_amount_minor: None,
                    budget_exchange_rate_scaled: Some(108_000_000),
                    occurred_on: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap(),
                    note: " foreign expense ".into(),
                    transfer_account_id: None,
                    tags: Vec::new(),
                },
            )],
        )
        .await
        .unwrap();
    assert_eq!(duplicates, vec![12]);
    let overview = repository
        .month_overview(user_id, month)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(overview.expense_minor, 10_800);
    assert_eq!(overview.categories[0].spent_minor, 10_800);
    assert_eq!(overview.unconverted_transactions_count, 0);
    let rounded = repository
        .create_transaction(
            user_id,
            &TransactionDraft {
                account_id: usd.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 1,
                budget_amount_minor: Some(2),
                budget_exchange_rate_scaled: Some(150_000_000),
                occurred_on: NaiveDate::from_ymd_opt(2026, 11, 11).unwrap(),
                note: "Rounded conversion".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rounded.budget_amount_minor, Some(2));
    let idempotent_draft = TransactionDraft {
        account_id: usd.id,
        category_id: Some(category.id),
        kind: TransactionKind::Expense,
        amount_minor: 4_321,
        budget_amount_minor: Some(4_667),
        budget_exchange_rate_scaled: Some(108_000_000),
        occurred_on: NaiveDate::from_ymd_opt(2026, 11, 12).unwrap(),
        note: "Idempotency race".into(),
        transfer_account_id: None,
        tags: Vec::new(),
    };
    let fingerprint = "a".repeat(64);
    let idempotency_key = Uuid::new_v4();
    let (first, second) = tokio::join!(
        repository.create_import_transaction(
            user_id,
            idempotency_key,
            &idempotent_draft,
            &fingerprint
        ),
        repository.create_import_transaction(
            user_id,
            idempotency_key,
            &idempotent_draft,
            &fingerprint
        ),
    );
    let outcomes = [first.unwrap(), second.unwrap()];
    assert!(
        outcomes
            .iter()
            .all(|outcome| *outcome == ImportTransactionOutcome::Imported)
    );
    let imported_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transactions WHERE workspace_id=$1 AND note='Idempotency race'",
    )
    .bind(workspace_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(imported_count, 1);
    assert_eq!(
        repository
            .create_import_transaction(user_id, idempotency_key, &idempotent_draft, &fingerprint)
            .await
            .unwrap(),
        ImportTransactionOutcome::Imported
    );
    let mut changed_request = idempotent_draft.clone();
    changed_request.note.push_str(" changed");
    assert_eq!(
        repository
            .create_import_transaction(user_id, idempotency_key, &changed_request, &"b".repeat(64),)
            .await
            .unwrap(),
        ImportTransactionOutcome::IdempotencyConflict
    );
    assert_eq!(
        repository
            .create_import_transaction(user_id, Uuid::new_v4(), &idempotent_draft, &fingerprint,)
            .await
            .unwrap(),
        ImportTransactionOutcome::Duplicate
    );
    let mut racing_duplicate = idempotent_draft.clone();
    racing_duplicate.occurred_on = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
    racing_duplicate.note = "Concurrent duplicate".into();
    let (first, second) = tokio::join!(
        repository.create_import_transaction(
            user_id,
            Uuid::new_v4(),
            &racing_duplicate,
            &fingerprint,
        ),
        repository.create_import_transaction(
            user_id,
            Uuid::new_v4(),
            &racing_duplicate,
            &fingerprint,
        ),
    );
    let outcomes = [first.unwrap(), second.unwrap()];
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| **outcome == ImportTransactionOutcome::Imported)
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| **outcome == ImportTransactionOutcome::Duplicate)
            .count(),
        1
    );
    let report = repository
        .financial_report(
            user_id,
            &FinancialReportFilters {
                date_from: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
                date_to: NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
                account_id: Some(usd.id),
                category_id: Some(category.id),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(report.expense_minor, 20_136);
    assert_eq!(report.currency.code(), "EUR");

    sqlx::query(
        "INSERT INTO transactions(workspace_id,account_id,category_id,kind,amount_minor,currency,occurred_on,note) VALUES($1,$2,$3,'expense',500,'USD','2026-11-12','historical no rate')",
    )
    .bind(workspace_id)
    .bind(usd.id)
    .bind(category.id)
    .execute(&pool)
    .await
    .unwrap();
    let overview = repository
        .month_overview(user_id, month)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(overview.expense_minor, 20_136);
    assert_eq!(overview.unconverted_transactions_count, 1);
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn recurring_foreign_currency_occurrences_keep_the_saved_conversion(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "foreign-recurring").await;
    let account = repository
        .create_account(user_id, "USD account", &Currency::new("USD").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let category = repository
        .create_category(user_id, "Bills", crate_kind("expense"), "#123456", None)
        .await
        .unwrap()
        .unwrap();
    let due = chrono::Utc::now().date_naive() - chrono::Days::new(1);
    let rule = repository
        .create_recurring_transaction(
            user_id,
            &TransactionDraft {
                account_id: account.id,
                category_id: Some(category.id),
                kind: TransactionKind::Expense,
                amount_minor: 10_000,
                budget_amount_minor: Some(10_800),
                budget_exchange_rate_scaled: Some(108_000_000),
                occurred_on: due,
                note: "Foreign recurring bill".into(),
                transfer_account_id: None,
                tags: Vec::new(),
            },
            RecurrenceFrequency::Monthly,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rule.draft.budget_exchange_rate_scaled, Some(108_000_000));
    let Some(Some(transaction)) = repository
        .process_recurring_transaction(user_id, rule.id, false)
        .await
        .unwrap()
    else {
        panic!("due recurring transaction should be recorded");
    };
    assert_eq!(transaction.amount_minor, 10_000);
    assert_eq!(transaction.currency.code(), "USD");
    assert_eq!(transaction.budget_amount_minor, Some(10_800));
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn transaction_tags_persist_filter_and_remain_workspace_scoped(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "tagged").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-tagged").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let category = repository
        .create_category(user_id, "Travel", crate_kind("expense"), "#225588", None)
        .await
        .unwrap()
        .unwrap();
    let date = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
    let draft = TransactionDraft {
        account_id: account.id,
        category_id: Some(category.id),
        kind: TransactionKind::Expense,
        amount_minor: 12_500,
        budget_amount_minor: Some(12_500),
        budget_exchange_rate_scaled: Some(100_000_000),
        occurred_on: date,
        note: "Train tickets".into(),
        transfer_account_id: None,
        tags: vec!["Holiday".into(), "Family".into()],
    };
    let created = repository
        .create_transaction(user_id, &draft)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(created.tags, vec!["Family", "Holiday"]);
    assert!(!created.reconciled);
    assert!(
        repository
            .set_transactions_reconciled(user_id, &[created.id], true)
            .await
            .unwrap()
    );

    let filters = TransactionFilters {
        month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
        query: None,
        kind: None,
        account_id: None,
        category_id: None,
        tag: Some("holiday".into()),
        unclassified_only: false,
        unreconciled_only: false,
        date_from: None,
        date_to: None,
        page: 1,
        page_size: 25,
        sort_by: None,
        sort_descending: false,
    };
    let listed = repository
        .list_transactions(user_id, &filters)
        .await
        .unwrap()
        .unwrap()
        .items
        .remove(0);
    assert_eq!(listed.tags, vec!["Family", "Holiday"]);
    assert!(listed.reconciled);
    assert!(
        repository
            .set_transactions_reconciled(user_id, &[created.id], false)
            .await
            .unwrap()
    );
    let unreconciled = repository
        .list_transactions(
            user_id,
            &TransactionFilters {
                unreconciled_only: true,
                ..filters.clone()
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unreconciled.total, 1);
    assert_eq!(unreconciled.items[0].id, created.id);
    assert_eq!(
        repository
            .list_transactions(other_user_id, &filters)
            .await
            .unwrap()
            .unwrap()
            .total,
        0
    );

    let mut updated_draft = draft;
    updated_draft.tags = vec![" Business ".into()];
    let updated = repository
        .update_transaction(user_id, created.id, &updated_draft)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.tags, vec!["Business"]);
    assert!(
        !updated.reconciled,
        "editing a transaction resets reconciliation"
    );
    assert_eq!(
        repository
            .list_transactions(user_id, &filters)
            .await
            .unwrap()
            .unwrap()
            .total,
        0
    );
    let mut business_filter = filters;
    business_filter.tag = Some("business".into());
    assert_eq!(
        repository
            .list_transactions(user_id, &business_filter)
            .await
            .unwrap()
            .unwrap()
            .items[0]
            .id,
        created.id
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn financial_alert_settings_persist_and_remain_workspace_scoped(pool: PgPool) {
    use boilerplate_budgets::domain::finance::{AccountBalanceThreshold, FinancialAlertSettings};

    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "alert-settings").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-alert-settings").await;
    let account = repository
        .create_account(user_id, "Checking", &Currency::new("EUR").unwrap(), 0)
        .await
        .unwrap()
        .unwrap();
    let settings = FinancialAlertSettings {
        budget_warning_percent: 75,
        account_balance_thresholds: vec![AccountBalanceThreshold {
            account_id: account.id,
            threshold_minor: 25_000,
        }],
    };

    assert!(
        repository
            .save_financial_alert_settings(user_id, &settings)
            .await
            .unwrap()
    );
    assert_eq!(
        repository.financial_alert_settings(user_id).await.unwrap(),
        settings
    );
    assert_eq!(
        repository
            .financial_alert_settings(other_user_id)
            .await
            .unwrap(),
        FinancialAlertSettings {
            budget_warning_percent: 80,
            account_balance_thresholds: Vec::new(),
        }
    );
    assert!(
        !repository
            .save_financial_alert_settings(
                other_user_id,
                &FinancialAlertSettings {
                    budget_warning_percent: 90,
                    account_balance_thresholds: vec![AccountBalanceThreshold {
                        account_id: account.id,
                        threshold_minor: 0,
                    }],
                },
            )
            .await
            .unwrap()
    );
    assert_eq!(
        repository
            .financial_alert_settings(other_user_id)
            .await
            .unwrap()
            .budget_warning_percent,
        80
    );
}

#[sqlx::test(migrations = "./migrations")]
#[ignore = "requires PostgreSQL; run inside the Compose API container with --ignored"]
async fn debt_records_and_plans_remain_workspace_scoped(pool: PgPool) {
    let repository = PostgresFinanceRepository::new(pool.clone());
    let (user_id, _) = create_user_workspace(&pool, "debts").await;
    let (other_user_id, _) = create_user_workspace(&pool, "other-debts").await;
    let debt = repository
        .save_debt(
            user_id,
            None,
            &DebtDraft {
                name: "Card".into(),
                balance_minor: 125_000,
                monthly_rate_basis_points: 175,
                minimum_payment_minor: 5_000,
                due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(debt.balance_minor, 125_000);
    assert_eq!(debt.monthly_rate_basis_points, 175);
    assert_eq!(debt.currency.code(), "EUR");
    assert_eq!(repository.list_debts(other_user_id).await.unwrap().len(), 0);

    let updated = repository
        .save_debt(
            user_id,
            Some(debt.id),
            &DebtDraft {
                name: "Card".into(),
                balance_minor: 100_000,
                monthly_rate_basis_points: 175,
                minimum_payment_minor: 5_000,
                due_date: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.balance_minor, 100_000);
    assert_eq!(updated.due_date, None);
    assert!(
        !repository
            .delete_debt(other_user_id, debt.id)
            .await
            .unwrap()
    );
    assert_eq!(repository.list_debts(user_id).await.unwrap().len(), 1);
}

fn crate_kind(kind: &str) -> boilerplate_budgets::domain::finance::CategoryKind {
    boilerplate_budgets::domain::finance::CategoryKind::parse(kind).unwrap()
}
