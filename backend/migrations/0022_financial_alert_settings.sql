ALTER TABLE financial_accounts
    ADD CONSTRAINT financial_accounts_id_workspace_unique UNIQUE (id, workspace_id);

CREATE TABLE financial_alert_settings (
    workspace_id UUID PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    budget_warning_percent SMALLINT NOT NULL DEFAULT 80
        CHECK (budget_warning_percent BETWEEN 1 AND 100),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE account_balance_alert_thresholds (
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    account_id UUID NOT NULL,
    threshold_minor BIGINT NOT NULL,
    PRIMARY KEY (workspace_id, account_id),
    FOREIGN KEY (account_id, workspace_id)
        REFERENCES financial_accounts(id, workspace_id) ON DELETE CASCADE
);
