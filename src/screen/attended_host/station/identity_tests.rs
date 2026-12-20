//! The window that the person chose is the window that is lent, the whole way of the Go: the strip's card, the station, the assembly, the Mac's platform and the adapter over a made-up window. The press in the
//! list is told to the station as the window tells it (`attended_ui::chosen`, with the program that the list showed behind the window and when it began, as the list noted them when it was made), and the
//! adapter notes who the window is then. A window whose number another process of the same app, or another app, has come to have by the Go (or by the right to work that comes after it) is not lent, in
//! words, before any lease is made and with nothing armed; neither is a window of a list that is older than the process that has it (the pid was handed out again); what a window is called is no part of who
//! it is; and choosing again is the way back. No window, key, screen, agent or permission of this Mac is touched: what is not tried here is the real operating system (the list of windows, the process
//! table and the press of a real row).

use super::*;
use crate::screen::Program;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::Port;
use crate::screen::attended::{self, uninstall};
use crate::screen::attended_host::mac::Staged;
use crate::screen::attended_host::tests::{THREAD, initialize};
use crate::screen::attended_mac::State;
use crate::screen::attended_mac::tests::{STAGE_PID, STAGE_STARTED, STAGE_WINDOW, Stage};
use std::sync::MutexGuard;

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// The station over the Mac's adapter and a made-up window, with a strip of its own, joined to the desktop as the app joins it.
struct Over {
    station: Arc<Station>,
    strip: Arc<Own>,
    stage: Arc<Stage>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Over {
    fn drop(&mut self) {
        ui::reset();
        uninstall();
    }
}

/// The Thread of a person with Claude in it, in front of them.
fn over() -> Over {
    let alone = ALONE.locked();
    uninstall();
    ui::reset();
    let stage = Arc::new(Stage::new());
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let station = Station::new(Arc::new(Staged(stage.clone())), Arc::new(Port::new()), strip.clone(), run);
    station.thread_began(THREAD, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) });
    station.select(Some(THREAD));
    station.plug();
    Over { station, strip, stage, queue, _alone: alone }
}

/// The window of the made-up app, as the list drew it.
fn window() -> ui::Scope {
    ui::Scope::Window { id: STAGE_WINDOW, app: "Fixture App".to_string(), title: "Fixture Window".to_string() }
}

impl Over {
    /// The jobs that the station gave to the platform's side, run in the order they were given until none is left.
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

    /// The person presses the window in the list: the card comes on the strip, and what the Thread's window does at a press tells the desktop's controller which window it is (`listed` is the
    /// process that the list showed behind it, in a list that was made just now: it knew when that process began as the made-up Mac says).
    fn press(&self, listed: Option<i32>) {
        self.press_in(listed.map(|pid| self.stage.program_now(pid)));
    }

    /// The same press, in a list that was made earlier: it showed this program behind the window, and when it began.
    fn press_in(&self, listed: Option<Program>) {
        let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
        self.strip.0.locked().choose(THREAD, recipient, window(), ui::Asked::Person).expect("a window may be chosen");
        ui::chosen(THREAD, &window(), listed);
    }

    /// The person presses Share on the card: the station is asked, and what it gave to the platform's side is done.
    fn go(&self) {
        let request = self.strip.0.locked().intend(ui::Intent::Share).expect("the share asks");
        self.station.request(request);
        self.settle();
    }

    fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    /// The words that the strip was told when the share did not begin, if it did not.
    fn refused_in_words(&self) -> Option<String> {
        match self.step() {
            ui::Step::Ended(ended) => match ended.why {
                ui::EndWhy::Refused(words) => Some(words),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a lease is held for the Thread.
    fn lent(&self) -> bool {
        attended::live().is_some_and(|open| open.controller().lease_of(THREAD).is_some())
    }

    /// The share did not begin: the strip says so in the words that tell the person to choose again, nothing is lent, the task is closed, and nothing was armed.
    fn assert_nothing_was_lent(&self, what: &str) {
        let words = self.refused_in_words().unwrap_or_else(|| panic!("{what}: the strip says in words that nothing began: {:?}", self.step()));
        assert!(words.contains("choose it again"), "{what}: {words}");
        assert!(!self.lent() && !self.station.is_open(), "{what}: nothing is lent and the task is closed");
        assert_eq!(self.stage.state_and_cause().0, State::Idle, "{what}: and nothing was armed");
    }
}

#[test]
fn the_window_that_was_chosen_is_lent_whatever_it_is_called_by_the_go() {
    let over = over();
    over.press(Some(STAGE_PID));
    // A page was loaded while the person read the card: the window is called something else, and it is the same window.
    over.stage.retitle_the_window("Another page, loaded a moment ago");
    over.go();

    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    assert!(over.lent());
    assert_eq!(over.stage.state_and_cause().0, State::Running, "the platform was armed for the window that was chosen");
}

#[test]
fn a_window_whose_number_another_process_of_the_same_app_has_by_the_go_is_not_lent_and_no_lease_is_made_for_it() {
    let over = over();
    over.press(Some(STAGE_PID));
    // The app was closed between the press and the Go, and another copy of it opened a window that came to have the number: the app is the same, and the window is not.
    over.stage.give_the_window_number_to_another_process();
    over.go();

    over.assert_nothing_was_lent("another process of the same app");
}

#[test]
fn a_window_whose_number_another_app_has_by_the_go_is_not_lent_either() {
    let over = over();
    over.press(Some(STAGE_PID));
    over.stage.give_the_window_number_to_another_app("Another App");
    over.go();

    over.assert_nothing_was_lent("another app");
}

#[test]
fn a_list_that_showed_another_process_behind_the_window_is_no_yes_to_the_window_that_is_there_though_nothing_changed_after_the_press() {
    let over = over();
    over.press(Some(STAGE_PID + 9));
    over.go();

    over.assert_nothing_was_lent("the list showed another process");
}

#[test]
fn choosing_again_is_the_way_back_and_the_window_that_has_the_number_then_is_the_one_that_is_lent() {
    let over = over();
    over.press(Some(STAGE_PID));
    over.stage.give_the_window_number_to_another_process();
    over.go();
    over.assert_nothing_was_lent("the first Go");

    // The person opens the list again, which shows the window that has the number now, presses it and says Go.
    over.press(Some(STAGE_PID + 1));
    over.go();
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    assert!(over.lent());
    assert_eq!(over.stage.state_and_cause().0, State::Running);
}

#[test]
fn the_right_to_work_is_to_the_window_that_was_chosen_and_not_to_one_that_has_its_number_by_then() {
    let over = over();
    over.press(Some(STAGE_PID));
    over.go();
    assert!(matches!(over.step(), ui::Step::Live(_)) && over.lent(), "{:?}", over.step());

    // The person says that it may be worked, and the window that has the number is another process's by then: the look that was lent is not turned into work for it, and is not left lent.
    over.stage.give_the_window_number_to_another_process();
    over.station.request(ui::Request::Work { scope: window() });
    over.settle();

    assert!(!over.lent(), "the look was not left lent for a yes that did not come to be");
    assert_eq!(over.stage.state_and_cause().0, State::Idle, "and nothing was armed to act");
}

#[test]
fn a_list_from_before_the_pid_was_handed_out_again_is_no_yes_to_the_window_and_choosing_again_lends_it_once() {
    let over = over();
    // The list was drawn when another process had the pid that the window's process has now: that one ended, and the pid was handed out again to the one that opened the window. The window and the pid are
    // as the list drew them, and nothing changed between the press and the Go.
    over.press_in(Some(Program { pid: STAGE_PID, started: Some(STAGE_STARTED - 3_600_000_000) }));
    assert!(matches!(over.step(), ui::Step::Preview(_)), "a press only asks: {:?}", over.step());
    over.go();
    over.assert_nothing_was_lent("a list from before the pid was handed out again");
    assert_eq!(over.stage.creations(), 0, "no window was made for the Go that was refused");

    // The person opens the list again, which shows the process that has the window now and when it began, presses the window and says Go: the window is lent, once.
    over.press(Some(STAGE_PID));
    over.go();
    assert!(matches!(over.step(), ui::Step::Live(_)), "{:?}", over.step());
    assert!(over.lent());
    assert_eq!(over.stage.state_and_cause().0, State::Running);
    assert_eq!(over.stage.creations(), 1, "one window was made, for the Go that was not refused");
}

#[test]
fn a_list_that_could_not_tell_when_its_program_began_is_no_yes_to_the_window_either() {
    let over = over();
    over.press_in(Some(Program { pid: STAGE_PID, started: None }));
    over.go();

    over.assert_nothing_was_lent("a list that could not tell when the program began");
    assert_eq!(over.stage.creations(), 0);
}
