-- Messages and events written in the same transaction share a timestamp, so order
-- the timeline by an insertion sequence as a tie-breaker.

ALTER TABLE ticket_messages ADD COLUMN seq bigint GENERATED ALWAYS AS IDENTITY;
ALTER TABLE ticket_events   ADD COLUMN seq bigint GENERATED ALWAYS AS IDENTITY;

DROP INDEX ticket_messages_ticket_idx;
DROP INDEX ticket_events_ticket_idx;
CREATE INDEX ticket_messages_ticket_idx ON ticket_messages (ticket_id, created_at, seq);
CREATE INDEX ticket_events_ticket_idx   ON ticket_events (ticket_id, created_at, seq);
