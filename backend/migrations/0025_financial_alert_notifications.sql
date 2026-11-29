CREATE TABLE financial_alert_states (
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    alert_type TEXT NOT NULL CHECK (alert_type IN ('budget_threshold', 'low_balance')),
    entity_id UUID NOT NULL,
    month DATE NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, alert_type, entity_id, month),
    CHECK (EXTRACT(DAY FROM month) = 1)
);

CREATE INDEX financial_alert_states_active_idx
    ON financial_alert_states (workspace_id, month)
    WHERE is_active;
