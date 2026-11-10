//! What `cursio acp` does about the adapter of an agent that goes through an npm package, before the agent starts and until it has answered
//! `initialize` once (fix105, `w2`). The files and the rules are `crate::adapters`; this is only the part that talks to the Thread.

use crate::adapters::{self, InUse, Ready, Where};
use crate::chat;

/// What a start found out about its adapter.
pub(super) struct Prepared {
    /// The folder the agent starts from, until it has answered `initialize` once.
    pub(super) in_use: Option<InUse>,
    /// A line for the Thread where a direct start was not possible and has not been said before: told after the agent is up, when a quiet
    /// note is kept (`ChatLog` drops the notes that were told before).
    pub(super) say: Option<String>,
    /// Whether the agent is started through `npx` as it was given, which fetches it when it is not on the computer yet: the Thread's wait for
    /// the first answer says so (`Engine::starts_by_npx`). An adapter that Cursio put on the computer itself is never started so.
    pub(super) by_npx: bool,
}

/// Makes the adapter of `command` ready. The first time it is installed, and the Thread is told the seconds that go by (`tell`, once for
/// each second), so that its line says `Getting Codex ready (first time only)` with a number that moves. What is not an adapter from a
/// package costs nothing. The way the adapter starts is told to the clock of the switch.
pub(super) fn prepare(command: &[String], mut tell: impl FnMut(chat::Event)) -> Prepared {
    let mut last = None::<u32>;
    let ready = adapters::make_ready(command, &mut |adapter, waited| {
        let secs = waited.as_secs().min(u32::MAX as u64) as u32;
        if last != Some(secs) {
            last = Some(secs);
            tell(chat::Event::Preparing { who: adapter.display.to_string(), secs });
        }
    });
    if let (Some(pane), Some(how)) = (crate::control::current_pane(), ready.how()) {
        crate::switch_timeline::note_how(pane, how);
    }
    let w = Where::here();
    match ready {
        Ready::Direct(in_use) => Prepared { in_use: Some(in_use), say: None, by_npx: false },
        Ready::Npx { why: Some(why) } => {
            let said = adapters::adapter_for(command).is_some_and(|(adapter, _)| adapters::said_once(&w, &adapter, &why));
            Prepared { in_use: None, say: said.then_some(why), by_npx: true }
        }
        Ready::Npx { why: None } => Prepared { in_use: None, say: None, by_npx: true },
        Ready::Own => Prepared { in_use: None, say: None, by_npx: false },
    }
}

/// The adapter answered `initialize` from the folder it was started from: a newer folder that was on trial is the one that starts from now,
/// and a look for a still newer one is made in the background (at most once a day).
pub(super) fn proved(in_use: &InUse) {
    adapters::proved(&Where::here(), &in_use.adapter, &in_use.folder);
    adapters::look_in_background(in_use.adapter.clone());
}

/// The adapter ended before it answered: the folder is not used again, and the line that was given runs for this Thread.
pub(super) fn distrust(in_use: &InUse) {
    adapters::distrust(&Where::here(), &in_use.adapter, &in_use.folder);
}
