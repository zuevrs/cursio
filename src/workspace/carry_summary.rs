//! `Continue from a summary` (`build55_carry_on_summary`): a Thread that cannot go on as it is goes on in a NEW session of the same agent, in the
//! same pane, and the words that say what the old one was doing stand in the field, unsent. The words are `chat_ui::carry_summary`'s, which reads
//! no window; what is here is what the window does with them.
//!
//! Three doors lead here: the card of a Thread whose session did not load (`ChatEvent::CarryOn`, the text read from the agent's file), `Switch
//! account` (the same event, the text made from the rows of the Thread: the new process takes the profile of the other account, which a running
//! one never sees), and the palette's command for a Thread that has a turn behind it (`Command::ContinueFromSummary`).

use super::*;
use crate::chat;
use crate::chat_ui::carry_summary;
use crate::sessions::Product;

/// What the Thread of a pane holds that a new session of it needs.
struct Old {
    who: String,
    folder: PathBuf,
    items: Vec<chat::Item>,
    working: bool,
}

/// What the palette says when the Thread has no message of the person's to carry on from.
const NOTHING_ASKED: &str = tr_const!("Nothing was asked in this Thread yet: there is nothing to carry on from");

impl Workspace {
    /// The Thread of the pane `id`, as far as a new session of it needs it; none for a pane that is not one.
    fn old_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Old> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let log = terminal.chat()?;
        let folder = terminal.cwd.clone().or_else(|| log.folder()).unwrap_or_default();
        Some(Old { who: log.who.clone(), folder, items: log.items.clone(), working: super::handoff::chat_is_working(log) })
    }

    /// Whether the palette offers `Continue from a summary` for the pane `id`: a Thread with a turn behind it and nothing at work in it.
    pub(super) fn carry_on_offered(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.shows_chat() && pane.terminal.read(cx).chat().is_some_and(carry_summary::offered))
    }

    /// The palette's `Continue from a summary`: the Thread in front goes on in a new session, with what it was doing in the field.
    pub(super) fn carry_on_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let Some(old) = self.old_of(id, cx) else { return };
        // A turn that goes on would be cut off by the new session, and what it has said so far is not yet the end of it: the same refusal as
        // the arrow that goes back to a message.
        if old.working {
            let notice = Product::named(&old.who).map(super::handoff::working_notice).unwrap_or_else(|| tr!("This agent is still at work: wait for the turn to end, or stop it first").to_string());
            return self.say(id, notice, true, cx);
        }
        match carry_summary::of_rows(&old.items, &old.who, &old.folder) {
            Some(text) => self.carry_on_in_place(id, text, window, cx),
            None => self.say(id, tr!(NOTHING_ASKED).to_string(), false, cx),
        }
    }

    /// Starts a new session of the agent of the pane `id` in the pane's place and puts `text` (the summary of the old one, or none) in its
    /// field, not sent. The rows of the old session stay above, with the line that marks them as the earlier one, and what was begun in the
    /// field stays over the summary. The old agent is hung up as it is for every in-place start (`replace_pane`), and the new one begins with
    /// the environment of the profile that is the active one now.
    pub(super) fn carry_on_in_place(&mut self, id: PaneId, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(old) = self.old_of(id, cx) else { return };
        let kept = carry_summary::kept_rows(&old.items);
        let carry = self.panes.get(&id).and_then(|pane| pane.chat.as_ref().map(|chat| chat.read(cx).carry_over(cx)));
        let Some(new) = self.new_chat_in_place(id, window, cx) else {
            let who = old.who.trim();
            let said = if who.is_empty() { tr!("A new session of this agent did not start").to_string() } else { tr_f!("A new session of {who} did not start", who = who) };
            return self.say(id, said, true, cx);
        };
        let cwd = self.panes.get(&new).and_then(|pane| pane.terminal.read(cx).cwd.clone()).unwrap_or(old.folder);
        if let Some(pane) = self.panes.get(&new) {
            pane.terminal.update(cx, |terminal, cx| {
                terminal.seed_chat_meta(old.who, cwd.to_string_lossy().into_owned(), cx);
                for item in kept {
                    terminal.chat_put(item, cx);
                }
            });
        }
        self.chat_changed(new, window, cx);
        if let Some(chat) = self.panes.get(&new).and_then(|pane| pane.chat.clone()) {
            let carry = carry.unwrap_or_default();
            chat.update(cx, |chat, cx| {
                chat.restore_after_restart(carry, None, window, cx);
                chat.add_text(&text, window, cx);
            });
        }
    }
}
