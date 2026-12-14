//! A key set on a command where the command stands in the list (`Set shortcut`, b2510; Rex Beta's `⌘↵ Change Keybinding`).
//!
//! The row that is lit has a quiet `Set shortcut` chip when the command can be given a key, and `⌘↵` does what the chip does: the chip becomes a well that says `Press the keys…`, the
//! next press is the key, and the window says what came of it at the foot of the window with Undo (`PaletteEvent::Remap`). What a press can be is the Keyboard page's rules
//! (`keymap::edit::hear`): Esc leaves it, a key the system keeps or that a pane needs for itself is refused with the reason, a key that another command has is taken from it and given back by the Undo, unless the command cannot be changed.
//! What the file keeps and what it kept before is `keymap::remap`, which the page uses too.

use super::*;
use crate::keymap::edit::{self, Heard};
use crate::keymap::listen;
use crate::keymap::remap::{self, Outcome};
use crate::keymap::table::row_of;
use gpui_kit::Keystroke;
use crate::design::{Form, Shaped};

/// A key that is being recorded for a command of the list.
pub(super) struct Recording {
    pub(super) command: Command,
    /// Why the last press was refused, said in the well in place of the invitation until the next press.
    pub(super) refused: Option<String>,
    /// The window is not listened to for a double tap of a modifier while this is held (`listen::hold`).
    _hold: listen::Hold,
    /// What hears the press before any key binding does: ⌘W recorded does not close anything, and a letter is not typed into the field.
    _hearing: Subscription,
}

impl Palette {
    /// Begins to record a key for `command` over the first key it has (a change) or as its first key (a command that has none). The same call again leaves it. A command that has no row to be
    /// changed on is left alone.
    pub(super) fn record_key(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if !command.has_rebindable_key() {
            return;
        }
        if self.key_recording.as_ref().is_some_and(|now| now.command == command) {
            self.stop_recording_key(cx);
            return;
        }
        let (this, window_handle) = (cx.weak_entity(), window.window_handle());
        self.key_recording = Some(Recording {
            command,
            refused: None,
            _hold: listen::hold(window_handle),
            _hearing: cx.intercept_keystrokes(move |event, window, cx| {
                if window.window_handle() != window_handle {
                    return;
                }
                let Some(this) = this.upgrade() else { return };
                if this.update(cx, |palette, cx| palette.key_heard(&event.keystroke, cx)) {
                    cx.stop_propagation();
                }
            }),
        });
        self.focus_handle(cx).focus(window, cx);
        self.remake = true;
        cx.notify();
    }

    /// Ends a recording and leaves the keys as they are.
    pub(super) fn stop_recording_key(&mut self, cx: &mut Context<Self>) {
        if self.key_recording.take().is_some() {
            self.remake = true;
            cx.notify();
        }
    }

    /// The command that a key is being recorded for.
    pub fn recording_key_for(&self) -> Option<Command> {
        self.key_recording.as_ref().map(|recording| recording.command)
    }

    /// A press while a key is recorded. Whether the palette took it: a modifier alone is nobody's yet.
    fn key_heard(&mut self, press: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(command) = self.recording_key_for() else { return false };
        let Some(row) = command.bind_id().and_then(row_of) else { return false };
        let layout = crate::app::keyboard_layout(cx);
        match edit::hear(press, layout.as_ref()) {
            Heard::Waiting | Heard::Tapped(_) => false,
            Heard::Cancel | Heard::Remove => {
                self.stop_recording_key(cx);
                true
            }
            Heard::Refused(why) => {
                self.refuse_key(why.to_string(), cx);
                true
            }
            Heard::Chord(chord) => {
                let keys = crate::keymap::live::keys();
                let at = (!edit::tokens_of(row, &keys).is_empty()).then_some(0);
                // The commands that this press runs now, and which of their keys it is: a key that is theirs is taken from them (and given back by the Undo of the line at the foot).
                let holders = edit::holders(cx, row, press);
                let (token, pressed) = (edit::Token::Chord(chord.clone()), crate::keymap::chord::Chord::new(edit::mods_of(press), &press.key));
                let runs = |held: &edit::Token| edit::runs_on(held, &token, &pressed, layout.as_ref());
                match remap::put(row, &keys, at, chord, &holders, &runs) {
                    Outcome::Same => self.stop_recording_key(cx),
                    Outcome::Taken(other) => self.refuse_key(tr_f!("Taken by {command}", command = other.title()), cx),
                    Outcome::Remapped(done) => {
                        self.stop_recording_key(cx);
                        // What the key costs is said in the same line, as the Keyboard page says it under the row: the system's own key on a Mac, or a key that the programs in a pane are given.
                        let words = match crate::keymap::reserved::care(&token).or_else(|| edit::care(&token)) {
                            Some(cost) => format!("{}. {cost}", done.words),
                            None => done.words,
                        };
                        cx.emit(PaletteEvent::Remap { now: done.now, before: done.before, words });
                    }
                }
                true
            }
        }
    }

    fn refuse_key(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(recording) = self.key_recording.as_mut() {
            recording.refused = Some(why);
            self.remake = true;
            cx.notify();
        }
    }
}

/// The quiet chip of the lit row of a command that can be given a key: a press on it begins the recording, and is not the row's (the row would run the command).
pub(super) fn chip(row: usize, command: Command, fill: Hsla, ink: Hsla, palette: WeakEntity<Palette>) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .id(("palette-set-shortcut", row))
            .h(px(20.0))
            .px(px(8.0))
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .bg(fill)
            .text_size(px(11.0))
            .text_color(ink)
            .cursor_pointer()
            .child(tr!("Set shortcut"))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                palette.update(cx, |palette, cx| palette.record_key(command, window, cx)).ok();
            }),
        || "palette-set-shortcut".to_string(),
    )
    .into_any_element()
}

/// The well that asks for the press, in place of the keys of the row: the invitation, or why the last press was refused.
pub(super) fn well(refused: Option<&str>, theme: &Theme) -> gpui_kit::AnyElement {
    let state = if refused.is_some() { controls::FieldState::Refused } else { controls::FieldState::Focused };
    probe::named(
        controls::field_well(theme, state)
            .h(px(24.0))
            .px(px(controls::MD))
            .max_w(px(280.0))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .text_size(px(12.0))
            .text_color(if refused.is_some() { theme.danger } else { theme.text_dim })
            .child(SharedString::from(refused.map_or_else(|| tr!("Press the keys\u{2026}").to_string(), str::to_string))),
        || "palette-key-well".to_string(),
    )
    .into_any_element()
}
