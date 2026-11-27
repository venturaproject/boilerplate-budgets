CREATE TABLE app_user_activity_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    target_user_id UUID NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    actor_user_id UUID REFERENCES app_users(id) ON DELETE SET NULL,
    event_type TEXT NOT NULL CHECK (event_type IN (
        'user_created',
        'user_profile_updated',
        'user_activated',
        'user_deactivated',
        'session_started',
        'session_ended',
        'sessions_revoked',
        'password_changed',
        'roles_changed',
        'role_permissions_changed'
    )),
    details JSONB NOT NULL DEFAULT '{}'::JSONB CHECK (jsonb_typeof(details) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX app_user_activity_target_created_idx
    ON app_user_activity_events (target_user_id, created_at DESC, id DESC);
