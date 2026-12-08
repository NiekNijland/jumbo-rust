//! Europe/Amsterdam without a time zone database: UTC+1, and UTC+2 from 01:00 UTC on the last
//! Sunday of March until 01:00 UTC on the last Sunday of October (the EU rule). Plain calendar
//! arithmetic, so every port computes exactly the same.

use time::{Date, Duration, Month, OffsetDateTime, Time};

const WINTER: i64 = 3600;
const SUMMER: i64 = 7200;

/// The unix instant (01:00 UTC) of the last Sunday of a 31 day month.
fn transition(year: i32, month: Month) -> Option<i64> {
    let last = Date::from_calendar_date(year, month, 31).ok()?;
    let sunday = last - Duration::days(i64::from(last.weekday().number_days_from_sunday()));

    Some(
        sunday
            .with_time(Time::from_hms(1, 0, 0).ok()?)
            .assume_utc()
            .unix_timestamp(),
    )
}

/// The offset from UTC in seconds at a unix instant.
pub(crate) fn offset_at(unix: i64) -> i64 {
    let Ok(utc) = OffsetDateTime::from_unix_timestamp(unix) else {
        return WINTER;
    };
    let year = utc.year();

    match (
        transition(year, Month::March),
        transition(year, Month::October),
    ) {
        (Some(start), Some(end)) if unix >= start && unix < end => SUMMER,
        _ => WINTER,
    }
}

/// The calendar date in Europe/Amsterdam at a unix instant.
pub(crate) fn date_at(unix: i64) -> Date {
    OffsetDateTime::from_unix_timestamp(unix.saturating_add(offset_at(unix)))
        .map_or(Date::MIN, OffsetDateTime::date)
}

/// The first date on or after `date` that falls on an ISO weekday (1 is Monday, 7 is Sunday).
pub(crate) fn next_weekday(date: Date, iso_weekday: u8) -> Date {
    let current = date.weekday().number_from_monday();
    let ahead = (iso_weekday + 7 - current) % 7;

    date.checked_add(Duration::days(i64::from(ahead)))
        .unwrap_or(date)
}

