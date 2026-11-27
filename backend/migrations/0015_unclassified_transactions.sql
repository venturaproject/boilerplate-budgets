CREATE INDEX transactions_unclassified_workspace_date_idx
    ON transactions (workspace_id, occurred_on DESC)
    WHERE category_id IS NULL AND kind IN ('income', 'expense');

CREATE INDEX transactions_classification_suggestion_idx
    ON transactions (workspace_id, kind, lower(btrim(note)), occurred_on DESC)
    WHERE category_id IS NOT NULL;
