-- Provision usable starter entities for workspaces created before finance setup existed.
INSERT INTO financial_accounts (workspace_id, name, currency)
SELECT w.id, 'Everyday account', w.base_currency
FROM workspaces w
WHERE NOT EXISTS (
    SELECT 1 FROM financial_accounts a
    WHERE a.workspace_id = w.id AND a.archived_at IS NULL
);

INSERT INTO budget_categories (workspace_id, name, kind, color)
SELECT w.id, seed.name, seed.kind, seed.color
FROM workspaces w
CROSS JOIN (VALUES
    ('Income', 'income', '#2f9e72'),
    ('Housing', 'expense', '#8b7cf6'),
    ('Food', 'expense', '#f59e0b'),
    ('Transport', 'expense', '#3b82f6')
) AS seed(name, kind, color)
WHERE NOT EXISTS (
    SELECT 1 FROM budget_categories c
    WHERE c.workspace_id = w.id AND c.name = seed.name AND c.archived_at IS NULL
);
