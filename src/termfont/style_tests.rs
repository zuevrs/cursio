//! The face that `font.style` names, as the text of a pane is drawn in it (`Look::of`): its own weight in place of the weight row's, its lean, and the
//! steps that `thin` takes off it.

use super::*;
use crate::config::{FontConfig, FontWeight, Thin};

fn look(style: &str, weight: FontWeight, thin: Thin) -> Look {
    Look::of(&FontConfig { style: style.to_string(), weight, thin, ..FontConfig::default() }, &[])
}

#[test]
fn with_no_style_said_the_weight_row_decides_and_the_letters_stand_upright_as_they_always_did() {
    for weight in [FontWeight::Light, FontWeight::Regular, FontWeight::Medium, FontWeight::Custom(350)] {
        let look = look("", weight, Thin::Off);
        assert_eq!((look.weight, look.italic), (weight, false));
    }
    assert!(!Look::default().italic);
}

#[test]
fn a_style_that_is_said_gives_its_weight_in_place_of_the_weight_rows_and_leans_where_it_says_italic() {
    for (style, weight, italic) in [
        ("Regular", FontWeight::Regular, false),
        ("Italic", FontWeight::Regular, true),
        ("Light", FontWeight::Light, false),
        ("Light Italic", FontWeight::Light, true),
        ("Medium", FontWeight::Medium, false),
        ("Bold", FontWeight::Custom(700), false),
        ("Bold Italic", FontWeight::Custom(700), true),
        ("Thin", FontWeight::Custom(100), false),
    ] {
        // Whatever the weight row says, the face says its own.
        for row in [FontWeight::Light, FontWeight::Medium, FontWeight::Custom(650)] {
            let look = look(style, row, Thin::Off);
            assert_eq!((look.weight, look.italic), (weight, italic), "{style} over a weight row of {row:?}");
        }
    }
}

#[test]
fn thin_takes_its_steps_off_the_weight_of_the_face_that_is_named_and_the_lean_stays() {
    let medium = look("Medium Italic", FontWeight::Regular, Thin::Light);
    assert_eq!((medium.weight, medium.italic), (FontWeight::Regular, true), "one step of a hundred lighter than medium");
    let light = look("Light Italic", FontWeight::Regular, Thin::Strong);
    assert_eq!((light.weight, light.italic), (FontWeight::Custom(100), true), "two steps lighter than light, held to the least a weight may be");
}

#[test]
fn a_name_that_is_no_face_is_left_to_the_weight_row() {
    // The config leaves such a name out when it reads the file; a `Look` made from a config that was built by hand still does not lean or change the weight.
    let look = look("Fancy", FontWeight::Light, Thin::Off);
    assert_eq!((look.weight, look.italic), (FontWeight::Light, false));
}

#[test]
fn the_switch_that_forces_bold_and_italic_reaches_the_look_and_is_off_unless_the_file_turns_it_on() {
    assert!(!Look::default().force_styles);
    assert!(!Look::of(&FontConfig::default(), &[]).force_styles);
    assert!(Look::of(&FontConfig { force_styles: true, ..FontConfig::default() }, &[]).force_styles);
}
