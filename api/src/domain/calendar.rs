//! The business calendar: when SLA clocks are allowed to run.
//!
//! A calendar is either *always open* (24/7 policies) or a weekly schedule of
//! one opening window per weekday in an IANA time zone, minus whole-day
//! holidays. Everything is converted to UTC windows so the SLA maths never
//! has to think about time zones or daylight-saving changes.

use std::collections::BTreeSet;

use chrono::{
    DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc,
};
use chrono_tz::Tz;

/// How far ahead the calendar will look for open time before giving up.
/// Ten years is far beyond any SLA target the schema allows.
pub const HORIZON_DAYS: i64 = 3660;

/// One opening window in local time, e.g. 09:00–17:00.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayHours {
    pub opens: NaiveTime,
    pub closes: NaiveTime,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CalendarError {
    #[error("unknown time zone {0:?}")]
    UnknownTimeZone(String),
    #[error("closing time must be after opening time")]
    WindowOrder,
    #[error("the calendar has no open hours on any weekday")]
    NeverOpen,
}

#[derive(Debug, Clone)]
pub struct BusinessCalendar {
    kind: Kind,
}

#[derive(Debug, Clone)]
enum Kind {
    AlwaysOpen,
    Weekly {
        tz: Tz,
        /// Indexed by `weekday.num_days_from_monday()`.
        days: [Option<DayHours>; 7],
        holidays: BTreeSet<NaiveDate>,
    },
}

impl BusinessCalendar {
    /// A calendar with no closed time at all (used by 24/7 SLA policies).
    pub fn always_open() -> Self {
        Self {
            kind: Kind::AlwaysOpen,
        }
    }

    /// Builds a weekly calendar. `days` is indexed Monday = 0 … Sunday = 6.
    pub fn weekly(
        timezone: &str,
        days: [Option<DayHours>; 7],
        holidays: impl IntoIterator<Item = NaiveDate>,
    ) -> Result<Self, CalendarError> {
        let tz: Tz = timezone
            .parse()
            .map_err(|_| CalendarError::UnknownTimeZone(timezone.to_owned()))?;
        if days.iter().flatten().any(|d| d.closes <= d.opens) {
            return Err(CalendarError::WindowOrder);
        }
        if days.iter().all(Option::is_none) {
            return Err(CalendarError::NeverOpen);
        }
        Ok(Self {
            kind: Kind::Weekly {
                tz,
                days,
                holidays: holidays.into_iter().collect(),
            },
        })
    }

    pub fn is_always_open(&self) -> bool {
        matches!(self.kind, Kind::AlwaysOpen)
    }

    /// The opening window for one local date, as UTC instants, if the business is open that day.
    pub fn window_on(&self, date: NaiveDate) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
        match &self.kind {
            Kind::AlwaysOpen => {
                let start = Utc.from_utc_datetime(&date.and_time(NaiveTime::MIN));
                Some((start, start + Duration::days(1)))
            }
            Kind::Weekly { tz, days, holidays } => {
                if holidays.contains(&date) {
                    return None;
                }
                let hours = days[date.weekday().num_days_from_monday() as usize]?;
                let opens = resolve_local(tz, date.and_time(hours.opens));
                let closes = resolve_local(tz, date.and_time(hours.closes));
                (closes > opens).then_some((opens, closes))
            }
        }
    }

    /// Open windows (UTC) that end after `from`, in order, clipped so none starts before `from`.
    /// The iterator stops after [`HORIZON_DAYS`].
    pub fn windows_from(
        &self,
        from: DateTime<Utc>,
    ) -> impl Iterator<Item = (DateTime<Utc>, DateTime<Utc>)> + '_ {
        let first_day = match &self.kind {
            Kind::AlwaysOpen => from.date_naive(),
            // Start a day early: a window on the previous local date can still be open in UTC.
            Kind::Weekly { tz, .. } => from.with_timezone(tz).date_naive() - Duration::days(1),
        };
        (0..=HORIZON_DAYS + 1)
            .filter_map(move |offset| self.window_on(first_day + Duration::days(offset)))
            .filter(move |(_, end)| *end > from)
            .map(move |(start, end)| (start.max(from), end))
    }
}

