//! The chip that says a key mode is on (k2 of `build184`; Rex's `KeyMode`). While a mode of `[[key_mode]]` is on in this window, ONE quiet chip with its
//! name stands in the right group of the bar, before the buttons, and a press on it turns the mode off, as Escape and `key-mode-leave` do. It is told by
//! `keymap::listen` (which holds the switch), draws nothing while no mode is on, and takes no room from a window that has none.

use super::*;
use crate::design::{self, Tone};
use crate::keymap::{listen, live, modes};

/// The most the chip is wide: a name is 24 letters at most, and a narrow bar gives its tabs the room before the chip.
const WIDTH_MOST: f32 = 160.0;

impl Workspace {
    /// The chip, or nothing while no key mode is on in this window.
    pub(super) fn render_key_mode_chip(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(name) = listen::active_mode(window.window_handle()) else {
            probe::forget_exact("key-mode-chip");
            return None;
        };
        let theme = self.theme;
        let by_escape = live::modes().named(&name).is_some_and(|mode| mode.until == modes::Ending::Escape);
        let hint = if by_escape { tr!("Esc leaves it, and so does a press on this chip") } else { tr!("A press on this chip leaves it") };
        Some(
            probe::named(
                controls::chip("key-mode-chip", name.clone(), theme)
                    .boxed(design::rhythm::CONTROL)
                    .on(Tone::Ground)
                    .bright(true)
                    .max_w(px(WIDTH_MOST))
                    .tooltip(widgets::tip_with(tr_f!("Key mode: {name}", name = name), hint.to_string(), theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        listen::leave_mode(cx);
                    })),
                || "key-mode-chip".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The key modes of the file as lines of the palette (`Key mode: NAME`), so that one is turned on without its key, or without having one.
    pub(super) fn key_mode_rows(&self) -> Vec<Entry> {
        modes::Modes::of(&self.config.keys).iter().map(|mode| Entry::key_mode(&mode.name, mode.keys.len(), &mode.ending_words())).collect()
    }

    /// What a script reads of the chip: `key mode: NAME` and the keys of the mode, or nothing while no mode is on.
    pub(super) fn key_mode_report(&self) -> String {
        let Some(name) = listen::mode_anywhere() else { return String::new() };
        let lines = live::modes().named(&name).map(|mode| mode.lines()).unwrap_or_default();
        format!("key mode: {name}\n{}", lines.iter().map(|line| format!("  {line}\n")).collect::<String>())
    }
}
