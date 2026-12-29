//! The Control sign in a key chip (P2-10 of the third audit, the owner's call): every font draws U+2303 as a small caret, San Francisco's too,
//! so `^⌥C` in a key box reads as a caret and an Option sign. A chip draws the sign as a mark of its own (`assets::CONTROL`), from the one
//! function that every key box, cap and aside of the window draws its chord with (`chord`). The text of a chord is not changed: `describe_key`,
//! `key_caps` and the palette's keys are written as they were, with U+2303, and this is only how they are drawn.

use super::*;
use gpui_kit::AssetSource as _;

/// The text that `pieces` were cut from, put back together.
fn joined(pieces: &[Piece<'_>]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Text(run) => (*run).to_string(),
            Piece::Control => CONTROL_SIGN.to_string(),
        })
        .collect()
}

#[test]
fn a_chord_is_cut_at_its_control_signs_and_nowhere_else() {
    assert_eq!(pieces("\u{2303}\u{2325}C"), [Piece::Control, Piece::Text("\u{2325}C")]);
    assert_eq!(pieces("\u{2303}\u{2318}="), [Piece::Control, Piece::Text("\u{2318}=")]);
    assert_eq!(pieces("A\u{2303}B"), [Piece::Text("A"), Piece::Control, Piece::Text("B")]);
    assert_eq!(pieces("\u{2303}\u{2303}"), [Piece::Control, Piece::Control]);
    assert_eq!(pieces("\u{2303}"), [Piece::Control], "a cap that is only the sign");
    // What has no Control in it is one run, as it was: the chords of the palette and the words of a box that is off or refused.
    assert_eq!(pieces("\u{2318}P / \u{21e7}\u{2318}P"), [Piece::Text("\u{2318}P / \u{21e7}\u{2318}P")]);
    assert_eq!(pieces("Not valid"), [Piece::Text("Not valid")]);
    assert_eq!(pieces(""), []);
}

#[test]
fn every_chord_that_can_be_a_shortcut_is_cut_with_a_mark_for_each_control_it_holds_and_loses_nothing() {
    let mut walked = 0;
    for bits in 0..16u8 {
        let (ctrl, alt, shift, cmd) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
        let Ok(spec) = crate::hotkey::spec_for("k", ctrl, alt, shift, cmd) else { continue };
        walked += 1;
        let said = crate::settings_ui::describe_key(true, &spec);
        let cut = pieces(&said);
        assert_eq!(joined(&cut), said, "{spec}: nothing is lost in the cutting");
        assert_eq!(cut.iter().filter(|piece| **piece == Piece::Control).count(), usize::from(ctrl), "{spec} is {said:?}: a mark exactly when Control is held");
    }
    assert!(walked >= 8, "the keys that can be shortcuts were walked: {walked}");
}

#[test]
fn the_mark_is_a_drawing_of_the_set_on_the_grid_of_the_others() {
    let svg = crate::assets::Assets.load(assets::CONTROL).expect("the set loads").expect("the Control mark is in the set");
    let svg = std::str::from_utf8(&svg).expect("an svg is text");
    assert!(svg.contains("viewBox=\"0 0 24 24\"") && svg.contains("stroke=\"currentColor\"") && svg.contains("fill=\"none\""), "{svg}");
    // A chevron and nothing else (two strokes of a path, no letter), heavier than the stroke of 2 that the others have, and as wide as the Option sign.
    assert_eq!(svg.matches("<path").count(), 1, "{svg}");
    assert!(svg.contains("stroke-width=\"2.6\""), "{svg}");
}

#[test]
fn a_key_box_a_cap_and_an_aside_draw_their_chords_with_the_one_function() {
    let source = crate::testkit::tree::read("src/controls.rs");
    for name in ["key_well", "key_cap_over", "aside_over"] {
        let from = source.find(&format!("pub fn {name}(")).unwrap_or_else(|| panic!("{name} is in controls.rs"));
        let body = source[from..].split("\n}\n").next().expect("the end of the function");
        assert!(body.contains("chord("), "{name} draws its text as it is: the Control sign would be a caret in it");
    }
}
