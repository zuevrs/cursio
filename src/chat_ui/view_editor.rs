//! Control-G in the field of a Thread (the key that Claude Code has for the same): the words go to the person's own editor, and what the editor leaves comes back into the field. The window does the
//! hand-off (`workspace/draft_edit.rs`: which editor the person has, the file, the tab it runs in); this is the Thread's end of it: the key, and the field and the quiet lines when the editor is done.

use super::*;
use crate::draft_editor::Ended;

impl ChatView {
    /// Control-G in the field: the window is asked to hand the words of the field to the person's editor (`ChatEvent::EditDraft`). Whether the key was taken: it is not while a queued message or a goal is
    /// being changed in the field (the words are not a draft then), nor while a message is being edited where it stands, nor on a system that has no login shell to ask for the editor. A Thread on another
    /// computer says that it cannot, and asks nothing.
    pub(super) fn edit_draft_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !cfg!(unix) || self.edit_session.is_some() || self.editing.is_some() {
            return false;
        }
        if self.machine.is_some() {
            self.draft_from_editor(Ended::Away, window, cx);
            return true;
        }
        let words = self.composer.read(cx).value().to_string();
        cx.emit(ChatEvent::EditDraft(words));
        true
    }

    /// How the hand-off came out. The words that the editor left go into the field, with the caret at their end and the keyboard where it was: they take the place of the words that the field had when the editor
    /// was asked for, and where the field was changed since, they come after what is there, in a paragraph of their own, so that no words are lost. Words that the editor did not change do nothing. Every
    /// other end is ONE quiet line in the Thread, and the field is as it was.
    pub fn draft_from_editor(&mut self, ended: Ended, window: &mut Window, cx: &mut Context<Self>) {
        let words = match ended {
            Ended::Edited { text, was } => {
                if text == was {
                    return;
                }
                let now = self.composer.read(cx).value().to_string();
                let words = if now == was || now.trim().is_empty() { text } else { format!("{}\n\n{}", now.trim_end(), text) };
                self.composer.update(cx, |input, cx| input.set_value(prompt_chips::restored(&words, &[]), window, cx));
                self.caret_to_end_quietly(&words, window, cx);
                self.empty = words.trim().is_empty();
                self.draft_save_now(cx);
                cx.notify();
                return;
            }
            Ended::NoEditor => tr!("No editor is set: name one in $VISUAL or $EDITOR in your shell").to_string(),
            Ended::Unwritten(why) => tr_f!("The draft could not be put in a file for your editor: {why}", why = why),
            Ended::Failed => tr!("Your editor ended with an error, so the draft is as it was").to_string(),
            Ended::Away => tr!(crate::os_words::system_words(tr_const!("A Thread on another computer cannot open an editor of this Mac"))).to_string(),
        };
        self.quiet(&words, cx);
    }
}
