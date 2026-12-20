//! What a Terminal pane does with a press by itself, asked as a dry run for `Explain a shortcut` (`keymap::explain`, `workspace/explain_key.rs`): the keys that `key_down_read` keeps for the pane before
//! the program is given the press, in the order it asks about them, in the state the pane is in. The keymap has had its turn by then: a press that reaches the pane is one that no command of the table
//! took. Nothing is sent, scrolled, selected or opened for the answer, the screen is only looked at, and no part of what is typed is kept or said: the answer is which way the press goes, and that is all.
//!
//! The order itself is `keeps::of`, which knows no window and can be tried without one; this file asks it of the pane that is on the screen (`Now`) and puts the words of the window to what it says. The pane
//! keeps for itself: every key while it shows an earlier time (typing is off), while copy mode is on, and while an input method composes text (a chord of Control or Command is not part of that); Shift with a
//! paging key and Command with Home or End when the pane is not on the screen of a program (the history goes up); the rest of a suggestion that is shown in grey; the keys that move in the list that Tab opened;
//! Tab at the prompt of a shell that it can ask what the line can be completed with; and, on a PC, Control-C when words are selected (a copy), Control-V (a paste), Control with → (a word of the suggestion)
//! and AltGr (the character that the key makes). Control-C is also the stop of an agent that works in the pane. Option with a key that makes a character is told apart too: where Option is Alt the program is
//! given an Escape before the key, and where it is not the pane types what the keyboard makes of the key. An accent that waits for its letter is told as that text too: a dead key's on a PC, and Alt or Option
//! held with a key that types one. A link to another program and a paste that ask first take every key while their sheet is up, before every other state of the pane, and the answer says that the card has the
//! press (the sheet shows its own words, and Return and Escape answer it). What the answer cannot tell is a dead key whose mark is an ordinary character of ASCII (the `^` of a German layout, the `'` of the US
//! international one): the system says so only with the press itself (`prefer_character_input`), and the window's hearing of a press, which asks this, has the keystroke and no more.

mod keeps;

use super::*;
use crate::keymap::explain::{Place, Reads, Where};
use keeps::Kept;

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
        let held = &keystroke.modifiers;
        let press = keeps::Press { key: keystroke.key.as_str(), control: held.control, alt: held.alt, shift: held.shift, platform: held.platform, text: keystroke.key_char.as_deref() };
        let now = Now { view: self, keystroke, mode: self.mode(cx), cx };
        let command = |what: &str| Reads::Command(what.to_string(), Place::Terminal);
        Some(match keeps::of(cfg!(windows), &press, &now)? {
            // The sheet of a link and the card of a paste are questions that wait, and the keys are theirs as those of a Thread's question are: the words of that one.
            Kept::LinkCard | Kept::PasteCard => Reads::GivenTo(Where::Question),
            Kept::StandsBack => Reads::GivenTo(Where::Replay),
            Kept::CopyMode => Reads::GivenTo(Where::CopyMode),
            Kept::Composing => Reads::GivenTo(Where::Composing),
            Kept::PageUp => command(tr!("Scroll the history up a page")),
            Kept::PageDown => command(tr!("Scroll the history down a page")),
            Kept::Oldest => command(tr!("Scroll to the oldest line")),
            Kept::Newest => command(tr!("Scroll to the newest line")),
            Kept::RestOfSuggestion => command(tr!("Take the rest of the suggestion")),
            Kept::WordOfSuggestion => command(tr!("Take the next word of the suggestion")),
            Kept::ListMove => command(tr!("Move in the list that Tab opened")),
            Kept::ListTake => command(tr!("Take the chosen word of the list that Tab opened")),
            Kept::Completion => Reads::GivenTo(Where::Completion),
            // The two that the table has rows for, under the words of the rows: the pane's own copy and paste, which Control-Shift-C and Control-Shift-V run too.
            Kept::Copy => command(tr!("Copy")),
            Kept::Paste => command(tr!("Paste")),
            Kept::StopAgent => command(tr!("Stop the agent that works in this pane")),
            Kept::AltGrText | Kept::DeadAccent | Kept::OptionText => Reads::GivenTo(Where::OptionText),
            Kept::AltKey => Reads::GivenTo(Where::AltKey),
        })
    }

    /// Whether a suggestion is shown at the prompt now: what `key_down_read` finds before it takes the rest of one.
    fn suggestion_is_shown(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let term = terminal.term.lock();
        self.suggestion_for(&term, cx).is_some()
    }
}

/// The pane as it stands, for `keeps::of`: each question is looked at only when the order comes to it.
struct Now<'a> {
    view: &'a TerminalView,
    /// The press, with the swap of Control and Command taken back where the file says so.
    keystroke: &'a gpui_kit::Keystroke,
    mode: TermMode,
    cx: &'a App,
}

impl keeps::Pane for Now<'_> {
    fn link_waits(&self) -> bool {
        self.view.pending_link.is_some()
    }

    fn paste_waits(&self) -> bool {
        self.view.pending_paste.is_some()
    }

    fn stands_back(&self) -> bool {
        self.view.replay.as_ref().is_some_and(|replay| replay.back())
    }

    fn in_copy_mode(&self) -> bool {
        self.view.copy_mode.is_some()
    }

    fn composing(&self) -> bool {
        self.view.marked_text.is_some()
    }

    fn program_has_the_screen(&self) -> bool {
        self.mode.contains(TermMode::ALT_SCREEN)
    }

    fn suggestion_is_shown(&self) -> bool {
        self.view.suggestion_is_shown(self.cx)
    }

    fn list_is_open(&self) -> bool {
        self.view.offer.is_some()
    }

    fn tab_asks_the_shell(&self) -> bool {
        self.view.line_for_tab(self.cx).is_some()
    }

    /// What the key does: it asks for the rows of a selection, and a copy then reads its text and finds nothing in a long selection of blanks (`copy_or_paste_by_key`, `copy_selection`): the key is then the program's.
    fn selection_has_words(&self) -> bool {
        let terminal = self.view.terminal.read(self.cx);
        terminal.selection_rows().is_some() && terminal.selection_text().is_some()
    }

    fn agent_at_work(&self) -> bool {
        let terminal = self.view.terminal.read(self.cx);
        terminal.tsp().is_running() || terminal.ask.as_ref().is_some_and(|ask| ask.id.is_some())
    }

    fn option_is_alt(&self) -> bool {
        self.view.option_is_alt(self.keystroke)
    }
}
