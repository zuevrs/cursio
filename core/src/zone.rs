//! Time zones, read from the system's own files (TZif) or written as a POSIX rule. A schedule that says "daily 09:00"
//! means nine o'clock where the person is, and the hour that a clock skips or repeats twice a year must neither make
//! it run twice nor not at all. No crate is needed for that: the file format is small, and a Mac or a Linux keeps the files. A Windows keeps none: a place is
//! looked up there in the table that Cursio carries (`names`), and the zone of the computer is the rule that its clock follows (`os_time::system_zone`).

use std::path::PathBuf;

/// Seconds since 1970-01-01 00:00 UTC.
pub type Unix = i64;

pub const DAY: i64 = 86_400;

/// The first occurrence of this local time after now. A skipped time resolves
/// to the jump, and a repeated time can still have a second occurrence.
pub fn moment_of(zone: &Zone, day: i64, seconds: i64, now: i64) -> Option<i64> {
    match zone.resolve(day.checked_mul(DAY)?.checked_add(seconds)?) {
        Wall::One(at) | Wall::Skipped(at) => (at > now).then_some(at),
        Wall::Twice(first, second) => [first, second].into_iter().find(|at| *at > now),
    }
}

/// The day number (days since 1970-01-01) of a date of the Gregorian calendar.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date (year, month, day) of a day number.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

pub fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The day of the week of a day number, 0 being Sunday.
pub fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

/// What a wall clock says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    /// 0 is Sunday.
    pub weekday: i64,
}

/// A date and time written out as the wall clock of a zone says it.
pub fn civil_of_local(local: i64) -> Civil {
    let days = local.div_euclid(DAY);
    let secs = local.rem_euclid(DAY);
    let (year, month, day) = civil_from_days(days);
    Civil { year, month, day, hour: secs / 3600, minute: secs % 3600 / 60, second: secs % 60, weekday: weekday(days) }
}

/// What a wall-clock time is, as instants. Twice a year a clock skips an hour (the time is then nowhere) and repeats
/// one (the time is then twice).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wall {
    One(Unix),
    /// The first and the second time the clock says it.
    Twice(Unix, Unix),
    /// The clock never says it; this is the instant it jumps over it.
    Skipped(Unix),
}

// ---- the rule of a zone as a POSIX TZ string ----------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum Day {
    /// `Mm.w.d`: the d-th day of the week (0 is Sunday) of the w-th week of the month (5 is the last).
    Month { month: i64, week: i64, day: i64 },
    /// `Jn`: day 1 to 365 of the year, the 29th of February not counted.
    Julian(i64),
    /// `n`: day 0 to 365, the 29th of February counted.
    Counted(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Switch {
    day: Day,
    /// Seconds after midnight, on the clock that is on until then.
    time: i64,
}

impl Switch {
    /// The instant it happens in `year`, when the clock before it is `offset` seconds east of UTC.
    fn instant(&self, year: i64, offset: i64) -> Unix {
        let new_year = days_from_civil(year, 1, 1);
        let day = match self.day {
            Day::Month { month, week, day } => {
                let first = days_from_civil(year, month, 1);
                let mut at = first + (day - weekday(first)).rem_euclid(7) + (week - 1) * 7;
                while at >= first + days_in_month(year, month) {
                    at -= 7;
                }
                at
            }
            Day::Julian(n) => new_year + n - 1 + i64::from(is_leap(year) && n >= 60),
            Day::Counted(n) => new_year + n,
        };
        day * DAY + self.time - offset
    }
}

/// `EST5EDT,M3.2.0,M11.1.0`: the standard time, and when there is one the summer time with the days it begins and ends.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Posix {
    /// Seconds east of UTC.
    standard: i64,
    summer: Option<(i64, Switch, Switch)>,
}

struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn number(&mut self) -> Option<i64> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// The name of a zone: letters, or anything between `<` and `>`.
    fn name(&mut self) -> bool {
        if self.eat(b'<') {
            while self.peek().is_some_and(|byte| byte != b'>') {
                self.at += 1;
            }
            return self.eat(b'>');
        }
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
            self.at += 1;
        }
        self.at - start >= 3
    }

    /// `[+-]hh[:mm[:ss]]` in seconds. The hours are up to 167 (a week less an hour: what a time of a switch may be, and more than a zone is ever off) and the minutes and the seconds up to 59,
    /// as the counts of a clock: a number that is more has no meaning, and one that is long enough overflows the seconds.
    fn clock(&mut self) -> Option<i64> {
        let sign = if self.eat(b'-') {
            -1
        } else {
            self.eat(b'+');
            1
        };
        let mut seconds = self.number().filter(|hours| *hours <= 167)? * 3600;
        if self.eat(b':') {
            seconds += self.number().filter(|minutes| *minutes <= 59)? * 60;
            if self.eat(b':') {
                seconds += self.number().filter(|count| *count <= 59)?;
            }
        }
        Some(sign * seconds)
    }

    fn switch(&mut self) -> Option<Switch> {
        let day = if self.eat(b'M') {
            let month = self.number()?;
            self.eat(b'.').then_some(())?;
            let week = self.number()?;
            self.eat(b'.').then_some(())?;
            let day = self.number()?;
            ((1..=12).contains(&month) && (1..=5).contains(&week) && (0..=6).contains(&day))
                .then_some(Day::Month { month, week, day })?
        } else if self.eat(b'J') {
            let n = self.number()?;
            (1..=365).contains(&n).then_some(Day::Julian(n))?
        } else {
            let n = self.number()?;
            (0..=365).contains(&n).then_some(Day::Counted(n))?
        };
        let time = if self.eat(b'/') { self.clock()? } else { 7200 };
        Some(Switch { day, time })
    }
}

impl Posix {
    fn parse(text: &str) -> Result<Posix, String> {
        let bad = || format!("{text}: not a time zone rule (such as EST5EDT,M3.2.0,M11.1.0)");
        let mut cursor = Cursor { text: text.trim().as_bytes(), at: 0 };
        if !cursor.name() {
            return Err(bad());
        }
        // POSIX counts the hours west of Greenwich.
        let standard = -cursor.clock().ok_or_else(bad)?;
        if cursor.peek().is_none() {
            return Ok(Posix { standard, summer: None });
        }
        if !cursor.name() {
            return Err(bad());
        }
        let summer = if cursor.peek().is_some_and(|byte| byte != b',') { -cursor.clock().ok_or_else(bad)? } else { standard + 3600 };
        // Without days, the United States' rule of the time of writing.
        let (start, end) = if cursor.eat(b',') {
            let start = cursor.switch().ok_or_else(bad)?;
            cursor.eat(b',').then_some(()).ok_or_else(bad)?;
            (start, cursor.switch().ok_or_else(bad)?)
        } else {
            let day = |month, week| Day::Month { month, week, day: 0 };
            (Switch { day: day(3, 2), time: 7200 }, Switch { day: day(11, 1), time: 7200 })
        };
        if cursor.peek().is_some() {
            return Err(bad());
        }
        Ok(Posix { standard, summer: Some((summer, start, end)) })
    }

    fn offset_at(&self, at: Unix) -> i64 {
        let Some((summer, start, end)) = &self.summer else {
            return self.standard;
        };
        let year = civil_from_days((at + self.standard).div_euclid(DAY)).0;
        let begins = start.instant(year, self.standard);
        let ends = end.instant(year, *summer);
        let in_summer = if begins < ends { at >= begins && at < ends } else { !(at >= ends && at < begins) };
        if in_summer { *summer } else { self.standard }
    }
}

// ---- a zone ---------------------------------------------------------------------------------

