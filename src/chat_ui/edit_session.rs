//! The field that changes what was said already, as Cursor's composer does (its edit session): a message that waited for its turn is taken back into the field, or the objective of
//! the goal is written again. While it lasts the empty field says `Editing queued message...` or `Editing goal...`, and a banner stands over the card with the same words and a
//! Cancel. Cancel, and Escape, put it all back where it stood: the message in the queue at the place it had, the goal as it was, and the words and files that were in the field
//! before. Send does what Send does: the message goes to the end of the queue and is moved to its old place, the goal is made again with the new words.
//!
//! Both tell the agent more than once, and the link may take the first and not the next. A command that was not taken leaves the session as it was, with the words and the files in the
//! field and the old draft in the session, and the next press tells what is left: a message that was told is never told twice, and a goal that was dropped is never dropped twice.
//!
//! What stood in the field when a message was taken back into it is held apart (`edit_apart.rs`): the field is the message's own, with its own words and files, and the draft comes back whole, with its
//! files and its caret, with Cancel and with Send.
//!
//! The rules (`Session`, `moves_back`) are plain data, tested with no window (`tests/edit_session.rs`); the window's part and the banner are under `impl ChatView`.

use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::reasons::{Reason, Spot};

/// What the field is changing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    /// A message that waited: its place among all that wait (the engine's, then the window's own), its place among those that wait for the agent to come up where it was one of them,
    /// its words and the files that went with it, and the name that the program gave it where it was a combination of messages (`was`, 0 for any other: it is said again under that name, so that
    /// the program gives back what it was made of).
    Message { owner: crate::send_policy::Who, place: usize, held: Option<usize>, words: String, files: Vec<String>, was: u64 },
    /// The goal, with the objective that it had, and whether the goal that was is dropped already: Send tells the drop and then the create, and where the link took the drop and not
    /// the create the session stays, and the next press tells the create alone (Cancel makes the goal again as it was).
    Goal { objective: String, dropped: bool },
}

/// One session: what is changed, and what the field held before it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Session {
    pub(super) subject: Subject,
    /// The words of the field before, which come back with Cancel and with the end of the session.
    pub(super) draft: String,
    /// The files that were on the field before; the ones that the session brought leave with it.
    pub(super) draft_files: Vec<String>,
    /// For a message: the whole draft that stood in the field when it was taken back, held apart so that the field has the message's own words and files and nothing else (`edit_apart.rs`);
    /// it comes back with Cancel and with Send. None for the goal, whose session leaves the files of the field where they are.
    pub(super) apart: Option<edit_apart::Apart>,
}

impl Session {
    /// What the empty field says while the session lasts.
    pub(super) fn placeholder(&self) -> &'static str {
        match self.subject {
            Subject::Message { .. } => tr!("Editing queued message\u{2026}"),
            Subject::Goal { .. } => tr!("Editing goal\u{2026}"),
        }
    }

    /// What the banner says.
    pub(super) fn banner(&self) -> &'static str {
        match self.subject {
            Subject::Message { .. } => tr!("Editing queued message"),
            Subject::Goal { .. } => tr!("Editing goal"),
        }
    }

    /// Whether the session is about the goal.
    pub(super) fn is_goal(&self) -> bool {
        matches!(self.subject, Subject::Goal { .. })
    }

    /// Whether the session is about the goal and the goal that was is dropped already, so that what is left to tell is the new one.
    pub(super) fn goal_dropped(&self) -> bool {
        matches!(self.subject, Subject::Goal { dropped: true, .. })
    }

    /// The drop of the goal that was went through: it is not told again.
    pub(super) fn drop_went(&mut self) {
        if let Subject::Goal { dropped, .. } = &mut self.subject {
            *dropped = true;
        }
    }

    pub(super) fn held_place(&self) -> Option<usize> {
        match &self.subject {
            Subject::Message { held, .. } => *held,
            Subject::Goal { .. } => None,
        }
    }

    /// The place that the message had in the engine's queue; none for the goal and for a message that waited for the agent to come up (the window's own list has its place).
    pub(super) fn queue_place(&self) -> Option<usize> {
        match &self.subject {
            Subject::Message { place, held: None, .. } => Some(*place),
            _ => None,
        }
    }
}

/// The moves, one step each, that take a message that was said again and stands last of those that wait (`end` is its place) to the place that it had (`place`): each passes the one
/// before it, so they are `end` to `end - 1`, then that to the one before, down to `place`. None where it stood last or the queue is shorter than it was.
pub(super) fn moves_back(place: usize, end: usize) -> Vec<(usize, usize)> {
    (place + 1..=end).rev().map(|from| (from, from - 1)).collect()
}

