//! `Remove NAME` of the palette (b5107, Rex Beta's `client.host.remove`): a computer taken off the list of Settings, Computers by a row that is found by typing, after one question in the line that
//! other questions are asked in (a computer that is gone has to be set up again, and the key of a row is easy to press). What it does after the answer is what the `Remove` of the computer's menu
//! does (`Workspace::forget_computer`): the entry of the file goes and an open connection ends, and what runs there carries on.

use super::*;
use crate::palette::{Ask, Palette};

/// The question that is asked once before a computer goes.
pub(super) const FORGET_COMPUTER: &str = "remove-computer";

impl Workspace {
    /// The row `Remove NAME` was picked: the question, with the name of the computer kept in its state so that the answer knows what it was about.
    pub(super) fn ask_forget_computer(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let hint = tr_f!("Remove {name} from the list? What runs there carries on. Enter removes it, Esc leaves it.", name = name);
        let ask = Ask { what: FORGET_COMPUTER, state: name.to_string(), hint, preset: String::new() };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A line that was asked for has been answered: whether it was the question of this file's, which the others must not see. The list is looked at again: a computer that went in between (the page of
    /// Settings has a button for it too) is not removed twice.
    pub(super) fn computer_asks_answered(&mut self, what: &str, state: &str, cx: &mut Context<Self>) -> bool {
        if what != FORGET_COMPUTER {
            return false;
        }
        if self.config.machines.iter().any(|spec| spec.name.trim() == state) {
            self.forget_computer(state, cx);
        }
        true
    }
}