/// The places a system keeps its time zone files.
const FOLDERS: [&str; 5] =
    ["/usr/share/zoneinfo", "/var/db/timezone/zoneinfo", "/usr/lib/zoneinfo", "/usr/share/lib/zoneinfo", "/etc/zoneinfo"];

/// A time zone: how far its clock is from UTC, at each instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    name: String,
    /// When the clock changed, ascending, and to which of `offsets`.
    changes: Vec<(Unix, usize)>,
    /// Seconds east of UTC.
    offsets: Vec<i64>,
    /// After the last change, a rule rather than a list.
    rule: Option<Posix>,
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// The zone that `Zone::local` says on this thread while a test holds one (`local_in_test`): the zone of the machine that runs a test is no fact to test by.
    static LOCAL_IN_TEST: std::cell::RefCell<Option<Zone>> = const { std::cell::RefCell::new(None) };
}

/// Holds the zone that `Zone::local` says on this thread, as long as it lives; the zone that was held before comes back when it is dropped.
#[cfg(any(test, test_support))]
pub struct LocalInTest(Option<Zone>);

/// Makes `Zone::local` say `zone` on this thread until the guard that is returned is dropped.
#[cfg(any(test, test_support))]
pub fn local_in_test(zone: Zone) -> LocalInTest {
    LocalInTest(LOCAL_IN_TEST.with(|held| held.replace(Some(zone))))
}

#[cfg(any(test, test_support))]
impl Drop for LocalInTest {
    fn drop(&mut self) {
        LOCAL_IN_TEST.with(|held| *held.borrow_mut() = self.0.take());
    }
}

impl Zone {
    pub fn utc() -> Zone {
        Zone::fixed("UTC", 0)
    }

    /// A clock that is always `offset` seconds east of UTC.
    pub fn fixed(name: &str, offset: i64) -> Zone {
        Zone { name: name.to_string(), changes: Vec::new(), offsets: vec![offset], rule: None }
    }

    /// A zone written as a POSIX rule: `CET-1CEST,M3.5.0,M10.5.0/3`.
    pub fn posix(rule: &str) -> Result<Zone, String> {
        let parsed = Posix::parse(rule)?;
        Ok(Zone { name: rule.trim().to_string(), changes: Vec::new(), offsets: vec![parsed.standard], rule: Some(parsed) })
    }

    /// What the zone is called, as it was asked for.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The zone that the table of places by name has for `name`, called as it was asked for. It is what a computer with no zone files to read has (`names`).
    #[cfg(any(windows, any(test, test_support)))]
    fn from_table(name: &str) -> Option<Zone> {
        let zone = Zone::posix(names::rule_of(name)?).ok()?;
        Some(Zone { name: name.to_string(), ..zone })
    }

