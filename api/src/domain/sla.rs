//! SLA clock maths: deadlines and elapsed time measured in business time,
//! with pause intervals (waiting on the customer, or resolved) cut out.
//!
//! All functions are pure: the service layer loads the calendar, the policy
//! and the ticket's pauses, calls these, and caches the results on the ticket.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use super::calendar::BusinessCalendar;

/// A period during which a clock is stopped. `end == None` means "still paused".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause {
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,
}

/// Sorts and merges overlapping pauses so the sweep below can walk them once.
fn normalise(pauses: &[Pause]) -> Vec<Pause> {
    let mut sorted: Vec<Pause> = pauses.to_vec();
    sorted.sort_by_key(|p| p.start);
    let mut merged: Vec<Pause> = Vec::with_capacity(sorted.len());
    for p in sorted {
        if let Some(last) = merged.last_mut() {
            match last.end {
                None => continue, // an open pause swallows everything after it
                Some(end) if p.start <= end => {
                    last.end = match p.end {
                        None => None,
                        Some(e) => Some(e.max(end)),
                    };
                    continue;
                }
                _ => {}
            }
        }
        merged.push(p);
    }
    merged
}

/// The parts of `[start, end)` not covered by any pause. `pauses` must be normalised.
fn subtract(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    pauses: &[Pause],
) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    let mut out = Vec::new();
    let mut cursor = start;
    for p in pauses {
        if cursor >= end {
            break;
        }
        let p_end = p.end.unwrap_or(DateTime::<Utc>::MAX_UTC);
        if p_end <= cursor || p.start >= end {
            continue;
        }
        if p.start > cursor {
            out.push((cursor, p.start));
        }
        cursor = cursor.max(p_end);
    }
    if cursor < end {
        out.push((cursor, end));
    }
    out
}

/// The instant at which `target` of running time has elapsed since `start`.
///
/// Returns `None` when the clock is stopped by an open pause before the target
/// is reached (the deadline is unknown until the pause ends), or when the
/// calendar has no open time within its horizon.
pub fn deadline(
    calendar: &BusinessCalendar,
    start: DateTime<Utc>,
    target: Duration,
    pauses: &[Pause],
) -> Option<DateTime<Utc>> {
    let pauses = normalise(pauses);
    let open_pause_start = pauses.iter().find(|p| p.end.is_none()).map(|p| p.start);
    let mut remaining = target;
    if remaining <= Duration::zero() {
        return Some(start);
    }
    for (ws, we) in calendar.windows_from(start) {
        if let Some(ps) = open_pause_start
            && ws >= ps
        {
            return None;
        }
        for (a, b) in subtract(ws, we, &pauses) {
            let len = b - a;
            if len >= remaining {
                return Some(a + remaining);
            }
            remaining -= len;
        }
    }
    None
}

/// Running time between `start` and `end` (business time minus pauses).
pub fn elapsed(
    calendar: &BusinessCalendar,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    pauses: &[Pause],
) -> Duration {
    if end <= start {
        return Duration::zero();
    }
    let pauses = normalise(pauses);
    let mut total = Duration::zero();
    for (ws, we) in calendar.windows_from(start) {
        if ws >= end {
            break;
        }
        for (a, b) in subtract(ws, we.min(end), &pauses) {
            total += b - a;
        }
    }
    total
}

/// How a single SLA target (first response or resolution) currently stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ClockState {
    /// Running, with more than the at-risk share of the target left.
    OnTrack,
    /// Running, with the at-risk share of the target or less left.
    AtRisk,
    /// Not finished and past its deadline.
    Breached,
    /// Stopped by a pause before its deadline.
    Paused,
    /// Finished within the target.
    Met,
    /// Finished, but after the deadline.
    Missed,
}

impl ClockState {
    pub fn is_finished(self) -> bool {
        matches!(self, ClockState::Met | ClockState::Missed)
    }
}

/// The cached SLA fields for one clock, as stored on the ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachedClock {
    pub due_at: Option<DateTime<Utc>>,
    pub at_risk_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub breached: Option<bool>,
}

/// Computes the cached deadline and at-risk instants for a clock that started at `start`.
///
/// `at_risk_percent` is the share of the target that, once it is all that is
/// left, flags the ticket as at risk (e.g. 25 → at risk with a quarter left).
pub fn schedule(
    calendar: &BusinessCalendar,
    start: DateTime<Utc>,
    target_minutes: i64,
    at_risk_percent: i64,
    pauses: &[Pause],
) -> (Option<DateTime<Utc>>, Option<DateTime<Utc>>) {
    let target = Duration::minutes(target_minutes);
    let warn_after = Duration::seconds(target.num_seconds() * (100 - at_risk_percent) / 100);
    (
        deadline(calendar, start, target, pauses),
        deadline(calendar, start, warn_after, pauses),
    )
}

