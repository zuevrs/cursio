//! What the clock and the CPU are asked in one place, so that the rest of the code does not say `localtime_r` or `clock_gettime` by itself:
//! how far the clock of this computer is from UTC at a moment (`utc_offset`), and the CPU time that a thread has used (`thread_cpu_ms`).
//!
//! On a Unix both are the C library's own calls, written as they were where they stood before. A Windows C runtime has no `tm_gmtoff`
//! in its `tm`, so the offset there is what `localtime_s` says the wall clock reads at the moment, less the moment itself (`wall_less_instant`),
//! and the CPU time of a thread is the kernel's own count of it (`GetThreadTimes`).

use std::time::{SystemTime, UNIX_EPOCH};

/// How many seconds the clock of this computer is ahead of UTC at a moment.
// A `long` is an `i64` where this is built, and the conversion is for the places where it is less.
#[cfg(unix)]
#[allow(clippy::useless_conversion)]
pub fn utc_offset(at: SystemTime) -> i64 {
    // The type of the call is left to it (`as _`): `time_t` is named by the C library, and on musl its name is one that is going to change.
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as _;
    // SAFETY: a plain call of the C library, which writes to memory of ours.
    unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut local).is_null() { 0 } else { i64::from(local.tm_gmtoff) }
    }
}

/// How many seconds the clock of this computer is ahead of UTC at a moment. The C runtime of Windows says what the wall clock reads at the
/// moment, in the zone of the computer and with its summer time, and the difference to the moment is the offset. A moment before 1970 is
/// asked as 1970 itself, as it is on a Unix, and one that the runtime cannot place (past the year 3000) is 0, as a Unix has it when its
/// call fails.
#[cfg(windows)]
pub fn utc_offset(at: SystemTime) -> i64 {
    let secs = at.duration_since(UNIX_EPOCH).map(|after| after.as_secs()).unwrap_or(0) as i64;
    let asked = secs as libc::time_t;
    // SAFETY: a plain call of the C runtime, which writes to memory of ours.
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_s(&mut local, &asked) != 0 {
            return 0;
        }
        local
    };
    wall_less_instant(
        secs,
        (i64::from(local.tm_year) + 1900, i64::from(local.tm_mon) + 1, i64::from(local.tm_mday)),
        (i64::from(local.tm_hour), i64::from(local.tm_min), i64::from(local.tm_sec)),
    )
}

/// How far a wall clock is ahead of UTC, when at the instant `secs` (seconds since 1970-01-01 00:00 UTC) it reads this date and this time of
/// day: the reading counted in seconds from 1970 as if it were UTC, less the instant.
#[cfg(any(windows, test))]
fn wall_less_instant(secs: i64, (year, month, day): (i64, i64, i64), (hour, minute, second): (i64, i64, i64)) -> i64 {
    crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600 + minute * 60 + second - secs
}

