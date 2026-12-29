//! The preview of the session that a Thread goes back to (build89, `s2`).
//!
//! `cursio acp --resume ID` reads the last exchanges of the session from the agent's own file on a thread of its own, before the agent has been
//! started, and tells the window them as rows (`chat::Event::Preview`): the Thread shows what was said at once, in about a tenth of a second,
//! while the agent comes up and replays the session behind them. When the agent is up, its replay takes the rows' place whole (`ChatLog::end_preview`).
//! It is for the agents whose record Cursio reads (`sessions::tail::has_preview`: their files, the databases of OpenCode, Hermes Agent and Devin where they have made one and `sqlite3` is, and the files of Gemini CLI, Grok,
//! Droid, Antigravity and the unified program of Cursor Agent where the folder of them is); for the
//! others, for a record that is empty, not there or cannot be read, and for an agent that will not replay the session (it can only go on from it,
//! `Gate::withdraw`) nothing is told and no error is said.

use super::options::Options;
use super::*;
use std::sync::{Arc, Mutex, PoisonError};

/// Whether the preview went out, and whether the engine has since said that it must not stand. One lock holds both while the frame is written,
/// so that the engine never withdraws a preview before it is written (and tells the window to take it away) and never lets one be written after.
#[derive(Default)]
pub struct Gate {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    written: bool,
    withdrawn: bool,
}

impl Gate {
    /// Writes the frame of the preview on the screen, unless it was withdrawn. The frame is one write, so that it does not stand in the
    /// middle of one that the engine writes.
    fn put(&self, frame: &str) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.withdrawn {
            return;
        }
        let mut out = std::io::stdout();
        if out.write_all(frame.as_bytes()).and_then(|()| out.flush()).is_ok() {
            state.written = true;
        }
    }

    /// The agent will not replay the session, so a preview must not stand: none is written from now on. Whether one was, which the window is then
    /// told to take away.
    pub fn withdraw(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.withdrawn = true;
        state.written
    }

    /// A gate for a test that says the preview went out.
    #[cfg(any(test, test_support))]
    pub fn written() -> Arc<Gate> {
        Arc::new(Gate { state: Mutex::new(State { written: true, withdrawn: false }) })
    }
}

/// Whether `CURSIO_NO_PREVIEW=1` says that no preview is read: the way a Thread went back to a session before the preview was, which the
/// measurements of the switch (`e2e/preview_table.sh`) compare it with.
fn switched_off() -> bool {
    std::env::var_os("CURSIO_NO_PREVIEW").is_some_and(|value| value == "1")
}

/// The agent whose file is to be read: the one that the command runs, or that the pane is called (`--name`, where the command is a wrapper that
/// says nothing of it), when Cursio reads its files.
pub(super) fn product_of(options: &Options) -> Option<crate::sessions::Product> {
    let who = options.name.as_deref().unwrap_or_default();
    crate::accounts::product_for_command(&options.command, who).filter(|product| crate::sessions::tail::has_preview(*product))
}

/// Reads the session's file and tells the window the preview, on a thread of its own, when this start goes back to a session of an agent whose
/// file is read and the pane is a Thread (it has a key). None where there is nothing to read the file of: the gate is what the engine is given.
pub fn begin(options: &Options, key: Option<&chat::Token>) -> Option<Arc<Gate>> {
    begin_unless(options, key, switched_off())
}

/// `begin`, with the word of `CURSIO_NO_PREVIEW` given (a test cannot set a variable that the other tests read).
pub(super) fn begin_unless(options: &Options, key: Option<&chat::Token>, off: bool) -> Option<Arc<Gate>> {
    let (key, id) = (key?.clone(), options.resume.clone()?);
    // A return to a session that the window holds every row of (`--held`) needs none: it would put them there twice.
    if options.fork.is_some() || options.side.is_some() || options.once || off || super::options::parsed_held() {
        return None;
    }
    let product = product_of(options)?;
    let gate = Arc::new(Gate::default());
    let (cwd, mine) = (options.cwd.clone(), gate.clone());
    std::thread::Builder::new()
        .name("preview".to_string())
        .spawn(move || {
            let rows = crate::sessions::tail::preview_here(product, &cwd, &id);
            if !rows.is_empty() {
                mine.put(&chat::event_command(&key, &chat::Event::Preview { rows }));
            }
        })
        .ok()?;
    Some(gate)
}
