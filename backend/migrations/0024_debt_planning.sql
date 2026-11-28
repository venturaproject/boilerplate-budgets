CREATE TABLE financial_debts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    balance_minor BIGINT NOT NULL CHECK (balance_minor >= 0),
    monthly_rate_basis_points INTEGER NOT NULL CHECK (monthly_rate_basis_points BETWEEN 0 AND 10000),
    minimum_payment_minor BIGINT NOT NULL CHECK (minimum_payment_minor >= 0),
    due_date DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (workspace_id, id)
);

CREATE INDEX financial_debts_workspace_idx ON financial_debts(workspace_id, name);
