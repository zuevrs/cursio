//! `cursio schedule`: the schedules of the config, when each runs next, what each did, and a way to start one now or to
//! switch one off. With `--machine NAME` it is the same on another computer (`main.rs` runs it there).

use crate::config::{self, Config, ScheduleConfig};
use crate::config_edit::{self, Change, Setting};
use crate::control::Args;
use crate::runs::{self, Run, Status};
use crate::schedule::{self, Spec};
use crate::elapsed::{span_fine, took_secs};
use crate::scheduler;
use crate::server::{self, Line};
use crate::wire::{Reply, Request};
use crate::zone::{Unix, Zone};

pub(crate) const USAGE: &str = "\
usage: cursio schedule list [--json]
           the schedules of the config, when each runs next, and how it last went
       cursio schedule run NAME
           start a run now, as if it were due (also one that is off)
       cursio schedule history [NAME] [--json] [-n COUNT]
           what the runs did, newest first (the last 20 by default)
       cursio schedule add NAME --when TIME --agent LINE [--prompt TEXT] [--project DIR] [--queue]
       cursio schedule add NAME --when TIME --command LINE [--project DIR] [--queue]
           make an automation: from a terminal of your own it is written to the config; from an agent it only asks, and the person says yes on a card
       cursio schedule edit NAME [--rename NEW] [--when TIME] [--agent LINE] [--prompt TEXT] [--command LINE] [--project DIR] [--queue|--skip]
           change what one says: a word that is left out stays as it is, and an empty one is taken out
       cursio schedule remove NAME
           take one out of the config (what it ran stays in the history)
       cursio schedule enable|disable NAME
           switch a schedule on or off in the config, keeping the rest of the file as it is
       cursio schedule check \"SPEC\" [--tz ZONE]
           read a `when`, and say when it would run next (the next five times)
       any of them: --machine NAME, on another computer (but an agent makes, changes and removes automations from its own pane only)
       (the window calls a schedule an automation, and `cursio automation` is the same command)

A schedule is a [[schedule]] in the config: a name, a `when` (`every 30m`, `daily 09:00`,
`weekdays 18:30`, `weekly mon 10:00`, a cron line, `on file_changed \"src/**/*.rs\" debounce 30s`,
`on agent_done \"NAME/SEAT\"`, `on agent_failed \"NAME/SEAT\"`, `on github pr_opened`), and what it
starts: an `agent` or a `command` with a `project`. `on agent_failed` starts a rescuer once for each
failure of that agent, and not again for an agent that fails straight after it, before it has
finished a turn. `on github` also takes `review_requested` and `checks_failed`: the
session server asks the `gh` you are signed in with, in the `project`, about once a minute, and
each pull request that is news starts one run (an agent is told its number, and no more).
The session server keeps them: it must be running (it stays up while a schedule
is on). `cursio doctor` says what is wrong with the ones that cannot run.
";

pub fn command(args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        None => {
            eprint!("{USAGE}");
            return 2;
        }
        Some("--help" | "-h" | "help") => {
            print!("{USAGE}");
            return 0;
        }
        Some("list") => list(&args[1..]),
        Some("run") => run(&args[1..]),
        Some("history") => history(&args[1..]),
        Some(verb @ ("add" | "edit" | "remove")) => crate::schedule_make::command(verb, &args[1..]),
        Some("enable") => switch(&args[1..], true),
        Some("disable") => switch(&args[1..], false),
        Some("check") => check(&args[1..]),
        Some(other) => Err(format!("`{other}` is not something to do with schedules\n\n{USAGE}")),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("cursio: {message}");
            1
        }
    }
}

