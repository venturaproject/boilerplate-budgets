CREATE TABLE transaction_classification_rules (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    match_text TEXT NOT NULL CHECK (length(btrim(match_text)) BETWEEN 1 AND 100),
    category_id UUID NOT NULL REFERENCES budget_categories(id) ON DELETE CASCADE,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX transaction_classification_rules_workspace_match_unique
    ON transaction_classification_rules (workspace_id, kind, lower(btrim(match_text)));

CREATE INDEX transaction_classification_rules_workspace_enabled_idx
    ON transaction_classification_rules (workspace_id, kind)
    WHERE enabled;
