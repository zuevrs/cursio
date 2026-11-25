//! The field that changes what was said already, as Cursor's composer does (its edit session): a message that waited for its turn is taken back into the field, or the objective of
//! the goal is written again. While it lasts the empty field says `Editing queued message...` or `Editing goal...`, and a banner stands over the card with the same words and a
//! Cancel. Cancel, and Escape, put it all back where it stood: the message in the queue at the place it had, the goal as it was, and the words and files that were in the field
//! before. Send does what Send does: the message goes to the end of the queue and is moved to its old place, the goal is made again with the new words.
//!
//! The rules (`Session`, `moves_back`) are plain data, tested with no window (`tests/edit_session.rs`); the window's part and the banner are under `impl ChatView`.

use super::*;

/// The size of the banner's words (Cursor's 12) and the room round them: 6 above and below, 12 at the sides; its Cancel has 2 and 6. Both corners are 6, the first step of the ladder of
/// corners (Cursor's Cancel has 4, which the ladder has no step for).
const BANNER_TEXT: f32 = 12.0;
const BANNER_CORNER: f32 = 6.0;

/// What the field is changing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    /// A message that waited: its place among all that wait (the engine's, then the window's own), its place among those that wait for the agent to come up where it was one of them,
    /// its words and the files that went with it.
    Message { place: usize, held: Option<usize>, words: String, files: Vec<String> },
    /// The goal, with the objective that it had.
    Goal { objective: String },
}

/// One session: what is changed, and what the field held before it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Session {
    pub(super) subject: Subject,
    /// The words of the field before, which come back with Cancel and with the end of the session.
    pub(super) draft: String,
    /// The files that were on the field before; the ones that the session brought leave with it.
    pub(super) draft_files: Vec<String>,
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
    /// from the end of the queue; one that waited for the agent goes back among those that wait for it), the field has its old words and files again, and the goal was never touched.
    /// Whether there was a session to cancel.
    pub(super) fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.edit_session.take() else { return false };
        if let Subject::Message { place, held, words, files } = session.subject.clone() {
            self.queue_back(place, held, words, files, cx);
        }
        self.restore_draft(&session, window, cx);
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    /// A message that was taken back to be changed stands in the queue again where it stood.
    fn queue_back(&mut self, place: usize, held: Option<usize>, words: String, files: Vec<String>, cx: &mut Context<Self>) {
        let ready = self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) && !self.terminal.read(cx).picks_wait;
        // Still waiting for the agent to come up: it stands among those that wait for it, where it stood.
        if let Some(at) = held.filter(|_| !ready) {
            self.hold_again(at, words, files, cx);
            return;
        }
        // A program that has ended has no queue to take it, and what is told to it is told to nobody: the message waits for the Thread to come back, where the words that are typed in
        // such a Thread wait (`send_with`), and the engine's queue it came out of is gone with the program.
        if self.terminal.read(cx).chat().is_some_and(|log| log.over) {
            self.hold_again(self.held.len(), words, files, cx);
            return;
        }
        let end = self.terminal.read(cx).chat().map_or(0, rows::waiting_at_end);
        if !self.tell(&chat::Input::Say { text: words, files }, cx) {
            return;
        }
        self.queue_put_back(place, end, cx);
    }

    /// A message that was told as the last of those that wait (`end` is the place it takes) is moved to `place`. The moves are told and nothing is moved in the window's own list
    /// (`queue_move` does both): the row of the message is not there yet, the agent says that it is queued after it was told, and a swap that the window made of rows that are not
    /// all there would be counted as done and the agent's word of that same move dropped (`ChatLog::optimistic_swaps`), which leaves the rows in another order than the queue.
    /// The agent's word of each move puts the rows where they go.
    pub(super) fn queue_put_back(&mut self, place: usize, end: usize, cx: &mut Context<Self>) {
        for (from, to) in moves_back(place, end) {
            if !self.tell(&chat::Input::QueueMove { from, to }, cx) {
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
        self.edit_session = Some(Session { subject: Subject::Goal { objective }, draft, draft_files });
        // The Edit stands on the card of the plan, which floats over the strip and over the banner that stands on the field: the card gives way, or the Cancel would lie under it and
        // a press on the card's own buttons would reach it too.
        self.foot_close(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Send, in a session about the goal: the goal that was is dropped and made again with the words of the field. An empty field says nothing (Cancel is the way out). Whether
    /// the press was the session's, which it is for as long as the session lasts.
    pub(super) fn finish_goal_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.edit_session.as_ref().is_some_and(Session::is_goal) {
            return false;
        }
        let text = self.composer.read(cx).value().trim().to_string();
        if text.is_empty() {
            return true;
        }
        // A command that did not go says so (`tell`), and nothing is done after it: the session stays for another press.
        if !self.tell(&chat::Input::Goal { op: "drop".to_string(), objective: None }, cx) {
            return true;
        }
        self.tell(&chat::Input::Goal { op: "create".to_string(), objective: Some(text) }, cx);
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
        let theme = self.theme;
        let cancel = div()
            .id("chat-edit-cancel")
            .flex_none()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(BANNER_CORNER))
            .cursor_pointer()
            .text_color(dim(theme))
            .hover(|style| style.bg(theme.pill_hover).text_color(theme.text))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.cancel_edit(window, cx);
            }))
            .child(tr!("Cancel"));
        let banner = div()
            .w_full()
            .min_w_0()
            .mb(px(S1))
            .px(px(12.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(S2))
            .rounded(px(BANNER_CORNER))
            .bg(field_ground(theme))
            .text_size(px(BANNER_TEXT))
            .text_color(theme.text.opacity(0.9))
            .child(div().flex_1().min_w_0().truncate().child(session.banner()))
            .child(named(cancel, || "chat-edit-cancel".to_string()));
        let says = crate::probe::slug(session.banner(), || "words".to_string());
        Some(named(named(banner, || "chat-edit-banner".to_string()), move || format!("chat-edit-says-{says}")).into_any_element())
    }
}
