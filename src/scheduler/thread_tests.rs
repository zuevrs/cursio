//! The thread of the scheduler without its waiting (`Thread`), turn by turn on a clock that the test tells, in files of its own and with a host that is a stand-in: what it does with a config that cannot be
//! read, and with a write of the history or of the config that fails. A file that cannot be read says nothing of what is to run, a run that cannot be written down is written later, and a mark that
//! cannot be written is written later into the entry that it was decided for, and into no other that the person has put there since. No real agent, no socket, no server.

use super::*;
use crate::testkit::scratch::fresh;
use crate::zone::{DAY, days_from_civil};

/// Any time will do for the Automations that go on every few minutes.
const T0: Unix = 1_760_000_000;

const WHEN: &str = "at 2026-11-06 09:00";

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The time that `WHEN` says.
fn moment() -> Unix {
    utc(2026, 11, 6, 9, 0)
}

/// A host whose seats are up and whose agents have not said that they are done, or have, as `look` says; a start is refused with `refuse` when that says why. `configs` counts the times that it was told a config.
#[derive(Default)]
struct Quiet {
    started: Vec<Job>,
    refuse: Option<String>,
    look: Option<Look>,
    configs: usize,
}

impl Quiet {
    /// A host whose agents are done by the time that they are looked at.
    fn done() -> Quiet {
        Quiet { look: Some(Look::Done), ..Quiet::default() }
    }

    /// A host that cannot start anything.
    fn broken() -> Quiet {
        Quiet { refuse: Some("no seat came up".into()), ..Quiet::default() }
    }
}

impl Host for Quiet {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| self.look.clone().unwrap_or(Look::Working)).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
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

    fn config_read(&mut self, _: &Config) {
        self.configs += 1;
    }
}

fn entry(name: &str, when: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"./deploy.sh\"\nproject = \"/tmp\"\n{more}\n")
}

/// A run of an earlier life of the server, over, as its history has it.
fn old_run(id: u64, name: &str, started: Unix) -> Run {
    Run { id, schedule: name.into(), started, finished: Some(started + 60), status: Status::Done, why: "schedule".into(), seats: Vec::new(), note: None, read: true }
}

/// The files of one test: the config in `conf/` and the history in `state/`, each in a folder of its own, so that a test can shut away the one without the other.
struct Files {
    dir: PathBuf,
}

impl Files {
    fn new(name: &str, config: &str) -> Files {
        let dir = fresh(name);
        std::fs::create_dir_all(dir.join("conf")).unwrap();
        std::fs::write(dir.join("conf").join("config.toml"), config).unwrap();
        Files { dir }
    }

    fn config(&self) -> PathBuf {
        self.dir.join("conf").join("config.toml")
    }

    fn history(&self) -> PathBuf {
        self.dir.join("state").join("history.jsonl")
    }

    /// What the standing server has, on these files.
    fn setup(&self) -> Setup {
        let read = self.config();
        Setup {
            socket: self.dir.join("no-socket"),
            history: self.history(),
            config: Box::new(move || read_config(&read)),
            watched: Some(self.config()),
            tick: Duration::from_secs(1),
            idle_tick: Duration::from_secs(1),
        }
    }

    /// A thread that begins at `now` on these files: each call is a start of the server, as many as a test has.
    fn begin(&self, now: Unix) -> Thread {
        Thread::begin(self.setup(), now).0
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.config()).unwrap()
    }

    /// The first Automation of the file as the file says it now.
    fn entry(&self) -> ScheduleConfig {
        Config::parse(&self.text()).unwrap().schedules.list[0].clone()
    }

    /// The person's own write of the config.
    fn put(&self, text: &str) {
        std::fs::write(self.config(), text).unwrap();
    }

    /// The config is read only, as a person makes a file that an agent is not to change: it is read as ever and no writer of Cursio's changes it.
    fn read_only(&self, on: bool) {
        let path = self.config();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(if on { 0o400 } else { 0o600 })).unwrap();
        }
        #[cfg(not(unix))]
        {
            let mut permissions = std::fs::metadata(&path).unwrap().permissions();
            permissions.set_readonly(on);
            std::fs::set_permissions(&path, permissions).unwrap();
        }
    }

    /// The history as the next start would read it.
    fn runs(&self) -> Vec<Run> {
        runs::load(&self.history())
    }

    /// The folder of the history cannot be had (a disk that was taken away): what is in it is put aside, and a file stands where it was.
    fn take_history_away(&self) {
        std::fs::rename(self.dir.join("state"), self.dir.join("away")).unwrap();
        std::fs::write(self.dir.join("state"), "not a folder").unwrap();
    }

    fn give_history_back(&self) {
        std::fs::remove_file(self.dir.join("state")).unwrap();
        std::fs::rename(self.dir.join("away"), self.dir.join("state")).unwrap();
    }
}

