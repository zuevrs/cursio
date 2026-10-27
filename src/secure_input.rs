//! Secure Keyboard Entry: while it is on, macOS lets no other program read the keys that are typed into this one (a program that watches the
//! keyboard sees nothing, which is what a password is typed in). The system keeps a COUNT of the asks of each program, and does not say
//! whose ask is on: a program that asks twice and lets go once is still protected, and one that lets go more than it asked takes another
//! one's. So the window asks for one thing only, `Keeper::follow(want)`, and the keeper calls the system when, and only when, the answer
//! changes: at most one ask of ours is outstanding, and `Drop` lets it go.
//!
//! When it is wanted is one pure function, `wanted`: the window must have the keyboard, and then either the person asked for it for good
//! (`secure_keyboard_entry`) or the pane in front waits for a password and the person left the automatic part on (`auto_secure_input`).
//! The shell asks it again whenever one of the four may have changed (`Shell::follow_secure_input`).
//!
//! The system's three calls are the trait `SecureInput`. A test and a scripted run never have the real ones (`system`): the recording one
//! stands in, and says what it was asked (a script reads it as the line `secure input:` of `describe`).
//!
//! Two limits, both said to the person on the row of `Protect password prompts` (b337). The lock is the PROCESS's, not the pane's: the
//! system has no way to hold it for one pane, so while it is on every pane of every window of Cursio is covered, and a person who types
//! into a pane that waits for no password is protected too, which does no harm. And the automatic part sees a password only where the
//! pane's own terminal does: ECHO off with line mode on (`pty::waits_for_a_password`). A program inside tmux asks on a pane of tmux's,
//! and the terminal Cursio holds is tmux's outer one, which stays raw, so there the lock does not come on by itself (the switch of
//! `Secure Keyboard Entry` still holds it for good). Asking tmux for the tty of its active pane would see it; that is a second program's
//! state read from outside the pty, and it is not done here.

#[cfg(any(test, feature = "offscreen"))]
use std::cell::RefCell;
#[cfg(any(test, feature = "offscreen"))]
use std::rc::Rc;

/// What the system is asked: Carbon's `EnableSecureEventInput`, `DisableSecureEventInput` and `IsSecureEventInputEnabled` (`macos.rs`).
pub trait SecureInput {
    /// Asks for secure input: the system's count goes up by one.
    fn enable(&mut self);
    /// Lets go of one ask: the count goes down by one.
    fn disable(&mut self);
    /// What the system says: whether secure input is on, for whoever asked (it may be another program's ask and not ours).
    fn is_enabled(&self) -> bool;
    /// What a recording input was asked, in words; the real one has none.
    fn calls(&self) -> Option<String> {
        None
    }
}

/// Whether secure input is to be on: the window has the keyboard, and the person asked for it for good, or the pane in front waits for a
/// password and the automatic part is on. A window that has no keyboard has none of it, so a password typed in another program is
/// never held up by Cursio, and the ask is let go the moment the window goes (or hides).
pub fn wanted(setting: bool, auto: bool, echo_off_in_focused_pane: bool, window_is_key: bool) -> bool {
    window_is_key && (setting || (auto && echo_off_in_focused_pane))
}

/// The one holder of Cursio's ask. It is on or it is off, and the system is called only when that changes.
pub struct Keeper {
    input: Box<dyn SecureInput>,
    on: bool,
}

impl Keeper {
    pub fn new(input: Box<dyn SecureInput>) -> Self {
        Keeper { input, on: false }
    }

    /// Makes what the system holds of Cursio's ask what `want` says. Returns whether that was a change (and the system was called).
    pub fn follow(&mut self, want: bool) -> bool {
        if want == self.on {
            return false;
        }
        if want {
            self.input.enable();
            debug_assert!(self.input.is_enabled(), "the system says secure input is off right after it was asked for");
        } else {
            self.input.disable();
        }
        self.on = want;
        true
    }

    /// Whether Cursio's ask is on now.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// What the input was asked and where it stands, for a scripted run: `None` until something was asked.
    pub fn describe(&self) -> Option<String> {
        let calls = self.input.calls()?;
        Some(format!("secure input: {} ({calls})\n", if self.on { "on" } else { "off" }))
    }
}

impl Drop for Keeper {
    /// Whatever ends the keeper, the ask is let go: the system's count is not ours to leave behind.
    fn drop(&mut self) {
        self.follow(false);
    }
}

