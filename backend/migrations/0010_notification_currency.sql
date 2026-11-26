CREATE OR REPLACE FUNCTION notify_workspace_entity_change() RETURNS TRIGGER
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
                'currency', COALESCE(
                    entity -> 'currency',
                    (SELECT to_jsonb(a.currency)
                     FROM financial_accounts a
                     WHERE a.id = (entity ->> 'account_id')::uuid)
                ),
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
