//! The system's word that it is short of memory, carried to every window of this Mac (`memory::pressure` hears it, `Workspace::let_go_of_memory` lets go).
//!
//! A Mac says it in two levels, and a program that does not answer is left holding what it can build again while another program is stopped for want of room. Cursio's windows answer it:
//! the history of the terminals out of view, the system's web view of a Browser out of view and the agents that have been quiet a while are let go of, each as far as the level asks, and the
//! allocator's free pages, which the letting go has just made, go back to the system. Everything that is let go of comes back by itself when it is wanted.

use super::*;
use crate::memory::pressure::{self, Pressure};
use futures::future::{Either, select};

/// How long a level of trouble that stays is left before the windows are told it again. What a web view or an agent must have been out of use for is counted in minutes (`Pressure::answer`),
/// so a Browser that was in front when the notice came is let go of by a later answer, once it has been out of view long enough, and not only when the level next changes.
const ANSWER_AGAIN: Duration = Duration::from_secs(60);

/// One line for the window's log (`window.log`), for whoever reads it to see what the window did about the system's word; the person is shown none of it.
fn log(words: &str) {
    crate::window_log::note(words);
}

impl Shell {
    /// Begins to hear the system for as long as the window lives: each change of level is answered at once, and a level of trouble that stays is answered again every `ANSWER_AGAIN`. A scripted
    /// run and a test hear nothing: how short of memory the machine that runs them is must not change what they show (a test says what the system says: `memory_told`).
    pub(super) fn watch_memory(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !cfg!(target_os = "macos") || self.scripted || cfg!(test) {
            return;
        }
        let (tell, mut told) = futures::channel::mpsc::unbounded::<Pressure>();
        if !pressure::listen(move |level| tell.unbounded_send(level).is_ok()) {
            log("memory: the system's word that it is short of memory cannot be heard on this Mac");
            return;
        }
        log("memory: the system's word that it is short of memory is heard, and what can be built again is let go of when it comes");
        cx.spawn_in(window, async move |this, cx| {
            let mut said = Pressure::Normal;
            loop {
                let level = match select(told.next(), cx.background_executor().timer(ANSWER_AGAIN)).await {
                    Either::Left((Some(level), _)) => level,
                    Either::Left((None, _)) => break,
                    Either::Right(_) => pressure::now(),
                };
                if level != said {
                    log(&format!("memory: the system says {}", level.word()));
                    said = level;
                }
                if level == Pressure::Normal {
                    continue;
                }
                if this.update_in(cx, |this, window, cx| this.memory_told(level, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// The system says it is at `level`: what the level lets go of is let go of in every window of this Mac, and the allocator's free pages that this frees go back to the system, from a thread of the
    /// background so that a frame is not held for it. A level with room asks nothing. How many windows were told: the window of each machine, and the windows of the agents that are out of it.
    pub(crate) fn memory_told(&mut self, level: Pressure, window: &mut Window, cx: &mut Context<Self>) -> usize {
        if level == Pressure::Normal {
            return 0;
        }
        let mut told = 0;
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                told += 1 + workspace.update(cx, |workspace, cx| {
                    workspace.let_go_of_memory(level, window, cx);
                    workspace.let_go_of_memory_in_agent_windows(level, cx)
                });
            }
        }
        cx.background_executor().spawn(async { crate::memory::give_back() }).detach();
        told
    }
}