/// The Amsterdam `HH:MM` of a UTC `hour:minute` on a date. The offset is evaluated at that
/// instant, so a time past midnight wraps around and carries no date.
pub(crate) fn local_hour_minute(date: Date, hour: u8, minute: u8) -> String {
    let unix = date.midnight().assume_utc().unix_timestamp()
        + i64::from(hour) * 3600
        + i64::from(minute) * 60;
    let seconds = (unix + offset_at(unix)).rem_euclid(86_400);

    format!("{:02}:{:02}", seconds / 3600, seconds % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, PrimitiveDateTime, Time};

    use super::{SUMMER, WINTER, date_at, local_hour_minute, next_weekday, offset_at};

    fn unix(year: i32, month: Month, day: u8, (hour, minute, second): (u8, u8, u8)) -> i64 {
        PrimitiveDateTime::new(
            Date::from_calendar_date(year, month, day).unwrap(),
            Time::from_hms(hour, minute, second).unwrap(),
        )
        .assume_utc()
        .unix_timestamp()
    }

    fn date(year: i32, month: Month, day: u8) -> Date {
        Date::from_calendar_date(year, month, day).unwrap()
    }

    #[test]
    fn it_switches_around_both_2026_transitions() {
        assert_eq!(offset_at(unix(2026, Month::March, 29, (0, 59, 59))), WINTER);
        assert_eq!(offset_at(unix(2026, Month::March, 29, (1, 0, 0))), SUMMER);
        assert_eq!(
            offset_at(unix(2026, Month::October, 25, (0, 59, 59))),
            SUMMER
        );
        assert_eq!(offset_at(unix(2026, Month::October, 25, (1, 0, 0))), WINTER);
        assert_eq!(
            offset_at(unix(2026, Month::January, 15, (12, 0, 0))),
            WINTER
        );
        assert_eq!(offset_at(unix(2026, Month::July, 15, (12, 0, 0))), SUMMER);
        assert_eq!(
            offset_at(unix(2026, Month::December, 31, (12, 0, 0))),
            WINTER
        );
    }

    #[test]
    fn it_finds_the_last_sundays_of_march_and_october() {
        for (year, march, october) in [
            (2024, 31, 27),
            (2025, 30, 26),
            (2026, 29, 25),
            (2027, 28, 31),
            (2028, 26, 29),
            (2030, 31, 27),
        ] {
            assert_eq!(
                offset_at(unix(year, Month::March, march, (0, 59, 59))),
                WINTER
            );
            assert_eq!(
                offset_at(unix(year, Month::March, march, (1, 0, 0))),
                SUMMER
            );
            assert_eq!(
                offset_at(unix(year, Month::October, october, (0, 59, 59))),
                SUMMER
            );
            assert_eq!(
                offset_at(unix(year, Month::October, october, (1, 0, 0))),
                WINTER
            );
        }
    }

    #[test]
    fn it_evaluates_the_offset_at_the_instant_of_each_local_time() {
        let day = |month, day| date(2026, month, day);

        assert_eq!(local_hour_minute(day(Month::March, 29), 0, 30), "01:30");
        assert_eq!(local_hour_minute(day(Month::March, 29), 1, 0), "03:00");
        assert_eq!(local_hour_minute(day(Month::March, 29), 9, 0), "11:00");
        assert_eq!(local_hour_minute(day(Month::October, 25), 0, 30), "02:30");
        assert_eq!(local_hour_minute(day(Month::October, 25), 1, 0), "02:00");
        assert_eq!(local_hour_minute(day(Month::October, 25), 9, 0), "10:00");
    }

    #[test]
    fn it_converts_in_winter_and_summer_and_wraps_past_midnight() {
        assert_eq!(
            local_hour_minute(date(2026, Month::December, 14), 7, 0),
            "08:00"
        );
        assert_eq!(
            local_hour_minute(date(2026, Month::July, 13), 7, 0),
            "09:00"
        );
        assert_eq!(
            local_hour_minute(date(2026, Month::July, 13), 23, 30),
            "01:30"
        );
        assert_eq!(
            local_hour_minute(date(2026, Month::December, 14), 23, 30),
            "00:30"
        );
        assert_eq!(
            local_hour_minute(date(2026, Month::July, 13), 0, 0),
            "02:00"
        );
    }

    #[test]
    fn the_date_follows_local_midnight() {
        let at = |year, month, day, hour, minute, second| {
            date_at(unix(year, month, day, (hour, minute, second))).to_string()
        };

        assert_eq!(at(2026, Month::December, 7, 22, 59, 59), "2026-12-07");
        assert_eq!(at(2026, Month::December, 7, 23, 0, 0), "2026-12-08");
        assert_eq!(at(2026, Month::June, 30, 21, 59, 59), "2026-06-30");
        assert_eq!(at(2026, Month::June, 30, 22, 0, 0), "2026-07-01");
        assert_eq!(at(2026, Month::December, 31, 23, 0, 0), "2027-01-01");
        assert_eq!(at(2026, Month::March, 28, 22, 30, 0), "2026-03-28");
        assert_eq!(at(2026, Month::December, 8, 23, 30, 0), "2026-12-09");
    }

    #[test]
    fn it_finds_the_next_weekday_on_or_after_a_date() {
        let next = |date: Date, weekday| next_weekday(date, weekday).to_string();

        assert_eq!(next(date(2026, Month::December, 8), 2), "2026-12-08");
        assert_eq!(next(date(2026, Month::December, 8), 1), "2026-12-14");
        assert_eq!(next(date(2026, Month::December, 8), 7), "2026-12-13");
        assert_eq!(next(date(2026, Month::December, 29), 5), "2027-01-01");
        assert_eq!(next(date(2028, Month::February, 26), 2), "2028-02-29");
        assert_eq!(next(date(2026, Month::March, 26), 7), "2026-03-29");
        assert_eq!(next(date(1970, Month::January, 1), 4), "1970-01-01");
    }

    #[test]
    fn it_survives_instants_outside_the_calendar_range() {
        assert_eq!(offset_at(i64::MAX), WINTER);
        assert_eq!(date_at(i64::MAX), Date::MIN);
    }
}
