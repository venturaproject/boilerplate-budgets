ALTER TABLE savings_goals
    ADD COLUMN monthly_contribution_minor BIGINT NOT NULL DEFAULT 0
    CHECK (monthly_contribution_minor >= 0);
