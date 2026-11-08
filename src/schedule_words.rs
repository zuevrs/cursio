//! What a schedule says in plain words, for the settings page: when it comes, when it comes next, how it last went,
//! and a line for each run in its history. The page draws them; what they say is decided here, without a window.

use crate::config::ScheduleConfig;
use crate::runs::{Run, Status};
use crate::schedule::{Spec, month_name};
use crate::elapsed::{ago, span_fine, took_secs};
use crate::zone::{DAY, Zone, civil_from_days};

/// Seconds since 1970, now.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// A length of time as a person says it: `30 minutes`, `2 hours`, `1 day`; what is not whole in one unit is `1h 30m`.
fn long_span(seconds: i64) -> String {
    let unit = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match seconds {
        s if s < 60 => unit(s, "second"),
        s if s % 86_400 == 0 => unit(s / 86_400, "day"),
        s if s % 3600 == 0 => unit(s / 3600, "hour"),
        s if s % 60 == 0 && s < 3600 => unit(s / 60, "minute"),
        s => span_fine(s),
    }
}

/// The days of a `weekly` as words: `mon,fri` is `Monday and Friday`. A word that is not a day's name stays as written.
fn day_names(days: &str) -> String {
    const NAMES: [(&str, &str); 7] = [
        ("sun", "Sunday"),
        ("mon", "Monday"),
        ("tue", "Tuesday"),
        ("wed", "Wednesday"),
        ("thu", "Thursday"),
        ("fri", "Friday"),
        ("sat", "Saturday"),
    ];
    let named: Vec<String> = days
        .split(',')
        .map(|day| {
            let lower = day.to_ascii_lowercase();
            NAMES.iter().find(|(short, _)| lower.starts_with(short)).map_or(day.to_string(), |(_, long)| long.to_string())
        })
        .collect();
    match named.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A moment as a list says it: `6 Nov 09:00`, and with its year (`6 Nov 2027 09:00`) when that is not `year_now`.
pub fn moment_words(wall: i64, year_now: i64) -> String {
    let (year, month, day) = civil_from_days(wall.div_euclid(DAY));
    let of_day = wall.rem_euclid(DAY);
    let year = if year == year_now { String::new() } else { format!(" {year}") };
    let name = month_name(month);
    format!("{day} {}{year} {:02}:{:02}", name.get(..3).unwrap_or(&name), of_day / 3600, of_day % 3600 / 60)
}

/// The year it is on this computer's clock, which a moment is told without when it is that year's.
fn this_year() -> i64 {
    civil_from_days(Zone::local().local_of(unix_now()).div_euclid(DAY)).0
}

/// When a schedule comes, in words: `every 30m` is "Every 30 minutes", `weekly mon,fri 10:00` is "Every Monday and Friday
/// at 10:00", `on file_changed "src/**"` is "When files that match src/** change", `at 2026-11-06 09:00` is "Once, 6 Nov 09:00". A cron line
/// is shown as it was written, and what is not a schedule at all is given back as it was typed.
pub fn when_words(when: &str) -> String {
    when_words_in(when, this_year())
}

/// What the list says a schedule starts at: `when_words`, except for a moment that has run (`scheduler::once_ran`: the entry is told done, or the
/// history has the run of its time), which says so, `Ran once, 6 Nov 09:00`.
pub fn when_line(schedule: &ScheduleConfig, history: &[Run]) -> String {
    when_line_in(schedule, history, this_year())
}

/// `when_line` for a clock whose year is `year_now`.
pub fn when_line_in(schedule: &ScheduleConfig, history: &[Run], year_now: i64) -> String {
    match Spec::parse(&schedule.when) {
        Ok(Spec::Once { wall }) if crate::scheduler::once_ran(schedule, history) => format!("Ran once, {}", moment_words(wall, year_now)),
        _ => when_words_in(&schedule.when, year_now),
    }
}

/// `when_words` for a clock whose year is `year_now`: the only thing in it that depends on the clock.
pub fn when_words_in(when: &str, year_now: i64) -> String {
    let parsed = match Spec::parse(when) {
        Ok(spec) => spec,
        Err(_) => return when.trim().to_string(),
    };
    match parsed {
        Spec::Once { wall } => format!("Once, {}", moment_words(wall, year_now)),
        Spec::Every(seconds) => format!("Every {}", long_span(seconds)),
        Spec::FileChanged { glob, debounce } => format!("When files that match {glob} change and are quiet for {}", long_span(debounce)),
        Spec::AgentDone { rig, seat } => format!("When {seat} of {rig} is done"),
        Spec::At(_) => {
            let words: Vec<&str> = when.split_whitespace().collect();
            let first = words.first().map(|word| word.to_ascii_lowercase());
            match (first.as_deref(), words.as_slice()) {
                (Some("daily"), [_, time]) => format!("Every day at {time}"),
                (Some("weekdays"), [_, time]) => format!("Every weekday at {time}"),
                (Some("weekly"), [_, days, time]) => format!("Every {} at {time}", day_names(days)),
                (Some("@hourly"), _) => "Every hour".to_string(),
                (Some("@daily" | "@midnight"), _) => "Every day at midnight".to_string(),
                (Some("@weekly"), _) => "Every Sunday at midnight".to_string(),
                (Some("@monthly"), _) => "On the first of every month at midnight".to_string(),
                (Some("@yearly" | "@annually"), _) => "On the first of January at midnight".to_string(),
                _ => format!("On the cron line {}", when.trim()),
            }
        }
    }
}

/// When a time is, on the clock of a zone, as it is said in a day or two: `today 14:30`, `tomorrow 09:00`, `Tue 2026-10-20 10:00`.
fn at_words(zone: &Zone, now: i64, at: i64) -> String {
    // `Tue 2026-10-13 14:30 +03:00`: the day's name, its date, the time, the offset.
    let split = |shown: String| {
        let mut parts = shown.split(' ').map(str::to_string);
        (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default())
    };
    let (weekday, date, time) = split(zone.show(at));
    let today = split(zone.show(now)).1;
    let tomorrow = split(zone.show(now + 86_400)).1;
    if date == today {
        format!("today {time}")
    } else if date == tomorrow {
        format!("tomorrow {time}")
    } else {
        format!("{weekday} {date} {time}")
    }
}

/// When a schedule comes next, in words: off, when it happens (an event), due now (it missed its time while nothing ran
/// it), or the time and how long to it.
pub fn next_words(schedule: &ScheduleConfig, history: &[Run], now: i64) -> String {
    if !schedule.enabled {
        return "Off".to_string();
    }
    if schedule.spec().is_ok_and(|spec| spec.is_event()) {
        return "When it happens".to_string();
    }
    let Ok(zone) = schedule.zone() else {
        return "Never".to_string();
    };
    match crate::schedule_cmd::next_due(schedule, history, now) {
        Some(due) if due <= now => "Due now".to_string(),
        Some(due) => format!("{} (in {})", at_words(&zone, now, due), span_fine(due - now)),
        None => "Never".to_string(),
    }
}

/// The first line of what a run said, if it said anything.
fn first_line(note: &Option<String>) -> Option<&str> {
    note.as_deref().and_then(|note| note.lines().map(str::trim).find(|line| !line.is_empty()))
}

/// How the last run of a schedule went, in words: "Done 5m ago, took 2s", "Failed 3m ago: exit 3", or that it has not run.
pub fn last_words(history: &[Run], name: &str, now: i64) -> String {
    let Some(run) = history.iter().filter(|run| run.schedule == name).max_by_key(|run| run.id) else {
        return "Not run yet".to_string();
    };
    let when = ago(now - run.at());
    let said = first_line(&run.note).map(|line| format!(": {line}")).unwrap_or_default();
    match run.status {
        Status::Running => format!("Running for {}", took_secs(now - run.started)),
        Status::NeedsYou => format!("Needs you, asked {when}{said}"),
        Status::Done => format!("Done {when}, took {}", took_secs(run.finished.unwrap_or(run.started) - run.started)),
        Status::Failed => format!("Failed {when}{said}"),
        Status::TimedOut => format!("Timed out {when}"),
        Status::Skipped => format!("Skipped {when}{said}"),
    }
}

/// What started a run, in words.
fn why_words(why: &str) -> &str {
    match why {
        "schedule" => "on its time",
        "catch-up" => "late, after the time was missed",
        "manual" => "by hand",
        "file_changed" => "by a change in the files",
        "agent_done" => "by an agent that finished",
        other => other,
    }
}

/// A line of a schedule's history: how it ended, when, how long it took, what started it, and what it said.
pub fn history_words(run: &Run, now: i64) -> String {
    let word = run.status.word();
    let mut head = word[..1].to_uppercase() + &word[1..];
    head.push_str(&format!(", {}", ago(now - run.at())));
    if let (Some(end), true) = (run.finished, run.status != Status::Skipped) {
        head.push_str(&format!(", took {}", took_secs(end - run.started)));
    }
    let said = first_line(&run.note).map(|line| format!(": {line}")).unwrap_or_default();
    format!("{head}, {}{said}", why_words(&run.why))
}

/// What a schedule starts, in words: `Runs sh -c 'echo hi' in ~/app`, `Starts claude in ~/app`; and on
/// which computer, when it is not this one.
pub fn what_words(schedule: &ScheduleConfig) -> String {
    let place = schedule.project_dir().map(|dir| format!(" in {dir}")).unwrap_or_default();
    let there = schedule.machine_name().map(|machine| format!(" on {machine}")).unwrap_or_default();
    let what = if let Some(command) = schedule.command_text() {
        format!("Runs {command}{place}")
    } else if let Some(agent) = schedule.agent_name() {
        format!("Starts {agent}{place}")
    } else {
        "Starts nothing".to_string()
    };
    format!("{what}{there}")
}

/// The newest runs of a schedule, newest first.
pub fn history_of<'a>(history: &'a [Run], name: &str, most: usize) -> Vec<&'a Run> {
    let mut runs: Vec<&Run> = history.iter().filter(|run| run.schedule == name).collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    runs.truncate(most);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, schedule: &str, status: Status, started: i64, finished: Option<i64>, note: Option<&str>) -> Run {
        Run {
            id,
            schedule: schedule.to_string(),
            started,
            finished,
            status,
            why: "manual".to_string(),
            seats: Vec::new(),
            note: note.map(str::to_string),
            read: false,
        }
    }

    fn config(when: &str, enabled: bool) -> ScheduleConfig {
        // A literal string: the time of an event has quotes of its own.
        let text = format!("[[schedule]]\nname = \"nightly\"\nwhen = '{when}'\ncommand = \"true\"\nenabled = {enabled}\n");
        crate::config::Config::parse(&text).unwrap().schedules.list.remove(0)
    }

    #[test]
    fn when_is_told_as_a_person_would_say_it() {
        assert_eq!(when_words("every 30m"), "Every 30 minutes");
        assert_eq!(when_words("every 1h"), "Every 1 hour");
        assert_eq!(when_words("every 2h"), "Every 2 hours");
        assert_eq!(when_words("every 1d"), "Every 1 day");
        assert_eq!(when_words("daily 09:00"), "Every day at 09:00");
        assert_eq!(when_words("weekdays 18:30"), "Every weekday at 18:30");
        assert_eq!(when_words("weekly mon 10:00"), "Every Monday at 10:00");
        assert_eq!(when_words("weekly mon,wed,fri 10:00"), "Every Monday, Wednesday and Friday at 10:00");
        assert_eq!(when_words("@daily"), "Every day at midnight");
        assert_eq!(when_words("0 9 * * 1-5"), "On the cron line 0 9 * * 1-5");
        assert_eq!(when_words("on file_changed \"src/**/*.rs\""), "When files that match src/**/*.rs change and are quiet for 30 seconds");
        assert_eq!(when_words("on agent_done \"duo/builder\""), "When builder of duo is done");
        assert_eq!(when_words("sometimes"), "sometimes", "what is no schedule is given back as it was typed");
    }

    #[cfg(unix)]
    #[test]
    fn what_a_schedule_starts_is_told_with_where() {
        let read = |body: &str| {
            let text = format!("[[machine]]\nname = \"box\"\nhost = \"me@box\"\n[[schedule]]\nname = \"s\"\nwhen = \"every 1h\"\n{body}\n");
            crate::config::Config::parse(&text).unwrap().schedules.list.remove(0)
        };
        let command = read("command = \"sh -c 'echo hi'\"\nproject = \"~/app\"");
        assert_eq!(what_words(&command), "Runs sh -c 'echo hi' in ~/app");
        assert_eq!(what_words(&read("agent = \"claude\"\nproject = \"~/app\"\nmachine = \"box\"")), "Starts claude in ~/app on box");
        assert_eq!(what_words(&read("agent = \"claude\"")), "Starts claude");
    }

    #[test]
    fn the_next_time_says_off_event_or_how_long() {
        let now = 1_800_000_000;
        assert_eq!(next_words(&config("every 30m", false), &[], now), "Off");
        assert_eq!(next_words(&config("on file_changed \"*.md\"", true), &[], now), "When it happens");
        let soon = next_words(&config("every 30m", true), &[], now);
        assert!(soon.ends_with("(in 30m)"), "{soon}");
        // What it missed while nothing ran it is due at once.
        let late = [run(1, "nightly", Status::Done, now - 7200, Some(now - 7190), None)];
        let mut late_run = late[0].clone();
        late_run.why = "schedule".to_string();
        assert_eq!(next_words(&config("every 30m", true), &[late_run], now), "Due now");
    }

    #[test]
    fn the_last_run_is_told_by_how_it_ended() {
        let now = 10_000;
        assert_eq!(last_words(&[], "nightly", now), "Not run yet");
        let history = [
            run(1, "nightly", Status::Done, 9_000, Some(9_002), None),
            run(2, "nightly", Status::Failed, 9_700, Some(9_701), Some("exit 3\nmore")),
            run(3, "other", Status::Done, 9_900, Some(9_901), None),
        ];
        assert_eq!(last_words(&history, "nightly", now), "Failed 4m ago: exit 3", "the newest run of that schedule, and the first line of what it said");
        assert_eq!(last_words(&history, "other", now), "Done 1m ago, took 1s");
        let going = [run(4, "nightly", Status::Running, 9_950, None, None)];
        assert_eq!(last_words(&going, "nightly", now), "Running for 50s");
        let asks = [run(5, "nightly", Status::NeedsYou, 9_400, None, Some("Run it?"))];
        assert_eq!(last_words(&asks, "nightly", now), "Needs you, asked 10m ago: Run it?");
    }

    #[test]
    fn the_history_of_a_schedule_is_its_newest_runs_first_and_each_is_a_line() {
        let now = 10_000;
        let history = [
            run(1, "nightly", Status::Done, 9_000, Some(9_002), None),
            run(2, "nightly", Status::Failed, 9_700, Some(9_701), Some("exit 3")),
            run(3, "other", Status::Done, 9_900, Some(9_901), None),
            run(4, "nightly", Status::Skipped, 9_950, Some(9_950), Some("the run before it was still going")),
        ];
        let newest: Vec<u64> = history_of(&history, "nightly", 2).iter().map(|run| run.id).collect();
        assert_eq!(newest, [4, 2]);
        assert_eq!(history_words(&history[1], now), "Failed, 4m ago, took 1s, by hand: exit 3");
        assert_eq!(history_words(&history[3], now), "Skipped, just now, by hand: the run before it was still going");
    }
}

#[cfg(test)]
mod once_tests;
