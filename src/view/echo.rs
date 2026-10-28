//! What a key typed on a pane of another computer tells the guess of `echo_ahead`: the facts are gathered here, off the pane and its
//! screen, and the module of the guess decides. A pane on this Mac asks nothing of its screen.

use super::TerminalView;
use crate::echo_ahead::{self, Facts, Snapshot};
use alacritty_terminal::term::TermMode;
use gpui_kit::Context;
use std::time::Instant;

/// What a key sent to the pane was, as the guess sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Typed {
    /// One plain letter, as the program is sent it.
    Letter(char),
    /// Return, which leaves the letters that stand ahead and ends the line.
    Enter,
    /// Anything else: an arrow, Backspace, Tab, a chord, a key of the kitty keyboard.
    Other,
}

impl Typed {
    /// What a key was, from its name and the bytes the program is sent for it. Bytes that are one plain letter are that letter, whatever
    /// keys were pressed to make it; Return is told by its name, for a program with the kitty keyboard is sent it in a word of its own.
    pub(super) fn of(key: &str, bytes: &[u8]) -> Typed {
        if key == "enter" {
            return Typed::Enter;
        }
        let mut letters = std::str::from_utf8(bytes).ok().into_iter().flat_map(str::chars);
        match (letters.next(), letters.next()) {
            (Some(ch), None) if echo_ahead::simple(ch) => Typed::Letter(ch),
            _ => Typed::Other,
        }
    }

    /// What text that the system hands over as typed was. A plain letter does not reach a pane as an encoded key (`keys::encode_event`
    /// leaves it to the input method): it comes as one character of text, so this is the way a keyboard's letters are told apart from a
    /// word that an input method composed, which has several characters or a wide one, and is not guessed.
    pub(super) fn of_text(text: &str) -> Typed {
        let mut letters = text.chars();
        match (letters.next(), letters.next()) {
            (Some(ch), None) if echo_ahead::simple(ch) => Typed::Letter(ch),
            _ => Typed::Other,
        }
    }
}

impl TerminalView {
    /// Text that was typed, as the system's input path (`replace_text_in_range`) or a script's `type` hands it over, goes to the program as
    /// it is, once, as UTF-8. One plain letter is a keyboard's letter and is shown at once where the host will print it, when that is safe
    /// (`echo_ahead_after_key`); anything else is what `Terminal::input` always was, and ends what stood ahead.
    pub(super) fn send_typed_text(&mut self, text: &str, cx: &mut Context<Self>) {
        match Typed::of_text(text) {
            typed @ Typed::Letter(_) => {
                let sent = self.terminal.read(cx).input_typed(text.as_bytes().to_vec());
                self.echo_ahead_after_key(typed, sent, cx);
            }
            _ => {
                self.terminal.read(cx).input(text.as_bytes().to_vec());
            }
        }
    }

    /// A key was just sent to the pane (`sent` says whether the session took it: a conversation that is down refuses it, and it is not
    /// kept). A plain letter is shown at once where the host will print it, when that is safe; any other key ends what stood ahead.
    pub(super) fn echo_ahead_after_key(&mut self, typed: Typed, sent: bool, cx: &mut Context<Self>) {
        let on = self.remote_echo;
        let changed = {
            let terminal = self.terminal.read(cx);
            let trip = terminal.link_round_trip();
            let mut ahead = terminal.ahead();
            let had = ahead.is_tracking();
            if !on || !sent || trip.is_none() {
                // The setting is off, the key was refused, or the pane is on this Mac: there is no guess to make. A key that was sent is
                // on its way all the same, so the next letter is not guessed at until it is back.
                if sent {
                    ahead.sent_untracked(Instant::now());
                } else {
                    ahead.forget();
                }
                had
            } else {
                let now = Instant::now();
                match typed {
                    Typed::Enter => ahead.pressed(true, trip, now),
                    Typed::Other => ahead.pressed(false, trip, now),
                    Typed::Letter(ch) => {
                        let term = terminal.term.lock();
                        match Snapshot::of(&term) {
                            // A screen that is scrolled back or has no cursor is not one that a letter goes to.
                            None => ahead.forget(),
                            Some(snapshot) => {
                                let at_prompt = echo_ahead::at_prompt(&term);
                                let facts = Facts {
                                    on,
                                    round_trip: trip,
                                    password: terminal.waits_for_password,
                                    alt_screen: term.mode().contains(TermMode::ALT_SCREEN),
                                    at_prompt,
                                    program: terminal.process.as_deref().unwrap_or(""),
                                    command: if at_prompt { None } else { echo_ahead::command_stamp(&term) },
                                };
                                ahead.typed(ch, &facts, &snapshot.screen(), now);
                            }
                        }
                    }
                }
                true
            }
        };
        if changed {
            cx.notify();
        }
    }

    /// Whether the pane shows letters that its host has not printed yet: what the grey rest of a command (`suggestion_for`) waits for, since it
    /// is laid out from the host's cursor, which is behind them.
    pub(super) fn letters_stand_ahead(&self, cx: &gpui_kit::App) -> bool {
        self.terminal.read(cx).ahead().is_ahead()
    }

    /// `[terminal] remote_echo`: whether a pane on another computer shows what is typed at once (`echo_ahead`). Off, what stood ahead goes.
    pub fn set_remote_echo(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.remote_echo == on {
            return;
        }
        self.remote_echo = on;
        if !on {
            self.terminal.read(cx).ahead().forget();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_one_plain_letter_when_the_program_is_sent_one_and_that_is_all() {
        assert_eq!(Typed::of("a", b"a"), Typed::Letter('a'));
        assert_eq!(Typed::of("a", "é".as_bytes()), Typed::Letter('é'));
        assert_eq!(Typed::of("space", b" "), Typed::Letter(' '));
        // A chord that sends a control, an escape sequence, a word of two letters or a letter that is wide is not a letter of a key.
        for (key, bytes) in [("a", &b"\x01"[..]), ("up", b"\x1b[A"), ("backspace", b"\x7f"), ("tab", b"\t"), ("a", b"\x1ba"), ("x", "中".as_bytes()), ("a", b"")] {
            assert_eq!(Typed::of(key, bytes), Typed::Other, "{key} {bytes:?}");
        }
        // Return is told by its name in every keyboard mode.
        assert_eq!(Typed::of("enter", b"\r"), Typed::Enter);
        assert_eq!(Typed::of("enter", b"\x1b[13u"), Typed::Enter);
    }

    #[test]
    fn text_that_the_system_hands_over_is_a_letter_only_when_it_is_one_plain_character() {
        assert_eq!(Typed::of_text("l"), Typed::Letter('l'));
        assert_eq!(Typed::of_text(" "), Typed::Letter(' '));
        assert_eq!(Typed::of_text("é"), Typed::Letter('é'));
        // A word, a line with its Return, a character that is wide and a mark that is drawn on the letter before it are the host's to show.
        for text in ["", "ls", "ls\r", "\r", "\n", "\t", "中", "\u{301}", "\u{1b}", "😀"] {
            assert_eq!(Typed::of_text(text), Typed::Other, "{text:?}");
        }
    }
}