/// Converts a local wall-clock time to UTC. Ambiguous times (clocks going back)
/// take the earlier instant; times that don't exist (clocks going forward) move
/// forward to the first valid minute.
fn resolve_local(tz: &Tz, local: NaiveDateTime) -> DateTime<Utc> {
    let mut candidate = local;
    for _ in 0..=24 * 4 {
        match tz.from_local_datetime(&candidate) {
            LocalResult::Single(t) => return t.with_timezone(&Utc),
            LocalResult::Ambiguous(earliest, _) => return earliest.with_timezone(&Utc),
            LocalResult::None => candidate += Duration::minutes(15),
        }
    }
    // Unreachable for real time zones; fall back to treating the time as UTC.
    Utc.from_utc_datetime(&local)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn nine_to_five() -> [Option<DayHours>; 7] {
        let d = Some(DayHours {
            opens: t(9, 0),
            closes: t(17, 0),
        });
        [d, d, d, d, d, None, None]
    }

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn rejects_unknown_time_zone() {
        let err = BusinessCalendar::weekly("Mars/Olympus", nine_to_five(), []).unwrap_err();
        assert_eq!(err, CalendarError::UnknownTimeZone("Mars/Olympus".into()));
    }

    #[test]
    fn rejects_calendar_that_is_never_open() {
        let err = BusinessCalendar::weekly("UTC", [None; 7], []).unwrap_err();
        assert_eq!(err, CalendarError::NeverOpen);
    }

    #[test]
    fn rejects_inverted_window() {
        let mut days = nine_to_five();
        days[2] = Some(DayHours {
            opens: t(17, 0),
            closes: t(9, 0),
        });
        assert_eq!(
            BusinessCalendar::weekly("UTC", days, []).unwrap_err(),
            CalendarError::WindowOrder
        );
    }

    #[test]
    fn weekday_window_is_converted_to_utc() {
        let cal = BusinessCalendar::weekly("Asia/Kuala_Lumpur", nine_to_five(), []).unwrap();
        // Thursday 24 Dec 2026, 09:00–17:00 in UTC+8.
        let (open, close) = cal
            .window_on(NaiveDate::from_ymd_opt(2026, 12, 24).unwrap())
            .unwrap();
        assert_eq!(open, utc("2026-12-24T01:00:00Z"));
        assert_eq!(close, utc("2026-12-24T09:00:00Z"));
    }

    #[test]
    fn weekends_and_holidays_are_closed() {
        let xmas = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let cal = BusinessCalendar::weekly("UTC", nine_to_five(), [xmas]).unwrap();
        assert!(cal.window_on(xmas).is_none());
        assert!(
            cal.window_on(NaiveDate::from_ymd_opt(2026, 12, 26).unwrap())
                .is_none()
        ); // Saturday
        assert!(
            cal.window_on(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap())
                .is_some()
        ); // Monday
    }

    #[test]
    fn windows_from_clips_the_current_window() {
        let cal = BusinessCalendar::weekly("UTC", nine_to_five(), []).unwrap();
        let mut w = cal.windows_from(utc("2026-12-24T13:30:00Z"));
        assert_eq!(
            w.next().unwrap(),
            (utc("2026-12-24T13:30:00Z"), utc("2026-12-24T17:00:00Z"))
        );
        // Friday next, then straight to Monday.
        assert_eq!(w.next().unwrap().0, utc("2026-12-25T09:00:00Z"));
        assert_eq!(w.next().unwrap().0, utc("2026-12-28T09:00:00Z"));
    }

    #[test]
    fn windows_from_includes_previous_local_day_still_open_in_utc() {
        // Open 18:00–23:00 New York time = 23:00–04:00 UTC the next day.
        let d = Some(DayHours {
            opens: t(18, 0),
            closes: t(23, 0),
        });
        let cal = BusinessCalendar::weekly("America/New_York", [d; 7], []).unwrap();
        let first = cal
            .windows_from(utc("2026-12-24T02:00:00Z"))
            .next()
            .unwrap();
        assert_eq!(
            first,
            (utc("2026-12-24T02:00:00Z"), utc("2026-12-24T04:00:00Z"))
        );
    }

    #[test]
    fn spring_forward_day_is_one_hour_shorter() {
        // Europe/London springs forward on Sunday 28 March 2027 at 01:00.
        let d = Some(DayHours {
            opens: t(0, 0),
            closes: t(23, 0),
        });
        let cal = BusinessCalendar::weekly("Europe/London", [d; 7], []).unwrap();
        let (o, c) = cal
            .window_on(NaiveDate::from_ymd_opt(2027, 3, 28).unwrap())
            .unwrap();
        assert_eq!(c - o, Duration::hours(22));
    }

    #[test]
    fn nonexistent_opening_time_moves_forward() {
        // 01:30 doesn't exist in London on 28 March 2027; it becomes 02:00 BST = 01:00 UTC.
        let d = Some(DayHours {
            opens: t(1, 30),
            closes: t(5, 0),
        });
        let cal = BusinessCalendar::weekly("Europe/London", [d; 7], []).unwrap();
        let (o, _) = cal
            .window_on(NaiveDate::from_ymd_opt(2027, 3, 28).unwrap())
            .unwrap();
        assert_eq!(o, utc("2027-03-28T01:00:00Z"));
    }

    #[test]
    fn fall_back_ambiguous_time_takes_earlier_instant() {
        // 01:30 happens twice in London on 31 October 2027; take the BST one (00:30 UTC).
        let d = Some(DayHours {
            opens: t(1, 30),
            closes: t(5, 0),
        });
        let cal = BusinessCalendar::weekly("Europe/London", [d; 7], []).unwrap();
        let (o, c) = cal
            .window_on(NaiveDate::from_ymd_opt(2027, 10, 31).unwrap())
            .unwrap();
        assert_eq!(o, utc("2027-10-31T00:30:00Z"));
        assert_eq!(c, utc("2027-10-31T05:00:00Z"));
    }

    #[test]
    fn always_open_has_continuous_windows() {
        let cal = BusinessCalendar::always_open();
        let mut w = cal.windows_from(utc("2026-12-24T22:15:00Z"));
        let a = w.next().unwrap();
        let b = w.next().unwrap();
        assert_eq!(
            a,
            (utc("2026-12-24T22:15:00Z"), utc("2026-12-25T00:00:00Z"))
        );
        assert_eq!(b.0, a.1);
    }
}