fn unix_now() -> Unix {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// The config, with what is wrong in it said on the way.
fn read_config() -> Config {
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    for problem in &config.schedules.problems {
        eprintln!("cursio: {problem}");
    }
    config
}

/// Lines in columns: every cell but the last of a row is as wide as the widest of its column, and two spaces more. A width is in the cells of a
/// terminal (a han takes two, a mark that goes on its letter none), and not in `char`s, or a name in Chinese would push the next column away.
fn table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| rows.iter().filter_map(|row| row.get(column)).map(|cell| unicode_width::UnicodeWidthStr::width(cell.as_str())).max().unwrap_or(0))
        .collect();
    let mut out = String::new();
    for row in rows {
        let mut line = String::new();
        for (column, cell) in row.iter().enumerate() {
            line.push_str(cell);
            if column + 1 < row.len() {
                line.push_str(&" ".repeat(widths[column] - unicode_width::UnicodeWidthStr::width(cell.as_str()) + 2));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// When a schedule is next due, from when it last ran as the session server finds it: what it missed while it was off
/// is due now.
pub(crate) fn next_due(schedule: &ScheduleConfig, history: &[Run], now: Unix) -> Option<Unix> {
    let spec = schedule.spec().ok()?;
    let zone = schedule.zone().ok()?;
    // A moment has one time: it is due until it has run, and not after it. What was missed while the server was off is made up within the same
    // twelve hours as the other automations, and a moment that is later than that is only told as missed when the server starts. One that came before
    // the Automation was switched on again is not due: the server that goes on and the one that starts again do not run it either.
    let mark = scheduler::armed_at(&schedule.name);
    if matches!(spec, schedule::Spec::Once { .. }) {
        if scheduler::once_ran(schedule, history) {
            return None;
        }
        let at = schedule::instant_of(&spec, &zone)?;
        if scheduler::behind_the_mark(at, mark, now) {
            return None;
        }
        return (at + scheduler::CATCH_UP >= now).then_some(at);
    }
    let after = scheduler::counted_from(history, &schedule.name, now, mark).unwrap_or(now);
    schedule::next_after(&spec, after, &zone)
}

fn last_run<'a>(history: &'a [Run], name: &str) -> Option<&'a Run> {
    runs::last_run(history, name)
}

fn stamp(at: Unix) -> String {
    Zone::local().show(at)
}

/// How a run went, in a few words.
fn went(run: &Run, now: Unix) -> String {
    match run.finished {
        Some(end) if !matches!(run.status, Status::Skipped | Status::Quiet) && !run.end_unknown() => format!("{}, {} ({} long)", run.ending().word(), stamp(run.started), took_secs(end - run.started)),
        Some(_) => format!("{}, {}", run.ending().word(), stamp(run.started)),
        None => format!("{}, since {} ({})", run.ending().word(), stamp(run.started), took_secs(now - run.started)),
    }
}

/// One schedule as `list --json` says it. Every schedule has every key (`cli_contract_tests/shapes/schedule-list.json`): `agent_known` is whether the
/// agent word names an agent that a card knows, and `null` where the schedule starts a command and has no agent word, so that a script can tell a
/// misspelled name before the night it fails.
pub(crate) fn list_item(schedule: &ScheduleConfig, due: Option<Unix>, next: &str, last: Option<&Run>) -> serde_json::Value {
    serde_json::json!({
        "name": schedule.name,
        "when": schedule.when,
        "tz": schedule.tz,
        "enabled": schedule.enabled,
        "next": due,
        "next_text": next,
        "last": last,
        "agent_known": schedule.agent_name().map(crate::schedule_agent_word::agent_known),
    })
}

/// The lines under the table of `list` for the schedules whose agent word no card names: the same sentence that the form of an Automation says
/// under its field (`schedule_agent_word::AGENT_UNKNOWN`), with the schedule and the word that it is about.
pub(crate) fn unknown_agent_lines(list: &[ScheduleConfig]) -> Vec<String> {
    list.iter().filter_map(|schedule| crate::schedule_agent_word::agent_listing_note(&schedule.name, schedule.agent_name()?)).collect()
}

fn list(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio schedule list [--json]".to_string());
    }
    let config = read_config();
    let history = history_in(&runs::path()).unwrap_or_else(|words| {
        // The schedules are listed all the same, but what they say of the last runs (and of an Automation that was switched off after its failures) is not what happened: that is said, on the side where the table is not.
        eprintln!("cursio: {words}");
        Vec::new()
    });
    let now = unix_now();
    let mut rows = vec![vec!["NAME".to_string(), "WHEN".into(), "NEXT".into(), "LAST".into()]];
    let mut json = Vec::new();
    for schedule in &config.schedules.list {
        let event = schedule.spec().is_ok_and(|spec| spec.is_event());
        let due = (schedule.enabled && !event).then(|| next_due(schedule, &history, now)).flatten();
        let next = match (schedule.enabled, event, due) {
            // One that the guard switched off says why, where the others say when.
            (false, _, _) if runs::guarded(&history, &schedule.name).is_some() => format!("off (after {} failures in a row)", runs::GUARD_AFTER),
            (false, _, _) => "off".to_string(),
            (_, true, _) => "when it happens".to_string(),
            (_, _, Some(due)) if due <= now => "due now".to_string(),
            (_, _, Some(due)) => format!("{} (in {})", schedule.zone().map_or_else(|_| stamp(due), |zone| zone.show(due)), span_fine(due - now)),
            _ => "never".to_string(),
        };
        let last = last_run(&history, &schedule.name);
        rows.push(vec![
            schedule.name.clone(),
            schedule.when.clone(),
            next.clone(),
            last.map_or("-".to_string(), |run| went(run, now)),
        ]);
        json.push(list_item(schedule, due, &next, last));
    }
    if args.flag(&["--json"]) {
        println!("{}", serde_json::to_string_pretty(&json).map_err(|error| error.to_string())?);
        return Ok(0);
    }
    if config.schedules.list.is_empty() {
        println!("no schedules: add a [[schedule]] to {} (see `cursio schedule --help`)", config::config_path().display());
        return Ok(0);
    }
    print!("{}", table(&rows));
    let unknown = unknown_agent_lines(&config.schedules.list);
    if !unknown.is_empty() {
        println!();
        for line in unknown {
            println!("{line}");
        }
    }
    if matches!(server::probe(), server::Probe::NotRunning) {
        println!("\nthe session server is not running: schedules start only while it does (any pane started in Cursio starts it)");
    }
    Ok(0)
}

