ALTER TABLE transactions
    ADD COLUMN reconciled BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX transactions_workspace_reconciliation_idx
    ON transactions (workspace_id, occurred_on DESC, reconciled);