impl ChatView {
    /// Whether a session is open, for a test (the frame that is drawn reads the session itself).
    #[cfg(test)]
    pub fn editing_what_was_said(&self) -> bool {
        self.edit_session.is_some()
    }

    /// The words that a session leaves on the field: what the field held before it began, with its files.
    fn restore_draft(&mut self, session: &Session, window: &mut Window, cx: &mut Context<Self>) {
        self.files.retain(|file| session.draft_files.contains(&file.path));
        self.composer.update(cx, |input, cx| {
            input.set_value(session.draft.clone(), window, cx);
            input.set_cursor_position(end_of(&session.draft), window, cx);
        });
        self.empty = session.draft.trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
    }

    /// Cancel: the session is over and everything is as it was before it. A message goes back to the queue at the place that it had (told to the engine as one that is said, and moved
    /// from the end of the queue; one that waited for the agent goes back among those that wait for it), the field has its old words and files again, and the goal was never touched
    /// (one that Send dropped and could not make again is made as it was). Where the link does not take what Cancel has to tell, nothing is lost: the session stays, the field still has
    /// the message or the new words, and the old draft is kept in the session for the press that follows. Whether there was a session to cancel.
    pub(super) fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(mut session) = self.edit_session.take() else { return false };
        let back = match session.subject.clone() {
            Subject::Message { owner, place, held, words, files, was } => {
                let message = held::Held { owner, words, files };
                self.queue_back(place, held, message, was, cx)
            }
            Subject::Goal { objective, dropped } => !dropped || self.goal_back(objective, cx),
        };
        if !back {
            // The command that did not go has said so (`tell`), and the key that asked was this session's all the same: it does not stop the agent.
            self.edit_session = Some(session);
            cx.notify();
            return true;
        }
        // A message's session holds its draft apart, whole: it comes back as it was. The goal's session has the words and the files of the field before it.
        match session.apart.take() {
            Some(apart) => self.bring_apart_back(apart, window, cx),
            None => self.restore_draft(&session, window, cx),
        }
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    /// A message that was taken back to be changed stands in the queue again where it stood. Whether it is back: where the link did not take the message nothing was told, and the
    /// session stays for another press (the message is still in the field, with its files). Once it was told it is in the queue, once, and the session is over: a move after it that
    /// the link does not take leaves it where it stands, and it is never told a second time.
    fn queue_back(&mut self, place: usize, held: Option<usize>, message: held::Held, was: u64, cx: &mut Context<Self>) -> bool {
        // Cancel restores the original destination even if a different
        // assistant became ready while the field was open.
        let now = self.who_now(cx);
        let changed = !held::matches_owner(&message.owner, &now);
        if changed || self.terminal.read(cx).chat().is_some_and(|log| log.over) {
            self.hold_again(held.unwrap_or(place), message, cx);
            return true;
        }
        if !self.can_flush_held(cx) {
            let Some(at) = held else { return false };
            self.hold_again(at, message, cx);
            return true;
        }
        let held::Held { words, files, .. } = message;
        let end = self.terminal.read(cx).chat().map_or(0, rows::waiting_at_end);
        let say = if was != 0 { chat::Input::SayAgain { text: words.clone(), files, was } } else { chat::Input::Say { text: words.clone(), files } };
        if !self.tell(&say, cx) {
            return false;
        }
        self.queue_put_back(place, end, &words, cx);
        true
    }

    /// What tells the words and files of the field as a message: said again under its name where the session is about a combination of messages (the program gives back what it was made of,
    /// `acp/engine/joined.rs`), as any message is said otherwise.
    pub(super) fn say_input(&self, text: String, files: Vec<String>) -> chat::Input {
        match self.edit_session.as_ref().map(|session| &session.subject) {
            Some(Subject::Message { was, .. }) if *was != 0 => chat::Input::SayAgain { text, files, was: *was },
            _ => chat::Input::Say { text, files },
        }
    }

    /// The goal that Send dropped, and could not make again, is made as it was: with the objective that it had. Whether the agent was told.
    fn goal_back(&mut self, objective: String, cx: &mut Context<Self>) -> bool {
        self.tell(&chat::Input::Goal { op: "create".to_string(), objective: Some(objective) }, cx)
    }

