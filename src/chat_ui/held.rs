//! What is said while the agent is on its way up (build81_thread_ready_start, `b2`: a new Thread opens ready).
//!
//! The field of a Thread takes words from its first frame; its agent starts behind it, and that takes from under a second to a minute (the
//! first time an agent is put on the computer). A message said before `Hello { ready: true }` waits HERE, in the window, and it is told to the
//! engine in the frame in which the agent is up, once, in the order it was said. The FIRST message of a Thread that begins stands in the
//! conversation at once, as a row with a quiet mark that says it waits for the agent (`show_first_words`, `with_mark`, `ChatLog::put_early`),
//! and the field is free; the agent's telling of it, when it has it, is that row (`Event::User`) and the mark goes. What is said after the
//! first, and everything said in a Thread that is not a plain beginning (a session that is told again, a switch of agent, a start that begins
//! anew), is shown by the strip over the field as it shows any message that waits, after the ones that the engine's own queue holds.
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
//!   of the window's own (`/model`, `/new`) cannot be run before there is an agent: the Thread says `The Thread is not ready yet.` once while
//!   that note stands, and the words stay in the field, as for any command that cannot be run (Return pressed again over them, or held down, adds
//!   no line). `/settings` and the windows of an agent's screen say the same and empty the field, as for a command that was run (the arrow up
//!   brings it back), unless files are attached: then the words stay with them, and so does the one line.
//! - The chips of the bar (the model, the effort, the mode) stay shut until the agent has told what it has.
//! - A message that waits is saved with the draft of the pane (`draft_save_now`), so that a window that is closed between the press and the
//!   agent's coming up finds the words in the field again, and a restart of the pane (`Try again`, a switch) carries them on (`carry_over`).
//! - A switch of agent has a first message of its own, the pointer to the brief (`Workspace::replace_chat_in_pane`). It goes the moment the agent
//!   is up (`Terminal::pointer_waits`), and what was said meanwhile goes after it, in order. A return to an agent that was in the Thread before has none
//!   of its own: the brief of what the agent has not seen goes in front of the first words (`Workspace::look_at_return`), and what is said meanwhile
//!   waits until that choice is final, whether the agent is up already or not, and goes with the brief, once, with its files.

use super::*;

mod queue;
pub(crate) use queue::{Held, matches_owner};

/// The one thing that a command of the window's own says before the agent is up (`chat_offer::said` says it for the commands it knows).
pub(super) const NOT_READY: &str = tr_const!("The Thread is not ready yet.");

/// What a line that waits for the agent to come up answers to the key that says a line now (`queue_walk`): there is no turn to put it before, and it goes by itself when the agent is up.
pub(super) const WAITS_FOR_THE_AGENT: &str = tr_const!("Waits for the agent, then goes.");

/// How many messages wait in the engine's own queue: the places that the messages held here come after.
pub(super) fn engine_waiting(log: &chat::ChatLog) -> usize {
    log.items.queued_users()
}

