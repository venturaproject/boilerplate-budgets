CREATE TABLE notifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    recipient_user_id UUID NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    workspace_id UUID REFERENCES workspaces(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id UUID NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at TIMESTAMPTZ
);

CREATE INDEX notifications_recipient_created_idx
    ON notifications (recipient_user_id, created_at DESC);

CREATE FUNCTION notify_workspace_entity_change() RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    entity JSONB;
    previous JSONB;
    target_workspace_id UUID;
    entity_uuid UUID;
    event_name TEXT;
    member RECORD;
BEGIN
    entity := CASE WHEN TG_OP = 'DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END;
    previous := CASE WHEN TG_OP = 'INSERT' THEN '{}'::jsonb ELSE to_jsonb(OLD) END;
    target_workspace_id := (entity ->> 'workspace_id')::uuid;
    entity_uuid := (entity ->> 'id')::uuid;

    IF TG_OP = 'INSERT' THEN
        event_name := TG_ARGV[0] || '.created';
    ELSIF TG_OP = 'DELETE' THEN
        event_name := TG_ARGV[0] || '.deleted';
    ELSIF entity ? 'archived_at' AND previous -> 'archived_at' IS DISTINCT FROM entity -> 'archived_at' THEN
        event_name := TG_ARGV[0] || CASE WHEN entity -> 'archived_at' = 'null'::jsonb THEN '.restored' ELSE '.archived' END;
    ELSIF TG_ARGV[0] = 'recurring' AND previous -> 'next_due_on' IS DISTINCT FROM entity -> 'next_due_on' THEN
        event_name := 'recurring.occurrence_processed';
    ELSE
        event_name := TG_ARGV[0] || '.updated';
    END IF;

    FOR member IN
        SELECT user_id
        FROM workspace_memberships
        WHERE workspace_id = target_workspace_id
    LOOP
        INSERT INTO notifications (
            recipient_user_id, workspace_id, event_type, entity_type, entity_id, payload
        )
        VALUES (
            member.user_id,
            target_workspace_id,
            event_name,
            TG_ARGV[0],
            entity_uuid,
            jsonb_strip_nulls(jsonb_build_object(
                'name', entity -> 'name',
                'note', entity -> 'note',
                'kind', entity -> 'kind',
                'amount_minor', entity -> 'amount_minor',
                'currency', entity -> 'currency',
                'occurred_on', entity -> 'occurred_on',
                'next_due_on', entity -> 'next_due_on'
            ))
        );
    END LOOP;

    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER budget_categories_notification
AFTER INSERT OR UPDATE OR DELETE ON budget_categories
FOR EACH ROW EXECUTE FUNCTION notify_workspace_entity_change('category');

CREATE TRIGGER financial_accounts_notification
AFTER INSERT OR UPDATE OR DELETE ON financial_accounts
FOR EACH ROW EXECUTE FUNCTION notify_workspace_entity_change('financial_account');

CREATE TRIGGER transactions_notification
AFTER INSERT OR UPDATE OR DELETE ON transactions
FOR EACH ROW EXECUTE FUNCTION notify_workspace_entity_change('transaction');

CREATE TRIGGER recurring_transactions_notification
AFTER INSERT OR UPDATE OR DELETE ON recurring_transactions
FOR EACH ROW EXECUTE FUNCTION notify_workspace_entity_change('recurring');

CREATE FUNCTION notify_user_account_change() RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    event_name TEXT;
BEGIN
    IF TG_OP = 'INSERT' THEN
        event_name := 'user.created';
    ELSIF OLD.active IS DISTINCT FROM NEW.active THEN
        event_name := CASE WHEN NEW.active THEN 'user.activated' ELSE 'user.deactivated' END;
    ELSE
        RETURN NEW;
    END IF;

    INSERT INTO notifications (recipient_user_id, event_type, entity_type, entity_id, payload)
    VALUES (
        NEW.id,
        event_name,
        'user',
        NEW.id,
        jsonb_build_object('name', NEW.display_name)
    );

    RETURN NEW;
END;
$$;

CREATE TRIGGER app_users_notification
AFTER INSERT OR UPDATE OF active ON app_users
FOR EACH ROW EXECUTE FUNCTION notify_user_account_change();
