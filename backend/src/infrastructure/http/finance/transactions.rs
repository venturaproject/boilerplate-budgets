use super::*;

#[derive(Deserialize)]
pub(in crate::infrastructure::http) struct SetTransactionReconciliation {
    transaction_ids: Vec<Uuid>,
    reconciled: bool,
}

#[derive(Deserialize)]
pub(in crate::infrastructure::http) struct SetTransactionReconciliationState {
    reconciled: bool,
}

pub(in crate::infrastructure::http) async fn set_transactions_reconciled(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<SetTransactionReconciliation>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    state
        .finance
        .set_transactions_reconciled(user_id, &input.transaction_ids, input.reconciled)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn set_transaction_reconciled(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<SetTransactionReconciliationState>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    state
        .finance
        .set_transactions_reconciled(user_id, &[id], input.reconciled)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn list_financial_transactions(
    State(state): State<HttpState>,
    headers: HeaderMap,
    axum::extract::Query(query): axum::extract::Query<TransactionListQuery>,
) -> Result<Json<TransactionPageResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:read").await?;
    let kind = match query.kind.as_deref() {
        None | Some("") => None,
        Some("income") => Some(TransactionKind::Income),
        Some("expense") => Some(TransactionKind::Expense),
        Some("transfer") => Some(TransactionKind::Transfer),
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let sort_by = match query.sort_by.as_deref() {
        None | Some("") => None,
        Some("description") => Some(TransactionSortField::Description),
        Some("account") => Some(TransactionSortField::Account),
        Some("date") => Some(TransactionSortField::Date),
        Some("amount") => Some(TransactionSortField::Amount),
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let sort_descending = match query.sort_order.as_deref() {
        None | Some("") | Some("asc") => false,
        Some("desc") => true,
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let page = state
        .finance
        .list_transactions(
            user_id,
            TransactionFilters {
                month: query.month,
                query: query.query,
                kind,
                account_id: query.account_id,
                category_id: query.category_id,
                tag: query.tag,
                unclassified_only: query.unclassified.unwrap_or(false),
                unreconciled_only: query.unreconciled.unwrap_or(false),
                date_from: query.date_from,
                date_to: query.date_to,
                page: query.page.unwrap_or(1),
                page_size: query.page_size.unwrap_or(25),
                sort_by,
                sort_descending,
            },
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(TransactionPageResponse::from(page)))
}

pub(in crate::infrastructure::http) async fn list_classification_rules(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ClassificationRuleResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:read").await?;
    let rules = state
        .finance
        .classification_rules(user_id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(
        rules
            .into_iter()
            .map(ClassificationRuleResponse::from)
            .collect(),
    ))
}

pub(in crate::infrastructure::http) async fn create_classification_rule(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<ClassificationRuleInput>,
) -> Result<(StatusCode, Json<ClassificationRuleResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let kind = parse_rule_kind(&input.kind)?;
    let rule = state
        .finance
        .save_classification_rule(
            user_id,
            None,
            kind,
            &input.match_text,
            input.category_id,
            input.enabled.unwrap_or(true),
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((StatusCode::CREATED, Json(rule.into())))
}

pub(in crate::infrastructure::http) async fn update_classification_rule(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(rule_id): Path<Uuid>,
    Json(input): Json<ClassificationRuleInput>,
) -> Result<Json<ClassificationRuleResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let kind = parse_rule_kind(&input.kind)?;
    let rule = state
        .finance
        .save_classification_rule(
            user_id,
            Some(rule_id),
            kind,
            &input.match_text,
            input.category_id,
            input.enabled.unwrap_or(true),
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(rule.into()))
}

pub(in crate::infrastructure::http) async fn delete_classification_rule(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(rule_id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    state
        .finance
        .delete_classification_rule(user_id, rule_id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

fn parse_rule_kind(kind: &str) -> Result<TransactionKind, FinanceApiError> {
    match kind {
        "income" => Ok(TransactionKind::Income),
        "expense" => Ok(TransactionKind::Expense),
        _ => Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    }
}

pub(in crate::infrastructure::http) async fn save_budget_allocations(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<SaveAllocations>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "allocations:write").await?;
    let allocations = input
        .allocations
        .into_iter()
        .map(|item| (item.category_id, item.planned_minor))
        .collect::<Vec<_>>();
    state
        .finance
        .save_allocations(user_id, input.month, &allocations)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn create_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateTransaction>,
) -> Result<(StatusCode, Json<TransactionResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let kind = match input.kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let item = state
        .finance
        .create_transaction(
            user_id,
            TransactionDraft {
                account_id: input.account_id,
                category_id: input.category_id,
                kind,
                amount_minor: input.amount_minor,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: input.budget_exchange_rate_scaled,
                occurred_on: input.occurred_on,
                note: input.note,
                transfer_account_id: input.transfer_account_id,
                tags: input.tags,
            },
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((StatusCode::CREATED, Json(TransactionResponse::from(item))))
}

pub(in crate::infrastructure::http) async fn find_import_duplicates(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<ImportTransactionsInput>,
) -> Result<Json<Vec<u32>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let candidates = import_candidates(input.transactions)?;
    state
        .finance
        .find_import_duplicates(user_id, &candidates)
        .await
        .map(Json)
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn import_transactions(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<ImportTransactionsInput>,
) -> Result<Json<Vec<ImportTransactionResultResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let candidates = import_candidates(input.transactions)?;
    let results = state
        .finance
        .import_transactions(user_id, candidates)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(
        results
            .into_iter()
            .map(|result| ImportTransactionResultResponse {
                line: result.line,
                status: result.status.as_str().to_owned(),
            })
            .collect(),
    ))
}

fn import_candidates(
    rows: Vec<ImportTransactionInput>,
) -> Result<Vec<(u32, Uuid, TransactionDraft)>, FinanceApiError> {
    rows.into_iter()
        .map(|row| {
            let kind = match row.kind.as_str() {
                "income" => TransactionKind::Income,
                "expense" => TransactionKind::Expense,
                "transfer" => TransactionKind::Transfer,
                _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
            };
            Ok((
                row.line,
                row.idempotency_key,
                TransactionDraft {
                    account_id: row.account_id,
                    category_id: row.category_id,
                    kind,
                    amount_minor: row.amount_minor,
                    budget_amount_minor: None,
                    budget_exchange_rate_scaled: row.budget_exchange_rate_scaled,
                    occurred_on: row.occurred_on,
                    note: row.note,
                    transfer_account_id: row.transfer_account_id,
                    tags: Vec::new(),
                },
            ))
        })
        .collect()
}

pub(in crate::infrastructure::http) async fn list_recurring_transactions(
    State(state): State<HttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<RecurringTransactionResponse>>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:read").await?;
    state
        .finance
        .recurring_transactions(user_id)
        .await
        .map(|items| {
            Json(
                items
                    .into_iter()
                    .map(RecurringTransactionResponse::from)
                    .collect(),
            )
        })
        .map_err(FinanceApiError::Finance)
}

pub(in crate::infrastructure::http) async fn create_recurring_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateRecurringTransaction>,
) -> Result<(StatusCode, Json<RecurringTransactionResponse>), FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:write").await?;
    let kind = match input.kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let frequency = RecurrenceFrequency::parse(&input.frequency)
        .ok_or(FinanceApiError::Finance(FinanceError::InvalidInput))?;
    let item = state
        .finance
        .create_recurring_transaction(
            user_id,
            TransactionDraft {
                account_id: input.account_id,
                category_id: input.category_id,
                kind,
                amount_minor: input.amount_minor,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: input.budget_exchange_rate_scaled,
                occurred_on: input.occurred_on,
                note: input.note,
                transfer_account_id: input.transfer_account_id,
                tags: Vec::new(),
            },
            frequency,
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok((
        StatusCode::CREATED,
        Json(RecurringTransactionResponse::from(item)),
    ))
}

pub(in crate::infrastructure::http) async fn set_recurring_paused(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateRecurringTransaction>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:write").await?;
    state
        .finance
        .set_recurring_paused(user_id, id, input.paused)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::infrastructure::http) async fn update_recurring_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<CreateRecurringTransaction>,
) -> Result<Json<RecurringTransactionResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:write").await?;
    let kind = match input.kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let item = state
        .finance
        .update_recurring_transaction(
            user_id,
            id,
            &TransactionDraft {
                account_id: input.account_id,
                category_id: input.category_id,
                kind,
                amount_minor: input.amount_minor,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: input.budget_exchange_rate_scaled,
                occurred_on: input.occurred_on,
                note: input.note,
                transfer_account_id: input.transfer_account_id,
                tags: Vec::new(),
            },
            &input.frequency,
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(RecurringTransactionResponse::from(item)))
}

pub(in crate::infrastructure::http) async fn process_recurring_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path((id, action)): Path<(Uuid, String)>,
) -> Result<Response, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "recurring:process").await?;
    let skip = match action.as_str() {
        "record" => false,
        "skip" => true,
        _ => return Err(FinanceApiError::Finance(FinanceError::NotFound)),
    };
    match state
        .finance
        .process_recurring_transaction(user_id, id, skip)
        .await
        .map_err(FinanceApiError::Finance)?
    {
        Some(transaction) => Ok((
            StatusCode::CREATED,
            Json(TransactionResponse::from(transaction)),
        )
            .into_response()),
        None if skip => Ok(StatusCode::NO_CONTENT.into_response()),
        None => Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    }
}

