CREATE TABLE app_api_clients (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    client_id TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    secret_hash TEXT NOT NULL,
    user_id UUID NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    scopes TEXT[] NOT NULL CHECK (cardinality(scopes) > 0),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ
);

CREATE TABLE app_api_access_tokens (
    token_hash TEXT PRIMARY KEY,
    client_id UUID NOT NULL REFERENCES app_api_clients(id) ON DELETE CASCADE,
    scopes TEXT[] NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX app_api_access_tokens_expiry_idx ON app_api_access_tokens(expires_at);
CREATE INDEX app_api_clients_user_idx ON app_api_clients(user_id, created_at DESC);
