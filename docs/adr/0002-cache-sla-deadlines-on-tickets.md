---
status: accepted
date: 2026-12-24
---

# Cache SLA deadlines on tickets, computed by a pure engine

## Context and problem statement

"Breached" and "at risk" are the most important queues, the dashboard counts them, and the
default sort is "soonest deadline". A deadline depends on the ticket's creation time, its
priority's policy, the weekly business hours in the workspace time zone, holidays, and the
periods the ticket spent waiting on the customer. How should the API answer "which tickets are
breached right now?" quickly and correctly?

## Considered options

1. **Compute deadlines in Rust and cache them on the ticket** (`*_due_at`, `*_at_risk_at`);
   recompute on every write and when settings change.
2. Compute everything on read: load candidate tickets and their pauses, evaluate in Rust, filter
   and paginate in memory.
3. Implement business-time arithmetic in SQL (a calendar table plus window functions).

## Decision outcome

Chosen option: **1, cached instants computed by a pure engine**. The engine
(`domain::calendar` + `domain::sla`) is deterministic and unit-tested, including DST and
holidays. Caching both the deadline *and* the at-risk instant makes every clock state a simple
comparison with "now", so the queues are plain indexed SQL:

```sql
first_responded_at IS NULL AND first_response_due_at <= $now     -- breached
first_responded_at IS NULL AND first_response_at_risk_at <= $now -- at risk (and not breached)
```

A paused clock stores `NULL` as its deadline, unless the target was already used up before the
pause began — then the past deadline is kept, so a ticket can't escape "breached" by being set
to pending.

### Consequences

- Good: queue filters, counts and sorting are cheap and paginate in the database.
- Good: the read path needs no calendar maths except "business minutes left" on the detail page.
- Bad: every input change must trigger a recompute. This is centralised in
  `services::tickets::recompute` (per ticket) and `recompute_all_unclosed` (settings changes),
  and integration tests cover each trigger: replies, status changes, priority changes,
  business hours, holidays, policies and time zone.
- Bad: changing settings re-times every unclosed ticket in one transaction; fine for a small
  team, worth batching for very large backlogs.
- Neutral: completed outcomes (met/missed, minutes used) are recorded once and never recomputed,
  so changing a policy doesn't rewrite history.