/// Derives the state of a clock from its cached fields at time `now`.
pub fn state(clock: &CachedClock, now: DateTime<Utc>) -> ClockState {
    if clock.completed_at.is_some() {
        return if clock.breached == Some(true) {
            ClockState::Missed
        } else {
            ClockState::Met
        };
    }
    match clock.due_at {
        None => ClockState::Paused,
        Some(due) if due <= now => ClockState::Breached,
        Some(_) => match clock.at_risk_at {
            Some(warn) if warn <= now => ClockState::AtRisk,
            _ => ClockState::OnTrack,
        },
    }
}

/// Outcome of finishing a clock at `completed_at`: whether it breached, and the running minutes used.
pub fn complete(
    calendar: &BusinessCalendar,
    start: DateTime<Utc>,
    completed_at: DateTime<Utc>,
    target_minutes: i64,
    pauses: &[Pause],
) -> (bool, i64) {
    let used = elapsed(calendar, start, completed_at, pauses);
    // Round to whole minutes, but a clock finished even one second late is late.
    let breached = used > Duration::minutes(target_minutes);
    (breached, (used.num_seconds() + 59) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::calendar::DayHours;
    use chrono::{NaiveDate, NaiveTime};

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn office() -> BusinessCalendar {
        let d = Some(DayHours {
            opens: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            closes: NaiveTime::from_hms_opt(17, 0, 0).unwrap(),
        });
        BusinessCalendar::weekly("UTC", [d, d, d, d, d, None, None], []).unwrap()
    }

    #[test]
    fn deadline_within_the_same_day() {
        let d = deadline(
            &office(),
            utc("2026-12-22T10:00:00Z"),
            Duration::hours(2),
            &[],
        );
        assert_eq!(d, Some(utc("2026-12-22T12:00:00Z")));
    }

    #[test]
    fn deadline_rolls_over_the_night() {
        // Tuesday 16:00 + 2 business hours = Wednesday 10:00.
        let d = deadline(
            &office(),
            utc("2026-12-22T16:00:00Z"),
            Duration::hours(2),
            &[],
        );
        assert_eq!(d, Some(utc("2026-12-23T10:00:00Z")));
    }

    #[test]
    fn deadline_skips_the_weekend() {
        // Friday 16:00 + 4h = Monday 12:00.
        let d = deadline(
            &office(),
            utc("2026-12-25T16:00:00Z"),
            Duration::hours(4),
            &[],
        );
        assert_eq!(d, Some(utc("2026-12-28T12:00:00Z")));
    }

    #[test]
    fn ticket_created_out_of_hours_starts_at_next_opening() {
        // Saturday 03:00 + 1h = Monday 10:00.
        let d = deadline(
            &office(),
            utc("2026-12-26T03:00:00Z"),
            Duration::hours(1),
            &[],
        );
        assert_eq!(d, Some(utc("2026-12-28T10:00:00Z")));
    }

    #[test]
    fn deadline_skips_holidays() {
        let d = Some(DayHours {
            opens: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            closes: NaiveTime::from_hms_opt(17, 0, 0).unwrap(),
        });
        let boxing_day_observed = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let cal =
            BusinessCalendar::weekly("UTC", [d, d, d, d, d, None, None], [boxing_day_observed])
                .unwrap();
        let due = deadline(&cal, utc("2026-12-25T16:00:00Z"), Duration::hours(4), &[]);
        assert_eq!(due, Some(utc("2026-12-29T12:00:00Z")));
    }

    #[test]
    fn closed_pause_pushes_the_deadline_back() {
        let pauses = [Pause {
            start: utc("2026-12-22T11:00:00Z"),
            end: Some(utc("2026-12-22T14:00:00Z")),
        }];
        let d = deadline(
            &office(),
            utc("2026-12-22T10:00:00Z"),
            Duration::hours(2),
            &pauses,
        );
        assert_eq!(d, Some(utc("2026-12-22T15:00:00Z")));
    }

    #[test]
    fn open_pause_before_the_deadline_stops_the_clock() {
        let pauses = [Pause {
            start: utc("2026-12-22T11:00:00Z"),
            end: None,
        }];
        let d = deadline(
            &office(),
            utc("2026-12-22T10:00:00Z"),
            Duration::hours(2),
            &pauses,
        );
        assert_eq!(d, None);
    }

    #[test]
    fn open_pause_after_the_deadline_keeps_the_breach() {
        let pauses = [Pause {
            start: utc("2026-12-22T15:00:00Z"),
            end: None,
        }];
        let d = deadline(
            &office(),
            utc("2026-12-22T10:00:00Z"),
            Duration::hours(2),
            &pauses,
        );
        assert_eq!(d, Some(utc("2026-12-22T12:00:00Z")));
    }

    #[test]
    fn open_pause_that_starts_overnight_stops_the_clock() {
        // Paused Tuesday 20:00 (closed time) with 1 business hour still to run.
        let pauses = [Pause {
            start: utc("2026-12-22T20:00:00Z"),
            end: None,
        }];
        let d = deadline(
            &office(),
            utc("2026-12-22T16:00:00Z"),
            Duration::hours(2),
            &pauses,
        );
        assert_eq!(d, None);
    }

    #[test]
    fn overlapping_pauses_are_merged() {
        let pauses = [
            Pause {
                start: utc("2026-12-22T12:00:00Z"),
                end: Some(utc("2026-12-22T14:00:00Z")),
            },
            Pause {
                start: utc("2026-12-22T11:00:00Z"),
                end: Some(utc("2026-12-22T13:00:00Z")),
            },
        ];
        let e = elapsed(
            &office(),
            utc("2026-12-22T09:00:00Z"),
            utc("2026-12-22T17:00:00Z"),
            &pauses,
        );
        assert_eq!(e, Duration::hours(5));
    }

    #[test]
    fn elapsed_counts_only_business_time() {
        // Friday 15:00 → Monday 11:00 = 2h + 2h.
        let e = elapsed(
            &office(),
            utc("2026-12-25T15:00:00Z"),
            utc("2026-12-28T11:00:00Z"),
            &[],
        );
        assert_eq!(e, Duration::hours(4));
    }

    #[test]
    fn elapsed_is_zero_for_reversed_range() {
        let e = elapsed(
            &office(),
            utc("2026-12-25T15:00:00Z"),
            utc("2026-12-25T14:00:00Z"),
            &[],
        );
        assert_eq!(e, Duration::zero());
    }

    #[test]
    fn always_open_calendar_counts_wall_clock_time() {
        let cal = BusinessCalendar::always_open();
        let d = deadline(
            &cal,
            utc("2026-12-26T23:30:00Z"),
            Duration::minutes(60),
            &[],
        );
        assert_eq!(d, Some(utc("2026-12-27T00:30:00Z")));
    }

    #[test]
    fn schedule_sets_at_risk_before_deadline() {
        // 4h target, at risk with 25% (1h) left.
        let (due, warn) = schedule(&office(), utc("2026-12-22T09:00:00Z"), 240, 25, &[]);
        assert_eq!(due, Some(utc("2026-12-22T13:00:00Z")));
        assert_eq!(warn, Some(utc("2026-12-22T12:00:00Z")));
    }

    #[test]
    fn state_follows_the_cached_instants() {
        let clock = CachedClock {
            due_at: Some(utc("2026-12-22T13:00:00Z")),
            at_risk_at: Some(utc("2026-12-22T12:00:00Z")),
            completed_at: None,
            breached: None,
        };
        assert_eq!(
            state(&clock, utc("2026-12-22T11:00:00Z")),
            ClockState::OnTrack
        );
        assert_eq!(
            state(&clock, utc("2026-12-22T12:30:00Z")),
            ClockState::AtRisk
        );
        assert_eq!(
            state(&clock, utc("2026-12-22T13:00:00Z")),
            ClockState::Breached
        );
        let paused = CachedClock {
            due_at: None,
            at_risk_at: None,
            ..clock
        };
        assert_eq!(
            state(&paused, utc("2026-12-22T11:00:00Z")),
            ClockState::Paused
        );
        let done = CachedClock {
            completed_at: Some(utc("2026-12-22T12:00:00Z")),
            breached: Some(false),
            ..clock
        };
        assert_eq!(state(&done, utc("2026-12-23T00:00:00Z")), ClockState::Met);
        let late = CachedClock {
            breached: Some(true),
            ..done
        };
        assert_eq!(
            state(&late, utc("2026-12-23T00:00:00Z")),
            ClockState::Missed
        );
    }

    #[test]
    fn complete_rounds_minutes_up_and_detects_late_finish() {
        let (breached, minutes) = complete(
            &office(),
            utc("2026-12-22T09:00:00Z"),
            utc("2026-12-22T10:00:30Z"),
            60,
            &[],
        );
        assert!(breached);
        assert_eq!(minutes, 61);
        let (breached, minutes) = complete(
            &office(),
            utc("2026-12-22T09:00:00Z"),
            utc("2026-12-22T10:00:00Z"),
            60,
            &[],
        );
        assert!(!breached);
        assert_eq!(minutes, 60);
    }

    #[test]
    fn complete_ignores_paused_time() {
        let pauses = [Pause {
            start: utc("2026-12-22T10:00:00Z"),
            end: Some(utc("2026-12-23T10:00:00Z")),
        }];
        let (breached, minutes) = complete(
            &office(),
            utc("2026-12-22T09:00:00Z"),
            utc("2026-12-23T11:00:00Z"),
            180,
            &pauses,
        );
        assert!(!breached);
        assert_eq!(minutes, 120);
    }
}
