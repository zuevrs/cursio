//! What the window tells window control of each Thread. A Go lends a window to a Thread that a person began and to no other: a pane that an Automation made (as the history of the runs says, as its
//! name says, or as it was once seen to be), a pane that another pane started and a pane that this window cannot judge are refused where the person can read why, and a pane does not become a
//! person's by being named again. The Thread that is in front is the one that has the keyboard in the tab that is shown, in the window in use, and the Board over the tabs has none. The window is
//! GPUI's test platform; the station is the real one over stand-ins for the Mac and the agent, and the Go goes through its door as the strip's press does.

use super::attended_front::{Began, names_a_run};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::runs::{Run, Seat, Status};
use crate::screen::attended;
use crate::screen::attended_host::bridge::{Face, Runner};
use crate::screen::attended_host::station::Station;
use crate::screen::attended_ui as ui;
use crate::testkit::screen::attended::{ALONE, Machine, Port, uninstall};
use crate::unpoisoned::Locked as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::sync::{Arc, Mutex, MutexGuard};

/// A Thread that a person began.
const PERSON: PaneId = 61;
/// A Thread that the agent of `PERSON` started.
const HELPER: PaneId = 62;
/// A pane that a run of an Automation made, as the history says (and its name is not even the shape of a run's).
const BY_HISTORY: PaneId = 63;
/// A pane with the name of a run's pane and no run in the history: the history is a few seconds old, and keeps the newest runs only.
const BY_NAME: PaneId = 64;
/// A pane that a run made and whose program named it again.
const RENAMED: PaneId = 65;
/// A Thread that a person began and a program called something else.
const NAMED: PaneId = 66;
const ALL: [PaneId; 6] = [PERSON, HELPER, BY_HISTORY, BY_NAME, RENAMED, NAMED];

/// What the agent says of a session that is ready: a question and its answer, so that the Thread is up.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("front-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A run of an Automation that made the pane `pane` and called it `name`.
fn a_run(id: u64, pane: PaneId, name: &str) -> Run {
    Run {
        id,
        schedule: "nightly".to_string(),
        started: 1,
        finished: None,
        status: Status::Running,
        why: "schedule".to_string(),
        seats: vec![Seat { pane, name: name.to_string(), machine: None, watch: true }],
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

/// What the history of the runs says in these tests: the two panes that a run made, one by a name that is not a run's and one by the name that is.
fn history() -> Vec<Run> {
    vec![a_run(7, BY_HISTORY, "check"), a_run(8, RENAMED, "nightly-8/run")]
}

/// One tab of the six panes in a row, each a Thread that is up, and what each of them is: the helper has a parent, two were made by runs, one has the name of a run's pane and nothing else
/// and one was named by a program. The keyboard is in the first pane.
fn six_threads(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ALL, "front", window, cx);
        for pane in ALL {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx));
            let chat = cx.new(|cx| ChatView::new(terminal.clone(), ws.theme, "Menlo".into(), true, window, cx));
            ws.panes.get_mut(&pane).expect("the pane was just made").chat = Some(chat);
        }
        ws.active = 0;
        ws.session.set_parent_pane(HELPER, PERSON);
        for (pane, name) in [(BY_HISTORY, "check"), (BY_NAME, "weekly-12/run"), (RENAMED, "nightly-8/run"), (NAMED, "build")] {
            ws.panes.get_mut(&pane).expect("the pane was just made").own_name = Some(name.to_string());
        }
        ws
    });
    cx.run_until_parked();
    (guard, handle, workspace)
}

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + std::marker::Send>>>>;

/// The real station over stand-ins for the Mac and the agent, with a strip of its own. What it is asked to run is kept until `settle`, as the window's own thread would run it.
struct Stand {
    station: Arc<Station>,
    strip: Arc<Own>,
    machine: Arc<Machine>,
    port: Arc<Port>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Stand {
    fn drop(&mut self) {
        uninstall();
    }
}

fn stand() -> Stand {
    let alone = ALONE.locked();
    uninstall();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let station = Station::new(machine.clone(), port.clone(), strip.clone(), run);
    Stand { station, strip, machine, port, queue, _alone: alone }
}

/// A whole screen, as the list of what to show names it.
fn a_screen(id: u32) -> ui::Scope {
    ui::Scope::Display { id, name: format!("Screen {id}") }
}

impl Stand {
    fn settle(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }

