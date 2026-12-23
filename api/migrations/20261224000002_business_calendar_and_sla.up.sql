-- The workspace's business calendar and its SLA policies.

-- Exactly one settings row (id = 1).
CREATE TABLE workspace_settings (
    id              smallint    PRIMARY KEY DEFAULT 1,
    name            text        NOT NULL DEFAULT 'Support',
    timezone        text        NOT NULL DEFAULT 'UTC',
    at_risk_percent smallint    NOT NULL DEFAULT 25,
    auto_close_days smallint    NOT NULL DEFAULT 7,
    updated_at      timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT workspace_settings_singleton CHECK (id = 1),
    CONSTRAINT workspace_settings_name_length CHECK (char_length(btrim(name)) BETWEEN 1 AND 80),
    CONSTRAINT workspace_settings_at_risk_range CHECK (at_risk_percent BETWEEN 5 AND 90),
    CONSTRAINT workspace_settings_auto_close_range CHECK (auto_close_days BETWEEN 1 AND 90)
);

INSERT INTO workspace_settings DEFAULT VALUES;

-- One opening window per weekday; a missing weekday means closed all day.
-- weekday: 0 = Monday ... 6 = Sunday (ISO 8601 minus one).
CREATE TABLE business_hours (
    weekday   smallint PRIMARY KEY,
    opens_at  time     NOT NULL,
    closes_at time     NOT NULL,
    CONSTRAINT business_hours_weekday_range CHECK (weekday BETWEEN 0 AND 6),
    CONSTRAINT business_hours_window_order  CHECK (closes_at > opens_at)
);

INSERT INTO business_hours (weekday, opens_at, closes_at)
SELECT d, time '09:00', time '17:00' FROM generate_series(0, 4) AS d;

-- Whole days on which business-hours SLA clocks do not run.
CREATE TABLE holidays (
    id         uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    day        date        NOT NULL,
    name       text        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT holidays_name_length CHECK (char_length(btrim(name)) BETWEEN 1 AND 80)
);

CREATE UNIQUE INDEX holidays_day_key ON holidays (day);

-- One SLA policy per priority. Targets are minutes of business time
-- (or wall-clock time when business_hours_only is false).
CREATE TABLE sla_policies (
    priority               text        PRIMARY KEY,
    first_response_minutes integer     NOT NULL,
    resolution_minutes     integer     NOT NULL,
    business_hours_only    boolean     NOT NULL DEFAULT true,
    updated_at             timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT sla_policies_priority_check CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
    CONSTRAINT sla_policies_first_response_range CHECK (first_response_minutes BETWEEN 1 AND 129600),
    CONSTRAINT sla_policies_resolution_range CHECK (resolution_minutes BETWEEN 1 AND 259200),
    CONSTRAINT sla_policies_resolution_after_response CHECK (resolution_minutes >= first_response_minutes)
);

INSERT INTO sla_policies (priority, first_response_minutes, resolution_minutes, business_hours_only) VALUES
    ('urgent',   60,  480, false),
    ('high',    120,  960, true),
    ('normal',  480, 2400, true),
    ('low',    1440, 4800, true);
