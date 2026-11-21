//! The chip that lists what the key after the prefix does (k5 of `build83_keys_layer`), and what goes on from the chords of a sequence (k1 of
//! `build184`). While a person has pressed the prefix (`keymap_prefix`), or the first chord of a sequence (`cmd-k>cmd-s`), and the next key is waited
//! for, a small card stands near the foot of the panes: the chords pressed so far, `then`, and each key with what it runs, and that Esc ends the
//! wait. It is told by `keymap::listen` (which knows the clock and the keys, and holds the wait), draws nothing when no wait is on, and takes
//! neither the keyboard nor the pointer.

use super::*;
use crate::design::{self, Surface as _};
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
        Some(chip(&hint, area, self.strip_foot(), self.theme))
    }

    /// What a script reads of the chip: the prefix and what each key after it does (`prefix hint:`), or the chords of a sequence that were pressed
    /// and what each key after them does (`sequence hint:`), or nothing when no wait is on.
    pub(super) fn chain_hint_report(&self) -> String {
        match listen::hint_anywhere() {
            Some(hint) => format!(
                "{} hint: {} then {}\n",
                if crate::keymap::live::armed().prefix.as_ref() == Some(&hint.prefix) { "prefix" } else { "sequence" },
                hint.typed.iter().map(|chord| chord.glyphs()).collect::<Vec<_>>().join(" "),
                hint.choices.iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect::<Vec<_>>().join(", ")
            ),
            None => String::new(),
        }
    }
}

/// What the chip is made of: a frame of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow), its choices in a
/// row that wraps, `design::MD` apart across and the step's `gap` apart down (build168, s8: it had 8 above and below).
fn frame(theme: &Theme) -> gpui_kit::Div {
    div()
        .elevated(theme, design::POP)
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(design::MD))
        .gap_y(px(design::POP.gap))
        .text_size(px(12.0))
        .text_color(theme.text)
}

/// The chip as it is drawn: a floating card of the theme's, as the line at the foot is, in the middle of `area`.
fn chip(hint: &Hint, area: Rect, lift: f32, theme: Theme) -> gpui_kit::AnyElement {
    let pair = |keys: String, words: String| {
        div().flex().flex_none().items_center().gap(px(design::XS)).child(controls::keys(&keys, &theme)).child(div().child(words))
    };
    let faint = |words: &'static str| div().flex_none().text_color(theme.text_faint).child(words);
    let body = frame(&theme)
        .id("chain-hint")
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(design::XS))
                .children(hint.typed.iter().map(|chord| controls::keys(&chord.glyphs(), &theme)))
                .child(faint("then")),
        )
        .children(hint.choices.iter().map(|choice| pair(choice.keys.clone(), choice.words.to_string())))
        .child(faint("Esc cancels"));
    let body = probe::named(body, || "chain-hint".to_string());
    div().absolute().left(px(area.x)).w(px(area.w)).bottom(px(FOOT + lift)).flex().justify_center().child(body).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build168 s8: the chip is a frame of step 1 (`design::POP`: a control's corner, `MD` across, `HALF` above and below, the one ring and the tight shadow) whose choices stand
    /// `MD` apart across and the step's own gap apart where the row wraps, in every scheme; it had 8 above and below.
    #[test]
    fn the_chip_is_a_step_one_frame_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut frame(&theme));
            assert_frame(&style, &theme, design::POP, name);
            assert_room(&style, (design::MD, design::MD, design::HALF, design::HALF), name);
            assert_eq!((style.gap.width, style.gap.height), (room(design::MD), room(design::POP.gap)), "{name}: the choices' gaps, across and down");
        }
    }
}
