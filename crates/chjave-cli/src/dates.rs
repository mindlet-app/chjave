//! Saying when something happened, the way a person would.
//!
//! The core gives dates as seconds since 1970. A list reads better with
//! "2 min ago", "yesterday" or "Nov 12" than with a full date. JSON gets
//! the full date in the ISO 8601 form, with the local offset.
//!
//! The `jiff` crate turns seconds into a local date. It reads the time
//! zone rules of the system, so daylight saving time is right.

use chjave_core::clock;
use jiff::Timestamp;
use jiff::ZonedDateTime;
use jiff::tz::TimeZone;

use crate::messages::Messages;

/// "Now", and the time zone of the person.
#[derive(Debug, Clone)]
pub struct Clock {
    now: u64,
    zone: TimeZone,
}

impl Clock {
    pub fn system() -> Self {
        Self {
            now: clock::now(),
            zone: TimeZone::system(),
        }
    }

    /// A clock stopped at a chosen instant, for the tests.
    #[cfg(test)]
    pub fn stopped(now: u64, zone: TimeZone) -> Self {
        Self { now, zone }
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    /// How long ago, in a few characters: "just now", "2 min ago",
    /// "1 h ago", "yesterday", "Monday", "Nov 12", "Nov 12, 2025".
    pub fn ago(&self, m: &Messages, then: u64) -> String {
        let seconds = self.now.saturating_sub(then);
        let days = self.days_between(then);
        if seconds < 60 {
            m.just_now()
        } else if seconds < 3600 {
            m.minutes_ago(seconds / 60)
        } else if days == 0 || seconds < 6 * 3600 {
            // Something done at 23:00 is not "yesterday" at 01:00.
            m.hours_ago(seconds / 3600)
        } else if days == 1 {
            m.yesterday()
        } else if days < 7 {
            m.weekday(self.local(then).weekday().to_monday_zero_offset())
        } else {
            self.date(m, then)
        }
    }

    /// A day and an hour: "today 13:02", "yesterday 18:42", "Nov 12 09:14".
    pub fn moment(&self, m: &Messages, then: u64) -> String {
        let local = self.local(then);
        let hour = format!("{:02}:{:02}", local.hour(), local.minute());
        match self.days_between(then) {
            0 => format!("{} {hour}", m.today()),
            1 => format!("{} {hour}", m.yesterday()),
            _ => format!("{} {hour}", self.date(m, then)),
        }
    }

    /// A day, with its year only when it is not this year.
    pub fn date(&self, m: &Messages, then: u64) -> String {
        let local = self.local(then);
        let this_year = self.local(self.now).year() == local.year();
        m.date(
            local.day(),
            local.month(),
            (!this_year).then_some(local.year()),
        )
    }

    /// A day with its year, always: "Nov 12, 2026".
    pub fn full_date(&self, m: &Messages, then: u64) -> String {
        let local = self.local(then);
        m.date(local.day(), local.month(), Some(local.year()))
    }

    /// ISO 8601 with the local offset, for programs:
    /// "2026-11-12T09:14:00+01:00".
    pub fn iso(&self, then: u64) -> String {
        self.local(then)
            .strftime("%Y-%m-%dT%H:%M:%S%:z")
            .to_string()
    }

    fn local(&self, unix: u64) -> ZonedDateTime {
        let seconds = i64::try_from(unix).unwrap_or(0);
        Timestamp::from_second(seconds)
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned_datetime(self.zone.clone())
    }

    /// How many midnights passed between `then` and now, in local time.
    fn days_between(&self, then: u64) -> i64 {
        day_number(&self.local(self.now)) - day_number(&self.local(then))
    }
}

/// The number of a day, counted from a fixed origin, so that two days can
/// be subtracted. This is the classic "days from civil" calculation.
fn day_number(date: &ZonedDateTime) -> i64 {
    let (year, month, day) = (
        i64::from(date.year()),
        i64::from(date.month()),
        i64::from(date.day()),
    );
    // Count years from March, so that the leap day is the last of the year.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    /// Thursday 12 November 2026, 14:00 in Paris (13:00 UTC).
    const NOW: u64 = 1_794_488_400;
    const MINUTE: u64 = 60;
    const HOUR: u64 = 3600;
    const DAY: u64 = 86_400;

    fn clock() -> Clock {
        Clock::stopped(NOW, TimeZone::get("Europe/Paris").unwrap())
    }

    #[test]
    fn says_how_long_ago_in_french() {
        let m = Messages::new(Lang::Fr);
        let ago = |then| clock().ago(&m, then);
        assert_eq!(ago(NOW - 10), "à l'instant");
        assert_eq!(ago(NOW - 2 * MINUTE), "il y a 2 min");
        assert_eq!(ago(NOW - HOUR), "il y a 1 h");
        assert_eq!(ago(NOW - DAY), "hier");
        assert_eq!(ago(NOW - 3 * DAY), "lundi");
        assert_eq!(ago(NOW - 15 * DAY), "28 oct.");
        assert_eq!(ago(NOW - 400 * DAY), "8 oct. 2025");
    }

    #[test]
    fn says_how_long_ago_in_english() {
        let m = Messages::new(Lang::En);
        let ago = |then| clock().ago(&m, then);
        assert_eq!(ago(NOW - 2 * MINUTE), "2 min ago");
        assert_eq!(ago(NOW - DAY), "yesterday");
        assert_eq!(ago(NOW - 3 * DAY), "Monday");
        assert_eq!(ago(NOW - 15 * DAY), "Oct 28");
        assert_eq!(ago(NOW - 400 * DAY), "Oct 8, 2025");
    }

    #[test]
    fn two_hours_ago_across_midnight_is_not_yesterday() {
        let m = Messages::new(Lang::En);
        // 01:00 in Paris; the entry was used at 23:00 the day before.
        let one_in_the_morning = Clock::stopped(NOW - 13 * HOUR, clock().zone);
        assert_eq!(one_in_the_morning.ago(&m, NOW - 15 * HOUR), "2 h ago");
    }

    #[test]
    fn gives_a_day_and_an_hour() {
        let m = Messages::new(Lang::Fr);
        assert_eq!(clock().moment(&m, NOW - 58 * MINUTE), "aujourd'hui 13:02");
        assert_eq!(clock().moment(&m, NOW - DAY), "hier 14:00");
        assert_eq!(clock().moment(&m, NOW - 15 * DAY), "28 oct. 14:00");
        assert_eq!(clock().full_date(&m, NOW), "12 nov. 2026");
    }

    #[test]
    fn writes_iso_dates_with_the_local_offset() {
        assert_eq!(clock().iso(NOW), "2026-11-12T14:00:00+01:00");
    }
}
