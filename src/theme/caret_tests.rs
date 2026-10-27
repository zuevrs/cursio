//! The caret of the library's fields in a picture that must not depend on the time (`fix96`, p3, backlog b315). The library blinks it with no setting
//! to stop it, so a golden picture of a field that holds the keyboard (the Quick Entry bar) had a caret or not by the phase of a timer, about 20
//! pixels in four of its eight pictures at every check. The theme meant to hide it and did not: it gave the colour `transparent_black()`, which the
//! library reads as "unset" and replaces with the text's colour. These tests pin that rule of the library, so that a change of the library that
//! moves it says so here, and what `caret_ink` gives instead.

use super::*;
use gpui_kit::base::SemanticThemeTokens;
use gpui_kit::base::input::InputEditorStyle;

/// The caret that the library paints, of a field whose style was given `caret` and `text` (what the field does on every render:
/// `InputEditorStyle::resolved` at the start of a paint).
fn painted_caret(caret: Hsla, text: Hsla) -> Hsla {
    InputEditorStyle { foreground: text, caret, ..InputEditorStyle::default() }.resolved(&SemanticThemeTokens::default()).caret
}

#[test]
fn the_library_reads_a_caret_with_no_alpha_as_unset_and_paints_the_texts_colour_in_its_place() {
    let text = hsla(0.1, 0.5, 0.9, 1.0);
    // What the theme gave in a picture that must not depend on the time: the caret came out in the colour of the text, and blinked.
    assert_eq!(painted_caret(transparent_black(), text), text, "if this fails the library reads no alpha another way, and `UNSEEN_CARET` may go");
}

#[test]
fn a_hidden_caret_is_kept_by_the_library_as_it_was_given_and_is_not_the_texts_colour() {
    let text = hsla(0.1, 0.5, 0.9, 1.0);
    let caret = caret_ink(text, true);
    assert_eq!(caret, UNSEEN_CARET);
    assert_eq!(painted_caret(caret, text), UNSEEN_CARET, "the library keeps a caret that has an alpha, however small");
    assert_ne!(painted_caret(caret, text), text);
}

#[test]
fn an_unseen_caret_changes_no_pixel_of_an_8_bit_picture_over_any_ground_in_any_ink() {
    let alpha = UNSEEN_CARET.a;
    assert!(alpha > 0.0, "it is not nothing, or the library reads it as unset");
    for ink in [0u8, 1, 127, 128, 254, 255] {
        for ground in 0..=255u8 {
            let blended = f32::from(ground) * (1.0 - alpha) + f32::from(ink) * alpha;
            assert_eq!(blended.round() as u8, ground, "ink {ink} over ground {ground} reads {blended}");
        }
    }
}

#[test]
fn a_caret_that_is_shown_is_the_texts_own_in_every_scheme() {
    let mut walked = 0;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert_eq!(caret_ink(theme.text, false), theme.text, "{}: a person's field has the text's colour for its caret", scheme.name);
        walked += 1;
    }
    assert!(walked >= 10, "the schemes were walked: {walked}");
}