/// Asks the standing session server (started if it is not there) to start a run of a schedule now: what it says of it, or
/// why it did not. The command line, the settings and the palette all ask this way.
pub(crate) fn ask_to_run(name: &str) -> Result<String, String> {
    let mut line = Line::open(true).map_err(|error| no_server_words(&error))?;
    match line.call(&Request::RunSchedule { name: name.to_string() }).map_err(|error| no_answer_words(&error))? {
        Reply::Text { text, .. } => Ok(text),
        Reply::Error { message, .. } => Err(message),
        _ => Err("the session server answered something else".to_string()),
    }
}

/// What a person is told when the session server cannot be reached to run a schedule: the cause in words (`io_words`), never the system's
/// own text with its `(os error 2)`.
pub(crate) fn no_server_words(error: &std::io::Error) -> String {
    format!("no session server to run it ({})", crate::io_words::why(error))
}

/// What a person is told when the session server was reached and did not answer.
pub(crate) fn no_answer_words(error: &std::io::Error) -> String {
    format!("the session server did not answer: {}", crate::io_words::why(error))
}

fn run(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [name] = args.words.as_slice() else {
        return Err("which schedule? `cursio schedule run NAME`".to_string());
    };
    println!("{}", ask_to_run(name)?);
    Ok(0)
}

/// The runs in the history file at `path`, or what a person is told when the file is there and the disk will not give it: another program has it, the rights are not the user's, it is a
/// folder, it is too large to be one. That is no history with nothing in it, which `no runs yet` and `[]` would say. A file that is not there, or has no run in it, is an empty history.
fn history_in(path: &std::path::Path) -> Result<Vec<Run>, String> {
    runs::try_load(path).map_err(|error| format!("the history of runs ({}) could not be read: {}", path.display(), crate::io_words::why_at(path, &error)))
}

