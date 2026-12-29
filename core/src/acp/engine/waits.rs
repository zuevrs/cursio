//! The waits of a Thread that have a clock and a way out: the silence of an agent at work, and a Stop that the agent does not answer.
//!
//! Both are the engine's to watch, for it alone knows what the agent has said and what it has not, and a window that only counts on its own clock cannot tell a long think from a stream that went
//! dead (the line over the rows has said `no word from X for 1m` since fix182, with a Stop and nothing else). The program of a pane that a window shows turns the guard on (`Engine::watches_waits`);
//! a run with no window, and every test that does not ask for it, keeps what the engine always did, so nothing here changes what a script sees.
//!
//! THE SILENCE. A turn that has been at work for `SILENT_WITHIN` (two minutes, or what the card says: `VendorAcpQuirks::silent_within_secs`) with no message of the agent's is told to the window
//! (`Event::Silent`), once, and the window says it with `Stop`, `Keep waiting` and `Open in Terminal` beside the words. What counts as a sign of life is a message of the agent's own, of any kind; lines that
//! it prints and lines that make no sense are not (an agent that prints garbage for ten minutes has not said anything). The clock does not run while something else is waited for, each with a clock of its
//! own: a call or a command or a helper that is open, a question put to the person, a compaction, a turn that waits to be sent again, a Stop that is on its way. It begins again when that is over, and
//! `Keep waiting` doubles the time, up to an hour. Nothing is ever stopped by it: the choice is the person's.
//!
//! THE STOP. A Stop is a word to the agent and the agent may not take it: the turn then stood for ever, or until a second press, which the window offers after ten seconds (`Force stop`). With the guard
//! on, a Stop that has not been answered in `STOP_GRACE` ends the Thread's own work: the turn is over as the agent's own `cancelled` would have ended it, the agent's program is let go of where the agent
//! can be brought back (`can_wake`: a message does it), and ended where it cannot, and a note says what was done and what may remain. A Stop for a message sent now keeps its own words and its own wait
//! (`Hurry`), for the message is waiting behind it.
//!
//! THE START. A start that has gone on for `wait_ladder::DOOR_AT` has `Stop waiting` on the line over the rows, and until the agent has a session the engine takes it as the person giving the start up (`stop_the_start`).
//!
//! THE HISTORY. A line that an agent prints while it replays a session, that opens as JSON and is not JSON, is a line of the history that cannot be read. It is counted, and when the replay is over the
//! Thread says once, quietly, how many were left out (`tell_unread_lines`), with the first of them behind `More`, as the row of a record of the agent's own has its details, and in the window's log. The rows that
//! could be read stand as they are.

use super::*;
use crate::wait_ladder::{Silence, SILENT_WITHIN};

/// How long a Stop that the agent has not answered is waited for before the Thread's own work is ended. A Stop that an agent hears is over in well under a second; three seconds are what a
/// person takes to look at the button again.
pub(super) const STOP_GRACE: Duration = Duration::from_secs(3);

/// The id of the one row that says lines of a saved Thread were left out: a Thread has one, however many lines.
const UNREAD_LINES: &str = "unread-lines";

/// How much of the first unreadable line `More` shows under the row: a few lines of a pane, not the two thousand characters that the log keeps.
const MOST_UNREAD_SHOWN: usize = 300;

/// What the engine keeps of it.
#[derive(Default)]
pub(super) struct Guard {
    /// The program of a pane that a window shows asked for it (`Engine::watches_waits`).
    on: bool,
    /// The silence of the turn that is at work: counted from its beginning, and gone when it ends.
    silence: Option<Silence>,
    /// How many lines the agent printed while it replayed a session that opened as JSON and were not (`unread_in_replay`), and the first of them, as the log is told it.
    unread: usize,
    first_unread: Option<String>,
}

impl Engine {
    /// A pane that a window shows watches the waits of its Thread: the silence of an agent at work, and a Stop that is not answered. Off for every run that has no window, so a test that does not ask
    /// for it, a script and a terminal that is somebody else's see what they always saw.
    pub fn watches_waits(&mut self) {
        self.guard.on = true;
    }

    /// A turn begins, or the phase of the engine changes: the silence is counted for each turn from its first moment, and is no more once the turn is over.
    pub(super) fn silence_phase(&mut self) {
        self.guard.silence = (self.guard.on && matches!(self.phase, Phase::Turn(_))).then(|| Silence::begins(self.now, self.silent_within()));
    }

