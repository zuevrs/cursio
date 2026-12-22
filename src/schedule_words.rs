//! What a schedule says in plain words, for the settings page: when it comes, when it comes next, how it last went,
//! and a line for each run in its history. The page draws them; what they say is decided here, without a window.

use crate::config::ScheduleConfig;
use crate::gitops::PrEvent;
use crate::runs::{self, Blame, Ending, Run, Status};
use crate::schedule::Spec;
use crate::scheduler::preview::Preview;
use crate::elapsed::{ago, span_fine, took_secs};
use crate::zone::{DAY, Zone, civil_from_days};

/// Seconds since 1970, now.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// A length of time as a person says it: `30 minutes`, `2 hours`, `1 day`; what is not whole in one unit is `1h 30m`.
fn long_span(seconds: i64) -> String {
    // Each unit is a counted noun with its hole, whole, as a table of a language finds the words of a row by the English one-form. Two to a line,
    // so that one marker stands for the four (it pardons its own line and the next).
    let (second, day) = (|n: i64| tr_n!(n, "{n} second", "{n} seconds"), |n: i64| tr_n!(n, "{n} day", "{n} days")); // words-allow: a cadence is said in whole words (`Every 2 hours`), which `crate::elapsed` has no row for
    let (hour, minute) = (|n: i64| tr_n!(n, "{n} hour", "{n} hours"), |n: i64| tr_n!(n, "{n} minute", "{n} minutes"));
    match seconds {
        s if s < 60 => second(s),
        s if s % 86_400 == 0 => day(s / 86_400),
        s if s % 3600 == 0 => hour(s / 3600),
        s if s % 60 == 0 && s < 3600 => minute(s / 60),
        s => span_fine(s),
    }
}

/// The days of a `weekly` as words: `mon,fri` is `Monday and Friday`. A word that is not a day's name stays as written.
fn day_names(days: &str) -> String {
    // The short name is what a schedule is written with, and stays; the long one is the English key of the day's name, asked for where it is said.
    const NAMES: [(&str, &str); 7] = [
        ("sun", tr_const!("Sunday")),
        ("mon", tr_const!("Monday")),
        ("tue", tr_const!("Tuesday")),
        ("wed", tr_const!("Wednesday")),
        ("thu", tr_const!("Thursday")),
        ("fri", tr_const!("Friday")),
        ("sat", tr_const!("Saturday")),
    ];
    let named: Vec<String> = days
        .split(',')
        .map(|day| {
            let lower = day.to_ascii_lowercase();
            NAMES.iter().find(|(short, _)| lower.starts_with(short)).map_or(day.to_string(), |(_, long)| tr!(*long).to_string())
        })
        .collect();
    match named.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => tr_f!("{rest} and {last}", rest = first.join(", "), last = last),
    }
}

/// The name of a month, 1 to 12, as a date in a line says it (`Nov`), in the words of the window's language: the twelve rows are the ones that the date of a message in a Thread asks for. Out of range, empty.
/// The spec's own month (`schedule::month_name`) is English, for it is read by the parser and said in its refusals; a date that a person reads goes through here.
pub fn short_month(month: i64) -> &'static str {
    const MONTHS: [&str; 12] = [
        tr_const!("Jan"),
        tr_const!("Feb"),
        tr_const!("Mar"),
        tr_const!("Apr"),
        tr_const!("May"),
        tr_const!("Jun"),
        tr_const!("Jul"),
        tr_const!("Aug"),
        tr_const!("Sep"),
        tr_const!("Oct"),
        tr_const!("Nov"),
        tr_const!("Dec"),
    ];
    usize::try_from(month - 1).ok().and_then(|at| MONTHS.get(at)).map_or("", |name| tr!(*name))
}