    /// The person chooses a window in the strip of `thread` and presses Share, on a strip that nothing was asked of before. The strip begins anew with every Go, which the app's does not (it shows the
    /// share that is open and answers busy to a second Share), so a Go here can reach the station while a share is open, and takes its place.
    fn go(&self, thread: &str) {
        let request = {
            let mut strip = self.strip.0.locked();
            *strip = ui::Ui::new();
            let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
            let window = ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
            strip.choose(thread, recipient, window, ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        ui::Controller::request(&*self.station, request);
        self.settle();
    }

    /// The same for a whole screen: the person chooses it in the strip of `thread` and presses Start showing, on a strip that nothing was asked of before. The first press on a screen asks for its
    /// picture and lends nothing; what lends it is the press that follows the picture (`says_yes`).
    fn go_screen(&self, thread: &str, id: u32) {
        let request = {
            let mut strip = self.strip.0.locked();
            *strip = ui::Ui::new();
            let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
            strip.choose(thread, recipient, a_screen(id), ui::Asked::Person).expect("a screen may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        ui::Controller::request(&*self.station, request);
        self.settle();
    }

    /// The person presses Start showing again, on the card that shows the picture of the screen: the yes to that picture.
    fn says_yes(&self) {
        let request = self.strip.0.locked().intend(ui::Intent::Share).expect("the share asks");
        ui::Controller::request(&*self.station, request);
        self.settle();
    }

    fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    /// Whether the last Go opened window control: the strip is live and the station has the task.
    fn is_live(&self) -> bool {
        let live = matches!(self.step(), ui::Step::Live(_));
        live && self.station.is_open()
    }

    /// Whether the last Go was refused, in words on the strip.
    fn was_refused(&self) -> bool {
        matches!(self.step(), ui::Step::Ended(ended) if matches!(ended.why, ui::EndWhy::Refused(_)))
    }

    /// Whether nothing was opened and nothing was asked of the Mac or the agent.
    fn is_untouched(&self) -> bool {
        !self.station.is_open() && self.machine.said().is_empty() && self.port.said().is_empty()
    }
}

/// The keyboard is in `pane`, as the tab says.
fn focus(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[ws.active].focused = pane));
}

/// What the window tells the station now: the history of the runs as `history`, and `active` for whether the window is the one in use.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, stand: &Stand, history: Vec<Run>, active: bool) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.runs.history_is(history);
        ws.tell_station(&stand.station, active, cx);
    });
}

/// The keyboard goes to `pane` and the window tells the station; the name that the Thread of the pane goes by.
fn in_front(cx: &mut TestAppContext, workspace: &Entity<Workspace>, stand: &Stand, pane: PaneId, history: Vec<Run>) -> String {
    focus(cx, workspace, pane);
    tell(cx, workspace, stand, history, true);
    thread_of(cx, workspace, pane)
}

fn thread_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| attended::thread_name(workspace.read(cx).panes[&pane].chat.as_ref().expect("a Thread").entity_id().as_u64()))
}

#[gpui_kit::test]
fn a_go_lends_a_window_to_a_thread_that_a_person_began_and_to_no_pane_that_a_program_or_a_run_made(cx: &mut TestAppContext) {
    let stand = stand();
    let (_guard, _handle, workspace) = six_threads(cx);
    for refused in [HELPER, BY_HISTORY, BY_NAME, RENAMED] {
        let thread = in_front(cx, &workspace, &stand, refused, history());
        stand.go(&thread);
        assert!(stand.was_refused() && stand.is_untouched(), "pane {refused}: {:?}", stand.step());
    }
    for lent in [PERSON, NAMED] {
        let thread = in_front(cx, &workspace, &stand, lent, history());
        stand.go(&thread);
        assert!(stand.is_live(), "pane {lent}: {:?}", stand.step());
    }
}

#[gpui_kit::test]
fn the_window_says_how_each_pane_began_and_in_doubt_it_is_not_a_persons(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = six_threads(cx);
    let began = |cx: &mut TestAppContext, pane: PaneId| {
        cx.update(|cx| {
            let ws = workspace.read(cx);
            ws.runs.history_is(history());
            ws.began(pane)
        })
    };
    assert_eq!(
        ALL.map(|pane| began(cx, pane)),
        [Began::Person, Began::Child, Began::Automation, Began::Automation, Began::Automation, Began::Person]
    );
    assert_eq!(began(cx, 99), Began::Unknown, "a pane that this window does not have is not one to lend a window to");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    assert_eq!(began(cx, PERSON), Began::Unknown, "the parents and the runs that this window reads are this Mac's: they say nothing of how a Computer's pane began");
}

