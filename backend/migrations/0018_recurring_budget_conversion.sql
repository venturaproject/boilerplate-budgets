ALTER TABLE recurring_transactions
    ADD COLUMN budget_amount_minor BIGINT;

UPDATE recurring_transactions r
SET budget_amount_minor = CASE
    WHEN r.kind = 'transfer' THEN NULL
    WHEN a.currency = w.base_currency THEN r.amount_minor
    WHEN r.budget_exchange_rate_scaled IS NOT NULL
        THEN round(r.amount_minor::numeric * r.budget_exchange_rate_scaled::numeric / 100000000)::BIGINT
    ELSE NULL
END
FROM financial_accounts a
JOIN workspaces w ON w.id = a.workspace_id
WHERE a.id = r.account_id AND a.workspace_id = r.workspace_id;
