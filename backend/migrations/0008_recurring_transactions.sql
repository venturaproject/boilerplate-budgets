CREATE TABLE recurring_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES financial_accounts(id) ON DELETE RESTRICT,
    category_id UUID REFERENCES budget_categories(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense', 'transfer')),
    amount_minor BIGINT NOT NULL CHECK (amount_minor > 0),
    note TEXT NOT NULL DEFAULT '',
    transfer_account_id UUID REFERENCES financial_accounts(id) ON DELETE RESTRICT,
    frequency TEXT NOT NULL CHECK (frequency IN ('daily', 'weekly', 'monthly', 'yearly')),
    next_due_on DATE NOT NULL,
    paused BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((kind = 'transfer') = (transfer_account_id IS NOT NULL)),
    CHECK ((kind = 'transfer') = (category_id IS NULL))
);

CREATE INDEX recurring_transactions_workspace_due_idx
    ON recurring_transactions (workspace_id, next_due_on)
    WHERE paused = FALSE;
