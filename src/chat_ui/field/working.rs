//! The look of the signs in the writing field while the agent works (his A964e, the board's b2306): the signs in it are quieter than ours at rest. On the Glass (`Theme::glassy`, which reads as his window
//! did) the `+`, the voice, how much it thinks and the name read 1.00 of the full ink at rest and the words 0.83, and on the plain look of Cursio Dark the `+` reads 0.66 and the words 0.55
//! (`tests::field_working` measures both, in every scheme). Every number here is a SHARE, and every colour is made from the theme's own tokens, so that all looks take the same step and no hex
//! of a picture is written anywhere. The FILL of the field does not step back with them any more (his A1159b, 2026-11-28: Cursor's box has no working look of its own; the one `busy` style of its composer is
//! the submit button's, composer/m03903, and the box stays as far off the ground as it is at rest), so the ground that the shares are taken from is the field's own, `field_ground`.
//!
//! The ink of a part of the chrome is `share` of the way from the field's fill to the theme's full ink (`ink`). Cursor draws the `+` at 0.70, the voice at 0.74, the name of the model at 0.80, how
//! much it thinks at 0.68 (a second ink, dimmer) and the chevron at 0.61 (read from the pictures of his A964e; the line under the field, 0.80, is the foot row's and is not drawn here).
//! The words of the EMPTY field are 0.70 there as well, and they are not set here: the library draws them in the one placeholder ink of the theme (`muted_foreground`, our faintest token)
//! for every field of the window and no field can have an ink of its own for them, so `tests::field_working` only measures what they are.

use super::*;
use crate::theme::{contrast, mix, over};

/// How far from the fill to the full ink the `+` is drawn while the agent works.
pub(in crate::chat_ui) const PLUS: f32 = 0.70;
/// The same for the voice.
pub(in crate::chat_ui) const VOICE: f32 = 0.74;
/// The same for the name of the model in the chip.
pub(in crate::chat_ui) const NAME: f32 = 0.80;
/// The same for how much the model thinks, the word after the name: a second, dimmer ink.
pub(in crate::chat_ui) const EFFORT: f32 = 0.68;
/// The same for the chevron of the chip, as it is SEEN: the library draws it at `CARET_OPACITY` of the foreground that its button has, so the foreground is `caret`'s.
pub(in crate::chat_ui) const CHEVRON: f32 = 0.61;
/// How much of its foreground the library draws the chevron of a button with (`Button::dropdown_caret`): the chip's own chevron has always been three quarters of the quiet words' ink.
pub(in crate::chat_ui) const CARET_OPACITY: f32 = 0.75;
/// The least contrast that a word (the name, how much it thinks) reads on the fill: the share is lifted until it does, so a look whose ink is weak keeps its words.
pub(in crate::chat_ui) const WORDS_FLOOR: f32 = 4.5;
/// The same for a sign that is no word (the `+`, the voice, the chevron): the floor that a part of a control has.
pub(in crate::chat_ui) const SIGN_FLOOR: f32 = 3.0;

/// What a share is a share of: the theme's full ink, solid.
fn full(theme: Theme) -> gpui_kit::Hsla {
    gpui_kit::Hsla { a: 1.0, ..theme.text }
}

/// An ink that is `share` of the way from `ground` to the theme's full ink, and never under `floor` : 1 on `ground`: where the share would read less, it is lifted toward the full ink by the least
/// step (of twentieths) that does.
pub(in crate::chat_ui) fn ink(theme: Theme, ground: gpui_kit::Hsla, share: f32, floor: f32) -> gpui_kit::Hsla {
    let wanted = mix(ground, full(theme), share);
    if contrast(wanted, ground) >= floor {
        return wanted;
    }
    (1..=20).map(|step| mix(wanted, full(theme), step as f32 / 20.0)).find(|tried| contrast(*tried, ground) >= floor).unwrap_or_else(|| full(theme))
}

