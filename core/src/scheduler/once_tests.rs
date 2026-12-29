//! A moment (`at 2026-11-06 09:00`, R13) in the scheduler: it runs once and the run goes into the history as any other does; the entry is
//! told done by one key of the config (`done`), which the thread writes through the config's own writer; and a start of the server neither
//! makes it again nor loses one that came while it was off, inside the twelve hours that are made up (`CATCH_UP`) and not after them. The
//! clock is told to the engine, as in `tests`; the host is a stand-in that starts nothing.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The time the moments of these tests are at.
fn moment() -> Unix {
    utc(2026, 11, 6, 9, 0)
}

const WHEN: &str = "at 2026-11-06 09:00";

/// A host whose seats are up and whose agents have not said that they are done.
#[derive(Default)]
struct Quiet {
    started: Vec<Job>,
}

impl Host for Quiet {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| Look::Working).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        self.started.push(job.clone());
        Ok(vec![Seat { pane: 100 + 10 * job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, _: &[Seat]) {}

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }
}

fn entry(name: &str, when: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"./deploy.sh\"\nproject = \"/tmp\"\n{more}\n")
}

fn engine(text: &str, history: Vec<Run>, now: Unix) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, history, now).0
}

fn why_of(engine: &Engine) -> Vec<(String, String, Status)> {
    engine.runs().iter().map(|run| (run.schedule.clone(), run.why.clone(), run.status)).collect()
}

#[test]
fn a_moment_runs_once_on_its_time_and_is_told_done_once() {
    let mut host = Quiet::default();
    let mut engine = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() - 20 * 3600);
    assert_eq!(engine.slots[0].due, Some(moment()));
    assert_eq!(engine.wanted(), 1, "an entry that has its time to come keeps the server");
    engine.step(moment() - 60, &mut host);
    assert!(engine.runs().is_empty() && engine.take_finished().is_empty(), "a minute before, nothing happens");
    engine.step(moment(), &mut host);
    assert_eq!(why_of(&engine), [("deploy".to_string(), "schedule".to_string(), Status::Running)]);
    assert_eq!(host.started.len(), 1);
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    assert!(engine.take_finished().is_empty(), "it is told once");
    assert_eq!(engine.slots[0].due, None);
    // Nothing brings it back: a minute, a day, a year on, and a config that is read again with the entry as it was.
    for later in [moment() + 60, moment() + DAY, moment() + 400 * DAY] {
        engine.step(later, &mut host);
    }
    engine.reload(Config::parse(&entry("deploy", WHEN, "")).unwrap(), moment() + 400 * DAY);
    engine.step(moment() + 401 * DAY, &mut host);
    assert_eq!(engine.runs().len(), 1, "{:?}", why_of(&engine));
    assert_eq!(host.started.len(), 1);
}

#[test]
fn a_moment_that_is_behind_has_nothing_to_come_and_does_not_keep_the_server_up() {
    // The key says that it ran.
    assert_eq!(engine(&entry("deploy", WHEN, &format!("done = \"{WHEN}\"")), Vec::new(), moment() + DAY).wanted(), 0);
    // Not told done, and past the twelve hours: until the start has told it as skipped it is a time that comes, and after that nothing is left.
    let mut host = Quiet::default();
    let mut late = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() + 3 * DAY);
    assert_eq!(late.wanted(), 1);
    late.step(moment() + 3 * DAY, &mut host);
    assert_eq!(late.wanted(), 0, "{:?}", why_of(&late));
    assert!(host.started.is_empty());
}

#[test]
fn a_start_after_the_run_does_not_make_it_again_by_what_the_history_says_or_by_what_the_config_says() {
    let mut host = Quiet::default();
    let mut first = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() - 3600);
    first.step(moment(), &mut host);
    let history = first.runs().to_vec();
    assert_eq!(history.len(), 1);
    // The history alone (the write of the key failed): the server comes up an hour after.
    let mut again = Quiet::default();
    let mut restarted = engine(&entry("deploy", WHEN, ""), history.clone(), moment() + 3600);
    restarted.step(moment() + 3600, &mut again);
    assert_eq!(restarted.runs().len(), 1, "{:?}", why_of(&restarted));
    assert!(again.started.is_empty() && restarted.take_finished().is_empty());
    // The key alone (the history is gone).
    let mut keyed = engine(&entry("deploy", WHEN, &format!("done = \"{WHEN}\"")), Vec::new(), moment() + 3600);
    keyed.step(moment() + 3600, &mut again);
    assert!(keyed.runs().is_empty() && again.started.is_empty(), "{:?}", why_of(&keyed));
    assert_eq!(keyed.wanted(), 0);
    // The key says the same moment however it is spaced and cased, and another moment is not this one.
    let spaced = Config::parse(&entry("deploy", "AT  2026-11-6   9:00", &format!("done = \"{WHEN}\""))).unwrap();
    assert!(spaced.schedules.list[0].is_done());
    let other = Config::parse(&entry("deploy", WHEN, "done = \"at 2026-11-05 09:00\"")).unwrap();
    assert!(!other.schedules.list[0].is_done(), "a key that was written for another moment does not count");
    let mut next = engine(&entry("deploy", WHEN, "done = \"at 2026-11-05 09:00\""), Vec::new(), moment() - 3600);
    next.step(moment(), &mut again);
    assert_eq!(next.runs().len(), 1, "an entry whose moment was changed after it ran runs at the new one");
}

