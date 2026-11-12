//! What is said while the agent is on its way up (build81_thread_ready_start, `b2`: a new Thread opens ready).
//!
//! The field of a Thread takes words from its first frame; its agent starts behind it, and that takes from under a second to a minute (the
//! first time an agent is put on the computer). A message said before `Hello { ready: true }` waits HERE, in the window. The strip over the field
//! shows it as it shows any message that waits, after the ones that the engine's own queue holds, and it is told to the engine in the frame in
//! which the agent is up, once, in the order it was said.
//!
//! The engine is not asked to hold it, for three reasons that each decided it. Until the agent is spawned the program does not read what the
//! window writes at all, and bytes written before `cursio acp` begins would reach the shell that is typing its line. What a message needs the
//! agent for is not known before it is up (its commands, which files and pictures it takes, the session id that its queue is saved under).
//! And a message that waited should be what it would have been if it had been said when the agent came up: the engine meets it then, in
//! `said`, as it meets any other, with nothing of its own for the time before.
//!
//! What a message can still do before the agent is up, in one place:
//! - Words, files and `@` mentions are taken and held (a mention that is still being read keeps the words in the field until it is read, as it
//!   always did). Which files the agent takes is the engine's to say when the message goes, with the note it always had.
//! - A line that begins with `/` is the agent's, and is held, where the window has no command of that name (`chat_offer::said`). A command
//!   of the window's own (`/model`, `/new`), `/settings` and the windows of an agent's screen cannot be run before there is an agent: the
//!   Thread says `The Thread is not ready yet.` and the field is emptied, as for any command that was run (the arrow up brings it back).
//! - The chips of the bar (the model, the effort, the mode) stay shut until the agent has told what it has.
//! - A message that waits is saved with the draft of the pane (`draft_save_now`), so that a window that is closed between the press and the
//!   agent's coming up finds the words in the field again, and a restart of the pane (`Try again`, a switch) carries them on (`carry_over`).
//! - A switch of agent has a first message of its own, the pointer to the brief (`Workspace::replace_chat_in_pane`). It goes the moment the agent
//!   is up (`Terminal::pointer_waits`), and what was said meanwhile goes after it, in order.

use super::*;

/// One message that waits for the agent: what was written, and the files that went along with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) words: String,
    pub(crate) files: Vec<String>,
}

/// The one thing that a command of the window's own says before the agent is up (`chat_offer::said` says it for the commands it knows).
pub(super) const NOT_READY: &str = "The Thread is not ready yet.";

/// How many messages wait in the engine's own queue: the places that the messages held here come after.
pub(super) fn engine_waiting(log: &chat::ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count()
}

