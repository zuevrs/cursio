//! The name of the banner of an ask, and a press that comes after the run that told it. The system keeps a banner in the notification center after the app has quit, and hands a press on
//! it, by the banner's name and its button, to whatever run of the app is there. An ask is named after what the queue calls it (`waiting::Id`), so a run that called its first ask what an
//! earlier run called its own would take a yes pressed on the earlier banner for an answer to the ask that it has now. These are two runs, one after the other, as a restart makes them,
//! and what the second does with the names of the first. Nothing here touches the system: a recorder takes its place (`Poster`), and what is told is a pane, a line and a title made up.

use super::*;
use crate::waiting::{self, Change, Item, Queue, Route, Source};

/// What the system would have been told, in order.
#[derive(Default)]
struct Recorder {
    posted: Vec<SystemNotification>,
    dismissed: Vec<String>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.posted.push(notification);
    }

    fn dismiss(&mut self, name: &str) {
        self.dismissed.push(name.to_string());
    }
}

/// The pane of the Thread that asks, a number that every run has a tab for.
const PANE: u32 = 83;

/// A restart: the next run begins after the clock has moved on, as it does by the time a person has started the app again.
fn restart() {
    std::thread::sleep(Duration::from_millis(5));
}

/// What the banner of an ask says of a Thread: the agent, the project, and what it asks leave for.
fn note(machine: Option<&str>, pane: u32, line: &str, anchor: Option<address::Anchor>) -> Note {
    Note { machine: machine.map(str::to_string), pane, kind: Kind::Waiting, title: "Claude \u{b7} api".to_string(), body: format!("Permission: {line}"), anchor }
}

/// One run of the app, as `Shell::new` begins it: a notifier, and the queue of its asks numbered from where the notifier says.
struct Run {
    notifier: Notifier,
    queue: Queue,
    recorder: Recorder,
}

impl Run {
    fn begins(system: bool) -> Run {
        let notifier = Notifier::new(system);
        let queue = Queue::starting_at(notifier.first_ask_number());
        Run { notifier, queue, recorder: Recorder::default() }
    }

    /// The agent of the pane asks leave to run `line` (ask number `ask` of its chat), and the queue's changes are told as `Shell::told_asks` tells them: what the queue calls the new ask,
    /// and the name of its banner.
    fn asked(&mut self, note: Note, ask: u64, line: &str) -> (String, String) {
        let key = (note.machine.clone(), note.pane);
        let mut item = Item::new(key.clone(), Source::Acp, waiting::Kind::Permission, line, Route::Acp { pane: key, ask });
        item.ident = ask.to_string();
        item.options = waiting::choices(&["Allow once", "Allow always", "Reject"]);
        let mut told = None;
        for change in self.queue.sync(vec![item], Instant::now()) {
            match change {
                Change::Raised(id) => {
                    assert!(self.notifier.ask(id.as_str(), note.clone(), true, Some(line), &mut self.recorder));
                    told = Some(id.to_string());
                }
                Change::Removed { id, .. } => self.notifier.withdraw_ask(id.as_str(), &mut self.recorder),
                Change::Changed(_) => {}
            }
        }
        let name = self.notifier.last_banner_name().expect("the banner of an ask").to_string();
        (told.expect("a new ask"), name)
    }
}

#[test]
fn the_banner_of_an_ask_of_an_earlier_run_is_not_named_as_the_banner_of_an_ask_of_this_one() {
    for machine in [None, Some("devbox")] {
        let mut earlier = Run::begins(true);
        let (_, old) = earlier.asked(note(machine, PANE, "Run `ls`", None), 1, "Run `ls`");
        restart();
        let mut later = Run::begins(true);
        let (_, new) = later.asked(note(machine, PANE, "Run `ls`", None), 1, "Run `ls`");
        assert_ne!(old, new, "{machine:?}");
        // Each is still about the pane, as the name of every notification is.
        let about = Some((machine.map(str::to_string), PANE));
        assert_eq!((untag(&old), untag(&new)), (about.clone(), about), "{machine:?}");
    }
}

#[test]
fn a_yes_or_a_no_pressed_on_the_banner_of_an_earlier_run_asks_nothing_of_this_one() {
    let mut earlier = Run::begins(true);
    let (_, old) = earlier.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    drop(earlier);
    restart();
    // The first ask of this run is for the same pane, and for another line.
    let mut later = Run::begins(true);
    let (id, new) = later.asked(note(None, PANE, "Run `rm -rf target`", None), 1, "Run `rm -rf target`");
    for button in ["allow", "deny"] {
        assert_eq!(later.notifier.respond(&old, Some(button)), None, "{button} on the banner of the earlier run");
        // The banner of this run is the one a press is for: its own ask, and the line that it said.
        let response = later.notifier.respond(&new, Some(button)).expect("the banner on show, with its buttons");
        assert_eq!((response.ask_id.as_deref(), response.said.as_deref(), response.tag.as_str()), (Some(id.as_str()), Some("Run `rm -rf target`"), new.as_str()));
    }
}