pub(in crate::infrastructure::http) async fn update_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(input): Json<CreateTransaction>,
) -> Result<Json<TransactionResponse>, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:write").await?;
    let kind = match input.kind.as_str() {
        "income" => TransactionKind::Income,
        "expense" => TransactionKind::Expense,
        "transfer" => TransactionKind::Transfer,
        _ => return Err(FinanceApiError::Finance(FinanceError::InvalidInput)),
    };
    let item = state
        .finance
        .update_transaction(
            user_id,
            id,
            TransactionDraft {
                account_id: input.account_id,
                category_id: input.category_id,
                kind,
                amount_minor: input.amount_minor,
                budget_amount_minor: None,
                budget_exchange_rate_scaled: input.budget_exchange_rate_scaled,
                occurred_on: input.occurred_on,
                note: input.note,
                transfer_account_id: input.transfer_account_id,
                tags: input.tags,
            },
        )
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(Json(TransactionResponse::from(item)))
}

pub(in crate::infrastructure::http) async fn delete_transaction(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, FinanceApiError> {
    let user_id = finance_user(&state, &headers, "transactions:delete").await?;
    state
        .finance
        .delete_transaction(user_id, id)
        .await
        .map_err(FinanceApiError::Finance)?;
    Ok(StatusCode::NO_CONTENT)
}