/// A moment as a list says it: `6 Nov 09:00`, and with its year (`6 Nov 2027 09:00`) when that is not `year_now`.
pub fn moment_words(wall: i64, year_now: i64) -> String {
    let (year, month, day) = civil_from_days(wall.div_euclid(DAY));
    let of_day = wall.rem_euclid(DAY);
    let year = if year == year_now { String::new() } else { format!(" {year}") };
    format!("{day} {}{year} {:02}:{:02}", short_month(month), of_day / 3600, of_day % 3600 / 60)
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
        Ok(Spec::Once { wall }) if crate::scheduler::once_ran(schedule, history) => tr_f!("Ran once, {when}", when = moment_words(wall, year_now)),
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
        Spec::Once { wall } => tr_f!("Once, {when}", when = moment_words(wall, year_now)),
        Spec::Every(seconds) => tr_f!("Every {span}", span = long_span(seconds)),
        Spec::FileChanged { glob, debounce } => tr_f!("When files that match {glob} change and are quiet for {span}", glob = glob, span = long_span(debounce)),
        Spec::AgentDone { rig, seat } => tr_f!("When {seat} of {rig} is done", seat = seat, rig = rig),
        Spec::AgentFailed { rig, seat } => tr_f!("When {seat} of {rig} fails", seat = seat, rig = rig),
        Spec::Github { event } => match event {
            PrEvent::Opened => tr!("When a pull request is opened").to_string(),
            PrEvent::ReviewRequested => tr!("When a review of a pull request is asked of you").to_string(),
            PrEvent::ChecksFailed => tr!("When the checks of one of your pull requests fail").to_string(),
        },
        Spec::At(_) => {
            let words: Vec<&str> = when.split_whitespace().collect();
            let first = words.first().map(|word| word.to_ascii_lowercase());
            match (first.as_deref(), words.as_slice()) {
                (Some("daily"), [_, time]) => tr_f!("Every day at {time}", time = time),
                (Some("weekdays"), [_, time]) => tr_f!("Every weekday at {time}", time = time),
                (Some("weekly"), [_, days, time]) => tr_f!("Every {days} at {time}", days = day_names(days), time = time),
                (Some("@hourly"), _) => tr!("Every hour").to_string(),
                (Some("@daily" | "@midnight"), _) => tr!("Every day at midnight").to_string(),
                (Some("@weekly"), _) => tr!("Every Sunday at midnight").to_string(),
                (Some("@monthly"), _) => tr!("On the first of every month at midnight").to_string(),
                (Some("@yearly" | "@annually"), _) => tr!("On the first of January at midnight").to_string(),
                _ => tr_f!("On the cron line {line}", line = when.trim()),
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
        tr_f!("today {time}", time = time)
    } else if date == tomorrow {
        tr_f!("tomorrow {time}", time = time)
    } else {
        format!("{weekday} {date} {time}")
    }
}

/// When a schedule comes next, in words: off, when it happens (an event), due now (it missed its time while nothing ran
/// it), or the time and how long to it. It is the first of the times that `Preview` tells.
pub fn next_words(schedule: &ScheduleConfig, history: &[Run], now: i64) -> String {
    match Preview::of_entry(schedule, history, now) {
        // One that the guard switched off says why, in the place where the others say when.
        Preview::Paused => match runs::guarded(history, &schedule.name) {
            Some(_) => tr_f!("Off after {n} failures in a row", n = runs::GUARD_AFTER),
            None => tr!("Off").to_string(),
        },
        Preview::Event => tr!("When it happens").to_string(),
        Preview::Missed { .. } => tr!("Due now").to_string(),
        Preview::Runs { zone, times } => match times.first() {
            Some(&due) => tr_f!("{time} (in {span})", time = at_words(&zone, now, due), span = span_fine(due - now)),
            None => tr!("Never").to_string(),
        },
        Preview::Spent | Preview::Wrong(_) => tr!("Never").to_string(),
    }
}

/// The first line of what a run said, if it said anything.
fn first_line(note: &Option<String>) -> Option<&str> {
    note.as_deref().and_then(|note| note.lines().map(str::trim).find(|line| !line.is_empty()))
}

/// The ONE word that says how a run stands or ended, the same on the rail's card, the Automations page, the bar's list and in every line of a history: `Said` (it ran to its end
/// and has something to read), `Quiet` (its free check printed nothing, so nothing was started), `Failed` (it failed, or was still going at its time limit), `Missed` (its time
/// passed while nothing ran it) and `Skipped` (the run before it was still going), and `Running` or `Needs you` while it is not over.
pub fn ending_word(ending: Ending) -> &'static str {
    match ending {
        Ending::Running => tr!("Running"),
        Ending::NeedsYou => tr!("Needs you"),
        Ending::Said => tr!("Said"),
        Ending::Quiet => tr!("Quiet"),
        Ending::Failed => tr!("Failed"),
        Ending::Missed => tr!("Missed"),
        Ending::Skipped => tr!("Skipped"),
    }
}

/// The one word of a run (`ending_word`).
pub fn word_of(run: &Run) -> &'static str {
    ending_word(run.ending())
}

