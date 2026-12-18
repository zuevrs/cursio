//! `Send later…` on the Send button of a Thread (`chat_ui/later_send.rs`): the window asks for the moment in the palette's one line, sets the words of the field to go at it, and looks at
//! what waits once a tick.
//!
//! The question is the palette's own kind of one line (`Palette::asking`), as `Rename project...` is: the pane goes with the question and comes back with the answer, so the answer is for the
//! Thread that was asked about even if the person has gone to another tab. A moment that cannot be read, or has passed, or is too far, is asked again with what is wrong said where the question
//! was, and nothing is set. A message that waits belongs to the Thread and not to the window: closing the tab does not send it, and it is held for the person when the Thread comes back.

use super::*;
use crate::palette::{Ask, Palette};
use crate::send_later::Note;

/// Which question an answer of the palette is for.
pub(super) const SEND_LATER: &str = "send-later";

impl Workspace {
    /// The question for the moment of the Thread in `pane`, with `preset` already in the line and `hint` under it.
    fn ask_for_the_moment(&mut self, pane: PaneId, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what: SEND_LATER, state: pane.to_string(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// `Send later…` was chosen on the Send button of the Thread in `pane`: what stops the words of its field from being set is said where the person is looking, and where nothing does the
    /// line asks for the moment.
    pub(super) fn ask_later(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
        if let Some(why) = chat.read(cx).later_refusal(cx) {
            self.say_here(why, true, cx);
            return;
        }
        let hint = chat.read(cx).later_hint(crate::limits::now(), cx);
        self.ask_for_the_moment(pane, String::new(), hint, window, cx);
    }

    /// An answer of the palette that was this file's question: whether it was. The words of the Thread's field are set to go at the moment that was typed, and the Thread's strip says when.
    pub(super) fn later_answered(&mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != SEND_LATER {
            return false;
        }
        let Some(pane) = state.parse::<PaneId>().ok() else { return true };
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return true };
        // The Thread may have changed since the question was asked (the field was sent or emptied): that is said and not asked again.
        if let Some(why) = chat.read(cx).later_refusal(cx) {
            self.say_here(why, true, cx);
            return true;
        }
        let now = crate::limits::now();
        match chat.update(cx, |chat, cx| chat.later_choose(text, now, window, cx)) {
            Ok(note) => {
                // A moment that the clock has twice, or not at all, that night is said once: what was taken is not a surprise.
                if let Some(note) = note {
                    let words = match note {
                        Note::Twice { .. } => tr!("That time comes twice that night: the first is taken."),
                        Note::Skipped => tr!("That time is not on the clock that night: it goes as the clock jumps over it."),
                    };
                    self.say_here(words.to_string(), false, cx);
                }
            }
            Err(why) => {
                let hint = tr_f!("{why}. Type it again", why = why);
                self.ask_for_the_moment(pane, text.to_string(), hint, window, cx);
            }
        }
        true
    }

    /// The messages that wait for a moment are looked at, once a tick of the window: each Thread asks itself whether its moment has come (`ChatView::later_look`). A Thread whose pane is closed has
    /// no one to look; its message is in its file and is held for the person when the Thread is opened again.
    pub(super) fn look_at_later(&mut self, now: i64, cx: &mut Context<Self>) {
        let chats: Vec<Entity<crate::chat_ui::ChatView>> = self.panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            chat.update(cx, |chat, cx| chat.later_look(now, cx));
        }
    }
}