#[test]
fn two_projects_of_one_title_that_ask_for_the_same_line_are_told_apart_by_their_runs() {
    let project = |folder: &str| address::Anchor { project: Some(PathBuf::from(folder)), thread: Some("t-1".to_string()), recipient: None };
    // `api` in one folder before the restart, and `api` in another after it: the same first line, the same pane number, the same command.
    let mut earlier = Run::begins(true);
    let (_, old) = earlier.asked(note(None, PANE, "Run `cargo test`", Some(project("/w/one/api"))), 1, "Run `cargo test`");
    drop(earlier);
    restart();
    let mut later = Run::begins(true);
    let (id, new) = later.asked(note(None, PANE, "Run `cargo test`", Some(project("/w/two/api"))), 1, "Run `cargo test`");
    assert_ne!(old, new);
    for button in ["allow", "deny"] {
        assert_eq!(later.notifier.respond(&old, Some(button)), None, "{button}");
    }
    // The press on its own banner is for its own ask, and a click on it finds its own project.
    assert_eq!(later.notifier.respond(&new, Some("allow")).and_then(|response| response.ask_id), Some(id));
    assert_eq!(later.notifier.respond(&new, None).and_then(|response| response.anchor), Some(project("/w/two/api")));
}

#[test]
fn a_click_on_the_banner_of_an_earlier_run_still_brings_up_the_pane_of_its_number_and_answers_nothing() {
    let mut earlier = Run::begins(true);
    let (_, old) = earlier.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    drop(earlier);
    restart();
    let mut later = Run::begins(true);
    later.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    for action in [None, Some("open")] {
        let response = later.notifier.respond(&old, action).expect("a click, and the button Open, always bring their pane up");
        assert_eq!((response.action, response.ask_id.clone(), response.said.clone(), response.thread.clone(), response.anchor.clone()), (Action::Open, None, None, None, None));
        assert_eq!(untag(&response.tag), Some((None, PANE)));
    }
}

#[test]
fn an_ask_told_again_in_the_same_run_keeps_its_name_and_its_buttons_and_the_next_ask_has_another() {
    let mut run = Run::begins(true);
    let (id, name) = run.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    // Told again in the same words, it is an update under the same name, and a press on it is still for its ask.
    assert!(run.notifier.ask(&id, note(None, PANE, "Run `ls`", None), false, Some("Run `ls`"), &mut run.recorder));
    assert_eq!(run.recorder.posted.iter().map(|posted| posted.tag.to_string()).collect::<Vec<_>>(), [name.clone(), name.clone()]);
    assert_eq!(run.notifier.respond(&name, Some("allow")).and_then(|response| response.ask_id), Some(id));
    // The next ask of the pane is a banner of its own: the one before is taken away, and a press on it is dead.
    let (next_id, next) = run.asked(note(None, PANE, "Run `cargo test`", None), 2, "Run `cargo test`");
    assert_ne!(next, name);
    assert_eq!(run.recorder.dismissed, [name.clone()]);
    assert_eq!(run.notifier.respond(&name, Some("allow")), None);
    assert_eq!(run.notifier.respond(&next, Some("allow")).and_then(|response| response.ask_id), Some(next_id));
}

#[test]
fn a_run_that_tells_nobody_numbers_its_asks_as_it_always_did() {
    let mut run = Run::begins(false);
    assert_eq!(run.notifier.first_ask_number(), 0);
    let (id, name) = run.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    assert_eq!((id.as_str(), name.as_str()), (":83#1", "cursio::83#1"));
    assert!(run.recorder.posted.is_empty(), "nothing is told to the system");
}

#[test]
fn the_numbers_of_a_run_that_tells_the_system_begin_from_the_clock_and_a_later_run_begins_later() {
    let first = Notifier::new(true).first_ask_number();
    assert!(first > 0);
    restart();
    assert!(Notifier::new(true).first_ask_number() > first);
}

/// What the shell makes its queue of asks from: the notifier of the run says where the numbers begin. A queue that is made as `Queue::default()` begins from nought in every run, and the first ask of a
/// pane would be named as the first ask of it in the run before. A window that tells the system cannot be built here (it would take the app's own keys and the Dock's icon), so this reads the line of
/// `Shell::new` that makes the queue, as other tests read the one line that a thing comes in by.
#[test]
fn the_shell_makes_its_queue_of_asks_from_where_its_notifier_says() {
    let (_, shell) = crate::testkit::sources::by_path().iter().find(|(path, _)| *path == "src/shell.rs").expect("the shell's file is in the program");
    assert!(shell.contains("crate::waiting::Queue::starting_at(notifier.first_ask_number())"), "the queue of the shell's asks begins where its notifier says");
    assert!(!shell.contains("waiting::Queue::default()"), "a queue that begins from nought names its asks as the run before did");
}

#[test]
fn the_banner_of_an_ask_is_never_named_as_a_plain_banner_of_the_same_run_was() {
    let mut run = Run::begins(true);
    let plain = Note { machine: None, pane: PANE, kind: Kind::Told, title: "api".to_string(), body: "words".to_string(), anchor: None };
    assert!(run.notifier.deliver(plain, &mut run.recorder));
    let plain = run.recorder.posted[0].tag.to_string();
    let (_, ask) = run.asked(note(None, PANE, "Run `ls`", None), 1, "Run `ls`");
    assert_ne!(plain, ask);
    // The ask is a banner of its own, and the plain one that it takes the place of is the one that is taken away.
    assert_eq!(run.recorder.dismissed, [plain]);
}