    /// The program ends: the silence of the turn that was at work goes with it, for a program that has left says nothing more (`leave`), and a turn that was cut is no turn that is silent.
    pub(super) fn silence_ends(&mut self) {
        self.guard.silence = None;
    }

    /// How long this agent may say nothing: its card's number, or the two minutes of every card.
    fn silent_within(&self) -> Duration {
        self.vendor().and_then(|card| card.acp_quirks.silent_within_secs()).map_or(SILENT_WITHIN, Duration::from_secs)
    }

    /// The agent sent a message: a sign of life. The notice of a silence that was said is taken back.
    pub(super) fn silence_heard(&mut self, out: &mut Vec<Out>) {
        let Some(mut silence) = self.guard.silence else {
            return;
        };
        let said = silence.alive(self.now);
        self.guard.silence = Some(silence);
        if said {
            self.window(out, chat::Event::Silent { secs: None });
        }
    }

    /// What is waited for besides the agent's word, each with a clock of its own: a silence that it excuses is not counted.
    fn silence_is_excused(&self) -> bool {
        !self.asks.is_empty()
            || !self.tool_asks.is_empty()
            || self.transcript.calls_open()
            || self.again.waiting.is_some()
            || self.cancelling.is_some()
            || self.compaction_takes_its_time()
            || self.self_compacting.is_some()
            || self.compaction_shown != compaction::Shown::Nothing
            || self.keep_waits()
            || self.model_wait.is_some()
            || self.own.is_some()
    }

    /// A compaction that the person asked for says nothing while the agent summarises the Thread, and it is waited for as long as one that the agent begins by itself (`SELF_COMPACTION_WITHIN`). A silence that goes
    /// on after that is the agent's like any other: a compaction that hung had its seconds and a Stop, and no word that something had gone wrong.
    fn compaction_takes_its_time(&self) -> bool {
        (self.compacting || self.compacts_alone) && self.now.saturating_sub(self.turn_began) < SELF_COMPACTION_WITHIN
    }

    /// At each tick of a turn: the silence is said once when the time is up, and a silence that something excuses is counted from the moment that ends.
    pub(super) fn silence_tick(&mut self, out: &mut Vec<Out>) {
        let Some(mut silence) = self.guard.silence else {
            return;
        };
        let now = self.now;
        let told = if self.silence_is_excused() { silence.alive(now).then_some(None) } else { silence.due(now).map(Some) };
        self.guard.silence = Some(silence);
        if let Some(secs) = told {
            self.window(out, chat::Event::Silent { secs });
        }
    }

    /// `Keep waiting`: a silence that was said is taken back, and said again after twice the time. A press that comes after the agent spoke (the notice was gone) changes nothing.
    pub(super) fn keep_waiting(&mut self, out: &mut Vec<Out>) {
        let Some(mut silence) = self.guard.silence else {
            return;
        };
        if silence.said_for(self.now).is_none() {
            return;
        }
        silence.keep_waiting(self.now);
        self.guard.silence = Some(silence);
        self.window(out, chat::Event::Silent { secs: None });
    }

    /// What a window that comes late is told of a silence that stands.
    pub(super) fn silence_told(&self) -> Option<chat::Event> {
        let secs = self.guard.silence?.said_for(self.now)?;
        matches!(self.phase, Phase::Turn(_)).then_some(chat::Event::Silent { secs: Some(secs) })
    }

    /// At each tick of a turn that is being stopped: a Stop that the agent has not answered in `STOP_GRACE` is the Thread's to end. True where it did, and the rest of the tick has nothing left to do.
    pub(super) fn stop_unheard_tick(&mut self, out: &mut Vec<Out>) -> bool {
        let Some(since) = self.cancelling else {
            return false;
        };
        // A Stop for a message that is sent now has the wait of its own (`Hurry`, `SEND_NOW_WITHIN`): the message stays behind it.
        if !self.guard.on || !self.chat.on || self.hurry.cutting() || self.now.saturating_sub(since) < STOP_GRACE {
            return false;
        }
        self.end_unheard_stop(out);
        true
    }