/// One thing a recording input was asked.
#[cfg(any(test, feature = "offscreen"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Enable,
    Disable,
}

/// What the recording input has seen: its asks in order, the count as the system would hold it, and (for the tests) the most that count
/// was and the times it was let go of more than it was asked (which the real system would pass on to another program's ask).
#[cfg(any(test, feature = "offscreen"))]
#[derive(Default)]
struct Log {
    calls: Vec<Call>,
    depth: i32,
    #[cfg(test)]
    deepest: i32,
    #[cfg(test)]
    too_many_lets_go: u32,
}

/// The input of a test and of a scripted run: nothing is asked of the system, and what was asked is kept. Clones share one log, so that a
/// test keeps a handle to it after the keeper has taken the input.
#[cfg(any(test, feature = "offscreen"))]
#[derive(Clone, Default)]
pub struct Recorder {
    log: Rc<RefCell<Log>>,
}

#[cfg(test)]
impl Recorder {
    /// The asks, in order.
    pub fn asked(&self) -> Vec<Call> {
        self.log.borrow().calls.clone()
    }

    /// The system's count as these asks leave it.
    pub fn depth(&self) -> i32 {
        self.log.borrow().depth
    }

    /// The most the count was at any moment.
    pub fn deepest(&self) -> i32 {
        self.log.borrow().deepest
    }

    /// How many times it was let go of when nothing was asked.
    pub fn too_many_lets_go(&self) -> u32 {
        self.log.borrow().too_many_lets_go
    }
}

#[cfg(any(test, feature = "offscreen"))]
impl SecureInput for Recorder {
    fn enable(&mut self) {
        let mut log = self.log.borrow_mut();
        log.calls.push(Call::Enable);
        log.depth += 1;
        #[cfg(test)]
        {
            log.deepest = log.deepest.max(log.depth);
        }
    }

    fn disable(&mut self) {
        let mut log = self.log.borrow_mut();
        log.calls.push(Call::Disable);
        if log.depth == 0 {
            #[cfg(test)]
            {
                log.too_many_lets_go += 1;
            }
        } else {
            log.depth -= 1;
        }
    }

    fn is_enabled(&self) -> bool {
        self.log.borrow().depth > 0
    }

    fn calls(&self) -> Option<String> {
        let log = self.log.borrow();
        if log.calls.is_empty() {
            return None;
        }
        let asked = log.calls.iter().filter(|call| **call == Call::Enable).count();
        Some(format!("asked {asked}, let go {}", log.calls.len() - asked))
    }
}

/// The input of a Mac that asks for nothing, and of any other system (there is no secure input there).
#[cfg(all(not(target_os = "macos"), not(any(test, feature = "offscreen"))))]
struct Nothing;

#[cfg(all(not(target_os = "macos"), not(any(test, feature = "offscreen"))))]
impl SecureInput for Nothing {
    fn enable(&mut self) {}
    fn disable(&mut self) {}
    fn is_enabled(&self) -> bool {
        false
    }
}

