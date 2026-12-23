-- Customers, tickets and everything that happens on a ticket.

CREATE TABLE customers (
    id         uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    name       text        NOT NULL,
    email      text        NOT NULL,
    company    text,
    notes      text        NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT customers_name_length     CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    CONSTRAINT customers_email_lowercase CHECK (email = lower(email)),
    CONSTRAINT customers_email_shape     CHECK (email LIKE '_%@_%' AND char_length(email) <= 254),
    CONSTRAINT customers_company_length  CHECK (company IS NULL OR char_length(company) <= 120),
    CONSTRAINT customers_notes_length    CHECK (char_length(notes) <= 4000)
);

CREATE UNIQUE INDEX customers_email_key ON customers (email);
CREATE INDEX customers_name_idx ON customers (lower(name));

CREATE TABLE tickets (
    id                              bigint      GENERATED ALWAYS AS IDENTITY (START WITH 1001) PRIMARY KEY,
    subject                         text        NOT NULL,
    status                          text        NOT NULL DEFAULT 'new',
    priority                        text        NOT NULL DEFAULT 'normal',
    channel                         text        NOT NULL DEFAULT 'web',
    customer_id                     uuid        NOT NULL REFERENCES customers (id) ON DELETE RESTRICT,
    assignee_id                     uuid        REFERENCES users (id) ON DELETE SET NULL,
    created_at                      timestamptz NOT NULL DEFAULT now(),
    updated_at                      timestamptz NOT NULL DEFAULT now(),
    -- SLA cache, recomputed by the service layer whenever an input changes.
    first_response_due_at           timestamptz,
    first_response_at_risk_at       timestamptz,
    first_responded_at              timestamptz,
    first_response_breached         boolean,
    first_response_business_minutes integer,
    resolution_due_at               timestamptz,
    resolution_at_risk_at           timestamptz,
    resolved_at                     timestamptz,
    resolution_breached             boolean,
    resolution_business_minutes     integer,
    closed_at                       timestamptz,
    CONSTRAINT tickets_subject_length CHECK (char_length(btrim(subject)) BETWEEN 3 AND 200),
    CONSTRAINT tickets_status_check   CHECK (status IN ('new', 'open', 'pending', 'resolved', 'closed')),
    CONSTRAINT tickets_priority_check CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
    CONSTRAINT tickets_channel_check  CHECK (channel IN ('web', 'email', 'phone')),
    CONSTRAINT tickets_resolved_at_matches_status CHECK ((status IN ('resolved', 'closed')) = (resolved_at IS NOT NULL)),
    CONSTRAINT tickets_closed_at_matches_status   CHECK ((status = 'closed') = (closed_at IS NOT NULL)),
    CONSTRAINT tickets_first_response_complete CHECK (
        (first_responded_at IS NULL) = (first_response_breached IS NULL)
        AND (first_responded_at IS NULL) = (first_response_business_minutes IS NULL)
    ),
    CONSTRAINT tickets_resolution_complete CHECK (
        (resolved_at IS NULL) = (resolution_breached IS NULL)
        AND (resolved_at IS NULL) = (resolution_business_minutes IS NULL)
    ),
    CONSTRAINT tickets_first_response_after_creation CHECK (first_responded_at IS NULL OR first_responded_at >= created_at),
    CONSTRAINT tickets_resolved_after_creation       CHECK (resolved_at IS NULL OR resolved_at >= created_at)
);

CREATE INDEX tickets_status_idx          ON tickets (status, created_at DESC);
CREATE INDEX tickets_assignee_status_idx ON tickets (assignee_id, status);
CREATE INDEX tickets_customer_idx        ON tickets (customer_id, created_at DESC);
CREATE INDEX tickets_resolution_due_idx  ON tickets (resolution_due_at) WHERE resolved_at IS NULL;
CREATE INDEX tickets_first_response_due_idx ON tickets (first_response_due_at) WHERE first_responded_at IS NULL;
CREATE INDEX tickets_resolved_at_idx     ON tickets (resolved_at) WHERE resolved_at IS NOT NULL;

CREATE TABLE ticket_messages (
    id             uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    ticket_id      bigint      NOT NULL REFERENCES tickets (id) ON DELETE CASCADE,
    author_type    text        NOT NULL,
    author_user_id uuid        REFERENCES users (id) ON DELETE SET NULL,
    internal       boolean     NOT NULL DEFAULT false,
    body           text        NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ticket_messages_author_type_check CHECK (author_type IN ('agent', 'customer')),
    CONSTRAINT ticket_messages_body_length CHECK (char_length(btrim(body)) BETWEEN 1 AND 20000),
    CONSTRAINT ticket_messages_notes_are_agents CHECK (NOT internal OR author_type = 'agent'),
    CONSTRAINT ticket_messages_customer_has_no_user CHECK (author_type = 'agent' OR author_user_id IS NULL)
);

CREATE INDEX ticket_messages_ticket_idx ON ticket_messages (ticket_id, created_at);

-- Periods when the resolution clock is stopped (waiting on the customer, or resolved).
CREATE TABLE ticket_pauses (
    id         uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    ticket_id  bigint      NOT NULL REFERENCES tickets (id) ON DELETE CASCADE,
    reason     text        NOT NULL,
    started_at timestamptz NOT NULL,
    ended_at   timestamptz,
    CONSTRAINT ticket_pauses_reason_check CHECK (reason IN ('pending', 'resolved')),
    CONSTRAINT ticket_pauses_order CHECK (ended_at IS NULL OR ended_at >= started_at)
);

-- At most one open pause per ticket.
CREATE UNIQUE INDEX ticket_pauses_one_open_key ON ticket_pauses (ticket_id) WHERE ended_at IS NULL;
CREATE INDEX ticket_pauses_ticket_idx ON ticket_pauses (ticket_id, started_at);

-- Audit trail shown as the ticket's timeline.
CREATE TABLE ticket_events (
    id            uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    ticket_id     bigint      NOT NULL REFERENCES tickets (id) ON DELETE CASCADE,
    actor_user_id uuid        REFERENCES users (id) ON DELETE SET NULL,
    kind          text        NOT NULL,
    from_value    text,
    to_value      text,
    created_at    timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT ticket_events_kind_check CHECK (kind IN ('created', 'status_changed', 'priority_changed', 'assigned', 'subject_changed'))
);

CREATE INDEX ticket_events_ticket_idx ON ticket_events (ticket_id, created_at);

-- Reusable reply snippets ("macros").
CREATE TABLE canned_responses (
    id         uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    title      text        NOT NULL,
    body       text        NOT NULL,
    created_by uuid        REFERENCES users (id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT canned_responses_title_length CHECK (char_length(btrim(title)) BETWEEN 1 AND 100),
    CONSTRAINT canned_responses_body_length  CHECK (char_length(btrim(body)) BETWEEN 1 AND 5000)
);

CREATE UNIQUE INDEX canned_responses_title_key ON canned_responses (lower(title));
