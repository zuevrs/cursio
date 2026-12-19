//! What a Terminal pane does with a press by itself, asked as a dry run for `Explain a shortcut` (`keymap::explain`, `workspace/explain_key.rs`): the keys that `key_down_read` keeps for the pane before
//! the program is given the press, in the order it asks about them, in the state the pane is in. The keymap has had its turn by then: a press that reaches the pane is one that no command of the table
//! took. Nothing is sent, scrolled, selected or opened for the answer, the screen is only looked at, and no part of what is typed is kept or said: the answer is which way the press goes, and that is all.
//!
//! The pane keeps these for itself: every key while copy mode is on, Shift with a paging key and Command with Home or End when the pane is not on the screen of a program (the history goes up), the rest of a
//! suggestion that is shown in grey, the keys that move in the list that Tab opened, and Tab at the prompt of a shell that it can ask what the line can be completed with. Option with a key that makes a
//! character is told apart too: where Option is Alt the program is given an Escape before the key, and where it is not the pane types what the keyboard makes of the key. The states that last a moment
//! (a link or a paste that asks, a screen that shows an earlier time, text being composed) are not asked: they take every key for as long as they last, and say so on the pane itself.

use super::*;
use crate::keymap::explain::{Place, Reads, Where};

impl TerminalView {
    /// What the pane does by itself with `press`, as it stands now; none where the press goes to the program, or to the text that it types, as it does at rest. The same questions as `key_down_read`
    /// asks, in the same order, so that `Explain a shortcut` says where the press really goes (`key_reads_window_tests`).
    pub(crate) fn reads_by_itself(&self, press: &gpui_kit::Keystroke, cx: &App) -> Option<Reads> {
        // `[terminal] swap_ctrl_cmd`: the key that arrives as Command is Control to the program, and the one that arrives as Control is Command (`key_down`).
        let swapped;
        let keystroke = if swap_keys::on() {
            swapped = swap_keys::keystroke(press);
            &swapped
        } else {
            press
        };
        // Copy mode has the keys: they move its cursor over what the pane keeps, and the program hears none of them.
        if self.copy_mode.is_some() {
            return Some(Reads::GivenTo(Where::CopyMode));
        }
        let mode = self.mode(cx);
        let modifiers = &keystroke.modifiers;
        let key = keystroke.key.as_str();
        // Shift with a paging key scrolls the history, unless the program has its own screen.
        if modifiers.shift && !modifiers.control && !modifiers.alt && !modifiers.platform && !mode.contains(TermMode::ALT_SCREEN) {
            match key {
                "pageup" => return Some(Reads::Command(tr!("Scroll the history up a page").to_string(), Place::Terminal)),
                "pagedown" => return Some(Reads::Command(tr!("Scroll the history down a page").to_string(), Place::Terminal)),
                "home" => return Some(Reads::Command(tr!("Scroll to the oldest line").to_string(), Place::Terminal)),
                "end" => return Some(Reads::Command(tr!("Scroll to the newest line").to_string(), Place::Terminal)),
                _ => {}
            }
        }
        // Command with Home or End goes to the oldest line of the history or to the newest.
        match command_scroll::of(keystroke, mode) {
            Some(Scroll::Top) => return Some(Reads::Command(tr!("Scroll to the oldest line").to_string(), Place::Terminal)),
            Some(Scroll::Bottom) => return Some(Reads::Command(tr!("Scroll to the newest line").to_string(), Place::Terminal)),
            _ => {}
        }
        let plain = !modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_control = modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
        let only_alt = modifiers.alt && !modifiers.control && !modifiers.platform && !modifiers.shift;
        // The rest of a command that is shown in grey, or a word of it, is taken with the keys that take it, where one is shown.
        let all = (plain && matches!(key, "right" | "end")) || (only_control && matches!(key, "f" | "e"));
        let by_word = (only_alt && matches!(key, "right" | "f")) || (cfg!(windows) && only_control && key == "right");
        if (all || by_word) && self.suggestion_is_shown(cx) {
            let what = if by_word { tr!("Take the next word of the suggestion") } else { tr!("Take the rest of the suggestion") };
            return Some(Reads::Command(what.to_string(), Place::Terminal));
        }
        // The list that Tab opened takes the keys that move in it.
        if self.offer.is_some()
            && let Some(what) = list_key_does(keystroke)
        {
            return Some(Reads::Command(what.to_string(), Place::Terminal));
        }
        // Tab at a zsh or fish prompt asks what the line can be completed with.
        if key == "tab" && plain && self.line_for_tab(cx).is_some() {
            return Some(Reads::GivenTo(Where::Completion));
        }
        // Option with a key that makes a character: Alt for the program (an Escape before the key), or the character that the keyboard makes of it.
        if modifiers.alt && !modifiers.control && !modifiers.platform && key.chars().count() == 1 {
            return Some(Reads::GivenTo(if self.option_is_alt(keystroke) { Where::AltKey } else { Where::OptionText }));
        }
        None
    }

    /// Whether a suggestion is shown at the prompt now: what `key_down_read` finds before it takes the rest of one.
    fn suggestion_is_shown(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        self.suggestion_for(&term, cx).is_some()
    }
}

/// What a key does in the list that Tab opened, when the list takes it (`offer_key`): the keys that move in it and the one that takes a word from it. Escape is the list's too, and is the wait's first.
fn list_key_does(keystroke: &gpui_kit::Keystroke) -> Option<&'static str> {
    let modifiers = &keystroke.modifiers;
    let plain = !modifiers.control && !modifiers.alt && !modifiers.platform;
    let only_control = modifiers.control && !modifiers.alt && !modifiers.platform && !modifiers.shift;
    match keystroke.key.as_str() {
        "down" | "up" | "tab" | "pagedown" | "pageup" if plain => Some(tr!("Move in the list that Tab opened")),
        "n" | "p" if only_control => Some(tr!("Move in the list that Tab opened")),
        "enter" if plain && !modifiers.shift => Some(tr!("Take the chosen word of the list that Tab opened")),
        _ => None,
    }
}