/// One line of the history.
fn history_line(run: &Run, now: Unix) -> String {
    let took = match run.finished {
        // The end of a run that a start of the server ended is when the server was found stopped, which is no time that the run took.
        Some(_) if run.end_unknown() => "not known".to_string(),
        Some(end) => took_secs(end - run.started),
        None => format!("{} so far", took_secs(now - run.started)),
    };
    let note = run.note.as_deref().map(|note| format!("  {}", note.lines().next().unwrap_or(""))).unwrap_or_default();
    // The name is padded to 20 cells by hand: `{:<20}` counts `char`s.
    let room = " ".repeat(20usize.saturating_sub(unicode_width::UnicodeWidthStr::width(run.schedule.as_str())));
    format!("{:>4}  {}{room} {:<9}  {}  {:>11}  {}{note}", run.id, run.schedule, run.ending().word(), stamp(run.started), took, run.why)
}

/// A run as `history --json` says it: the keys that the file of runs leaves out when a run has nothing to say (and the `machine` of a seat) are
/// there, `null` (or an empty list), so that every run of the document has the same keys (`runs.jsonl` itself stays as it is).
pub(crate) fn run_json(run: &Run) -> serde_json::Value {
    let mut value = serde_json::to_value(run).unwrap_or_default();
    if let Some(object) = value.as_object_mut() {
        for key in ["finished", "note"] {
            object.entry(key).or_insert(serde_json::Value::Null);
        }
        object.entry("seats").or_insert_with(|| serde_json::json!([]));
        for seat in object.get_mut("seats").and_then(|seats| seats.as_array_mut()).into_iter().flatten() {
            if let Some(seat) = seat.as_object_mut() {
                seat.entry("machine").or_insert(serde_json::Value::Null);
            }
        }
    }
    value
}

fn history(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--json"], &["-n"])?;
    let count = match args.option(&["-n"]) {
        Some(text) => text.parse::<usize>().map_err(|_| format!("-n wants a number, not {text}"))?,
        None => 20,
    };
    // One schedule at most: a second name was dropped, and the history of the first was shown as if it were the answer.
    if args.words.len() > 1 {
        return Err("usage: cursio schedule history [NAME] [--json] [-n COUNT]".to_string());
    }
    let wanted = args.words.first().map(|name| name.trim().to_lowercase());
    // A history that the disk will not give is told as that, and not as `[]` or `no runs yet`.
    let mut history = history_in(&runs::path())?;
    history.retain(|run| wanted.as_ref().is_none_or(|name| run.schedule.to_lowercase() == *name));
    history.reverse();
    history.truncate(count);
    if args.flag(&["--json"]) {
        let runs: Vec<serde_json::Value> = history.iter().map(run_json).collect();
        println!("{}", serde_json::to_string_pretty(&runs).map_err(|error| error.to_string())?);
        return Ok(0);
    }
    if history.is_empty() {
        println!("no runs yet");
        return Ok(0);
    }
    let now = unix_now();
    for run in &history {
        println!("{}", history_line(run, now));
    }
    Ok(0)
}

fn switch(rest: &[String], on: bool) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [name] = args.words.as_slice() else {
        return Err(format!("which schedule? `cursio schedule {} NAME`", if on { "enable" } else { "disable" }));
    };
    let change = Change::SetInEntry { array: "schedule", name: name.clone(), key: "enabled", value: Setting::Bool(on) };
    config_edit::save(&[change])?;
    println!("{name}: {} (the session server reads the config again by itself, within a second)", if on { "on" } else { "off" });
    Ok(0)
}

/// The next times a `when` comes, a line each.
fn times(spec: &Spec, zone: &Zone, now: Unix, count: usize) -> Vec<String> {
    schedule::upcoming(spec, now, zone, count).into_iter().map(|at| format!("{}  (in {})", zone.show(at), span_fine(at - now))).collect()
}