/// How the last run of a schedule went, in words: "Said 5m ago, took 2s", "Failed 3m ago: exit 3", or that it has not run.
pub fn last_words(history: &[Run], name: &str, now: i64) -> String {
    let Some(run) = runs::last_run(history, name) else {
        return tr!("Not run yet").to_string();
    };
    let when = ago(now - run.at());
    let said = first_line(&run.note).map(|line| format!(": {line}")).unwrap_or_default();
    match run.status {
        Status::Running => tr_f!("Running for {took}", took = took_secs(now - run.started)),
        Status::NeedsYou => tr_f!("Needs you, asked {when}{said}", when = when, said = said),
        Status::Done => tr_f!("Said {when}, took {took}", when = when, took = took_secs(run.finished.unwrap_or(run.started) - run.started)),
        // A run that was still going at its limit failed, and its note says how long it had been going.
        Status::Failed | Status::TimedOut => tr_f!("Failed {when}{said}", when = when, said = said),
        Status::Skipped if run.ending() == Ending::Missed => tr_f!("Missed {when}{said}", when = when, said = said),
        Status::Skipped => tr_f!("Skipped {when}{said}", when = when, said = said),
        Status::Quiet => tr_f!("Quiet {when}", when = when),
    }
}

/// What started a run, in words.
fn why_words(why: &str) -> String {
    if let Some((event, number)) = crate::scheduler::github::pull_request_of(why) {
        return match event {
            PrEvent::Opened => tr_f!("by pull request #{number} being opened", number = number),
            PrEvent::ReviewRequested => tr_f!("by a review of pull request #{number} being asked of you", number = number),
            PrEvent::ChecksFailed => tr_f!("by the checks of pull request #{number} failing", number = number),
        };
    }
    let words = match why {
        "schedule" => tr!("on its time"),
        "catch-up" => tr!("late, after the time was missed"),
        "manual" => tr!("by hand"),
        "file_changed" => tr!("by a change in the files"),
        "agent_done" => tr!("by an agent that finished"),
        "agent_failed" => tr!("by an agent that failed"),
        // What is told when GitHub could not be asked, or came with more pull requests than start runs (`scheduler::github`).
        "github" => tr!("asking GitHub"),
        other => other,
    };
    words.to_string()
}

/// What a failure that was not the run's own says it was, in the few words that stand in front of the reason under an Automation: the provider's service was busy, a limit was reached, the
/// connection was lost. They are the Thread's own words for the same causes, so that one cause has one wording. Nothing for the run's own failure.
pub fn blame_words(blame: Blame) -> Option<&'static str> {
    match blame {
        Blame::Itself => None,
        Blame::Provider => Some(tr!("The service is busy")),
        Blame::Limit => Some(tr!("A limit was reached")),
        Blame::Network => Some(tr!("The connection was lost")),
    }
}

/// What the card of an Automation says once the guard has switched it off: why it is off, and what to do.
pub fn guard_words() -> String {
    tr_f!("Switched off after {n} failures in a row. Switch it on to try again.", n = runs::GUARD_AFTER)
}

/// A line of a schedule's history: how it ended, when, how long it took, what started it, and what it said. The guard's line is not a run: it says that it switched the
/// Automation off.
pub fn history_words(run: &Run, now: i64) -> String {
    if run.is_guard() {
        return tr_f!("Switched off, {when}: after {n} failures in a row", when = ago(now - run.at()), n = runs::GUARD_AFTER);
    }
    let status = word_of(run);
    let when = ago(now - run.at());
    let why = why_words(&run.why);
    // A quiet run says in its word that its check had nothing to tell, and its note would only say it again.
    let said = if run.status == Status::Quiet { String::new() } else { first_line(&run.note).map(|line| format!(": {line}")).unwrap_or_default() };
    // A run that a start of the server ended has the end of its line from when the server was found stopped: that is no time that it took.
    match (run.finished, !matches!(run.status, Status::Skipped | Status::Quiet) && !run.end_unknown()) {
        (Some(end), true) => tr_f!("{status}, {when}, took {took}, {why}{said}", status = status, when = when, took = took_secs(end - run.started), why = why, said = said),
        _ => tr_f!("{status}, {when}, {why}{said}", status = status, when = when, why = why, said = said),
    }
}

