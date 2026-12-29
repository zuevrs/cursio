//! Going to another session in a Thread that is up (omp's `/resume` window, `build66_omp_overlays` o3). The agent keeps running: what is asked of it
//! is what it is asked at its start when a session is to be gone back to (`session/load`), and what it answers is shown as it is then. The window
//! is told nothing until the agent has answered, so that a session that cannot be opened leaves the Thread as it was, with a line that says why;
//! when it is opened, the window is told it all from the beginning (`window_resend`), as one that has come late is.

use super::*;

/// What the engine held of the Thread that is being left, to be put back when the session that was asked for cannot be opened.
pub(super) struct Swap {
    session: Option<String>,
    resume: Option<String>,
    forked: Option<String>,
    transcript: Transcript,
    chat: Telling,
    titled: Option<String>,
    last_usage: Option<(crate::sessions::Usage, u64)>,
    replayed: u64,
}

impl Engine {
    /// Why a session cannot be opened now, in words for the Thread's own quiet note; none when it can.
    fn swap_refused(&self) -> Option<String> {
        let who = if self.who.is_empty() { "The agent".to_string() } else { self.who.clone() };
        if !self.opts.omp_rpc || !self.can_load {
            return Some(format!("{who} cannot open another session in this Thread."));
        }
        if self.swap.is_some() {
            return Some("Another session is being opened.".to_string());
        }
        match self.phase {
            Phase::Idle => {}
            Phase::Turn(_) => return Some("Stop the turn first (Esc), then open another session.".to_string()),
            _ => return Some("The Thread is not ready yet.".to_string()),
        }
        if !self.asks.is_empty() {
            return Some("Answer the question first, then open another session.".to_string());
        }
        if !self.queue.is_empty() {
            return Some("Messages are waiting. Send them or take them back, then open another session.".to_string());
        }
        None
    }

    /// The window asks for the session in `file` (omp opens a session by its file). It is asked for at once; nothing is shown of it until it
    /// is open.
    pub(super) fn open_session(&mut self, file: String, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        if let Some(why) = self.swap_refused() {
            self.window(out, chat::Event::Note { text: why, bad: false });
            return;
        }
        let file = file.trim().to_string();
        if file.is_empty() {
            return;
        }
        // What the new Thread has of the agent itself (what it can do) is what the old one had; what was said in the session is its own.
        let old = std::mem::take(&mut self.chat);
        self.chat.on = true;
        self.chat.commands = old.commands.clone();
        self.chat.forkable = old.forkable.clone();
        self.chat.rewindable = old.rewindable.clone();
        self.chat.steerable = old.steerable.clone();
        self.chat.takes = old.takes.clone();
        self.chat.takes_in_turn = old.takes_in_turn.clone();
        self.chat.declared = old.declared.clone();
        self.chat.reads_helpers = old.reads_helpers.clone();
        self.chat.quiet = old.quiet.clone();
        self.chat.models = old.models.clone();
        // The new session is the same agent: its card's words about titles are the old transcript's (b782).
        let fresh = self.transcript.begun_again();
        self.swap = Some(Swap {
            session: self.session.take(),
            resume: self.opts.resume.take(),
            forked: self.forked.take(),
            transcript: std::mem::replace(&mut self.transcript, fresh),
            chat: old,
            titled: self.titled.take(),
            last_usage: self.last_usage.take(),
            replayed: self.replayed,
        });
        self.replayed = 0;
        self.opts.resume = Some(file);
        self.retries = 0;
        self.retry_at = None;
        self.new_session(out);
    }

    /// The agent opened the session that was asked for: the window is told the Thread of it, from the beginning.
    pub(super) fn swap_done(&mut self, out: &mut Vec<Out>) {
        if self.swap.take().is_some() {
            self.leaf = None;
            self.retries = 0;
            self.retry_at = None;
            self.window_resend(out);
        }
    }

    /// The agent could not open it. A session that another program HOLDS is waited for as the start of a Thread waits for one (`session_failed`): that program may be
    /// on its way out, so the session is asked for again a few times, and the Thread says once that it waits. Any other failure is said at once.
    pub(super) fn swap_not_opened(&mut self, failure: Failure, out: &mut Vec<Out>) {
        if held_by_another(&failure) && self.retries < HELD_RETRIES {
            self.retries += 1;
            self.retry_at = Some(self.now + HELD_RETRY_AFTER);
            if self.retries == 1 {
                let words = "waiting for the program that has this session open to let go of it (it can take a minute)\u{2026}";
                let shown = self.look.dim(words);
                self.note(out, &shown);
                // Told to the window at once and kept by nobody: `window` keeps what is said while a session is being opened for the Thread that comes, and
                // this line is of the Thread that stays, which says why nothing happens. It goes away with that Thread when the other one is shown.
                out.push(Out::Chat(chat::Event::Note { text: words.to_string(), bad: false }));
            }
            return;
        }
        self.swap_failed(failure, out);
    }

    /// The agent could not open it: the Thread is as it was, and says why.
    pub(super) fn swap_failed(&mut self, failure: Failure, out: &mut Vec<Out>) {
        let Some(before) = self.swap.take() else { return };
        self.retries = 0;
        self.retry_at = None;
        self.session = before.session;
        self.opts.resume = before.resume;
        self.forked = before.forked;
        self.transcript = before.transcript;
        self.chat = before.chat;
        self.titled = before.titled;
        self.last_usage = before.last_usage;
        self.replayed = before.replayed;
        self.replaying = false;
        self.enter(Phase::Idle);
        let what = if self.leaf.take().is_some() { "go to that turn" } else { "open that session" };
        let words = format!("Could not {what}: {}", failure.said());
        let shown = self.look.dim(&words);
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: true });
    }
}