#[gpui_kit::test]
fn a_pane_that_a_run_made_does_not_become_a_persons_when_its_program_names_it_again_and_a_number_that_comes_back_is_judged_anew(cx: &mut TestAppContext) {
    let stand = stand();
    let (_guard, handle, workspace) = six_threads(cx);
    let thread = in_front(cx, &workspace, &stand, RENAMED, history());
    stand.go(&thread);
    assert!(stand.was_refused() && stand.is_untouched(), "{:?}", stand.step());

    // Its program names it `Fixing the build`, and the history is a few seconds older or has lost the line: nothing but what was seen says that a run made it.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&RENAMED).expect("the pane is here").own_name = Some("Fixing the build".to_string())));
    let thread = in_front(cx, &workspace, &stand, RENAMED, Vec::new());
    stand.go(&thread);
    assert!(stand.was_refused() && stand.is_untouched(), "{:?}", stand.step());

    // The pane is closed, and the pane that the server numbers the same next is not that one. It is closed as the window closes one: the tab lets go of it as the window does, for a tab that kept
    // its place in the row would be drawn with a pane that the window no longer has.
    assert!(cx.update(|cx| workspace.read(cx).panes.contains_key(&RENAMED)), "the pane is here to be closed");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_by_id(RENAMED, window, cx))).expect("the window is open");
    assert!(!cx.update(|cx| workspace.read(cx).panes.contains_key(&RENAMED)), "the pane is closed");
    tell(cx, &workspace, &stand, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, &[RENAMED], "again", window, cx))).expect("the window is open");
    let began = cx.update(|cx| workspace.read(cx).began(RENAMED));
    assert_eq!(began, Began::Person, "a number that no pane has any more is not remembered");
}

#[gpui_kit::test]
fn the_thread_that_is_in_front_is_the_one_with_the_keyboard_in_the_window_in_use_and_the_board_or_another_computer_has_none(cx: &mut TestAppContext) {
    let stand = stand();
    let (_guard, handle, workspace) = six_threads(cx);
    let person = in_front(cx, &workspace, &stand, PERSON, history());
    assert_eq!(cx.update(|cx| workspace.read(cx).focused_thread_name()), Some(person.clone()));

    // A window that is not the one in use does not change which Thread is in front: the person is in the window that is lent.
    focus(cx, &workspace, NAMED);
    tell(cx, &workspace, &stand, history(), false);
    let named = thread_of(cx, &workspace, NAMED);
    stand.go(&named);
    assert!(stand.was_refused() && stand.is_untouched(), "{:?}", stand.step());
    stand.go(&person);
    assert!(stand.is_live(), "{:?}", stand.step());

    // The Board lies over the tabs: no Thread is in front, and a Go is not a Go in a Thread.
    let person = in_front(cx, &workspace, &stand, PERSON, history());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| workspace.read(cx).focused_thread_name()), None);
    tell(cx, &workspace, &stand, history(), true);
    stand.go(&person);
    assert!(stand.was_refused(), "{:?}", stand.step());
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_overview(window, cx))).expect("the window is open");
    tell(cx, &workspace, &stand, history(), true);
    stand.go(&person);
    assert!(stand.is_live(), "the Thread is in front again: {:?}", stand.step());

    // The window shows another Computer.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.in_front = false));
    assert_eq!(cx.update(|cx| workspace.read(cx).focused_thread_name()), None);
    tell(cx, &workspace, &stand, history(), true);
    stand.go(&person);
    assert!(stand.was_refused(), "{:?}", stand.step());
}

