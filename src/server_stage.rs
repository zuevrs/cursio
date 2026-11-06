//! The stage a Thread is in and since when, as `agent explain` says it (fix209, the owner's A580: a helper whose start took 34 s and nobody could
//! say where the time went). A Thread's start leaves two traces on this computer: the notes that the programs of the pane wrote for the clock of
//! starts (`switch_timeline::last_note_in`: the shell is up, the line is typed, `cursio acp` began, the adapter was spawned, said hello, answered
//! `initialize`, the session was asked for, the agent said it is ready) and what the server itself heard the Thread tell in what the pane printed
//! (`hear_output`: hello, and ready). The notes have the finer stages; the file is taken away by the window when a start that it watched ends, and
//! then what the server heard is all there is. Of the two the one that came last is the stage the Thread is in.

use super::*;
use crate::switch_timeline::{self, Stage};

/// What the server heard a Thread tell of itself (`Event::Hello`) in a frame it passed on, and when. A Thread that tells again later (it was asleep
/// and wakes, it begins a new session) takes the place of what was heard: the stage it is in now is the last it said.
pub(super) fn heard_hello(inner: &mut PaneInner, json: &str) {
    if let Ok(crate::chat::Event::Hello { ready, .. }) = serde_json::from_str::<crate::chat::Event>(json) {
        inner.thread_heard = Some((if ready { Stage::Ready } else { Stage::Hello }, Instant::now()));
    }
}

/// The stage that is the newer of the two, with how many seconds ago it came; the one from the notes where both came at once, since it is the
/// finer. `None` where neither has a stage.
pub(super) fn newer(noted: Option<(Stage, f64)>, heard: Option<(Stage, f64)>) -> Option<(Stage, f64)> {
    match (noted, heard) {
        (Some(noted), Some(heard)) => Some(if heard.1 < noted.1 { heard } else { noted }),
        (noted, heard) => noted.or(heard),
    }
}

/// The stage of the Thread in `pane` and how many seconds ago it came, now (`now_ms` is the clock of this computer in milliseconds since 1970).
pub(super) fn of(pane: u32, heard: Option<(Stage, Instant)>, now_ms: u64) -> Option<(Stage, f64)> {
    of_in(&switch_timeline::notes_dir(), pane, heard, now_ms)
}

/// `of` with the folder of the notes given: a test keeps them in a folder of its own.
pub(super) fn of_in(dir: &std::path::Path, pane: u32, heard: Option<(Stage, Instant)>, now_ms: u64) -> Option<(Stage, f64)> {
    let noted = switch_timeline::last_note_in(dir, pane).map(|(stage, at)| (stage, now_ms.saturating_sub(at) as f64 / 1000.0));
    newer(noted, heard.map(|(stage, at)| (stage, at.elapsed().as_secs_f64())))
}