    /// A message that was told as the last of those that wait (`end` is the place it takes) is moved to `place`. The moves are told and nothing is moved in the window's own list
    /// (`queue_move` does both): the row of the message is not there yet, the agent says that it is queued after it was told, and a swap that the window made of rows that are not
    /// all there would be counted as done and the agent's word of that same move dropped (`ChatLog::optimistic_swaps`), which leaves the rows in another order than the queue.
    /// The agent's word of each move puts the rows where they go. Each move names the words that were told (`words`): the places are only what the window saw when it asked, and a line that
    /// came to the queue after that (a worker's notice) stands before the message, so by the places alone it is that line that would move and the message would stay last. By its words the
    /// program moves the message, and a message that is not waiting is moved by no move at all; a program that does not read the words moves by the places, as it always did.
    pub(super) fn queue_put_back(&mut self, place: usize, end: usize, words: &str, cx: &mut Context<Self>) {
        for (from, to) in moves_back(place, end) {
            if !self.tell(&chat::Input::QueueMove { from, to, text: Some(words.to_string()) }, cx) {
                return;
            }
        }
    }

    /// The goal is to be written again: its objective comes into the field, and the field is what the session changes. Only where the agent keeps the goal as a turn of its own (omp's):
    /// one that it keeps as the state of its session cannot be made again from here.
    pub(super) fn begin_goal_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit_session.is_some() {
            self.focus.focus(window, cx);
            return;
        }
        let Some(goal) = self.terminal.read(cx).chat().and_then(|log| log.goal.clone()).filter(|goal| !goal.is_session_state()) else { return };
        let (draft, draft_files) = (self.composer.read(cx).value().to_string(), self.attached());
        let objective = goal.objective;
        self.composer.update(cx, |input, cx| {
            input.replace_all(objective.clone(), window, cx);
            input.set_cursor_position(end_of(&objective), window, cx);
        });
        self.empty = objective.trim().is_empty();
        self.edit_session = Some(Session { subject: Subject::Goal { objective, dropped: false }, draft, draft_files, apart: None });
        // The Edit stands on the card of the plan, which floats over the strip and over the banner that stands on the field: the card gives way, or the Cancel would lie under it and
        // a press on the card's own buttons would reach it too.
        self.foot_close(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Send, in a session about the goal: the goal that was is dropped and made again with the words of the field. An empty field says nothing (Cancel is the way out). Whether
    /// the press was the session's, which it is for as long as the session lasts. A command that the link does not take leaves the session open with the words in the field and the
    /// old draft in the session; a goal that was dropped is not dropped again by the press that follows, which tells the create alone (with the words as they are by then).
    pub(super) fn finish_goal_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.edit_session.as_ref().is_some_and(Session::is_goal) {
            return false;
        }
        let text = self.composer.read(cx).value().trim().to_string();
        if text.is_empty() {
            return true;
        }
        let create = chat::Input::Goal { op: "create".to_string(), objective: Some(text) };
        if !self.edit_session.as_ref().is_some_and(Session::goal_dropped) {
            // What the program cannot take as one command is not told, and the goal is not dropped for it: the drop would go, the create would be refused, and the goal and the new words
            // would both be gone. Its size is asked as it is told (`tell` refuses the same way, with the same note).
            if chat::too_long_to_say(&create) {
                self.terminal.update(cx, |terminal, cx| terminal.note(Reason::NotSentTooLong.at(Spot::Note), cx));
                return true;
            }
            // A command that did not go says so (`tell`), and nothing is done after it: the session stays for another press.
            if !self.tell(&chat::Input::Goal { op: "drop".to_string(), objective: None }, cx) {
                return true;
            }
            if let Some(session) = self.edit_session.as_mut() {
                session.drop_went();
            }
        }
        // The goal that was is gone: a create that does not go leaves the session as it is, and the press that follows tells the create alone.
        if !self.tell(&create, cx) {
            return true;
        }
        if let Some(session) = self.edit_session.take() {
            self.restore_draft(&session, window, cx);
        }
        cx.notify();
        true
    }

    /// The banner over the card while a session lasts: its words and the Cancel. Nothing is drawn while a card of a question stands over the field, and where there is no session it takes
    /// no room.
    pub(super) fn edit_banner(&self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Its names only: `chat-edit-diff-` is the rows of the changes that the agent made, which stand in the same frame.
        crate::probe::forget_exact("chat-edit-banner");
        crate::probe::forget_exact("chat-edit-cancel");
        forget_named("chat-edit-says-");
        let session = self.edit_session.as_ref().filter(|_| !asking)?;
        let says = crate::probe::slug(session.banner(), || "words".to_string());
        // The family's one card (`foot_card.rs`): what is being edited in its head and the way out at its right.
        let card = FootCard::new(self.theme, "chat-edit-banner", Sign::Edit, session.banner())
            .also_named(format!("chat-edit-says-{says}"))
            .ways([Way::new("chat-edit-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| {
                this.cancel_edit(window, cx);
            }))])
            .width(self.foot_width());
        Some(card.element())
    }
}
