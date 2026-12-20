//! The station over the platform that a PC is shipped with (`attended_win::shipped`): the same station as anywhere, which opens only for the person's Go, and a platform that lends nothing that
//! was not in a list that it made. A test of this build has no list, so the Go that is pressed for a window is refused in the platform's words, the strip is told, and nothing stays open.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::Port;
use crate::screen::attended::{self, uninstall};
use crate::screen::attended_host::tests::{THREAD, initialize};

/// The jobs that the station hands to its runner, kept for the test to run.
type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

#[test]
fn over_the_platform_that_a_pc_ships_with_a_go_for_a_window_that_was_not_offered_is_refused_and_nothing_stays_open() {
    let _alone = ALONE.locked();
    uninstall();
    let port = Arc::new(Port::new());
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let jobs: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let jobs = jobs.clone();
        Arc::new(move |job| jobs.locked().push(job))
    };
    let station = Station::new(crate::screen::attended_win::shipped(), port.clone(), strip.clone(), run);
    station.thread_began(THREAD, ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) });
    station.select(Some(THREAD));

    let request = {
        let mut strip = strip.0.locked();
        let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
        let window = ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(THREAD, recipient, window, ui::Asked::Person).expect("a window may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks")
    };
    station.request(request);
    loop {
        let todo: Vec<_> = std::mem::take(&mut *jobs.locked());
        if todo.is_empty() {
            break;
        }
        for job in todo {
            job();
        }
    }

    assert!(!station.is_open() && attended::live().is_none(), "nothing was opened");
    let step = strip.0.locked().step().clone();
    assert!(matches!(step, ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "the strip is told that it did not begin: {step:?}");
    // The poll over a platform that lent nothing is quiet.
    station.poll();
    assert!(!station.is_open());
    uninstall();
}
