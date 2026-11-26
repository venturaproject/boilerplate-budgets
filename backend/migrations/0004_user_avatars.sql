ALTER TABLE app_users
    ADD COLUMN avatar_content_type TEXT,
    ADD COLUMN avatar_data BYTEA,
    ADD CONSTRAINT app_users_avatar_content_type_check
        CHECK (avatar_content_type IS NULL OR avatar_content_type IN ('image/png', 'image/jpeg', 'image/webp')),
    ADD CONSTRAINT app_users_avatar_data_pair_check
        CHECK ((avatar_content_type IS NULL) = (avatar_data IS NULL));
