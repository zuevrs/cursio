//! A pane of omp that goes to its other form (a Thread to its screen, and back) waits for the program it leaves to be gone.
//!
//! omp keeps one conversation in one file and lets one program write it at a time. A switch ends the old pane and makes the new one at once, and
//! the new one types `omp --resume ID` into a shell that is up 243 ms later (his trial window of 2026-11-22: `old_ended` 3 ms after the press);
//! the program that was ended may still be closing then, and holds the file. The one that comes finds it held, writes on in a NEW file
//! (`continuationOf` the old one), and after a Thread, a screen and a Thread again the conversation is in three. So the pane that comes is held
//! (`Terminal::hold_for_switch_lookup`) until every program that was under the old pane's shell is gone, for at most `WAITS_FOR_THE_OLD`, as the
//! switch of Cursor Agent is held for its store (`cursor_bridge`); a program that ignores its hang-up for that long is let go of by the bound, not waited for.
//!
//! Only a switch that goes back to a session waits (a new conversation has no file to find held), only on this computer (the programs of
//! another are not seen from here), and only the pane of omp whose program is still there (`switch_of` says none for one that ended).

use super::*;
use crate::sessions::Product;

/// How long the form that comes waits for the one that goes. omp lets go of its session as it ends, which is a moment, and seconds on a loaded
/// computer; past this the old program is not waited for, because a switch that never comes is worse than a conversation in two files.
const WAITS_FOR_THE_OLD: Duration = Duration::from_millis(3_000);

/// How often the programs that are waited for are looked at.
const POLL: Duration = Duration::from_millis(25);