/// Whether the reason a run was started is news in a list of the runs of one schedule: the reasons that each of its runs has by the kind of schedule it is (its time, a change in the files, an agent that
/// finished or failed) are what the words of its time already say, and a line of the list that said them again would be the same words six times.
fn why_is_news(why: &str) -> bool {
    !matches!(why, "schedule" | "file_changed" | "agent_done" | "agent_failed")
}

/// A line of a schedule's history as the open row of the settings window draws it, where the closed row above has already said some of it: `status_told` leaves out the word of how the run
/// ended (the closed row says it for the newest run when it is not the quiet kind), `said_told` leaves out the first line of the run's note (the line under the closed row has the reason of a
/// failure), and the reason a run was started is left out where it is the schedule's own kind (`why_is_news`). What is left of the newest run is when it was and how long it took.
pub fn history_row_words(run: &Run, now: i64, status_told: bool, said_told: bool) -> String {
    if run.is_guard() {
        return history_words(run, now);
    }
    let when = ago(now - run.at());
    let timed = match (run.finished, !matches!(run.status, Status::Skipped | Status::Quiet) && !run.end_unknown()) {
        (Some(end), true) => tr_f!("{ago}, took {took}", ago = when, took = took_secs(end - run.started)),
        _ => when,
    };
    let mut parts = Vec::new();
    if !status_told {
        parts.push(word_of(run).to_string());
    }
    parts.push(timed);
    if why_is_news(&run.why) {
        parts.push(why_words(&run.why));
    }
    let said = if run.status == Status::Quiet || said_told { String::new() } else { first_line(&run.note).map(|line| format!(": {line}")).unwrap_or_default() };
    format!("{}{said}", parts.join(", "))
}

/// What a schedule starts, in words: `Runs sh -c 'echo hi' in ~/app`, `Starts claude in ~/app`; and on
/// which computer, when it is not this one.
pub fn what_words(schedule: &ScheduleConfig) -> String {
    // Three short phrases that stand one after another: what it starts, in which folder, on which computer.
    let place = schedule.project_dir().map(|dir| tr_f!("in {dir}", dir = dir));
    let there = schedule.machine_name().map(|machine| tr_f!("on {machine}", machine = machine));
    let (what, place) = if let Some(command) = schedule.command_text() {
        (tr_f!("Runs {command}", command = command), place)
    } else if let Some(agent) = schedule.agent_name() {
        (tr_f!("Starts {agent}", agent = agent), place)
    } else {
        (tr!("Starts nothing").to_string(), None)
    };
    [Some(what), place, there].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// The newest runs of a schedule, newest first.
pub fn history_of<'a>(history: &'a [Run], name: &str, most: usize) -> Vec<&'a Run> {
    let mut runs: Vec<&Run> = history.iter().filter(|run| run.schedule == name).collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.id));
    runs.truncate(most);
    runs
}

pub mod summary;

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
            finding: None,
            spent: None,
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
        assert_eq!(when_words("on agent_failed \"duo/builder\""), "When builder of duo fails");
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
        let said = last_words(&history, "other", now);
        assert!(said.starts_with(word_of(&history[2])) && said.ends_with(" 1m ago, took 1s"), "the word of the run, when it ended, and how long it took: {said}");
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

    #[test]
    fn a_run_that_a_start_of_the_server_ended_says_no_time_that_it_took() {
        // The server stopped and was found so seven hours and thirteen minutes after the run began: the end of its line is when it was found, and no time that the run took.
        let found = 9_000 + 7 * 3600 + 13 * 60;
        let ended = |note: &str| run(1, "nightly", Status::Failed, 9_000, Some(found), Some(note));
        let hours = took_secs(found - 9_000);
        for note in [runs::STOPPED_BEFORE_SEAT, runs::STOPPED_WHILE_RAN] {
            let lost = ended(note);
            let (whole_line, open_row) = (history_words(&lost, found + 60), history_row_words(&lost, found + 60, false, false));
            assert!(!whole_line.contains(&hours) && !open_row.contains(&hours), "{whole_line} / {open_row}");
        }
        // Any other failure keeps the time that it took, so the check above can fail.
        let other = ended("exit 3");
        assert!(history_words(&other, found + 60).contains(&hours) && history_row_words(&other, found + 60, false, false).contains(&hours));
    }
}

#[cfg(test)]
mod once_tests;

#[cfg(test)]
mod one_word_tests;

#[cfg(test)]
mod guard_tests;

#[cfg(test)]
mod dates_tests;

#[cfg(test)]
mod summary_tests;

#[cfg(test)]
mod spent_tests;