/// How far an ink is from `ground` toward the theme's full ink, as a share: what `ink` makes, read back. A see-through ink is first laid on the ground; the share is read along the three
/// channels at once (the projection of the way the ink went on the way the full ink goes), so it is the same for any hue.
pub(in crate::chat_ui) fn share_of(theme: Theme, ground: gpui_kit::Hsla, ink: gpui_kit::Hsla) -> f32 {
    let (full, ink, ground) = (full(theme).to_rgb(), over(ink, ground).to_rgb(), ground.to_rgb());
    let (up, down) = [(ink.r - ground.r, full.r - ground.r), (ink.g - ground.g, full.g - ground.g), (ink.b - ground.b, full.b - ground.b)]
        .into_iter()
        .fold((0.0_f32, 0.0_f32), |(up, down), (part, whole)| (up + part * whole, down + whole * whole));
    if down < 1e-9 { 1.0 } else { up / down }
}

/// The inks of the `+` and of the voice: what they always were (`text_dim`) at rest, and their shares of the way from the field's fill to the full ink while the agent works.
pub(in crate::chat_ui) fn signs(theme: Theme, working: bool) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    if !working {
        return (theme.text_dim, theme.text_dim);
    }
    let ground = field_ground(theme);
    (ink(theme, ground, PLUS, SIGN_FLOOR), ink(theme, ground, VOICE, SIGN_FLOOR))
}

/// The foreground to give the model's chip so that its chevron is SEEN at `share` of the way from `ground` to the full ink (and never under `floor` : 1 on it): the library draws the chevron at
/// `CARET_OPACITY` of the foreground, so the foreground is that much further along the way (as far as the full ink at the most).
fn caret(theme: Theme, ground: gpui_kit::Hsla, share: f32, floor: f32) -> gpui_kit::Hsla {
    let way = share_of(theme, ground, ink(theme, ground, share, floor));
    mix(ground, full(theme), (way / CARET_OPACITY).min(1.0))
}

/// The most that the chevron of the chip is asked to read on the fill the chip has while the pointer is on it or its menu is open (`Theme::pill_hover`, the text's own ink at `HOVER_STEP` over the field, which
/// is what `model_chip` hands the button): the floor of a sign that is no word with a hair of margin. The quiet words' ink at three quarters read 2.96 to 1 there in Cursio Light (and 2.93 in Cursio Dark:
/// a dark look is not touched here).
pub(in crate::chat_ui) const CHEVRON_PRESSED_LEAST: f32 = 3.3;

/// The foreground of the chip's button at rest: the quiet words' ink, and in a light look no weaker than what makes the chevron (three quarters of it) read `CHEVRON_PRESSED_LEAST` on the pressed fill.
fn rest_caret(theme: Theme) -> gpui_kit::Hsla {
    let quiet = dim(theme);
    if theme.appearance == crate::theme::Appearance::Dark {
        return quiet;
    }
    let pressed = over(theme.pill_hover, field_ground(theme));
    let seen = |foreground: gpui_kit::Hsla| contrast(over(foreground.opacity(CARET_OPACITY), pressed), pressed);
    if seen(quiet) >= CHEVRON_PRESSED_LEAST { quiet } else { caret(theme, pressed, 0.0, CHEVRON_PRESSED_LEAST) }
}

/// The inks of the model's chip: the name, how much it thinks, and the foreground of its button, from which the chevron is drawn (at `CARET_OPACITY` of it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct ChipInks {
    pub name: gpui_kit::Hsla,
    pub effort: gpui_kit::Hsla,
    pub caret: gpui_kit::Hsla,
}

/// What the chip of the model is drawn in: its own inks at rest (the full ink for the name, `text_dim` for how much it thinks, the quiet words' ink for the button), and while the agent works
/// their shares of the way from the field's fill to the full ink.
pub(in crate::chat_ui) fn chip_inks(theme: Theme, working: bool) -> ChipInks {
    if !working {
        return ChipInks { name: theme.text, effort: theme.text_dim, caret: rest_caret(theme) };
    }
    let ground = field_ground(theme);
    ChipInks { name: ink(theme, ground, NAME, WORDS_FLOOR), effort: ink(theme, ground, EFFORT, WORDS_FLOOR), caret: caret(theme, ground, CHEVRON, SIGN_FLOOR) }
}
