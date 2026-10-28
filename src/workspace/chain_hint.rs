//! The chip that lists what the key after the prefix does (k5 of `build83_keys_layer`). While a person has pressed the prefix (`keymap_prefix`)
//! and the second key is waited for, a small card stands near the foot of the panes: the prefix, `then`, and each key with what it runs, and
//! that Esc ends the wait. It is told by `keymap::listen` (which knows the clock and the keys, and holds the wait), draws nothing when no wait is
//! on, and takes neither the keyboard nor the pointer.

use super::*;
use crate::design::{self, Surface as _, Tone};
use crate::keymap::listen::{self, Hint};

/// How far above the foot of the panes the chip stands: over the line that says what the window did (`notice`), which is 28 points high and 2
/// above the foot, and clear of the row under a composer.
const FOOT: f32 = 36.0;
/// The most the chip is wide, in a window that has the room: more choices wrap to another line.
const WIDTH_MOST: f32 = 560.0;

impl Workspace {
    /// The chip, over the panes, or nothing. `area` is where the panes are.
    pub(super) fn render_chain_hint(&self, area: Rect, window: &Window) -> Option<gpui_kit::AnyElement> {
        let Some(hint) = listen::hint(window.window_handle()) else {
            probe::forget_named("chain-hint");
            return None;
        };
        Some(chip(&hint, area, self.theme))
    }

    /// What a script reads of the chip: the prefix and what each key after it does, or nothing when no wait is on.
    pub(super) fn chain_hint_report(&self) -> String {
        match listen::hint_anywhere() {
            Some(hint) => format!(
                "prefix hint: {} then {}\n",
                hint.prefix.glyphs(),
                hint.choices.iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect::<Vec<_>>().join(", ")
            ),
            None => String::new(),
        }
    }
}

/// The chip as it is drawn: a floating card of the theme's, as the line at the foot is, in the middle of `area`.
fn chip(hint: &Hint, area: Rect, theme: Theme) -> gpui_kit::AnyElement {
    let pair = |keys: String, words: String| {
        div().flex().flex_none().items_center().gap(px(design::XS)).child(controls::keys(&keys, &theme)).child(div().child(words))
    };
    let faint = |words: &'static str| div().flex_none().text_color(theme.text_faint).child(words);
    let body = div()
        .id("chain-hint")
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .px(px(design::MD))
        .py(px(design::SM))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(design::MD))
        .gap_y(px(design::XS))
        .rounded(px(controls::RADIUS_CARD))
        .tone(&theme, Tone::Floating)
        .text_size(px(12.0))
        .text_color(theme.text)
        .child(div().flex().flex_none().items_center().gap(px(design::XS)).child(controls::keys(&hint.prefix.glyphs(), &theme)).child(faint("then")))
        .children(hint.choices.iter().map(|choice| pair(choice.keys.clone(), choice.words.to_string())))
        .child(faint("Esc cancels"));
    let body = probe::named(body, || "chain-hint".to_string());
    div().absolute().left(px(area.x)).w(px(area.w)).bottom(px(FOOT)).flex().justify_center().child(body).into_any_element()
}
