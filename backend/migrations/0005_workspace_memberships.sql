ALTER TABLE workspaces
    ADD COLUMN owner_user_id UUID REFERENCES app_users(id) ON DELETE CASCADE;

CREATE TABLE workspace_memberships (
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('owner', 'member')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, user_id)
);

CREATE INDEX workspace_memberships_user_idx
    ON workspace_memberships (user_id, created_at);

WITH personal_workspaces AS (
    INSERT INTO workspaces (name, base_currency, owner_user_id)
    SELECT display_name || ' — personal', 'EUR', id
    FROM app_users
    RETURNING id, owner_user_id
)
INSERT INTO workspace_memberships (workspace_id, user_id, role)
SELECT id, owner_user_id, 'owner'
FROM personal_workspaces;