fn check(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &["--tz"])?;
    if args.words.is_empty() {
        return Err("what to check? `cursio schedule check \"weekdays 18:30\"`".to_string());
    }
    let text = args.words.join(" ");
    let spec = match Spec::parse(&text) {
        Ok(spec) => spec,
        Err(error) => {
            eprintln!("cursio: that is not a schedule:\n{}", error.pointed(&text));
            return Ok(1);
        }
    };
    let zone = match args.option(&["--tz"]) {
        Some(name) => Zone::named(name)?,
        None => Zone::local(),
    };
    // What only the clock knows: a moment (`at 2026-11-06 09:00`) that has gone by, or is more than ten years ahead.
    if let Err(error) = Spec::parse_as_of(&text, unix_now(), &zone) {
        eprintln!("cursio: that is not a schedule:\n{}", error.pointed(&text));
        return Ok(1);
    }
    if spec.is_event() {
        println!("{text}: runs when it happens, and not at a time");
        return Ok(0);
    }
    println!("{text}, in {}:", zone.name());
    for line in times(&spec, &zone, unix_now(), 5) {
        println!("  {line}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runs::Seat;

    fn run(id: u64, status: Status, note: Option<&str>) -> Run {
        Run {
            id,
            schedule: "nightly".into(),
            started: 1_760_000_000,
            finished: status.over().then_some(1_760_000_042),
            status,
            why: "schedule".into(),
            seats: vec![Seat { pane: 1 << 20, name: "nightly-1/run".into(), machine: None, watch: true }],
            note: note.map(str::to_string),
            read: false,
            finding: None,
            spent: None,
        }
    }

    #[test]
    fn columns_are_lined_up_and_the_last_is_left_alone() {
        let rows = vec![
            vec!["NAME".to_string(), "WHEN".into(), "LAST".into()],
            vec!["nightly".to_string(), "daily 03:00".into(), "done".into()],
            vec!["a".to_string(), "every 5m".into(), "-".into()],
        ];
        assert_eq!(table(&rows), "NAME     WHEN         LAST\nnightly  daily 03:00  done\na        every 5m     -\n");
    }

    #[test]
    fn a_line_of_history_says_what_the_run_did() {
        let line = history_line(&run(12, Status::Failed, Some("no seat came up\nsecond line")), 1_760_000_100);
        assert!(line.starts_with(&format!("  12  {:<20} failed ", "nightly")), "{line}");
        assert!(line.contains("42s") && line.ends_with("schedule  no seat came up"), "{line}");
        // The time it took is a column of eleven, set off from the start and from the reason by two blanks.
        assert!(line.ends_with(&format!("  {:>11}  schedule  no seat came up", "42s")), "{line}");
        let going = history_line(&run(13, Status::Running, None), 1_760_000_100);
        assert!(going.contains("1m 40s so far"), "{going}");
    }

    #[test]
    fn a_run_that_a_start_of_the_server_ended_says_no_time_that_it_took() {
        // The server stopped and was found so seven hours and thirteen minutes after the run began: the end of its line is when it was found, and no time that the run took.
        let found = 1_760_000_000 + 7 * 3600 + 13 * 60;
        let ended = |note: &str, seats: Vec<Seat>| Run { finished: Some(found), seats, ..run(14, Status::Failed, Some(note)) };
        let hours = took_secs(found - 1_760_000_000);
        let lost = ended(crate::runs::STOPPED_BEFORE_SEAT, Vec::new());
        let went_on = ended(crate::runs::STOPPED_WHILE_RAN, vec![Seat { pane: 1 << 20, name: "nightly-14/run".into(), machine: None, watch: true }]);
        for one in [&lost, &went_on] {
            let (line, how) = (history_line(one, found + 60), went(one, found + 60));
            assert!(!line.contains(&hours) && !how.contains(&hours), "{line} / {how}");
        }
        // Any other failure keeps the time that it took, so the check above can fail.
        let other = ended("no seat came up", Vec::new());
        assert!(history_line(&other, found + 60).contains(&hours) && went(&other, found + 60).contains(&hours));
    }

    #[test]
    fn the_next_times_of_a_when_are_told_in_its_zone() {
        let spec = Spec::parse("daily 09:00").unwrap();
        let zone = Zone::fixed("MSK", 3 * 3600);
        let lines = times(&spec, &zone, 1_760_000_000, 3);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("Fri 2025-10-10 09:00 +03:00"), "{lines:?}");
        assert!(lines[0].ends_with("(in 21h 6m)"), "{lines:?}");
        assert!(lines[2].starts_with("Sun 2025-10-12 09:00 +03:00"), "{lines:?}");
    }
}
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod agent_word_tests;
#[cfg(test)]
mod hostile_times_tests;
#[cfg(test)]
mod listing_words_tests;
#[cfg(test)]
mod unread_history_tests;