    /// The zone called `name`: `UTC`, an offset (`+03:00`, `UTC-5`) or a name from the system's time zone database
    /// (`Europe/Moscow`; on Windows, which keeps none, from the table that Cursio carries). Why not, when there is none.
    pub fn named(name: &str) -> Result<Zone, String> {
        let name = name.trim();
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "utc" | "z" | "gmt" | "etc/utc") {
            return Ok(Zone::utc());
        }
        if let Some(offset) = offset_word(lower.strip_prefix("utc").unwrap_or(&lower)) {
            return Ok(Zone::fixed(name, offset));
        }
        let plain = !name.is_empty()
            && name.len() <= 64
            && !name.starts_with('/')
            && !name.split('/').any(|part| part.is_empty() || part == "." || part == "..")
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '/'));
        if !plain {
            return Err(format!("{name} is not a time zone (a name such as Europe/Moscow, or an offset such as +03:00)"));
        }
        for folder in FOLDERS {
            let path = PathBuf::from(folder).join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                return Zone::from_tzif(name, &bytes);
            }
        }
        #[cfg(windows)]
        return Zone::named_on_windows(name);
        #[cfg(not(windows))]
        Err(format!("no time zone is called {name} (it is looked for in /usr/share/zoneinfo; is tzdata installed?)"))
    }

    /// A zone asked for by name on Windows, which keeps no time zone files to read: the zone of this computer when the name is the one it has (what Windows says of
    /// its own clock, which Windows keeps up to date), else the place of that name in the table that Cursio carries (`names`), and else the words that say why not
    /// and what to write instead.
    #[cfg(windows)]
    fn named_on_windows(name: &str) -> Result<Zone, String> {
        if let Some(zone) = Zone::of_windows().filter(|zone| zone.name.eq_ignore_ascii_case(name)) {
            return Ok(zone);
        }
        Zone::from_table(name).ok_or_else(|| {
            format!(
                "no time zone is called {name}: Windows keeps no time zone files, and none of the places that Cursio carries has that name; \
                 write a name such as Europe/Moscow as the time zone database spells it, or an offset such as +03:00"
            )
        })
    }

    /// The zone that Windows says the clock of this computer follows: the rule that it keeps, called by the name of the place that the table of its
    /// zones gives (`Europe/Moscow`), or by the name of its key where the table has none (a zone that is newer than the table).
    #[cfg(windows)]
    fn of_windows() -> Option<Zone> {
        let (key, rule) = crate::os_time::system_zone()?;
        let zone = Zone::posix(&crate::os_time::posix_rule(&rule)).ok()?;
        let name = match crate::os_time::iana_of(&key) {
            Some(place) => place.to_string(),
            None if key.is_empty() => "local".to_string(),
            None => key,
        };
        Some(Zone { name, ..zone })
    }

    /// This computer's: `TZ` when it says, else the file `/etc/localtime`, else UTC; on Windows, which has neither file, what Windows says that
    /// the clock follows.
    pub fn local() -> Zone {
        #[cfg(any(test, test_support))]
        if let Some(zone) = LOCAL_IN_TEST.with(|held| held.borrow().clone()) {
            return zone;
        }
        if let Ok(tz) = std::env::var("TZ") {
            let tz = tz.trim().trim_start_matches(':');
            if !tz.is_empty() {
                if let Ok(zone) = Zone::named(tz) {
                    return zone;
                }
                if let Ok(zone) = Zone::posix(tz) {
                    return zone;
                }
            }
        }
        #[cfg(windows)]
        if let Some(zone) = Zone::of_windows() {
            return zone;
        }
        let name = std::fs::read_link("/etc/localtime")
            .ok()
            .and_then(|link| link.to_string_lossy().rsplit_once("zoneinfo/").map(|(_, name)| name.to_string()))
            .unwrap_or_else(|| "local".to_string());
        std::fs::read("/etc/localtime").ok().and_then(|bytes| Zone::from_tzif(&name, &bytes).ok()).unwrap_or_else(Zone::utc)
    }

    /// A zone file, as zic writes it (RFC 8536).
    pub fn from_tzif(name: &str, bytes: &[u8]) -> Result<Zone, String> {
        let bad = |why: &str| format!("{name}: not a time zone file ({why})");
        let header = |at: usize| -> Result<[usize; 6], String> {
            let part = bytes.get(at..at + 44).filter(|part| part.starts_with(b"TZif")).ok_or_else(|| bad("no header"))?;
            let mut counts = [0; 6];
            for (n, count) in counts.iter_mut().enumerate() {
                let word = &part[20 + n * 4..24 + n * 4];
                *count = u32::from_be_bytes([word[0], word[1], word[2], word[3]]) as usize;
            }
            Ok(counts)
        };
        let version = bytes.get(4).copied().unwrap_or(0);
        let [utc, standard, leaps, times, types, chars] = header(0)?;
        let mut at = 0;
        let mut wide = false;
        let mut counts = [utc, standard, leaps, times, types, chars];
        if version >= b'2' {
            // The second block has the times in 64 bits, and is followed by the rule that goes on after them.
            at = 44 + times * 5 + types * 6 + chars + leaps * 8 + standard + utc;
            counts = header(at)?;
            wide = true;
        }
        let [utc, standard, leaps, times, types, chars] = counts;
        let size = if wide { 8 } else { 4 };
        let data = at + 44;
        let take = |from: usize, len: usize| bytes.get(from..from + len).ok_or_else(|| bad("cut short"));
        let stamps = take(data, times * size)?;
        let kinds = take(data + times * size, times)?;
        let infos = take(data + times * size + times, types * 6)?;
        if types == 0 {
            return Err(bad("no clock"));
        }
        let offsets: Vec<i64> = infos
            .chunks(6)
            .map(|info| i64::from(i32::from_be_bytes([info[0], info[1], info[2], info[3]])))
            .collect();
        let mut changes = Vec::with_capacity(times);
        for (n, stamp) in stamps.chunks(size).enumerate() {
            let when = if wide {
                i64::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3], stamp[4], stamp[5], stamp[6], stamp[7]])
            } else {
                i64::from(i32::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3]]))
            };
            let kind = usize::from(kinds[n]);
            if kind >= offsets.len() {
                return Err(bad("a change to a clock that is not there"));
            }
            changes.push((when, kind));
        }
        let mut rule = None;
        if wide {
            let after = data + times * size + times + types * 6 + chars + leaps * (size + 4) + standard + utc;
            if let Some(rest) = bytes.get(after..)
                && let Some(line) = rest.strip_prefix(b"\n").and_then(|rest| rest.split(|byte| *byte == b'\n').next())
                && !line.is_empty()
            {
                rule = std::str::from_utf8(line).ok().and_then(|text| Posix::parse(text).ok());
            }
        }
        Ok(Zone { name: name.to_string(), changes, offsets, rule })
    }

    /// Seconds east of UTC that the clock is, at an instant.
    pub fn offset_at(&self, at: Unix) -> i64 {
        match self.changes.last() {
            None => self.rule.as_ref().map_or(self.offsets[0], |rule| rule.offset_at(at)),
            Some(&(last, kind)) if at >= last => self.rule.as_ref().map_or(self.offsets[kind], |rule| rule.offset_at(at)),
            Some(_) if at < self.changes[0].0 => self.offsets[0],
            Some(_) => {
                let n = self.changes.partition_point(|&(when, _)| when <= at);
                self.offsets[self.changes[n - 1].1]
            }
        }
    }

    /// What the wall clock says at an instant, as seconds from 1970-01-01 00:00 on it.
    pub fn local_of(&self, at: Unix) -> i64 {
        at + self.offset_at(at)
    }

    pub fn civil(&self, at: Unix) -> Civil {
        civil_of_local(self.local_of(at))
    }

    /// The instants at which the wall clock says `wall` (seconds from 1970-01-01 00:00 on it).
    pub fn resolve(&self, wall: i64) -> Wall {
        // A change that matters is within a day of it, whichever way the clock is read.
        let before = self.offset_at(wall - DAY);
        let after = self.offset_at(wall + DAY);
        let mut found: Vec<Unix> = Vec::new();
        for offset in [before, after] {
            let at = wall - offset;
            if self.offset_at(at) == offset && !found.contains(&at) {
                found.push(at);
            }
        }
        found.sort_unstable();
        match found.as_slice() {
            [one] => Wall::One(*one),
            [first, second] => Wall::Twice(*first, *second),
            _ => Wall::Skipped(self.jump(wall, before, after)),
        }
    }

    /// The instant the clock jumps over `wall`: between where it would be with the old offset and with the new.
    fn jump(&self, wall: i64, before: i64, after: i64) -> Unix {
        let mut low = wall - before.max(after);
        let mut high = wall - before.min(after);
        let old = self.offset_at(low);
        if self.offset_at(high) == old {
            return high;
        }
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.offset_at(middle) == old {
                low = middle;
            } else {
                high = middle;
            }
        }
        high
    }

    /// An instant as a person reads it in this zone: `Tue 2026-10-13 09:00 +03:00`, the day's name in the words of the language of the window (the same seven that the days of a schedule use).
    pub fn show(&self, at: Unix) -> String {
        let civil = self.civil(at);
        let offset = self.offset_at(at);
        let days = [tr!("Sun"), tr!("Mon"), tr!("Tue"), tr!("Wed"), tr!("Thu"), tr!("Fri"), tr!("Sat")];
        format!(
            "{} {:04}-{:02}-{:02} {:02}:{:02} {}{:02}:{:02}",
            days[civil.weekday as usize],
            civil.year,
            civil.month,
            civil.day,
            civil.hour,
            civil.minute,
            if offset < 0 { '-' } else { '+' },
            offset.abs() / 3600,
            offset.abs() % 3600 / 60,
        )
    }
}

