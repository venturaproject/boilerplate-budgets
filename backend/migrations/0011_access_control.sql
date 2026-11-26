CREATE TABLE app_permissions (
    name TEXT PRIMARY KEY,
    description TEXT NOT NULL,
    group_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE app_roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    system BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE app_role_permissions (
    role_id UUID NOT NULL REFERENCES app_roles(id) ON DELETE CASCADE,
    permission_name TEXT NOT NULL REFERENCES app_permissions(name) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_name)
);

CREATE TABLE app_user_roles (
    user_id UUID NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES app_roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE INDEX app_user_roles_role_idx ON app_user_roles(role_id);

INSERT INTO app_permissions (name, description, group_name) VALUES
    ('users:read', 'View user accounts', 'users'),
    ('users:write', 'Create, update, and activate user accounts', 'users'),
    ('roles:read', 'View roles and permissions', 'roles'),
    ('roles:write', 'Create and manage roles', 'roles');

INSERT INTO app_roles (name, description, system) VALUES
    ('ADMIN', 'Administrator role with full access', TRUE),
    ('USER', 'Standard account role', TRUE);

INSERT INTO app_role_permissions (role_id, permission_name)
SELECT r.id, p.name
FROM app_roles r
CROSS JOIN app_permissions p
WHERE r.name = 'ADMIN';

INSERT INTO app_user_roles (user_id, role_id)
SELECT u.id, r.id
FROM app_users u
JOIN app_roles r ON r.name = CASE u.role WHEN 'admin' THEN 'ADMIN' ELSE 'USER' END;
