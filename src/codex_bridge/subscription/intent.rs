//! Classify only complete live utterances. Free-form work still requires
//! the matching V3 handoff. Its arguments never supply the words or target.
use super::{control::{control, Control}, WindowPress, assignment, sequence, spoken_title};

#[derive(Debug, PartialEq)]
pub(super) enum Intent { Pause, Resume, Cancel, Local, Window, Thread, Conversation }

pub(super) fn classify(line: &str, window: &Option<WindowPress>, delegated: bool, paused: bool) -> Intent {
    if let Some(command) = control(line) { return match command {
        Control::Pause => Intent::Pause, Control::Resume => Intent::Resume, Control::Cancel => Intent::Cancel,
    } }
    if paused { return Intent::Conversation }
    if let Some(w) = window && (spoken_title(line.trim(), window).is_some() || sequence::plan(line, w.parse).is_some()) {
        return Intent::Local
    }
    if !delegated || !assignment::eligible(line) { return Intent::Conversation }
    if window.is_some() { Intent::Window } else { Intent::Thread }
}