#[test]
fn a_start_before_the_moment_still_has_it_and_a_run_by_hand_does_not_use_it_up() {
    let mut host = Quiet::default();
    let mut engine = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() - 5 * DAY);
    assert_eq!(engine.slots[0].due, Some(moment()));
    let manual = engine.run_now("deploy", moment() - 60, &mut host).unwrap();
    assert_eq!(manual.why, "manual");
    assert!(engine.take_finished().is_empty(), "a run that a person asks for is not the moment");
    engine.step(moment(), &mut host);
    // The run by hand is still going: the moment's run is skipped for it by the rule of the entry, and the moment is done all the same.
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    let whys: Vec<String> = engine.runs().iter().map(|run| run.why.clone()).collect();
    assert_eq!(whys, ["manual", "schedule"], "{:?}", why_of(&engine));
    // A server that starts after this finds the moment settled by its history, though the first of the runs is a manual one.
    let history = engine.runs().to_vec();
    let mut restarted = self::engine(&entry("deploy", WHEN, ""), history, moment() + 3600);
    restarted.step(moment() + 3600, &mut Quiet::default());
    assert_eq!(restarted.runs().len(), 2, "{:?}", why_of(&restarted));
}

#[test]
fn a_moment_missed_while_the_server_was_off_is_made_up_inside_twelve_hours_and_not_after() {
    let mut host = Quiet::default();
    // Three hours late: made up, and told as a catch-up.
    let mut late = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() + 3 * 3600);
    assert_eq!(late.slots[0].due, Some(moment()), "a start finds what was missed");
    late.step(moment() + 3 * 3600, &mut host);
    assert_eq!(why_of(&late), [("deploy".to_string(), "catch-up".to_string(), Status::Running)]);
    assert_eq!(late.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    // Twelve hours to the second is still inside; a second more is not.
    let mut edge = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() + CATCH_UP);
    edge.step(moment() + CATCH_UP, &mut host);
    assert_eq!(edge.runs().last().map(|run| run.status), Some(Status::Running), "{:?}", why_of(&edge));
    let mut over = engine(&entry("deploy", WHEN, ""), Vec::new(), moment() + CATCH_UP + 1);
    let mut nobody = Quiet::default();
    over.step(moment() + CATCH_UP + 1, &mut nobody);
    let run = over.runs().last().cloned().expect("a run that was not made is told");
    assert_eq!((run.status, run.why.as_str(), run.read), (Status::Skipped, "catch-up", true));
    assert!(run.note.as_deref().is_some_and(|note| note.contains("while the computer or Cursio's background server was off")), "{run:?}");
    assert!(nobody.started.is_empty());
    assert_eq!(over.take_finished(), [("deploy".to_string(), WHEN.to_string())], "a moment that was too late is done as well");
    // And it is not made up by the next start, whatever the time.
    let mut after = engine(&entry("deploy", WHEN, ""), over.runs().to_vec(), moment() + 2 * DAY);
    after.step(moment() + 2 * DAY, &mut nobody);
    assert_eq!(after.runs().len(), 1);
    assert!(nobody.started.is_empty());
}