// ---- a config that cannot be read -----------------------------------------------------------

#[test]
fn a_file_that_cannot_be_read_is_told_with_its_reason_and_is_not_the_defaults() {
    let files = Files::new("thread-read", &entry("deploy", WHEN, ""));
    assert_eq!(read_config(&files.config()).unwrap().schedules.list.len(), 1);
    // A mistake in the TOML: no config at all, and where the mistake is.
    files.put(&format!("{}\n[[schedule\nname = \"x\"\n", entry("deploy", WHEN, "")));
    let why = read_config(&files.config()).unwrap_err();
    assert!(why.contains("config.toml") && why.contains("line "), "{why}");
    // No file at all is the defaults, as it is for every other reader of the config.
    std::fs::remove_file(files.config()).unwrap();
    assert!(read_config(&files.config()).unwrap().schedules.list.is_empty());
}

#[test]
fn a_mistake_in_the_file_while_a_moment_comes_loses_neither_the_run_nor_the_key() {
    let good = entry("deploy", WHEN, "");
    let broken = format!("{good}\n[[schedule\nname = \"x\"\n");
    let files = Files::new("thread-mistake", &good);
    let mut host = Quiet::default();
    let mut thread = files.begin(moment() - 3600);
    assert_eq!(thread.engine.slots[0].due, Some(moment()));
    // The person types a mistake: the thread goes on with the Automation that it has, and the host is not told of a config that is none.
    files.put(&broken);
    thread.turn(moment() - 60, &mut host);
    assert!(thread.unread.as_deref().is_some_and(|why| why.contains("config.toml")), "{:?}", thread.unread);
    assert_eq!((thread.engine.slots.len(), thread.engine.wanted(), host.configs), (1, 1, 0));
    // The time comes while the file is still wrong: the run is made and is in the history, and the key cannot be written into a file that cannot be read.
    thread.turn(moment(), &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(files.runs().len(), 1);
    assert_eq!(files.text(), broken, "a file with a mistake in it is left as it is");
    assert_eq!(thread.unsaved.moments.len(), 1);
    // The mistake is put right: the key goes in at the next try, which waits its time, and nothing is run twice.
    files.put(&good);
    thread.turn(moment() + 10, &mut host);
    assert!(thread.unread.is_none(), "{:?}", thread.unread);
    assert_eq!(host.configs, 1);
    assert_eq!(thread.unsaved.moments.len(), 1, "a try waits");
    thread.turn(moment() + RETRY_EVERY, &mut host);
    assert!(files.entry().is_done(), "{}", files.text());
    assert!(thread.unsaved.moments.is_empty());
    assert_eq!(host.started.len(), 1);
    // A start of the server after it neither makes the run again nor loses it.
    let mut later = Quiet::default();
    let mut restarted = files.begin(moment() + 3600);
    restarted.turn(moment() + 3600, &mut later);
    assert!(later.started.is_empty() && restarted.engine.wanted() == 0);
    assert_eq!(files.runs().len(), 1);
}

#[test]
fn a_start_between_the_run_and_its_key_does_not_make_the_run_again() {
    let good = entry("deploy", WHEN, "");
    let files = Files::new("thread-between", &good);
    let mut host = Quiet::default();
    let mut life = files.begin(moment() - 60);
    files.put(&format!("{good}\n[[schedule\n"));
    life.turn(moment(), &mut host);
    assert_eq!((host.started.len(), files.runs().len()), (1, 1));
    // The server ends before the key is written, the file is put right, and the server starts again: the history has the run, and the file has not the key.
    drop(life);
    files.put(&good);
    let mut again = Quiet::default();
    let mut life = files.begin(moment() + 30);
    life.turn(moment() + 30, &mut again);
    life.turn(moment() + 3600, &mut again);
    assert!(again.started.is_empty(), "the run was made again");
}

#[test]
fn a_file_with_a_mistake_at_the_start_is_read_when_it_is_put_right() {
    let good = entry("deploy", WHEN, "");
    let files = Files::new("thread-start", &format!("{good}\n[[schedule\n"));
    let mut host = Quiet::default();
    let mut thread = files.begin(moment() - 3600);
    assert!(thread.unread.is_some() && thread.engine.slots.is_empty());
    thread.turn(moment() - 3000, &mut host);
    assert!(thread.unread.is_some(), "it is looked at again at each turn, and it is still wrong");
    files.put(&good);
    thread.turn(moment() - 2900, &mut host);
    assert!(thread.unread.is_none() && host.configs == 1);
    assert_eq!(thread.engine.slots[0].due, Some(moment()));
    thread.turn(moment(), &mut host);
    assert_eq!(host.started.len(), 1);
}

#[test]
fn a_run_by_hand_while_the_file_cannot_be_read_says_what_it_ran_as() {
    let good = entry("deploy", WHEN, "");
    let files = Files::new("thread-hand", &good);
    let mut host = Quiet::default();
    let mut thread = files.begin(moment() - 3600);
    files.put(&format!("{good}\n[[schedule\n"));
    thread.turn(moment() - 3000, &mut host);
    // The Automation that the thread has is run, and the answer says that it is the one from before the mistake.
    let told = thread.run_now("deploy", moment() - 2990, &mut host).unwrap();
    assert!(told.starts_with("run 1 of deploy started") && told.contains("cannot be read"), "{told}");
    // A name that it does not have may be one that the file has.
    let refused = thread.run_now("backup", moment() - 2980, &mut host).unwrap_err();
    assert!(refused.contains("no schedule is called backup") && refused.contains("cannot be read"), "{refused}");
    // Once the file can be read the answers say nothing of it.
    files.put(&good);
    thread.turn(moment() - 2900, &mut host);
    let refused = thread.run_now("deploy", moment() - 2890, &mut host).unwrap_err();
    assert!(refused.contains("running already") && !refused.contains("cannot be read"), "{refused}");
}

// ---- a write that fails ---------------------------------------------------------------------

#[test]
fn a_run_that_cannot_be_written_to_the_history_is_kept_and_written_later_and_the_old_lines_stay() {
    let files = Files::new("thread-history", &entry("deploy", WHEN, ""));
    runs::record(&files.history(), &old_run(1, "nightly", moment() - DAY)).unwrap();
    let mut host = Quiet::default();
    let mut thread = files.begin(moment() - 3600);
    files.take_history_away();
    thread.turn(moment(), &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(thread.unsaved.runs.keys().copied().collect::<Vec<u64>>(), [2]);
    // The key of the config is written all the same: it is the other word that the moment has run, and it holds while the history cannot.
    assert!(files.entry().is_done(), "{}", files.text());
    // A start of the server at this point finds the key and not the run, and makes nothing again.
    files.give_history_back();
    let mut restart = Quiet::default();
    files.begin(moment() + 2).turn(moment() + 2, &mut restart);
    assert!(restart.started.is_empty());
    // The thread that is still here: a try waits its time, and then the line stands beside the old one.
    thread.turn(moment() + 5, &mut host);
    assert_eq!(files.runs().len(), 1, "a try waits");
    thread.turn(moment() + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.runs.is_empty());
    let history: Vec<(u64, Status)> = files.runs().iter().map(|run| (run.id, run.status)).collect();
    assert_eq!(history, [(1, Status::Done), (2, Status::Running)]);
}

#[test]
fn a_key_that_comes_late_still_keeps_a_moment_from_running_after_the_clock_was_put_back() {
    let files = Files::new("thread-back", &entry("deploy", WHEN, ""));
    let mut host = Quiet::default();
    files.read_only(true);
    let mut thread = files.begin(moment() - 3600);
    thread.turn(moment(), &mut host);
    assert_eq!((host.started.len(), thread.unsaved.moments.len()), (1, 1), "the key cannot be written into a file that is read only");
    // The clock is put back two hours: the run that goes on is taken back with it, to before its moment, and the history can no longer say that the moment ran. A try that waited
    // for the clock to reach its time again would wait those two hours, and the key is what is left.
    thread.turn(moment() - 7200, &mut host);
    assert_eq!(thread.unsaved.moments.len(), 1);
    files.read_only(false);
    thread.turn(moment() - 7200 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.moments.is_empty(), "the try was put off by the hours that the clock lost");
    assert!(files.entry().is_done(), "{}", files.text());
    // The server starts again while the clock is still behind, and then reaches the moment: it is not made again.
    let mut later = Quiet::default();
    let mut restarted = files.begin(moment() - 7000);
    assert_eq!(restarted.engine.slots[0].due, None);
    restarted.turn(moment(), &mut later);
    assert!(later.started.is_empty());
}

#[test]
fn a_mark_is_not_written_into_a_moment_that_the_person_has_changed_since() {
    let files = Files::new("thread-changed", &entry("deploy", WHEN, ""));
    let mut host = Quiet::done();
    files.read_only(true);
    let mut thread = files.begin(moment() - 3600);
    thread.turn(moment(), &mut host);
    assert_eq!(thread.unsaved.moments.len(), 1);
    // The person puts the moment off by a day, by the form or by hand: the file is theirs, and the new moment has not run.
    let later = entry("deploy", "at 2026-11-07 09:00", "about = \"a day later\"");
    files.read_only(false);
    files.put(&later);
    thread.turn(moment() + 5, &mut host);
    assert_eq!(thread.engine.slots[0].due, Some(moment() + DAY));
    thread.turn(moment() + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.moments.is_empty());
    assert_eq!(files.text(), later, "the key of the moment that ran is not written into the one that has not");
    // The new moment comes, runs once, and its key says which moment it is.
    thread.turn(moment() + DAY, &mut host);
    assert_eq!(host.started.len(), 2);
    assert_eq!(files.entry().done.as_deref(), Some("at 2026-11-07 09:00"), "{}", files.text());
}

#[test]
fn an_edge_of_the_time_makes_one_run_and_the_starts_after_it_none() {
    // A server that begins a second before the time makes the run at the time; the starts after it find the run and the key.
    let files = Files::new("thread-before", &entry("deploy", WHEN, ""));
    let mut host = Quiet::default();
    let mut life = files.begin(moment() - 1);
    life.turn(moment() - 1, &mut host);
    assert!(host.started.is_empty());
    life.turn(moment(), &mut host);
    assert_eq!(host.started.len(), 1);
    for at in [moment() + 1, moment() + 3600] {
        let mut after = Quiet::default();
        let mut restarted = files.begin(at);
        restarted.turn(at, &mut after);
        assert!(after.started.is_empty() && restarted.engine.wanted() == 0, "a start at {at} made the run again");
    }
    // A server that was off at the time and begins a second after it makes the run once, as the run of its time and not as one that was made up.
    let files = Files::new("thread-after", &entry("deploy", WHEN, ""));
    let mut host = Quiet::default();
    let mut life = files.begin(moment() + 1);
    life.turn(moment() + 1, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(files.runs().iter().map(|run| run.why.as_str()).collect::<Vec<_>>(), ["schedule"]);
    let mut after = Quiet::default();
    files.begin(moment() + 2).turn(moment() + 2, &mut after);
    assert!(after.started.is_empty());
}

// ---- the guard, and a reload that comes while its word is not written -------------------------

/// Three runs that fail one after another, each at its time, in a config that cannot be changed: the guard switches the Automation off, and the file still says that it is on.
fn guarded(files: &Files, host: &mut Quiet) -> Thread {
    files.read_only(true);
    let mut thread = files.begin(T0);
    for round in 1..=3 {
        thread.turn(T0 + 600 * round, host);
    }
    assert_eq!(thread.unsaved.switched_off.len(), 1);
    assert!(!thread.engine.slots[0].schedule.enabled);
    assert!(files.entry().enabled, "{}", files.text());
    assert_eq!(files.runs().iter().filter(|run| run.is_guard()).count(), 1, "the history says that the guard switched it off");
    thread
}

#[test]
fn an_automation_that_the_guard_switched_off_stays_off_through_a_reload_until_the_file_says_so() {
    let own = entry("tests", "every 10m", "");
    let files = Files::new("thread-guard", &own);
    let mut host = Quiet::broken();
    let mut thread = guarded(&files, &mut host);
    // The person's editor writes the file again, with the entry as it was: what the file says is on, and the guard's word is not in it yet.
    files.read_only(false);
    files.put(&format!("# mine\n{own}"));
    files.read_only(true);
    thread.turn(T0 + 1805, &mut host);
    assert!(!thread.engine.slots[0].schedule.enabled, "the reload brought it back on");
    // Its time comes and nothing starts; the try that fails again waits for the next one.
    thread.turn(T0 + 2500, &mut host);
    assert_eq!(thread.engine.runs().len(), 4, "a run was made of an Automation that the guard had switched off");
    assert_eq!(thread.unsaved.switched_off.len(), 1);
    // The file can be written: the word goes in, and a start of the server finds the Automation off.
    files.read_only(false);
    thread.turn(T0 + 2500 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.switched_off.is_empty());
    assert!(!files.entry().enabled, "{}", files.text());
    let restarted = files.begin(T0 + 4000);
    assert!(!restarted.engine.slots[0].schedule.enabled);
    assert_eq!(restarted.engine.wanted(), 0);
}

#[test]
fn the_word_of_the_guard_is_not_written_over_an_entry_that_the_person_changed_since() {
    let files = Files::new("thread-guard-edit", &entry("tests", "every 10m", ""));
    let mut host = Quiet::broken();
    let mut thread = guarded(&files, &mut host);
    // The person looks at what failed, changes the Automation and saves: that is their newer word on it, and the guard's was about what it said before.
    let mended = entry("tests", "every 10m", "max_minutes = 30");
    files.read_only(false);
    files.put(&mended);
    thread.turn(T0 + 1805, &mut host);
    assert!(thread.engine.slots[0].schedule.enabled, "the guard's word was put on an entry that has been changed");
    thread.turn(T0 + 1805 + RETRY_EVERY, &mut host);
    assert!(thread.unsaved.switched_off.is_empty());
    assert_eq!(files.text(), mended);
    // The Automation goes on at its time, from a count of failures that begins again.
    thread.turn(T0 + 2500, &mut host);
    assert_eq!(thread.engine.runs().len(), 5);
    assert!(thread.engine.slots[0].schedule.enabled);
}