impl ChatView {
    /// Whether the field takes words now: the agent is up, or it is on its way and what is said waits for it (`held`).
    pub(super) fn takes_words(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| (log.ready || self.restarting || chat_states::takes_words_while_starting(log)) && !log.over)
    }

    /// Where the messages held here begin among all that wait (the engine's come first): none while nothing is held.
    pub(super) fn first_held(&self, cx: &App) -> Option<usize> {
        if self.held.is_empty() {
            return None;
        }
        Some(self.terminal.read(cx).chat().map_or(0, engine_waiting))
    }

    /// A message is put on the list of those that wait for the agent.
    pub(super) fn hold(&mut self, words: String, files: Vec<String>) {
        self.held.push(Held { words, files });
    }

    /// What waits here, for a test to read.
    pub fn held_words(&self) -> Vec<String> {
        self.held.iter().map(|held| held.words.clone()).collect()
    }

    /// What waits here is given up to go on to the Thread that is begun in this one's place (`Try again`, `Resume Thread`, `Continue in a copy`:
    /// `Workspace::begin_again_keeping_held`), so that the draft that this view saves as it is let go of holds the words of the field only and
    /// the new Thread is not given them twice.
    pub(crate) fn give_up_held(&mut self) -> Vec<(String, Vec<String>)> {
        std::mem::take(&mut self.held).into_iter().map(|held| (held.words, held.files)).collect()
    }

    /// What was given up and had no new Thread to go to is put back, before what was said since.
    pub(crate) fn take_back_held(&mut self, mut given: Vec<(String, Vec<String>)>, cx: &mut Context<Self>) {
        given.reverse();
        for (words, files) in given {
            self.held.insert(0, Held { words, files });
        }
        self.draft_save_now(cx);
        cx.notify();
    }

    /// What the pane was given to hold for its agent (`Terminal::pending_words`) is held here, after what was said in this view, once.
    pub(super) fn adopt_pending_words(&mut self, cx: &mut Context<Self>) {
        if self.terminal.read(cx).pending_words.is_empty() {
            return;
        }
        let given = self.terminal.update(cx, |terminal, _| std::mem::take(&mut terminal.pending_words));
        self.held.extend(given.into_iter().map(|(words, files)| Held { words, files }));
        self.draft_save_now(cx);
    }

    /// The rows that the strip draws for them: each with its place among all that wait, after the `first` that the engine holds.
    pub(super) fn held_rows(&self, first: usize) -> Vec<(usize, String, Vec<String>)> {
        self.held.iter().enumerate().map(|(at, held)| (first + at, held.words.clone(), held.files.clone())).collect()
    }

    /// The words that the draft of this pane is saved with: what waits for the agent comes first, in its order, and then what is in the field,
    /// each in a paragraph of its own; and the files of them all. A window that closes before the agent is up finds all of it in the field.
    pub(super) fn with_held(&self, text: String, files: Vec<String>) -> (String, Vec<String>) {
        if self.held.is_empty() {
            return (text, files);
        }
        let mut words: Vec<&str> = self.held.iter().map(|held| held.words.as_str()).collect();
        if !text.trim().is_empty() {
            words.push(text.as_str());
        }
        let mut all: Vec<String> = Vec::new();
        for path in self.held.iter().flat_map(|held| held.files.iter()).chain(files.iter()) {
            if !all.contains(path) {
                all.push(path.clone());
            }
        }
        (words.join("\n\n"), all)
    }

    /// Whether the agent is up and what waited here can go: told to the engine in order, each one once. One that cannot be told (the link to the
    /// session server is down or being mended) stays, and so do the ones after it, and the next change of the Thread tells them again.
    pub(super) fn flush_held(&mut self, cx: &mut Context<Self>) {
        if self.held.is_empty() {
            return;
        }
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return;
        }
        // A switch of agent says its own first message, the pointer to the brief, as soon as the agent is up (`Workspace::say_files_when_up`): what
        // a person said while the agent started goes after it, so that the agent reads where the work came from before it reads the words that follow.
        if self.terminal.read(cx).pointer_waits {
            return;
        }
        // The options that the person picked are still to be asked of the agent (a fork, a Thread that came back from the agent's own screen): the words go after them.
        if self.terminal.read(cx).picks_wait {
            return;
        }
        let waiting = std::mem::take(&mut self.held);
        let mut went = 0;
        self.take_up_the_pointer(cx);
        for held in &waiting {
            // The brief of a restart goes with the first message that is told after it, as it does for a message said in a Thread that is up.
            let saved = self.restart_prelude.clone();
            let text = crate::chat_restart::take_prelude(&mut self.restart_prelude, &held.words);
            let say = chat::Input::Say { text, files: held.files.clone() };
            #[cfg(all(test, feature = "offscreen"))]
            window_tests::told(&say);
            if !self.terminal.read(cx).send_chat(&say) {
                self.restart_prelude = saved;
                break;
            }
            went += 1;
        }
        self.held = waiting.into_iter().skip(went).collect();
        self.restarting = false;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// A message that waits here is taken back: it is not told to the agent. Whether it was there (`words` is the one that was meant, for
    /// the case that the list has moved since).
    pub(super) fn unhold(&mut self, at: usize, words: &str, cx: &mut Context<Self>) -> bool {
        if self.held.get(at).is_none_or(|held| held.words != words) {
            return false;
        }
        self.held.remove(at);
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// A message that waits here goes before or after another that waits here (`from` and `to` are places among the messages of the engine and
    /// these together, which `first` of them are the engine's). One that would cross into the engine's own queue stays where it is.
    pub(super) fn hold_move(&mut self, from: usize, to: usize, first: usize, cx: &mut Context<Self>) {
        let (Some(from), Some(to)) = (from.checked_sub(first), to.checked_sub(first)) else { return };
        if from >= self.held.len() || to >= self.held.len() || from == to {
            return;
        }
        let moved = self.held.remove(from);
        self.held.insert(to, moved);
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Whether a message that begins with `/` is one of the window's windows before the agent is up: the sheets of an agent's screen and
    /// `/settings` need an agent that has told what it has, and the Thread says so, quietly, and empties the field as it does for a command that
    /// was run. A command of the window's own says it by itself (`chat_offer::said`, `Cannot`), and the agent's own words wait with the rest.
    pub(super) fn answer_sheet_before_up(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !text.starts_with('/') || text.contains('\n') {
            return false;
        }
        let Some(talk) = self.talk(cx) else { return false };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        match chat_offer::said(&talk, &skills, text) {
            chat_offer::Said::Sheet(..) => {}
            chat_offer::Said::Agent if text.trim() == "/settings" => {}
            _ => return false,
        }
        self.quiet(NOT_READY, cx);
        // Where files are attached nothing was done with the words (as `hold_screen_command` leaves them): they stay, with the files.
        if self.files.is_empty() {
            self.recall.push(text, &[]);
            self.clear_field(window, cx);
        }
        self.offering = None;
        cx.notify();
        true
    }
}