#[test]
fn two_entries_at_one_instant_both_run_and_both_are_told_done() {
    let mut host = Quiet::default();
    let text = format!("{}{}", entry("deploy", WHEN, ""), entry("notify", WHEN, ""));
    let mut engine = engine(&text, Vec::new(), moment() - 3600);
    engine.step(moment(), &mut host);
    assert_eq!(engine.runs().len(), 2);
    let mut names: Vec<String> = engine.take_finished().into_iter().map(|(name, _)| name).collect();
    names.sort();
    assert_eq!(names, ["deploy", "notify"]);
    // A moment is one entry's: the other's time of day, in the same minute, is its own.
    let mut mixed = self::engine(&format!("{}{}", entry("a", WHEN, ""), entry("b", "at 2026-11-06 09:01", "")), Vec::new(), moment() - 3600);
    mixed.step(moment(), &mut host);
    assert_eq!(mixed.take_finished().len(), 1);
    mixed.step(moment() + 60, &mut host);
    assert_eq!(mixed.take_finished(), [("b".to_string(), "at 2026-11-06 09:01".to_string())]);
}

#[test]
fn a_moment_that_is_off_does_not_run_and_is_not_told_done() {
    let mut host = Quiet::default();
    let mut engine = engine(&entry("deploy", WHEN, "enabled = false"), Vec::new(), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    assert!(engine.runs().is_empty() && engine.take_finished().is_empty() && host.started.is_empty());
    assert_eq!(engine.wanted(), 0);
}

#[test]
fn a_moment_that_is_on_again_after_its_time_is_not_run_by_a_reload() {
    let mut host = Quiet::default();
    let mut engine = engine(&entry("deploy", WHEN, "enabled = false"), Vec::new(), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    engine.reload(Config::parse(&entry("deploy", WHEN, "")).unwrap(), moment() + 600);
    engine.step(moment() + 601, &mut host);
    assert!(engine.runs().is_empty(), "a time that came while it was off is not run when it is turned on: it is behind");
    // A moment that is changed to one that is ahead is armed for it.
    engine.reload(Config::parse(&entry("deploy", "at 2026-11-07 09:00", "")).unwrap(), moment() + 700);
    assert_eq!(engine.slots[0].due, Some(moment() + DAY));
}

// ---- the key in the config ---------------------------------------------------------------------

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-once-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const FILE: &str = "# my automations\n\n[[schedule]]\nname = \"deploy\"\nwhen = \"at 2026-11-06 09:00\" # the day of the release\ntz = \"UTC\"\ncommand = \"./deploy.sh\"\nproject = \"/tmp\"\n\n\
                    [[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ntz = \"UTC\"\ncommand = \"cargo test\"\n";

#[test]
fn the_key_is_written_into_the_entry_by_the_writer_of_the_config_and_nothing_else_moves() {
    let dir = folder("write");
    let path = dir.join("config.toml");
    std::fs::write(&path, FILE).unwrap();
    mark_done(&path, "deploy", "at 2026-11-06 09:00").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("done = ").count(), 1, "{text}");
    assert!(text.contains("# my automations") && text.contains("# the day of the release") && text.contains("name = \"nightly\""), "{text}");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    assert!(config.schedules.list[0].is_done() && !config.schedules.list[1].is_done());
    assert_eq!(config.schedules.list[0].done.as_deref(), Some("at 2026-11-06 09:00"));
    // Twice is the same file, and an entry that is not there is a refusal that leaves the file as it is.
    mark_done(&path, "deploy", "at 2026-11-06 09:00").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert!(mark_done(&path, "nobody", "at 2026-11-06 09:00").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    // The moment is changed (by hand or by the form): the key is old, and the entry is not done.
    let changed = text.replace("at 2026-11-06 09:00\" #", "at 2026-11-07 09:00\" #");
    assert!(!Config::parse(&changed).unwrap().schedules.list[0].is_done());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_config_that_is_a_link_stays_a_link_and_the_file_it_points_to_has_the_key() {
    let dir = folder("link");
    let real = dir.join("dotfiles");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("config.toml"), FILE).unwrap();
    let link = dir.join("config.toml");
    crate::os_fs::symlink(real.join("config.toml"), &link).unwrap();
    mark_done(&link, "deploy", "at 2026-11-06 09:00").unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link was replaced by a file");
    assert!(std::fs::read_to_string(real.join("config.toml")).unwrap().contains("done = \"at 2026-11-06 09:00\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_that_cannot_be_read_is_not_written_over_and_the_history_stays_the_word() {
    let dir = folder("broken");
    let path = dir.join("config.toml");
    let broken = format!("{FILE}\n[[schedule\nname = \"x\"\n");
    std::fs::write(&path, &broken).unwrap();
    assert!(mark_done(&path, "deploy", "at 2026-11-06 09:00").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "a file with a mistake in it is left as it is");
    let _ = std::fs::remove_dir_all(&dir);
}
