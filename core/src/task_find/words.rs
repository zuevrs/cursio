//! What the window says of the tasks of assistants in the words of the window: the name of the prefix that looks through them, and why a task is not gone to. Plain text with no window in it, so that the
//! one search (`palette`) and the window's own jump (`workspace/goto.rs`) say it from one place.

use super::hit::Gone;

/// The name of the narrowing to the tasks of assistants, as the help and the dump of the search say it.
pub fn name() -> &'static str {
    tr!("Assignments and replies")
}

/// What the help says that narrowing is for.
pub fn about() -> &'static str {
    tr!("what assistants asked for, and the replies")
}

/// What is said where the window has no door to the tasks at all: no assistant is there to look through.
pub fn no_door() -> &'static str {
    tr!("There are no assistants to look through")
}

/// What is said where the door answered after the person had gone to another place: the answer took them nowhere.
pub fn moved_on() -> &'static str {
    tr!("The task was not opened: you had gone to another place")
}

/// Why a task is not gone to, in a line that says nothing of what the task was.
pub fn gone(gone: &Gone) -> String {
    match gone {
        Gone::NoThread => tr!("This task has no Thread to open").to_string(),
        Gone::Closed => tr!("This task cannot be looked at any more").to_string(),
        Gone::Elsewhere(computer) => tr_f!("The Thread of this task is on {computer}", computer = computer),
        Gone::Unreadable(why) => tr_f!("The task could not be opened: {why}", why = why),
    }
}
