CREATE TABLE transaction_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (id, workspace_id)
);

CREATE UNIQUE INDEX transaction_tags_workspace_name_unique
    ON transaction_tags (workspace_id, lower(btrim(name)));

ALTER TABLE transactions
    ADD CONSTRAINT transactions_id_workspace_unique UNIQUE (id, workspace_id);

CREATE TABLE transaction_tag_assignments (
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    transaction_id UUID NOT NULL,
    tag_id UUID NOT NULL,
    PRIMARY KEY (transaction_id, tag_id),
    FOREIGN KEY (transaction_id, workspace_id)
        REFERENCES transactions(id, workspace_id) ON DELETE CASCADE,
    FOREIGN KEY (tag_id, workspace_id)
        REFERENCES transaction_tags(id, workspace_id) ON DELETE CASCADE
);

CREATE INDEX transaction_tag_assignments_tag_idx
    ON transaction_tag_assignments (tag_id, transaction_id);
