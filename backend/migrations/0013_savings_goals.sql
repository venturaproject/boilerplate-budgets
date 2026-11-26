CREATE TABLE savings_goals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 100),
    category_id UUID NOT NULL REFERENCES budget_categories(id) ON DELETE CASCADE,
    target_minor BIGINT NOT NULL CHECK (target_minor > 0),
    target_date DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, category_id)
);

CREATE INDEX savings_goals_workspace_idx ON savings_goals (workspace_id);