/// Waits until none of the programs `pids` is running, for `within` at most, and says whether they are all gone. It sleeps, so it is for a thread of its own.
pub(super) fn wait_until_gone(pids: &[u32], within: Duration) -> bool {
    let began = Instant::now();
    loop {
        let running = pids.iter().any(|pid| i32::try_from(*pid).is_ok_and(|pid| pid > 0 && crate::os_process::exists(pid)));
        if !running {
            return true;
        }
        if began.elapsed() >= within {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

impl Workspace {
    /// The programs that the conversation of omp in pane `id` may still be held by after the pane is let go of: its shell, and everything that runs under it
    /// (the Thread's own program and omp under it, or omp's screen). None where nothing is to be waited for: the switch begins a conversation anew
    /// (`session` is none), the pane is not omp's or not in a form that goes to the other, its program has ended, the window is on another computer, or the
    /// pane's program is not known.
    pub(super) fn omp_to_wait_for(&self, id: PaneId, input: &str, session: Option<&str>, cx: &gpui_kit::App) -> Vec<u32> {
        if session.is_none() || self.machine.is_some() {
            return Vec::new();
        }
        let Some(switch) = self.switch_of(id, cx).or_else(|| self.switch_on_its_way(id, cx)).filter(|switch| switch.product == Product::Omp) else {
            return Vec::new();
        };
        if agents::form_of(input.trim()) == switch.from {
            return Vec::new();
        }
        let Some(shell) = self.shell_of(id) else {
            return Vec::new();
        };
        // The children are looked up on a Unix computer only (`procinfo`); on any other the list stays the shell alone.
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut pids = vec![shell];
        #[cfg(unix)]
        if let Ok(root) = crate::os_process::Pid::try_from(shell) {
            pids.extend(crate::procinfo::child_tree(root));
        }
        pids
    }

    /// The pid of the program of pane `id`, as the server said it.
    fn shell_of(&self, id: PaneId) -> Option<u32> {
        #[cfg(test)]
        if let Some(pid) = tests::pid_of(id) {
            return Some(pid);
        }
        self.session.shell_pid(id)
    }

    /// Lets the pane `new`, which was held when it was made, start once `pids` are gone. The waiting is done off the window's thread.
    pub(super) fn release_when_omp_is_gone(&mut self, new: PaneId, pids: Vec<u32>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().spawn(async move { wait_until_gone(&pids, WAITS_FOR_THE_OLD) }).await;
            let _ = this.update(cx, |this, cx| this.release_after_omp_ended(new, cx));
        })
        .detach();
    }

    /// Starts the pane `id` with the command it was made with: the old program is gone, or it was waited for as long as it is.
    fn release_after_omp_ended(&mut self, id: PaneId, cx: &mut Context<Self>) {
        #[cfg(test)]
        if tests::keeps_the_start(id) {
            return;
        }
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        pane.terminal.update(cx, |terminal, cx| terminal.finish_switch_lookup(None, None, cx));
        cx.notify();
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "omp_end_wait_window_tests.rs"]
mod window_tests;

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        /// The program that a test says is in a pane (the stand-in panes of a test have none that a server told of).
        static PIDS: RefCell<HashMap<PaneId, u32>> = RefCell::new(HashMap::new());
        /// The panes that were released, where a test keeps a start from happening (a test of this Mac starts no shell on a pseudo-terminal).
        static STARTS: RefCell<Option<Vec<PaneId>>> = const { RefCell::new(None) };
    }

    pub(super) fn pid_of(pane: PaneId) -> Option<u32> {
        PIDS.with(|pids| pids.borrow().get(&pane).copied())
    }

    #[cfg(unix)]
    pub(crate) fn says_pane_runs(pane: PaneId, pid: u32) {
        PIDS.with(|pids| pids.borrow_mut().insert(pane, pid));
    }

    pub(super) fn keeps_the_start(pane: PaneId) -> bool {
        STARTS.with(|starts| match starts.borrow_mut().as_mut() {
            Some(list) => {
                list.push(pane);
                true
            }
            None => false,
        })
    }

    /// Writes the releases of this thread down instead of starting anything, for as long as the guard lives.
    pub(crate) struct KeepStarts;

    pub(crate) fn keep_starts() -> KeepStarts {
        STARTS.with(|starts| *starts.borrow_mut() = Some(Vec::new()));
        KeepStarts
    }

    impl KeepStarts {
        pub(crate) fn released(&self) -> Vec<PaneId> {
            STARTS.with(|starts| starts.borrow().clone().unwrap_or_default())
        }
    }

    impl Drop for KeepStarts {
        fn drop(&mut self) {
            STARTS.with(|starts| *starts.borrow_mut() = None);
            PIDS.with(|pids| pids.borrow_mut().clear());
        }
    }

    #[test]
    fn nothing_to_wait_for_is_not_waited_for() {
        let began = Instant::now();
        assert!(wait_until_gone(&[], Duration::from_secs(5)));
        // A number that no program has, and one that is no number of a program.
        assert!(wait_until_gone(&[0, u32::MAX, 0x7fff_fff0], Duration::from_secs(5)));
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(1)), "nothing was waited for: {:?}", began.elapsed());
    }

    #[test]
    fn a_program_that_is_still_there_is_waited_for_up_to_the_bound_and_no_longer() {
        let own = std::process::id();
        let began = Instant::now();
        assert!(!wait_until_gone(&[own], Duration::from_millis(120)), "this program is running");
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(120), "it was waited for: {took:?}");
        assert!(took < crate::testkit::slack_for(Duration::from_secs(5)), "and not past the bound: {took:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_ends_while_it_is_waited_for_ends_the_wait_at_once() {
        // A program of a test's own that lasts a moment: not an agent.
        let mut child = std::process::Command::new("/bin/sleep").arg("0.3").spawn().expect("sleep starts");
        let pid = child.id();
        let waiter = std::thread::spawn(move || {
            let began = Instant::now();
            let gone = wait_until_gone(&[pid], Duration::from_secs(20));
            (gone, began.elapsed())
        });
        // The program is ended and its end is taken, as the system does when the parent asks after it.
        child.wait().expect("sleep ends");
        let (gone, took) = waiter.join().expect("the waiter ends");
        assert!(gone, "the program ended: the wait says so");
        assert!(took < Duration::from_secs(10), "and did not wait for the bound: {took:?}");
    }
}
