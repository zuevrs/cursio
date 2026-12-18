//! The screen control of the Thread hears what is said in a conversation with its agent.
//!
//! A person who talks to an agent that works a window may tell it to stop, or may speak over it. The words go to the Thread's screen control first (`attended::Ears`, through `Turns::overhear`):
//! what it takes (a stop, a point at the error) is carried out as the person's own and is not also sent to the agent as a message, and talk to the agent holds the window back from it while it lasts.
//! Until the host has installed the one controller (`attended::install`) there is nothing to hear them, and the conversation goes as it always did.

use super::*;
use crate::screen::attended::{Ears, thread_name};
use crate::voice::turns::{CaptureId, Overhear};

/// The Thread's ears, as the conversation takes them.
struct ScreenEars(Ears);

impl Overhear for ScreenEars {
    fn partial(&mut self, id: CaptureId, words: &str) {
        self.0.partial(&opening(id), words);
    }

    fn said(&mut self, id: CaptureId, words: &str) -> bool {
        !self.0.said(&opening(id), words).goes_on()
    }
}

/// One opening of the microphone as the screen control is told of it: another talk, another name.
fn opening(id: CaptureId) -> String {
    format!("call-{}-{}", id.call().0, id.number())
}

impl Shell {
    /// What hears the conversation held in `pane` for the screen control of its Thread, or nothing where the host has not installed one.
    pub(super) fn call_ears(&self, workspace: &Entity<Workspace>, pane: PaneId, cx: &App) -> Option<Box<dyn Overhear>> {
        let (chat, _) = workspace.read(cx).voice_chat_to_say(pane, cx)?;
        let ears = Ears::shared(thread_name(chat.entity_id().as_u64()))?;
        Some(Box::new(ScreenEars(ears)))
    }
}
