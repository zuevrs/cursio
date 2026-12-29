//! Which copy of an agent's program a question about its plan is put to, and whether an answer is still for the one that is selected.
//!
//! A computer can hold two copies of one agent (`agents::copies`). The copy that the person's shell runs is the selected one where the shell has said which, and the first of the folders is where it has not;
//! the card's version, an update, a Thread and a question about the plan all go to that one (`agents::on_path` here, `agents::find` on the Agents page: one rule). It can move while a question is out: the
//! shell answers after the first question went out, an update puts a file in another folder, a copy is taken away. What the copy that was asked came to is then no word for the one that is selected now: its
//! refusal is not the refusal of the other one, and what it said is not what the other would say. The Agents page lets go of such an answer for a version
//! (`settings_ui::catalogue_page::rows::answers_for_the_file_that_is_there`); a question about a plan does the same here, as it lets go of an answer for a login that was left (`login`).

use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// The copy of the program of `agent` that a question goes to now: the selected one, found for the program that the card of the agent names (`VendorSpec::tui_binary`).
pub(super) fn selected(agent: VendorId) -> PathBuf {
    looked_in_test().unwrap_or_else(|| crate::agents::on_path(agent.spec().tui_binary))
}

/// Whether an answer is for a copy that is not the selected one any more: `asked` is the copy that the question was put to, and `name` is the agent as `at_hand` knows it. Then what the last question came
/// to and when the agent was last asked are let go of (`at_hand::forget`: they were the other copy's, and the selected one has not been asked, so the window asks it at its next tick), and the caller
/// lets go of the answer itself, with nothing said of it.
pub(super) fn left_behind(agent: VendorId, name: &str, asked: &Path) -> bool {
    // One copy is one copy by whatever spelling its place has now (`agents::copies::same_file`, the rule that the update ties a copy to a Thread by): on a PC a PATH that names the folder in another case does not make another copy.
    let left = !crate::agents::copies::same_file(&selected(agent), asked);
    if left {
        super::at_hand::forget(name);
    }
    left
}

#[cfg(not(any(test, test_support)))]
fn looked_in_test() -> Option<PathBuf> {
    None
}

/// What a look at the selected copy finds in a test that says it (`moves_in_test`).
#[cfg(any(test, test_support))]
fn looked_in_test() -> Option<PathBuf> {
    LOOKS.with(|looks| {
        let mut looks = looks.borrow_mut();
        if looks.len() > 1 { looks.pop_front() } else { looks.front().cloned() }
    })
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What the next looks at the selected copy find, in a test that says it: the test's own thread only.
    static LOOKS: std::cell::RefCell<std::collections::VecDeque<PathBuf>> = const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// What `moves_in_test` hands back: while it is held, the looks at the selected copy find what the test said.
#[cfg(any(test, test_support))]
pub(super) struct Moves;

#[cfg(any(test, test_support))]
impl Moves {
    /// The next looks find `copies`, from the first, as `moves_in_test` says: for a test that moves the selected copy more than once.
    pub(super) fn set(&self, copies: &[PathBuf]) {
        LOOKS.with(|looks| *looks.borrow_mut() = copies.iter().cloned().collect());
    }
}

#[cfg(any(test, test_support))]
impl Drop for Moves {
    fn drop(&mut self) {
        LOOKS.with(|looks| looks.borrow_mut().clear());
    }
}

/// For a test of an answer that comes after the selected copy moved: the first look at it finds the first of `copies`, the next finds the next, and the last one is what every look after finds. A question
/// looks twice, when it goes out and when its answer comes.
#[cfg(any(test, test_support))]
pub(super) fn moves_in_test(copies: &[PathBuf]) -> Moves {
    let moves = Moves;
    moves.set(copies);
    moves
}
