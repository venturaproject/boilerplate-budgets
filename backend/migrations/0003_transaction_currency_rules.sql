ALTER TABLE transactions
    ADD CONSTRAINT transaction_transfer_without_category
    CHECK (kind <> 'transfer' OR category_id IS NULL),
    ADD CONSTRAINT transaction_currency_iso_code
    CHECK (currency::text ~ '^[A-Z]{3}$');

ALTER TABLE financial_accounts
    ADD CONSTRAINT financial_account_currency_iso_code
    CHECK (currency::text ~ '^[A-Z]{3}$');

ALTER TABLE budget_periods
    ADD CONSTRAINT budget_period_currency_iso_code
    CHECK (currency::text ~ '^[A-Z]{3}$');

ALTER TABLE workspaces
    ADD CONSTRAINT workspace_currency_iso_code
    CHECK (base_currency::text ~ '^[A-Z]{3}$');
