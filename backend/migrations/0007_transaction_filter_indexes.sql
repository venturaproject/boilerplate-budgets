CREATE INDEX IF NOT EXISTS transactions_workspace_account_date_idx
    ON transactions (workspace_id, account_id, occurred_on DESC);

CREATE INDEX IF NOT EXISTS transactions_workspace_category_date_idx
    ON transactions (workspace_id, category_id, occurred_on DESC);

CREATE INDEX IF NOT EXISTS transactions_workspace_transfer_date_idx
    ON transactions (workspace_id, transfer_account_id, occurred_on DESC)
    WHERE transfer_account_id IS NOT NULL;