pub(super) fn queue_change(owner: &crate::send_policy::Who, now: &crate::send_policy::Who) -> Option<&'static str> {
    use crate::send_policy::Moved;
    if matches_owner(owner, now) {
        return None;
    }
    let reason = match owner.moved_to(now).unwrap_or(Moved::Account) {
        Moved::Computer => tr!("This Thread runs on another computer now."),
        Moved::Folder => tr!("This Thread works in another folder now."),
        Moved::Agent => tr!("This Thread has another agent now."),
        Moved::Account => tr!("This Thread is signed in to another account now."),
        Moved::Conversation => tr!("This Thread has begun again, with a new session."),
    };
    Some(reason)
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
    pub(super) fn hold(&mut self, words: String, files: Vec<String>, cx: &mut Context<Self>) {
        let owner = self.who_now(cx);
        if let Some(at) = self.edit_session.as_ref().and_then(edit_session::Session::held_place) {
            self.hold_again(at, Held { words, files, owner }, cx);
        } else {
            self.held.push(Held { words, files, owner });
        }
    }

    /// The first message that was said before the agent was up stands in the conversation at once, as a row with the quiet mark of a message that waits
    /// (`ChatLog::put_early`), and the strip does not list it any more: the field is free and the words are in the Thread, where the agent's own telling of
    /// them will stand. Only in a Thread that begins: a session that is told again, a Thread with a message already, a switch of agent and a start that
    /// begins anew keep the strip, for what the agent tells of them stands above or below such a row. Whether the row was made.
    pub(super) fn show_first_words(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(first) = self.held.first().cloned() else { return false };
        let begins = matches_owner(&first.owner, &self.who_now(cx))
            && !self.restarting
            && self.terminal.read(cx).resumed_from().is_none()
            && !self.terminal.read(cx).pointer_waits
            && !self.terminal.read(cx).picks_wait
            && self.terminal.read(cx).chat().is_some_and(|log| {
                log.early_words.is_none()
                    && !log.ready
                    && !log.over
                    && !log.login
                    && !log.agentless
                    && !log.waking
                    && log.session.is_none()
                    && !log.previewing()
                    && log.seam.is_none()
                    && log.history == 0
                    && !log.items.iter().any(|item| matches!(item, Item::User { .. }))
            });
        if !begins {
            return false;
        }
        self.terminal.update(cx, |terminal, cx| terminal.chat_put_early(first.words, first.files, cx));
        true
    }

    /// How many of the messages that wait here stand in the conversation as a row and not in the strip: the first, once its row was made (and while it
    /// is still there: a conversation that was told again from its beginning has none, and the strip lists the message again).
    pub(super) fn rows_among_held(&self, cx: &App) -> usize {
        let Some(first) = self.held.first() else { return 0 };
        if !matches_owner(&first.owner, &self.who_now(cx)) {
            return 0;
        }
        usize::from(self.terminal.read(cx).chat().is_some_and(|log| log.early_words.as_deref() == Some(first.words.as_str()) && log.early_row().is_some()))
    }

    /// What waits here, for a test to read.
    pub fn held_words(&self) -> Vec<String> {
        self.held.iter().map(|held| held.words.clone()).collect()
    }

    /// What waits here is given up to go on to the Thread that is begun in this one's place (`Try again`, `Resume Thread`, `Continue in a copy`:
    /// `Workspace::begin_again_keeping_held`), so that the draft that this view saves as it is let go of holds the words of the field only and
    /// the new Thread is not given them twice.
    pub(crate) fn give_up_held(&mut self) -> Vec<Held> {
        std::mem::take(&mut self.held)
    }

    /// What was given up and had no new Thread to go to is put back, before what was said since.
    pub(crate) fn take_back_held(&mut self, mut given: Vec<Held>, cx: &mut Context<Self>) {
        given.append(&mut self.held);
        self.held = given;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// What the pane was given to hold for its agent (`Terminal::pending_words`) is held here, after what was said in this view, once.
    pub(super) fn adopt_pending_words(&mut self, cx: &mut Context<Self>) {
        if self.terminal.read(cx).pending_words.is_empty() {
            return;
        }
        let given = self.terminal.update(cx, |terminal, _| std::mem::take(&mut terminal.pending_words));
        self.held.extend(given);
        // The first of what was given has its row as the first of what is said here has it.
        self.show_first_words(cx);
        self.draft_save_now(cx);
    }

    /// The rows that the strip draws for them: each with its place among all that wait, after the `first` that the engine holds. The message that
    /// stands in the conversation as a row (`show_first_words`) is not one of them.
    pub(super) fn held_rows(&self, first: usize, cx: &App) -> Vec<(usize, String, Vec<String>)> {
        let rows = self.rows_among_held(cx);
        self.held.iter().skip(rows).enumerate().map(|(at, held)| (first + at, held.words.clone(), held.files.clone())).collect()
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

    fn held_destination_ready(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        !terminal.lost && !terminal.reconnecting && !self.send_owner_pending(cx)
            && terminal.chat().is_some_and(|log| log.ready && !log.over && !log.login && !log.waking)
    }

    pub(super) fn can_flush_held(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        self.held_destination_ready(cx) && !self.words_wait() && !terminal.pointer_waits && !terminal.picks_wait
            && terminal.chat().is_some_and(|log| !log.asleep && log.asked().is_none())
    }

    /// Whether the agent is up and what waited here can go: told to the engine in order, each one once. One that cannot be told (the link to the
    /// session server is down or being mended) stays, and so do the ones after it, and the next change of the Thread tells them again.
    pub(super) fn flush_held(&mut self, cx: &mut Context<Self>) {
        if self.held.is_empty() && self.edit_session.is_none() {
            return;
        }
        // A refused Room send posts a terminal note, which calls sync and
        // flush_held again. Keep recovered words editable without ever retrying
        // them outside the Room's one-shot grant.
        if assistant_room::room_scope(self.terminal.read(cx).draft_scope()) || !self.held_destination_ready(cx) {
            return;
        }
        let owner = self.who_now(cx);
        if let Some(edit_session::Subject::Message { owner: original, .. }) = self.edit_session.as_mut().map(|session| &mut session.subject) {
            queue::bind_owner(original, &owner);
        }
        if self.held.is_empty() {
            return;
        }
        if !self.can_flush_held(cx) {
            // Settings or the budget can still block a declared destination.
            queue::bind(&mut self.held, &owner);
            return;
        }
        let mut waiting = std::mem::take(&mut self.held);
        let mut went = 0;
        queue::deliver(&mut waiting, &owner, |held, tail| {
            if self.who_now(cx) != owner || !self.can_flush_held(cx) {
                return false;
            }
            if went == 0 {
                self.take_up_the_pointer(cx);
            }
            // The brief of a restart goes with the first message that is told after it, as it does for a message said in a Thread that is up.
            let saved = self.restart_prelude.clone();
            let text = crate::chat_restart::take_prelude(&mut self.restart_prelude, &held.words);
            let (text, mut share) = crate::shell::strip_voice::shared_turn(&self.share_owner(cx), text);
            let mut say = chat::Input::Say { text, files: held.files.clone() };
            // The words were measured alone when they were held, and the brief may have come since (a return knows what it tells only once the agent is up): where they do not fit behind it
            // they go as they are, for a message that is too long is not taken, and the brief waits for the next words.
            if (self.restart_prelude != saved || share.is_some()) && chat::too_long_to_say(&say) {
                share = None;
                self.restart_prelude = saved.clone();
                say = chat::Input::Say { text: held.words.clone(), files: held.files.clone() };
            }
            // What waited is a message of the person's as any other: the pane's book follows it from the hand-over, and its file has it before the line is asked (`unsent.rs`).
            let attempt = crate::session::Attempt::next();
            self.keep_request(crate::send_policy::Origin::Typed, attempt, held.words.clone(), Vec::new(), held.files.clone(), 0, cx);
            if !self.tell_followed(&say, attempt, cx) {
                self.let_go_of_request(attempt, cx);
                self.restart_prelude = saved;
                return false;
            }
            self.share_turn_sent(share, cx);
            if went == 0 {
                self.assistant_prompt(&say, cx);
            }
            // The next handoff can fail or the window can close. The book
            // now owns this attempt, so only the tail belongs in the draft.
            std::mem::swap(&mut self.held, tail);
            self.draft_save_now(cx);
            std::mem::swap(&mut self.held, tail);
            went += 1;
            true
        });
        self.held = waiting;
        if went == 0 {
            return;
        }
        self.restarting = false;
        cx.notify();
    }

    /// A message that waits here is taken back: it is not told to the agent. Whether it was there (`words` is the one that was meant, for
    /// the case that the list has moved since). `at` is its place among the lines of the strip, which the message that stands as a row is not in.
    pub(super) fn unhold(&mut self, at: usize, words: &str, cx: &mut Context<Self>) -> bool {
        let Some(at) = at.checked_add(self.rows_among_held(cx)) else { return false };
        if self.held.get(at).is_none_or(|held| held.words != words) {
            return false;
        }
        self.held.remove(at);
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// A message that was taken back to be changed and is not (`edit_session`, Cancel) waits here again where it stood: `at` is its place among the lines of the strip, as `unhold` was given it.
    pub(super) fn hold_again(&mut self, at: usize, message: Held, cx: &mut Context<Self>) {
        let at = at.saturating_add(self.rows_among_held(cx)).min(self.held.len());
        self.held.insert(at, message);
        self.draft_save_now(cx);
        cx.notify();
    }

    /// A message that waits here goes before or after another that waits here (`from` and `to` are places among the messages of the engine and
    /// these together, which `first` of them are the engine's). One that would cross into the engine's own queue stays where it is.
    pub(super) fn hold_move(&mut self, from: usize, to: usize, first: usize, cx: &mut Context<Self>) {
        let (Some(from), Some(to)) = (from.checked_sub(first), to.checked_sub(first)) else { return };
        // The places are those of the lines of the strip: the message that stands as a row is before all of them and never moves.
        let rows = self.rows_among_held(cx);
        let (Some(from), Some(to)) = (from.checked_add(rows), to.checked_add(rows)) else { return };
        if !queue::reposition(&mut self.held, from, to) {
            return;
        }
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
        // Where files are attached nothing was done with the words (as `hold_screen_command` leaves them): they stay, with the files, and Return over them says it once while the note stands.
        if self.files.is_empty() {
            self.quiet(tr!(NOT_READY), cx);
            self.recall.push(text, &[]);
            self.clear_field(window, cx);
        } else {
            self.quiet_once(tr!(NOT_READY), cx);
        }
        self.offering = None;
        cx.notify();
        true
    }
}

/// The row of a message that was said before the agent was up (`ChatLog::early_mark`), with its quiet mark under the words, at the text edge: `Waiting
/// for the agent` while the agent is on its way, `Not sent` where the program ended before it was up (what the card over the field says of why is
/// the start's own, and `Try again` tells the message to the next agent). The mark is the Thread's small dim words and takes the height of a button
/// of the strip, so that the line of the start that hangs under the row comes under it and nothing moves for it. Probes `chat-early-mark-N` and
/// `chat-early-says-WORDS`.
pub(super) fn with_mark(row: AnyElement, mark: chat::Early, ix: usize, theme: Theme) -> AnyElement {
    let words = match mark {
        chat::Early::Waits => tr!("Waiting for the agent"),
        chat::Early::NotSent => tr!("Not sent"),
    };
    let says = crate::probe::slug(words, || "words".to_string());
    let line = div()
        .w_full()
        .h(px(STRIP))
        .pl(px(super::user_box::TEXT_IN))
        .flex()
        .items_center()
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .child(words);
    let line = named(named(line, move || format!("chat-early-mark-{ix}")), move || format!("chat-early-says-{says}"));
    div().w_full().flex().flex_col().child(row).child(line).into_any_element()
}
