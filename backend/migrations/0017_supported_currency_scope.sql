ALTER TABLE workspaces
    ADD CONSTRAINT workspaces_supported_base_currency_check
    CHECK (base_currency IN ('EUR', 'USD', 'GBP', 'CHF'));

ALTER TABLE financial_accounts
    ADD CONSTRAINT financial_accounts_supported_currency_check
    CHECK (currency IN ('EUR', 'USD', 'GBP', 'CHF'));

ALTER TABLE budget_periods
    ADD CONSTRAINT budget_periods_supported_currency_check
    CHECK (currency IN ('EUR', 'USD', 'GBP', 'CHF'));

ALTER TABLE transactions
    ADD CONSTRAINT transactions_supported_currency_check
    CHECK (currency IN ('EUR', 'USD', 'GBP', 'CHF'));