/// The system's own: the window of the app on a Mac. In a test and in a scripted run (the `offscreen` build) it is the recording one, so
/// that no test can ask the real system for anything.
pub fn system() -> Box<dyn SecureInput> {
    #[cfg(any(test, feature = "offscreen"))]
    {
        Box::new(Recorder::default())
    }
    #[cfg(all(target_os = "macos", not(any(test, feature = "offscreen"))))]
    {
        Box::new(crate::macos::SecureEventInput)
    }
    #[cfg(all(not(target_os = "macos"), not(any(test, feature = "offscreen"))))]
    {
        Box::new(Nothing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_wanted_only_with_the_keyboard_and_then_by_the_setting_or_by_a_password_prompt_that_the_automatic_part_covers() {
        // (setting, auto, echo off in the pane in front, the window has the keyboard) -> wanted
        let table = [
            (false, false, false, false, false),
            (false, false, false, true, false),
            (false, false, true, false, false),
            (false, false, true, true, false),
            (false, true, false, false, false),
            (false, true, false, true, false),
            (false, true, true, false, false),
            (false, true, true, true, true),
            (true, false, false, false, false),
            (true, false, false, true, true),
            (true, false, true, false, false),
            (true, false, true, true, true),
            (true, true, false, false, false),
            (true, true, false, true, true),
            (true, true, true, false, false),
            (true, true, true, true, true),
        ];
        for (setting, auto, echo_off, key, want) in table {
            assert_eq!(
                wanted(setting, auto, echo_off, key),
                want,
                "setting {setting}, auto {auto}, echo off {echo_off}, window has the keyboard {key}"
            );
        }
    }

    #[test]
    fn a_window_without_the_keyboard_never_wants_it_whatever_else_is_said() {
        for bits in 0..8u8 {
            assert!(!wanted(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, false), "bits {bits:03b}");
        }
    }

    #[test]
    fn the_system_is_called_once_for_each_change_and_not_for_an_answer_that_stays() {
        let recorder = Recorder::default();
        let mut keeper = Keeper::new(Box::new(recorder.clone()));
        let answers = [false, false, true, true, true, false, false, true, false, false];
        let changed: Vec<bool> = answers.iter().map(|answer| keeper.follow(*answer)).collect();
        assert_eq!(changed, [false, false, true, false, false, true, false, true, true, false]);
        assert_eq!(recorder.asked(), [Call::Enable, Call::Disable, Call::Enable, Call::Disable]);
        assert!(!keeper.is_on());
        assert_eq!(recorder.depth(), 0);
    }

    #[test]
    fn what_the_system_says_follows_the_asks_and_the_keeper_knows_its_own() {
        let recorder = Recorder::default();
        let mut keeper = Keeper::new(Box::new(recorder.clone()));
        assert!(!recorder.is_enabled() && !keeper.is_on());
        keeper.follow(true);
        assert!(recorder.is_enabled() && keeper.is_on());
        keeper.follow(false);
        assert!(!recorder.is_enabled() && !keeper.is_on());
    }

    #[test]
    fn a_thousand_changes_leave_it_off_with_never_more_than_one_ask_out_and_never_a_let_go_too_many() {
        let recorder = Recorder::default();
        let mut keeper = Keeper::new(Box::new(recorder.clone()));
        // A long run of answers that is not a pattern: a small generator, so that the test is the same each time.
        let mut seed = 0x2545_f491_u32;
        let mut changes = 0;
        for _ in 0..1000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let want = (seed >> 16) & 1 == 1;
            if keeper.follow(want) {
                changes += 1;
            }
            assert!(recorder.depth() == i32::from(keeper.is_on()), "the system's count is the keeper's own state, after each change");
        }
        keeper.follow(false);
        assert!(changes > 100, "the run did change its mind often: {changes}");
        assert_eq!(recorder.depth(), 0, "the last answer let it go");
        assert_eq!(recorder.deepest(), 1, "never two asks out together");
        assert_eq!(recorder.too_many_lets_go(), 0);
        let asked = recorder.asked();
        let enables = asked.iter().filter(|call| **call == Call::Enable).count();
        assert_eq!(enables * 2, asked.len(), "every ask was let go of once");
    }

    #[test]
    fn dropping_the_keeper_lets_go_of_an_ask_that_is_out_and_calls_nothing_when_none_is() {
        let recorder = Recorder::default();
        {
            let mut keeper = Keeper::new(Box::new(recorder.clone()));
            keeper.follow(true);
            assert_eq!(recorder.depth(), 1);
        }
        assert_eq!(recorder.depth(), 0, "the ask is let go when the keeper ends");
        assert_eq!(recorder.asked(), [Call::Enable, Call::Disable]);
        let quiet = Recorder::default();
        drop(Keeper::new(Box::new(quiet.clone())));
        assert!(quiet.asked().is_empty(), "a keeper that asked nothing lets go of nothing");
    }

    #[test]
    fn the_system_in_a_test_is_the_one_that_records_and_says_nothing_until_it_was_asked() {
        let mut system = system();
        assert!(system.calls().is_none(), "no ask yet: a script's `describe` has no line for it");
        assert!(!system.is_enabled());
        system.enable();
        assert_eq!(system.calls().as_deref(), Some("asked 1, let go 0"), "only the recording input answers this, and it is the one in a test build");
        system.disable();
        assert_eq!(system.calls().as_deref(), Some("asked 1, let go 1"));
    }

    #[test]
    fn the_keeper_describes_itself_only_after_the_first_ask() {
        let mut keeper = Keeper::new(system());
        assert_eq!(keeper.describe(), None);
        keeper.follow(true);
        assert_eq!(keeper.describe().as_deref(), Some("secure input: on (asked 1, let go 0)\n"));
        keeper.follow(false);
        assert_eq!(keeper.describe().as_deref(), Some("secure input: off (asked 1, let go 1)\n"));
    }
}