    /// Whether a Stop of the window is the Stop of a start: a window shows this pane and the agent has no session yet (`initialize`, a sign-in of the protocol and the first session are waited for).
    pub(super) fn start_may_be_stopped(&self) -> bool {
        self.guard.on && self.chat.on && matches!(self.phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_))
    }

    /// The person gave a start up (`Stop waiting` on the line over the rows, from `wait_ladder::DOOR_AT` on): the wait ends here and the program is let go of, as a start that did not answer is (`fatal`), and the
    /// Thread says that it was the person's doing, so that what stands in the room is the card of a Thread that did not start, with its ways on (`Try again`, `Open in Terminal`).
    pub(super) fn stop_the_start(&mut self, out: &mut Vec<Out>) {
        let name = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        let name = if name.trim().is_empty() { tr!("The agent").to_string() } else { name };
        self.fatal(tr_f!("{name} did not start: you stopped it", name = name), out);
    }

    /// The turn is over as the agent's own `cancelled` would have ended it, and the agent that did not answer is let go of or ended, whichever its card allows.
    fn end_unheard_stop(&mut self, out: &mut Vec<Out>) {
        let who = if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() };
        // What the card says that this Stop leaves running is read before the end of the turn clears it.
        let may_run = self.stop_left_command;
        let comes_back = self.can_wake();
        self.turn_ended(Ok(json!({"stopReason": "cancelled"})), out);
        // A turn whose end took the engine anywhere else (it was the only one of a run that ends with it) has nothing more to say.
        if self.phase != Phase::Idle {
            return;
        }
        let words = match (comes_back, may_run) {
            (true, false) => tr_f!("{who} did not answer the Stop, so Cursio let it go. Send a message to bring it back.", who = who),
            (true, true) => tr_f!("{who} did not answer the Stop, so Cursio let it go. The command may still run. Send a message to bring it back.", who = who),
            (false, false) => tr_f!("{who} did not answer the Stop, so Cursio ended it.", who = who),
            (false, true) => tr_f!("{who} did not answer the Stop, so Cursio ended it. The command may still run.", who = who),
        };
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let shown = self.look.dim(&format!("  {words}"));
        self.note(out, &shown);
        if comes_back {
            out.push(Out::Sleep);
            self.enter(Phase::Asleep);
            self.window(out, chat::Event::Asleep { on: true });
        } else {
            self.leave(130, out);
        }
    }
}

impl Engine {
    /// A line that the agent printed while it replays the session: counted where it opens as JSON and is not JSON, and the first is kept for the log, redacted and cut as every line that an agent prints is
    /// (`Ev::Noise`). A banner or a line of the agent's own log is no line of the history, and a line that is JSON and no message is not broken. Only for a pane that a window shows.
    pub(super) fn unread_in_replay(&mut self, line: &str) {
        if !self.guard.on || !self.chat.on || !self.replaying {
            return;
        }
        let line = line.trim();
        if !(line.starts_with('{') || line.starts_with('[')) || serde_json::from_str::<Value>(line).is_ok() {
            return;
        }
        self.guard.unread += 1;
        if self.guard.first_unread.is_none() {
            let plain = inert(line);
            let looked_at = crate::graphemes::head(&plain, MOST_LOG_LINE * 4);
            self.guard.first_unread = Some(crate::graphemes::head(&crate::report::redact(looked_at), MOST_LOG_LINE).to_string());
        }
    }

    /// The replay is over: what could not be read in it is said once, as one quiet row after the rows that could. The row is a warning of the kind that the agent's own record of a failure is (`Item::Failure`,
    /// no way out to press): its words are the count, and the first of the lines, cut short, is what `More` shows. The whole of that line, as far as the log takes it, goes to the window's log.
    pub(super) fn tell_unread_lines(&mut self, out: &mut Vec<Out>) {
        let (count, first) = (std::mem::take(&mut self.guard.unread), self.guard.first_unread.take());
        if count == 0 {
            return;
        }
        if let Some(first) = &first {
            crate::host::window_log(&format!("a line of the saved Thread could not be read and was left out: {first}"));
        }
        let first = first.unwrap_or_default();
        let shown = crate::graphemes::head(&first, MOST_UNREAD_SHOWN);
        let details = if shown.len() < first.len() { format!("{shown}…") } else { first.clone() };
        let title = tr_n!(count, "{n} line of the saved Thread could not be read and was left out", "{n} lines of the saved Thread could not be read and were left out");
        let failure = chat::Failure { id: UNREAD_LINES.to_string(), revision: 1, kind: chat::FailureKind::Unknown, error: false, title, details, actions: Vec::new() };
        self.window(out, chat::Event::Failure { failure });
    }

    /// A replay that failed, or a start that begins again, says nothing of the lines that were counted in it.
    pub(super) fn forget_unread_lines(&mut self) {
        self.guard.unread = 0;
        self.guard.first_unread = None;
    }
}
