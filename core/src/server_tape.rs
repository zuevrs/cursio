//! The server's side of the tape of an agent's pane (`pane_tape`): which panes have one, what is put on it as the pane prints and is resized,
//! what the saving thread does about the tapes every second, and the answer to `Request::ReadAt` (the screen as it stood, built again from it).
//!
//! Only the standalone server has tapes (its saving thread is what begins them): a server inside a window is private to it and nothing of it
//! outlives the window. A pane is taped while an agent is in it and not a Thread (a Thread's pane prints nothing that is a screen). The tape of
//! a pane that closes goes with it, and the folder of all tapes is swept when a server begins and when it ends.

use super::*;
use crate::pane_tape;

#[cfg(any(test, test_support))]
thread_local! {
    /// The time that tapes are told on this thread in place of the clock, for a test that lets minutes go by.
    pub(super) static CLOCK: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// The time in milliseconds since the epoch, as a tape is told it.
fn now_ms() -> u64 {
    #[cfg(any(test, test_support))]
    {
        if let Some(ms) = CLOCK.with(std::cell::Cell::get) {
            return ms;
        }
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_millis() as u64).unwrap_or(0)
}

impl Server {
    /// The screen of pane `id` as it stood `ago_ms` before now, built again from its tape (`Request::ReadAt`). The pane is let go of before the segment is read and
    /// played again: that takes as long as it takes, and the program goes on printing meanwhile.
    pub(super) fn read_at(&self, id: u32, ago_ms: u64) -> Result<String, String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        let found = lock(&pane.inner).tape.find(now_ms(), ago_ms);
        let hit = found.map_err(|missing| missing.words(id))?;
        hit.screen().ok_or_else(|| format!("the tape of pane {id} cannot be read for that time: its file is gone or damaged"))
    }
}

impl Server {
    /// What the tape of pane `id` holds and, with `ago_ms`, the screen as it stood that long ago as a picture for a window to draw (`Request::TapeAt`). A time further back than the tape goes is the oldest time that it
    /// holds: a bar that is dragged to its end asks for more than the last answer said it reached. Whatever is the matter is said in the reply (`said`), and nothing is sent as an `Error`. The pane is let go of
    /// before the segment is read and played again, as `read_at` does it.
    pub(super) fn tape_at(&self, id: u32, ago_ms: Option<u64>) -> Reply {
        let nothing = |said: String| Reply::Tape { pane: id, reach_ms: None, bursts: Vec::new(), moment: None, said: Some(said) };
        let Some(pane) = self.pane(id) else { return nothing("no such pane".to_string()) };
        let (reach, bursts, found) = {
            let inner = lock(&pane.inner);
            let now = now_ms();
            let reach = inner.tape.reach(now);
            let ago = ago_ms.map(|ago| ago.min(reach.unwrap_or(0)));
            let bursts = if ago.is_none() { inner.tape.bursts(now) } else { Vec::new() };
            (reach, bursts, ago.map(|ago| (ago, inner.tape.find(now, ago))))
        };
        let (mut moment, mut said) = (None, None);
        match found {
            None => {}
            Some((_, Err(missing))) => said = Some(missing.words(id)),
            Some((ago, Ok(hit))) => match hit.picture() {
                Some(picture) => {
                    moment = Some(wire::Moment {
                        ago_ms: ago,
                        cols: picture.cols,
                        rows: picture.rows,
                        screen: String::from_utf8_lossy(&picture.screen).into_owned(),
                    })
                }
                None => said = Some(format!("the tape of pane {id} cannot be read for that time: its file is gone or damaged")),
            },
        }
        // A pane with no tape says why in the reply to the question with no time as well, as it does to one with a time.
        if reach.is_none() && moment.is_none() && said.is_none() {
            said = Some(pane_tape::Missing::Nothing.words(id));
        }
        Reply::Tape { pane: id, reach_ms: reach, bursts, moment, said }
    }
}

impl PaneInner {
    /// What the program printed, told to the pane's tape before the terminal takes it. For a pane that has no tape it is one check.
    pub(super) fn tape_heard(&mut self, bytes: &[u8]) {
        if !self.tape.is_on() {
            return;
        }
        let PaneInner { tape, term, parser, .. } = self;
        tape.heard(now_ms(), bytes, || pane_tape::keyframe(term, parser));
    }

    /// The pane has a new number of columns or rows.
    pub(super) fn tape_resized(&mut self) {
        if self.tape.is_on() {
            self.tape.resized(now_ms(), (self.size.cols, self.size.rows));
        }
    }

    /// Begins the tape of the pane or ends it, as `wanted` says. A tape cannot begin while the terminal is in a state that a picture of its
    /// screen does not carry; the next look finds it again.
    pub(super) fn tape_set(&mut self, wanted: bool, folder: &std::path::Path) {
        if wanted == self.tape.is_on() {
            return;
        }
        if wanted {
            if let Some(screen) = pane_tape::keyframe(&mut self.term, &self.parser) {
                self.tape.start(now_ms(), (self.size.cols, self.size.rows), &screen, folder.to_path_buf());
            }
        } else {
            self.tape.stop(now_ms());
        }
    }
}

/// What the saving thread does every second about the tapes kept in `dir`, with the setting `terminal.pane_tape` as it read it (`wanted`) and
/// the config that tells an agent from a shell. Off: every tape is given up and the folder is swept, once (`cleared`), until the setting has
/// been on again. On: a pane with an agent in it is taped from now on and one that has none is not, and what was heard is put on the disk.
pub(super) fn keep_tapes_in(server: &Server, dir: &std::path::Path, wanted: bool, config: &config::Config, cleared: &mut bool) {
    let panes: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
    if !wanted {
        if !*cleared {
            for pane in &panes {
                lock(&pane.inner).tape.clear();
            }
            pane_tape::sweep(dir);
            *cleared = true;
        }
        return;
    }
    *cleared = false;
    let now = now_ms();
    for pane in panes {
        let busy = {
            let mut inner = lock(&pane.inner);
            let agent = pane.chat.is_none() && inner.exited.is_none() && pane.is_agent(&inner, config);
            inner.tape_set(agent, &pane_tape::folder(dir, pane.id));
            inner.tape.busy()
        };
        if busy {
            pane_tape::pass(now, |with| with(&mut lock(&pane.inner).tape));
        }
    }
}