#[gpui_kit::test]
fn a_go_that_takes_the_place_of_a_share_of_the_same_thread_closes_it_and_is_not_ended_by_its_end(cx: &mut TestAppContext) {
    let stand = stand();
    let (_guard, _handle, workspace) = six_threads(cx);
    let person = in_front(cx, &workspace, &stand, PERSON, history());
    stand.go(&person);
    assert!(stand.is_live(), "{:?}", stand.step());
    // The strip of this stand begins anew with every Go, so it does not show the share that is open, as the app's strip does (it answers busy to a second Share). The station can be asked for a Go
    // while a share is open all the same, and it makes the next as it closes the one that stands: that share is closed, and its end is told to nobody, for it is not the end of the new one.
    stand.go(&person);
    assert!(stand.is_live(), "the new share is on the strip that asked for it: {:?}", stand.step());
    assert!(stand.machine.said().contains(&"disarm".to_string()), "and the share that was open was let go of: {:?}", stand.machine.said());
}

#[gpui_kit::test]
fn a_go_for_a_screen_that_takes_the_place_of_a_share_of_the_same_thread_lets_it_go_and_the_card_shows_the_picture(cx: &mut TestAppContext) {
    let stand = stand();
    stand.machine.lends(&[(1, "Main, 1440 x 900")]);
    let (_guard, _handle, workspace) = six_threads(cx);
    let person = in_front(cx, &workspace, &stand, PERSON, history());
    stand.go(&person);
    assert!(stand.is_live(), "{:?}", stand.step());
    let before = stand.machine.said().len();
    // As for a window, the strip of this stand does not show the share that is open, and the station can be asked for a Go all the same. A whole screen is asked for its picture first, and that press
    // takes the place of the share too: the share is let go of and its end is told to nobody, and the card that asked shows the picture and is not ended by it.
    stand.go_screen(&person, 1);
    let ui::Step::Preview(card) = stand.step() else { panic!("the card shows the picture of the screen: {:?}", stand.step()) };
    assert!(card.picture.is_some(), "the picture that was made for the person is on the card");
    assert!(!stand.station.is_open(), "nothing is open or lent while the person looks at the picture");
    let said = stand.machine.said();
    let since = &said[before..];
    let (let_go, made) = (since.iter().position(|line| line == "disarm"), since.iter().position(|line| line.starts_with("peek_display 1 ")));
    assert!(let_go.is_some() && made.is_some() && let_go < made, "the share was let go of, and then the picture was made: {since:?}");

    // The press that follows the picture is the yes: the screen is lent for a look, in the Thread that asked.
    stand.says_yes();
    let ui::Step::Live(live) = stand.step() else { panic!("the share of the screen goes on: {:?}", stand.step()) };
    assert_eq!((live.scope, live.reach), (a_screen(1), ui::Reach::Look));
    assert!(stand.station.is_open());
}

#[test]
fn only_the_name_that_a_run_gives_its_pane_has_the_shape_of_one() {
    for name in ["nightly-7/run", "pull request review-12/seat 2", "a-b-3/run", "Nightly-0/RUN"] {
        assert!(names_a_run(name), "{name}");
    }
    for name in ["", "build", "nightly-7", "nightly-7/", "-7/run", "nightly-/run", "nightly-x/run", "nightly/run", "7/run"] {
        assert!(!names_a_run(name), "{name}");
    }
}

#[test]
fn a_pane_seen_to_be_a_runs_is_remembered_until_the_window_no_longer_has_it() {
    let runs = super::schedules::Runs::default();
    runs.note_made(3);
    runs.note_made(4);
    assert!(runs.was_made(3) && runs.was_made(4) && !runs.was_made(5));
    runs.keep_made_among(|pane| pane == 4);
    assert!(!runs.was_made(3) && runs.was_made(4));
}

#[gpui_kit::test]
fn returning_to_the_first_thread_does_not_reopen_control(cx: &mut TestAppContext) {
    let stand = stand();
    let (_guard, _handle, workspace) = six_threads(cx);
    let first = in_front(cx, &workspace, &stand, PERSON, history());
    stand.go(&first);
    assert!(stand.is_live());
    let second = in_front(cx, &workspace, &stand, NAMED, history());
    assert_ne!(first, second);
    stand.settle();
    let held = stand.step();
    assert!(matches!(&held, ui::Step::Live(live) if live.paused.is_some()));
    assert_eq!(in_front(cx, &workspace, &stand, PERSON, history()), first);
    stand.settle();
    assert_eq!(stand.step(), held);
    assert_eq!(stand.strip.0.locked().command(&second, ui::Command::Resume), Ok(None));
    assert_eq!(stand.strip.0.locked().command(&first, ui::Command::Resume), Ok(Some(ui::Request::Resume)));
}
