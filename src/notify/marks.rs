//! The Mark column of the notification grid: which of the four marks a tab may wear (`config::grid`, `build106`).
//!
//! `mark::Status::of` stays the plain reading of how a pane stands: the order of the states, their colours and their words are read from
//! it, and a tab still sorts, counts and says its second line by it. What the grid decides is only whether the DOT is drawn. Every place
//! that draws the mark of a pane (a tab of the bar, a row of the sidebar, the head of a pane, a tile of the rail, a card of the pile)
//! asks `keep`, so a state that the person turned off has no dot anywhere, and one turned on has it everywhere.
//!
//! The answer is one small number kept for the whole program, set from the config when the window starts and each time the config is
//! applied (`set`): the places that draw are many, and none of them should have to carry the config. A test has a number of its own on each
//! thread, so a window test that turns a mark off cannot take it from the test that runs beside it.

use crate::config::Config;
use crate::config::grid::{State, Way, STATES, fires};
use crate::mark::Status;
use crate::rail::Look;

/// The state of the grid that a mark stands for: `Needs` is "needs you", `Failed` is "error" and `Unseen` (it finished while you were
/// elsewhere and you have not looked) is "done".
pub fn state_of(status: Status) -> State {
    match status {
        Status::Working => State::Working,
        Status::Needs => State::Needs,
        // A limit is a failure to the grid: a person who turned the error marks off has none for a limit either, and no new row was made for it.
        Status::Failed | Status::Limit => State::Error,
        Status::Unseen => State::Done,
    }
}

/// The mark that a row of the grid stands for: the card of the grid draws the dot of each row as the tab draws that mark, and the tests walk the four rows by it.
pub fn status_for(state: State) -> Status {
    match state {
        State::Working => Status::Working,
        State::Needs => Status::Needs,
        State::Error => Status::Failed,
        State::Done => Status::Unseen,
    }
}

/// The bit of a state in the number that is kept.
fn bit(state: State) -> u8 {
    match state {
        State::Working => 1,
        State::Needs => 2,
        State::Error => 4,
        State::Done => 8,
    }
}

/// Every mark is shown: what a config file that says nothing gets.
const EVERY: u8 = 1 | 2 | 4 | 8;

#[cfg(not(test))]
static SHOWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(EVERY);

#[cfg(test)]
thread_local! {
    static SHOWN: std::cell::Cell<u8> = const { std::cell::Cell::new(EVERY) };
}

fn shown() -> u8 {
    #[cfg(not(test))]
    {
        SHOWN.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        SHOWN.with(|shown| shown.get())
    }
}

fn put(marks: u8) {
    #[cfg(not(test))]
    SHOWN.store(marks, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    SHOWN.with(|shown| shown.set(marks));
}

/// Whether a tab draws its mark at all (`tab_status`, b3179): on until the config says `false`, as a tab has always drawn it. Kept as the grid's number is, for the whole program and a number of its own
/// for each test thread, because the places that draw a tab are many.
#[cfg(not(test))]
static ON_TABS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[cfg(test)]
thread_local! {
    static ON_TABS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

fn on_tabs() -> bool {
    #[cfg(not(test))]
    {
        ON_TABS.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        ON_TABS.with(|on| on.get())
    }
}

fn put_on_tabs(on: bool) {
    #[cfg(not(test))]
    ON_TABS.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    ON_TABS.with(|kept| kept.set(on));
}

/// The marks that the grid says are shown, and whether the tabs draw theirs, as the settings of a window have them: what `fires` says of the Mark cell of each state, and `tab_status`.
pub fn set(config: &Config) {
    put(STATES.iter().filter(|state| fires(**state, Way::Mark, config)).fold(0, |marks, state| marks | bit(*state)));
    put_on_tabs(config.tab_status);
}

/// Whether the mark of this state is drawn.
pub fn shows(status: Status) -> bool {
    shown() & bit(state_of(status)) != 0
}

/// The mark as it is drawn: none where the grid turned that state's mark off.
pub fn keep(status: Option<Status>) -> Option<Status> {
    status.filter(|status| shows(*status))
}

/// The mark as a TAB draws it (the strip, the list at the side and the chip of a folded project): `keep`, and none at all where `tab_status` is off. The head of a pane, the rail, the park and the ring of a pane
/// are no tabs: they ask `keep` and keep their marks.
pub fn keep_on_tab(status: Option<Status>) -> Option<Status> {
    keep(status).filter(|_| on_tabs())
}

/// `Status::of`, as it is drawn.
pub fn status_of(look: Look, unseen: bool) -> Option<Status> {
    keep(Status::of(look, unseen))
}

/// `Status::of_stop`, as it is drawn: where the failure is a limit the mark is the amber `Limit`, and the grid's error cell decides whether it shows.
pub fn status_of_stop(look: Look, unseen: bool, limit: bool) -> Option<Status> {
    keep(Status::of_stop(look, unseen, limit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NotificationConfig;
    use crate::config::grid;

    /// The settings of a window that has these notifications and everything else as it comes.
    fn with(notifications: NotificationConfig) -> Config {
        Config { notifications, ..Config::default() }
    }

    #[test]
    fn a_state_and_its_mark_are_each_others_row() {
        for state in STATES {
            assert_eq!(state_of(status_for(state)), state);
        }
        for status in [Status::Needs, Status::Failed, Status::Unseen, Status::Working] {
            assert_eq!(status_for(state_of(status)), status);
        }
    }

    #[test]
    fn every_mark_is_shown_until_the_config_says_otherwise() {
        for status in [Status::Needs, Status::Failed, Status::Unseen, Status::Working] {
            assert!(shows(status));
            assert_eq!(keep(Some(status)), Some(status));
        }
        assert_eq!(keep(None), None);
        set(&Config::default());
        assert!(STATES.iter().all(|state| shows(status_for(*state))), "the defaults are today's: every state has its mark");
    }

    #[test]
    fn each_mark_goes_with_its_own_cell_and_no_other() {
        for off in STATES {
            let mut config = NotificationConfig::default();
            match off {
                State::Working => config.working_mark = false,
                State::Needs => config.needs_mark = false,
                State::Error => config.error_mark = false,
                State::Done => config.done_mark = false,
            }
            set(&with(config.clone()));
            for state in STATES {
                assert_eq!(shows(status_for(state)), state != off, "{state:?} with only {off:?} turned off");
                assert_eq!(grid::fires_in(state, Way::Mark, &config, grid::Dock::default()), state != off);
            }
        }
        set(&Config::default());
    }

    #[test]
    fn what_is_hidden_is_not_drawn_but_is_still_read() {
        let config = NotificationConfig { needs_mark: false, ..NotificationConfig::default() };
        set(&with(config));
        // The plain reading still says the pane asks; only the dot is left out.
        assert_eq!(Status::of(Look::Waiting, true), Some(Status::Needs));
        assert_eq!(status_of(Look::Waiting, true), None);
        assert_eq!(status_of(Look::Working, false), Some(Status::Working));
        set(&Config::default());
    }

    #[test]
    fn a_test_has_its_own_marks_on_each_thread() {
        let config = NotificationConfig { done_mark: false, ..NotificationConfig::default() };
        set(&with(config));
        let other = std::thread::spawn(|| shows(Status::Unseen)).join().unwrap();
        assert!(other, "another thread still has every mark");
        assert!(!shows(Status::Unseen));
        set(&Config::default());
    }
}
