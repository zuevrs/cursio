//! The formatting of the field by key: a press of the keys of a command puts its marks on the words that are selected, or on the lines they are in.
//! What the commands are is `format_bar.rs`, and the words they write are `prompt_marks.rs`.

use gpui_kit::Keystroke;

use super::format_bar::Action;
use super::prompt_marks;
use super::*;

impl ChatView {
    /// Runs one formatting command on the words of the field: the marks round the selection, or the lead of its lines. It is ONE step of undo, with the
    /// words that it wrote selected afterwards, so that the same command again undoes it. Whether anything was changed.
    pub(super) fn format_field(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let edit = match (action.mark(), action.block()) {
            (Some(mark), _) => prompt_marks::toggle_mark(&text, selection, mark),
            (_, Some(block)) => prompt_marks::toggle_block(&text, selection, block),
            _ => None,
        };
        let Some(edit) = edit else { return false };
        self.composer.update(cx, |field, cx| {
            field.set_selected_range(edit.range.clone(), cx);
            field.replace(edit.insert.clone(), window, cx);
            field.set_selected_range(edit.select.clone(), cx);
        });
        true
    }

    /// A press that is the key of a formatting command, while the keyboard is in the field and no list of offers is open over it. The keys are the ones
    /// `Action::for_press` reads for this system, and none of them is a key that the window takes for something else. Whether the press was one.
    pub(super) fn format_by_key(&mut self, press: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.offering.is_some() || !self.focus.is_focused(window) {
            return false;
        }
        let Some(action) = Action::for_press(press, crate::keymap::windows::windows_keys()) else { return false };
        // The press is the command's whether or not there was something to do (words inside a block of code have no marks): it is not the field's to type.
        self.format_field(action, window, cx);
        true
    }
}