/// `+03:00`, `-0530`, `+3`, `3`: seconds east of UTC.
fn offset_word(word: &str) -> Option<i64> {
    let (sign, digits) = match word.as_bytes().first()? {
        b'+' => (1, &word[1..]),
        b'-' => (-1, &word[1..]),
        _ => return None,
    };
    let (hours, minutes) = match digits.split_once(':') {
        Some((hours, minutes)) => (hours, minutes),
        // Four bytes are four letters only when they are ASCII: a word of two letters and a letter of two bytes is four bytes too.
        None if digits.len() == 4 && digits.is_ascii() => digits.split_at(2),
        None => (digits, "0"),
    };
    let (hours, minutes): (i64, i64) = (hours.parse().ok()?, minutes.parse().ok()?);
    // Counted after the check: a number that is long enough overflows the seconds, and `then_some` has counted them before it looks.
    if !((0..=14).contains(&hours) && (0..60).contains(&minutes)) {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60))
}

// The table of places by name that a computer with no zone files reads instead (`Zone::from_table`); the tests read it on every computer.
#[cfg(any(windows, any(test, test_support)))]
mod names;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod offset_word_tests;
#[cfg(test)]
mod clock_range_tests;
#[cfg(all(test, windows))]
mod windows_zone_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// An instant, from what the clock of UTC says.
    pub fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
        days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
    }

    #[test]
    fn dates_are_counted_from_1970_and_back() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 2, 29), 11_016);
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // Every day for two hundred years comes back as itself, and the weeks go round.
        for days in (-20_000..60_000).step_by(7) {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days);
            assert!((1..=days_in_month(year, month)).contains(&day));
        }
        // 2026-10-13 is a Tuesday, and the first day of 1970 a Thursday.
        assert_eq!(weekday(days_from_civil(2026, 10, 13)), 2);
        assert_eq!(weekday(0), 4);
        assert!(is_leap(2000) && !is_leap(1900) && is_leap(2024) && !is_leap(2026));
    }

    #[test]
    fn a_fixed_offset_is_the_same_all_year() {
        let zone = Zone::named("+03:00").unwrap();
        assert_eq!(zone.offset_at(0), 10_800);
        assert_eq!(zone.show(utc(2026, 10, 13, 6, 0)), "Tue 2026-10-13 09:00 +03:00");
        assert_eq!(Zone::named("UTC-5").unwrap().offset_at(1), -18_000);
        assert_eq!(Zone::named("-0530").unwrap().offset_at(1), -19_800);
        assert_eq!(Zone::named("utc").unwrap().offset_at(1), 0);
        assert_eq!(zone.resolve(utc(2026, 10, 13, 9, 0)), Wall::One(utc(2026, 10, 13, 6, 0)));
    }

    #[test]
    fn a_name_that_climbs_out_of_the_folder_is_not_a_zone() {
        for name in ["../../etc/passwd", "/etc/passwd", "Europe//Moscow", "a b", "", "Europe/../x"] {
            assert!(Zone::named(name).is_err(), "{name}");
        }
        assert!(Zone::named("Nowhere/Land").unwrap_err().contains("no time zone is called"));
    }

    #[test]
    fn a_posix_rule_is_summer_time_between_its_two_days() {
        // The United States' Eastern time: the second Sunday of March to the first of November, at 2 o'clock.
        let zone = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        assert_eq!(zone.offset_at(utc(2026, 3, 8, 6, 59)), -18_000);
        assert_eq!(zone.offset_at(utc(2026, 3, 8, 7, 0)), -14_400);
        assert_eq!(zone.offset_at(utc(2026, 11, 1, 5, 59)), -14_400);
        assert_eq!(zone.offset_at(utc(2026, 11, 1, 6, 0)), -18_000);
        assert_eq!(zone.offset_at(utc(2026, 7, 1, 12, 0)), -14_400);
        assert_eq!(zone.offset_at(utc(2026, 1, 1, 12, 0)), -18_000);
        // The south has summer over the new year.
        let south = Zone::posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(south.offset_at(utc(2026, 1, 1, 0, 0)), 39_600);
        assert_eq!(south.offset_at(utc(2026, 7, 1, 0, 0)), 36_000);
        // Without days, the Americans'; a name in angle brackets; a rule with no summer.
        assert_eq!(Zone::posix("EST5EDT").unwrap().offset_at(utc(2026, 7, 1, 12, 0)), -14_400);
        assert_eq!(Zone::posix("<+03>-3").unwrap().offset_at(utc(2026, 7, 1, 12, 0)), 10_800);
        // Lord Howe changes by half an hour.
        let howe = Zone::posix("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").unwrap();
        assert_eq!(howe.offset_at(utc(2026, 1, 1, 0, 0)), 39_600);
        assert_eq!(howe.offset_at(utc(2026, 7, 1, 0, 0)), 37_800);
        for bad in ["", "EST", "EST5EDT,M13.1.0,M11.1.0", "EST5EDT,M3.2.0", "5", "EST5EDT,M3.2.0,M11.1.0,x"] {
            assert!(Zone::posix(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_hour_a_clock_skips_is_nowhere_and_the_one_it_repeats_is_twice() {
        let zone = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        let wall = |year: i64, month: i64, day: i64, hour: i64, minute: i64| {
            days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
        };
        // 2026-03-08: at 02:00 the clock goes to 03:00.
        assert_eq!(zone.resolve(wall(2026, 3, 8, 1, 59)), Wall::One(utc(2026, 3, 8, 6, 59)));
        assert_eq!(zone.resolve(wall(2026, 3, 8, 2, 30)), Wall::Skipped(utc(2026, 3, 8, 7, 0)));
        assert_eq!(zone.resolve(wall(2026, 3, 8, 2, 0)), Wall::Skipped(utc(2026, 3, 8, 7, 0)));
        assert_eq!(zone.resolve(wall(2026, 3, 8, 3, 0)), Wall::One(utc(2026, 3, 8, 7, 0)));
        // 2026-11-01: at 02:00 it goes back to 01:00.
        assert_eq!(zone.resolve(wall(2026, 11, 1, 0, 59)), Wall::One(utc(2026, 11, 1, 4, 59)));
        assert_eq!(zone.resolve(wall(2026, 11, 1, 1, 30)), Wall::Twice(utc(2026, 11, 1, 5, 30), utc(2026, 11, 1, 6, 30)));
        assert_eq!(zone.resolve(wall(2026, 11, 1, 2, 0)), Wall::One(utc(2026, 11, 1, 7, 0)));
        // A shift of half an hour.
        let howe = Zone::posix("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").unwrap();
        assert_eq!(howe.resolve(wall(2026, 10, 4, 2, 15)), Wall::Skipped(utc(2026, 10, 3, 15, 30)));
        assert_eq!(howe.resolve(wall(2026, 4, 5, 1, 45)), Wall::Twice(utc(2026, 4, 4, 14, 45), utc(2026, 4, 4, 15, 15)));
    }

    /// A zone file of the kind zic writes, with the 64-bit block and the rule after it.
    fn tzif(offsets: &[i32], changes: &[(i64, u8)], rule: &str) -> Vec<u8> {
        let block = |wide: bool| {
            let mut out = Vec::new();
            for count in [0, 0, 0, changes.len() as u32, offsets.len() as u32, 4] {
                out.extend(u32::to_be_bytes(count));
            }
            for (when, _) in changes {
                if wide {
                    out.extend(i64::to_be_bytes(*when));
                } else {
                    out.extend(i32::to_be_bytes(*when as i32));
                }
            }
            out.extend(changes.iter().map(|(_, kind)| *kind));
            for offset in offsets {
                out.extend(i32::to_be_bytes(*offset));
                out.extend([0, 0]);
            }
            out.extend(b"ABC\0");
            out
        };
        let mut file = b"TZif2".to_vec();
        file.extend([0; 15]);
        file.extend(block(false));
        file.extend(b"TZif2");
        file.extend([0; 15]);
        file.extend(block(true));
        file.extend(format!("\n{rule}\n").as_bytes());
        file
    }

    #[test]
    fn a_zone_file_is_read_with_its_changes_and_the_rule_that_goes_on_after_them() {
        let spring_2025 = utc(2025, 3, 30, 1, 0);
        let autumn_2025 = utc(2025, 10, 26, 1, 0);
        let file = tzif(&[3600, 7200], &[(spring_2025, 1), (autumn_2025, 0)], "CET-1CEST,M3.5.0,M10.5.0/3");
        let zone = Zone::from_tzif("Test/Berlin", &file).unwrap();
        // Before the first change: the first clock; in the list; after it: the rule.
        assert_eq!(zone.offset_at(utc(2020, 1, 1, 0, 0)), 3600);
        assert_eq!(zone.offset_at(spring_2025 - 1), 3600);
        assert_eq!(zone.offset_at(spring_2025), 7200);
        assert_eq!(zone.offset_at(autumn_2025 - 1), 7200);
        assert_eq!(zone.offset_at(autumn_2025), 3600);
        assert_eq!(zone.offset_at(utc(2026, 7, 1, 0, 0)), 7200);
        assert_eq!(zone.offset_at(utc(2026, 12, 1, 0, 0)), 3600);
        assert_eq!(zone.name(), "Test/Berlin");
        // Cut short, or not a zone file at all.
        assert!(Zone::from_tzif("x", &file[..60]).is_err());
        assert!(Zone::from_tzif("x", b"hello").is_err());
        assert!(Zone::from_tzif("x", &[]).is_err());
    }

    /// The zone files of this computer, when it has them, say what the rules say.
    #[test]
    fn the_systems_zone_files_agree_with_the_rules_written_for_them() {
        let cases = [
            ("America/New_York", "EST5EDT,M3.2.0,M11.1.0"),
            ("Europe/Berlin", "CET-1CEST,M3.5.0,M10.5.0/3"),
            ("Australia/Sydney", "AEST-10AEDT,M10.1.0,M4.1.0/3"),
            ("Europe/Moscow", "<+03>-3"),
        ];
        for (name, rule) in cases {
            let Ok(zone) = Zone::named(name) else {
                println!("SKIPPED: {name} is not in this computer's time zone files");
                continue;
            };
            let rule = Zone::posix(rule).unwrap();
            for hours in 0..(366 * 24) {
                let at = utc(2026, 1, 1, 0, 0) + hours * 3600;
                assert_eq!(zone.offset_at(at), rule.offset_at(at), "{name} at hour {hours} of 2026");
            }
        }
    }
}