/// The zones of Windows as the database of the world calls them: the name of the key that Windows keeps a zone under (`TimeZoneKeyName`), and the
/// name of the place that the zone is for, as the Unicode CLDR file `windowsZones.xml` gives it for the world (territory `001`): one place for each
/// zone, the one a person would name the zone by. The names are spelt as that file spells them, which is not always the newest spelling in the
/// database (`Asia/Calcutta`, `America/Buenos_Aires`), so that this can be set side by side with the file. A Windows keeps no time zone files, and
/// this is how a zone of it gets the name that `zone.rs` and a person know it by.
#[cfg(any(windows, test))]
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("AUS Central Standard Time", "Australia/Darwin"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("Afghanistan Standard Time", "Asia/Kabul"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Aleutian Standard Time", "America/Adak"),
    ("Altai Standard Time", "Asia/Barnaul"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Arabic Standard Time", "Asia/Baghdad"),
    ("Argentina Standard Time", "America/Buenos_Aires"),
    ("Astrakhan Standard Time", "Europe/Astrakhan"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Aus Central W. Standard Time", "Australia/Eucla"),
    ("Azerbaijan Standard Time", "Asia/Baku"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("Bahia Standard Time", "America/Bahia"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Belarus Standard Time", "Europe/Minsk"),
    ("Bougainville Standard Time", "Pacific/Bougainville"),
    ("Canada Central Standard Time", "America/Regina"),
    ("Cape Verde Standard Time", "Atlantic/Cape_Verde"),
    ("Caucasus Standard Time", "Asia/Yerevan"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Asia Standard Time", "Asia/Almaty"),
    ("Central Brazilian Standard Time", "America/Cuiaba"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Central Pacific Standard Time", "Pacific/Guadalcanal"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("Chatham Islands Standard Time", "Pacific/Chatham"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Cuba Standard Time", "America/Havana"),
    ("Dateline Standard Time", "Etc/GMT+12"),
    ("E. Africa Standard Time", "Africa/Nairobi"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Easter Island Standard Time", "Pacific/Easter"),
    ("Eastern Standard Time", "America/New_York"),
    ("Eastern Standard Time (Mexico)", "America/Cancun"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Fiji Standard Time", "Pacific/Fiji"),
    ("GMT Standard Time", "Europe/London"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Georgian Standard Time", "Asia/Tbilisi"),
    ("Greenland Standard Time", "America/Godthab"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Haiti Standard Time", "America/Port-au-Prince"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("India Standard Time", "Asia/Calcutta"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Jordan Standard Time", "Asia/Amman"),
    ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Libya Standard Time", "Africa/Tripoli"),
    ("Line Islands Standard Time", "Pacific/Kiritimati"),
    ("Lord Howe Standard Time", "Australia/Lord_Howe"),
    ("Magadan Standard Time", "Asia/Magadan"),
    ("Magallanes Standard Time", "America/Punta_Arenas"),
    ("Marquesas Standard Time", "Pacific/Marquesas"),
    ("Mauritius Standard Time", "Indian/Mauritius"),
    ("Mid-Atlantic Standard Time", "Etc/GMT+2"),
    ("Middle East Standard Time", "Asia/Beirut"),
    ("Montevideo Standard Time", "America/Montevideo"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("Mountain Standard Time", "America/Denver"),
    ("Mountain Standard Time (Mexico)", "America/Mazatlan"),
    ("Myanmar Standard Time", "Asia/Rangoon"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("Namibia Standard Time", "Africa/Windhoek"),
    ("Nepal Standard Time", "Asia/Katmandu"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("Norfolk Standard Time", "Pacific/Norfolk"),
    ("North Asia East Standard Time", "Asia/Irkutsk"),
    ("North Asia Standard Time", "Asia/Krasnoyarsk"),
    ("North Korea Standard Time", "Asia/Pyongyang"),
    ("Omsk Standard Time", "Asia/Omsk"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Pacific Standard Time (Mexico)", "America/Tijuana"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("Paraguay Standard Time", "America/Asuncion"),
    ("Qyzylorda Standard Time", "Asia/Qyzylorda"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Russia Time Zone 10", "Asia/Srednekolymsk"),
    ("Russia Time Zone 11", "Asia/Kamchatka"),
    ("Russia Time Zone 3", "Europe/Samara"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("SA Western Standard Time", "America/La_Paz"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Saint Pierre Standard Time", "America/Miquelon"),
    ("Sakhalin Standard Time", "Asia/Sakhalin"),
    ("Samoa Standard Time", "Pacific/Apia"),
    ("Sao Tome Standard Time", "Africa/Sao_Tome"),
    ("Saratov Standard Time", "Europe/Saratov"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("South Sudan Standard Time", "Africa/Juba"),
    ("Sri Lanka Standard Time", "Asia/Colombo"),
    ("Sudan Standard Time", "Africa/Khartoum"),
    ("Syria Standard Time", "Asia/Damascus"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("Tasmania Standard Time", "Australia/Hobart"),
    ("Tocantins Standard Time", "America/Araguaina"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Tomsk Standard Time", "Asia/Tomsk"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
    ("Transbaikal Standard Time", "Asia/Chita"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Turks And Caicos Standard Time", "America/Grand_Turk"),
    ("US Eastern Standard Time", "America/Indianapolis"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("UTC", "Etc/UTC"),
    ("UTC+12", "Etc/GMT-12"),
    ("UTC+13", "Etc/GMT-13"),
    ("UTC-02", "Etc/GMT+2"),
    ("UTC-08", "Etc/GMT+8"),
    ("UTC-09", "Etc/GMT+9"),
    ("UTC-11", "Etc/GMT+11"),
    ("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("Vladivostok Standard Time", "Asia/Vladivostok"),
    ("Volgograd Standard Time", "Europe/Volgograd"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("W. Mongolia Standard Time", "Asia/Hovd"),
    ("West Asia Standard Time", "Asia/Tashkent"),
    ("West Bank Standard Time", "Asia/Hebron"),
    ("West Pacific Standard Time", "Pacific/Port_Moresby"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"),
    ("Yukon Standard Time", "America/Whitehorse"),
];

/// The name of the place that a zone of Windows is for, as the database of the world calls it: `Russian Standard Time` is `Europe/Moscow`. None
/// for a key that the table does not have (a zone that a Windows newer than the table has added).
#[cfg(any(windows, test))]
pub fn iana_of(key: &str) -> Option<&'static str> {
    WINDOWS_ZONES.iter().find(|(name, _)| name.eq_ignore_ascii_case(key)).map(|(_, iana)| *iana)
}

/// One of the two days a year on which a clock of Windows is changed, as the rule of a zone says it: not a date but the `week`th `weekday` of
/// `month` (week 5 is the last one, and weekday 0 is Sunday) at a time of day. A month of 0 says that there is no such day.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub month: u16,
    pub weekday: u16,
    pub week: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millis: u16,
}

/// What Windows keeps of the clock of a zone (`TIME_ZONE_INFORMATION`): the minutes that UTC is ahead of the clock (`bias`, which is positive west of
/// Greenwich), what the standard time and the summer time add to it, and the two days of the change. `daylight_date` is the day that the summer
/// time begins, said in the standard time; `standard_date` the day it ends, said in the summer time.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockRule {
    pub bias: i32,
    pub standard_bias: i32,
    pub daylight_bias: i32,
    pub standard_date: Change,
    pub daylight_date: Change,
}

/// A rule of Windows as the POSIX rule that `zone::Zone::posix` reads (`STD-1:00DST-2:00,M3.5.0/2:00:00,M10.5.0/3:00:00` for the clock of Berlin),
/// which counts the hours west of Greenwich as the bias does. A zone with no summer time has the standard time alone. The names in it are not the
/// zone's: nothing asks for them.
#[cfg(any(windows, test))]
pub fn posix_rule(rule: &ClockRule) -> String {
    let west = |minutes: i32| format!("{}{}:{:02}", if minutes < 0 { "-" } else { "" }, minutes.abs() / 60, minutes.abs() % 60);
    let standard = west(rule.bias + rule.standard_bias);
    if rule.standard_date.month == 0 || rule.daylight_date.month == 0 {
        return format!("STD{standard}");
    }
    let day = |change: Change| {
        // A zone that changes at the end of a day writes it as 23:59:59.999.
        let end_of_day = i32::from(change.second == 59 && change.millis == 999);
        let seconds = i32::from(change.hour) * 3600 + i32::from(change.minute) * 60 + i32::from(change.second) + end_of_day;
        format!("M{}.{}.{}/{}:{:02}:{:02}", change.month, change.week, change.weekday, seconds / 3600, seconds % 3600 / 60, seconds % 60)
    };
    format!("STD{standard}DST{},{},{}", west(rule.bias + rule.daylight_bias), day(rule.daylight_date), day(rule.standard_date))
}

/// The weekday and the week of the month that a change of the clock is said by, for the day that a `SYSTEMTIME` of the rule of a zone gives. Windows writes the day in one of two ways: with a year of
/// 0 it is the `day`th `weekday` of the month (week 5 is the last one), and with a year in it it is that date itself, `day` being the day of the month and the weekday not read: the way of a zone
/// whose changes are not on the same day of the same week every year (Morocco's, which follow Ramadan). A date is told here as the `week`th `weekday` of its month that it is, which is how the
/// rule that `zone::Zone::posix` reads says a day, and so what it makes of a zone is right for the year that Windows gave the dates for.
#[cfg(any(windows, test))]
fn weekday_and_week(year: u16, month: u16, weekday: u16, day: u16) -> (u16, u16) {
    if year == 0 {
        return (weekday, day);
    }
    let days = crate::zone::days_from_civil(i64::from(year), i64::from(month), i64::from(day));
    // The 1st to the 7th is the first of its weekday in the month, the 8th to the 14th the second, and so on: the 29th to the 31st is the fifth, which is the last one.
    (u16::try_from(crate::zone::weekday(days)).unwrap_or_default(), day.saturating_sub(1) / 7 + 1)
}

/// What the clock of this computer follows: the key name of its zone (`Russian Standard Time`) and its rule, as Windows says them. None when
/// Windows does not say.
#[cfg(windows)]
pub fn system_zone() -> Option<(String, ClockRule)> {
    /// A `SYSTEMTIME`: a date and a time of day in eight 16-bit parts. In the rule of a zone it is the day of a change.
    // The year is 0 for a day that is said by month, week and weekday, and is the year of the date for a day that is said as a date (`weekday_and_week`).
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }

    /// A `DYNAMIC_TIME_ZONE_INFORMATION`: what `TIME_ZONE_INFORMATION` has, with the name of the key of the zone and whether the person turned the
    /// summer time off.
    // The two names of the zone in the language of the person are not read, and are part of the layout (a name that begins with `_` is how that is said).
    #[repr(C)]
    struct Dynamic {
        bias: i32,
        _standard_name: [u16; 32],
        standard_date: SystemTime,
        standard_bias: i32,
        _daylight_name: [u16; 32],
        daylight_date: SystemTime,
        daylight_bias: i32,
        key_name: [u16; 128],
        daylight_disabled: u8,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDynamicTimeZoneInformation(info: *mut Dynamic) -> u32;
    }
    const INVALID: u32 = 0xFFFF_FFFF;

    // SAFETY: a struct of plain numbers, for which all zeros is a value.
    let mut info: Dynamic = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is memory of ours of the size that Windows declares, which the call fills in.
    if unsafe { GetDynamicTimeZoneInformation(&mut info) } == INVALID {
        return None;
    }
    let end = info.key_name.iter().position(|unit| *unit == 0).unwrap_or(info.key_name.len());
    let key = String::from_utf16_lossy(&info.key_name[..end]);
    let change = |at: SystemTime| {
        let (weekday, week) = weekday_and_week(at.year, at.month, at.weekday, at.day);
        Change { month: at.month, weekday, week, hour: at.hour, minute: at.minute, second: at.second, millis: at.millis }
    };
    let mut rule = ClockRule {
        bias: info.bias,
        standard_bias: info.standard_bias,
        daylight_bias: info.daylight_bias,
        standard_date: change(info.standard_date),
        daylight_date: change(info.daylight_date),
    };
    // A person who turned the summer time off has a clock that stays on the standard time.
    if info.daylight_disabled != 0 {
        rule.standard_date = Change::default();
        rule.daylight_date = Change::default();
    }
    Some((key, rule))
}

/// The CPU time that this thread has used so far, in milliseconds: what a frame costs when the machine is busy with other work, which
/// the clock on the wall counts as well.
#[cfg(all(unix, feature = "gui"))]
pub fn thread_cpu_ms() -> f64 {
    let mut at = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `at` is a timespec that the call fills in, and nothing else is read or written.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut at) };
    at.tv_sec as f64 * 1000.0 + at.tv_nsec as f64 / 1_000_000.0
}

/// The CPU time that this thread has used so far, in milliseconds: what a frame costs when the machine is busy with other work, which
/// the clock on the wall counts as well. Windows counts it in two parts, the time in the kernel and the time in the program, each as a
/// number of 100 nanoseconds, and the two together are what a Unix calls the CPU time of the thread.
#[cfg(all(windows, feature = "gui"))]
pub fn thread_cpu_ms() -> f64 {
    use std::ffi::c_void;

    /// A `FILETIME`: a count of 100 nanoseconds, in two halves.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadTimes(thread: *mut c_void, created: *mut FileTime, exited: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }

    let (mut created, mut exited, mut kernel, mut user) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
    // SAFETY: the handle of the calling thread is a pseudo handle that needs no closing, and the four times are memory of ours that the
    // call fills in.
    let read = unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut exited, &mut kernel, &mut user) };
    if read == 0 {
        return 0.0;
    }
    let ticks = |time: FileTime| ((u64::from(time.high) << 32) | u64::from(time.low)) as f64;
    (ticks(kernel) + ticks(user)) / 10_000.0
}

#[cfg(test)]
mod absolute_dates_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_clock_ahead_of_utc_is_the_difference_between_what_it_reads_and_the_moment() {
        // 2023-11-14 22:13:20 UTC read three hours on, in Moscow.
        assert_eq!(wall_less_instant(1_700_000_000, (2023, 11, 15), (1, 13, 20)), 10_800);
        // The epoch itself, read at three in the morning of the same day.
        assert_eq!(wall_less_instant(0, (1970, 1, 1), (3, 0, 0)), 10_800);
    }

    #[test]
    fn a_wall_clock_behind_utc_reads_the_day_before_across_the_turn_of_a_year() {
        // 2025-01-01 00:00:00 UTC read at 16:00 on the last day of 2024, eight hours behind.
        assert_eq!(wall_less_instant(1_735_689_600, (2024, 12, 31), (16, 0, 0)), -28_800);
        // 2023-11-14 22:13:20 UTC read five hours behind, on the same day.
        assert_eq!(wall_less_instant(1_700_000_000, (2023, 11, 14), (17, 13, 20)), -18_000);
    }

    #[test]
    fn a_zone_of_a_half_hour_and_a_leap_day_come_out_whole() {
        // 2000-02-29 00:00:00 UTC read at 05:30 in India.
        assert_eq!(wall_less_instant(951_782_400, (2000, 2, 29), (5, 30, 0)), 19_800);
        // And a clock that agrees with UTC is 0, a minute and a second in.
        assert_eq!(wall_less_instant(951_782_461, (2000, 2, 29), (0, 1, 1)), 0);
    }

    #[test]
    fn the_offset_of_this_computer_is_a_whole_number_of_quarter_hours_and_never_a_day() {
        let offset = utc_offset(SystemTime::now());
        assert_eq!(offset % 900, 0, "{offset}");
        assert!(offset.abs() < 15 * 3600, "{offset}");
    }

    #[cfg(feature = "gui")]
    #[test]
    fn the_cpu_time_of_a_thread_goes_up_while_it_works() {
        let before = thread_cpu_ms();
        // The thread works until its own clock has moved (Windows moves it every 15 milliseconds or so); the deadline only ends a hang.
        let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
        let mut sum = 0_u64;
        loop {
            sum = sum.wrapping_add(std::hint::black_box(1));
            if thread_cpu_ms() > before || std::time::Instant::now() >= until {
                break;
            }
        }
        assert!(sum > 0);
        assert!(thread_cpu_ms() > before, "a thread that worked used some CPU");
    }

    #[test]
    fn a_zone_of_windows_is_called_by_the_name_of_the_place_that_the_table_gives_for_it() {
        for (key, place) in [
            ("Russian Standard Time", "Europe/Moscow"),
            ("Pacific Standard Time", "America/Los_Angeles"),
            ("Eastern Standard Time", "America/New_York"),
            ("W. Europe Standard Time", "Europe/Berlin"),
            ("GMT Standard Time", "Europe/London"),
            ("China Standard Time", "Asia/Shanghai"),
            ("Tokyo Standard Time", "Asia/Tokyo"),
            ("India Standard Time", "Asia/Calcutta"),
            ("AUS Eastern Standard Time", "Australia/Sydney"),
            ("E. South America Standard Time", "America/Sao_Paulo"),
            ("Turkey Standard Time", "Europe/Istanbul"),
            ("Arabian Standard Time", "Asia/Dubai"),
            ("UTC", "Etc/UTC"),
        ] {
            assert_eq!(iana_of(key), Some(place), "{key}");
        }
        // Windows does not tell the case of a key apart, and a key that it has made since the table was written is none.
        assert_eq!(iana_of("russian standard time"), Some("Europe/Moscow"));
        assert_eq!(iana_of("Mars Standard Time"), None);
        assert_eq!(iana_of(""), None);
    }

    #[test]
    fn each_row_of_the_table_is_a_key_that_is_there_once_and_a_name_that_zone_rs_can_read() {
        assert!(WINDOWS_ZONES.len() >= 130, "{} rows", WINDOWS_ZONES.len());
        let mut seen = std::collections::BTreeSet::new();
        for (key, place) in WINDOWS_ZONES {
            assert!(seen.insert(key.to_ascii_lowercase()), "{key} is twice in the table");
            assert!(!key.is_empty() && key.len() < 128 && key.chars().all(|ch| ch.is_ascii() && !ch.is_ascii_control()), "{key}");
            // The spelling that `Zone::named` takes as the name of a place of the database.
            let plain = place.len() <= 64
                && !place.split('/').any(|part| part.is_empty() || part == "." || part == "..")
                && place.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '+' | '-' | '/'));
            assert!(plain, "{key}: {place}");
        }
        // A place that a row names and that `zone.rs` knows with no file to read: the row of UTC.
        let utc = iana_of("UTC").expect("the row of UTC");
        let zone = crate::zone::Zone::named(utc).expect("zone.rs knows the place that the row of UTC names");
        assert_eq!(zone.offset_at(1_700_000_000), 0);
    }

    /// The rules of zones as Windows keeps them (`Bias` in minutes, `daylight_date` where the summer time begins and `standard_date` where it ends).
    fn rule(bias: i32, daylight_bias: i32, begins: Option<(u16, u16, u16)>, ends: Option<(u16, u16, u16)>) -> ClockRule {
        let change = |day: Option<(u16, u16, u16)>| match day {
            Some((month, week, hour)) => Change { month, weekday: 0, week, hour, ..Change::default() },
            None => Change::default(),
        };
        ClockRule { bias, standard_bias: 0, daylight_bias, standard_date: change(ends), daylight_date: change(begins) }
    }
    fn berlin() -> ClockRule {
        rule(-60, -60, Some((3, 5, 2)), Some((10, 5, 3)))
    }
    fn pacific() -> ClockRule {
        rule(480, -60, Some((3, 2, 2)), Some((11, 1, 2)))
    }
    fn sydney() -> ClockRule {
        rule(-600, -60, Some((10, 1, 2)), Some((4, 1, 3)))
    }
    fn lord_howe() -> ClockRule {
        rule(-630, -30, Some((10, 1, 2)), Some((4, 1, 2)))
    }

    #[test]
    fn a_rule_of_windows_is_written_as_the_posix_rule_that_zone_rs_reads() {
        assert_eq!(posix_rule(&rule(-180, 0, None, None)), "STD-3:00");
        assert_eq!(posix_rule(&rule(-330, 0, None, None)), "STD-5:30");
        assert_eq!(posix_rule(&rule(0, 0, None, None)), "STD0:00");
        assert_eq!(posix_rule(&berlin()), "STD-1:00DST-2:00,M3.5.0/2:00:00,M10.5.0/3:00:00");
        assert_eq!(posix_rule(&pacific()), "STD8:00DST7:00,M3.2.0/2:00:00,M11.1.0/2:00:00");
        assert_eq!(posix_rule(&sydney()), "STD-10:00DST-11:00,M10.1.0/2:00:00,M4.1.0/3:00:00");
        assert_eq!(posix_rule(&lord_howe()), "STD-10:30DST-11:00,M10.1.0/2:00:00,M4.1.0/2:00:00");
        // A zone that changes at the end of a day writes it as 23:59:59.999.
        let late = ClockRule { standard_date: Change { month: 10, weekday: 5, week: 5, hour: 23, minute: 59, second: 59, millis: 999 }, ..berlin() };
        assert!(posix_rule(&late).ends_with(",M10.5.5/24:00:00"), "{}", posix_rule(&late));
        // A summer time that has only one of its two days is none.
        let half = ClockRule { standard_date: Change::default(), ..berlin() };
        assert_eq!(posix_rule(&half), "STD-1:00");
    }

    #[test]
    fn the_zone_of_a_rule_of_windows_changes_its_clock_on_the_day_and_the_hour_that_the_rule_says() {
        let instant = |year: i64, month: i64, day: i64, hour: i64| crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600;
        let offset = |rule: ClockRule, at: i64| crate::zone::Zone::posix(&posix_rule(&rule)).expect("a rule that zone.rs reads").offset_at(at);
        // Berlin: the last Sunday of March at 02:00 (01:00 UTC), and the last Sunday of October at 03:00 (01:00 UTC).
        assert_eq!(offset(berlin(), instant(2026, 1, 15, 12)), 3600);
        assert_eq!(offset(berlin(), instant(2026, 3, 29, 1) - 1), 3600);
        assert_eq!(offset(berlin(), instant(2026, 3, 29, 1)), 7200);
        assert_eq!(offset(berlin(), instant(2026, 7, 1, 12)), 7200);
        assert_eq!(offset(berlin(), instant(2026, 10, 25, 1) - 1), 7200);
        assert_eq!(offset(berlin(), instant(2026, 10, 25, 1)), 3600);
        // The Pacific coast: the second Sunday of March at 02:00 (10:00 UTC), and the first Sunday of November at 02:00 (09:00 UTC).
        assert_eq!(offset(pacific(), instant(2026, 3, 8, 10) - 1), -28_800);
        assert_eq!(offset(pacific(), instant(2026, 3, 8, 10)), -25_200);
        assert_eq!(offset(pacific(), instant(2026, 11, 1, 9) - 1), -25_200);
        assert_eq!(offset(pacific(), instant(2026, 11, 1, 9)), -28_800);
        // Where the summer is at the turn of the year, and where it is half an hour.
        assert_eq!(offset(sydney(), instant(2026, 1, 15, 0)), 39_600);
        assert_eq!(offset(sydney(), instant(2026, 7, 15, 0)), 36_000);
        assert_eq!(offset(lord_howe(), instant(2026, 1, 15, 0)), 39_600);
        assert_eq!(offset(lord_howe(), instant(2026, 7, 15, 0)), 37_800);
        // And where there is none.
        assert_eq!(offset(rule(-180, 0, None, None), instant(2026, 7, 15, 0)), 10_800);
        assert_eq!(offset(rule(-330, 0, None, None), instant(2026, 1, 15, 0)), 19_800);
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_the_zone_that_this_computer_follows_and_the_rule_gives_the_offset_that_the_clock_reads() {
        let (key, rule) = system_zone().expect("Windows says what zone the clock follows");
        assert!(iana_of(&key).is_some(), "the zone of this computer, {key}, is not in the table of WINDOWS_ZONES");
        let now = SystemTime::now();
        let at = now.duration_since(UNIX_EPOCH).map_or(0, |after| after.as_secs() as i64);
        let zone = crate::zone::Zone::posix(&posix_rule(&rule)).expect("a rule that zone.rs reads");
        assert_eq!(zone.offset_at(at), utc_offset(now), "{key}: {}", posix_rule(&rule));
    }
}
