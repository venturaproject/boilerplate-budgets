ALTER TABLE transactions
    ADD COLUMN budget_amount_minor BIGINT,
    ADD COLUMN budget_exchange_rate_scaled BIGINT;

-- Existing transactions denominated in their workspace budget currency have an
-- exact 1:1 conversion. Foreign-currency history has no reliable rate source,
-- so it remains null for explicit user review instead of inventing a rate.
UPDATE transactions t
SET budget_amount_minor = t.amount_minor,
    budget_exchange_rate_scaled = 100000000
FROM workspaces w
WHERE w.id = t.workspace_id
  AND t.currency = w.base_currency;

ALTER TABLE transactions
    ADD CONSTRAINT transactions_budget_conversion_pair_check
    CHECK ((budget_amount_minor IS NULL) = (budget_exchange_rate_scaled IS NULL)),
    ADD CONSTRAINT transactions_budget_exchange_rate_positive_check
    CHECK (budget_exchange_rate_scaled IS NULL OR budget_exchange_rate_scaled > 0);

ALTER TABLE recurring_transactions
    ADD COLUMN budget_exchange_rate_scaled BIGINT;

UPDATE recurring_transactions r
SET budget_exchange_rate_scaled = 100000000
FROM financial_accounts a
JOIN workspaces w ON w.id = a.workspace_id
WHERE a.id = r.account_id
  AND a.currency = w.base_currency;

ALTER TABLE recurring_transactions
    ADD CONSTRAINT recurring_budget_exchange_rate_positive_check
    CHECK (budget_exchange_rate_scaled IS NULL OR budget_exchange_rate_scaled > 0);
