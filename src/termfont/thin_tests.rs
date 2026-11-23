//! `font.thin` in what a pane is drawn at (`Look::of`): the weight the file says and `thin` lighter than that, never under the least a weight may be, and the very weight the file says at `off`.

use super::*;
use crate::config::{FONT_WEIGHTS, FontConfig, FontWeight, Thin};

fn weights() -> impl Iterator<Item = FontWeight> {
    (FONT_WEIGHTS.0..=FONT_WEIGHTS.1).step_by(10).map(|number| FontWeight::from_number(f64::from(number)).expect("a number of the range is a weight").0)
}

fn drawn_in(weight: FontWeight, thin: Thin) -> FontWeight {
    Look::of(&FontConfig { weight, thin, ..FontConfig::default() }, &[]).weight
}

#[test]
fn off_draws_the_weight_the_file_says_for_every_weight_a_file_may_say() {
    for weight in weights() {
        assert_eq!(drawn_in(weight, Thin::Off), weight, "{weight:?}");
    }
    assert_eq!(Look::of(&FontConfig::default(), &[]).weight, FontConfig::default().weight, "a file that says nothing has the weight it always had");
}

#[test]
fn light_and_strong_draw_lighter_and_strong_the_lighter_of_the_two_but_never_under_the_least() {
    for weight in weights() {
        let (off, light, strong) = (drawn_in(weight, Thin::Off).number(), drawn_in(weight, Thin::Light).number(), drawn_in(weight, Thin::Strong).number());
        assert!(strong <= light && light <= off, "{weight:?}: {off} {light} {strong}");
        assert!(strong >= FONT_WEIGHTS.0, "{weight:?}: no weight is lighter than the lightest one: {strong}");
        // Where there is room under the weight each step is a step: only the lightest two are held at the least.
        if off >= FONT_WEIGHTS.0 + 200 {
            assert!(strong < light && light < off, "{weight:?}: {off} {light} {strong}");
        }
    }
}

#[test]
fn the_word_weights_go_down_one_word_at_a_step() {
    assert_eq!(drawn_in(FontWeight::Regular, Thin::Light), FontWeight::Light, "regular text, drawn thinner, is the light weight of the family");
    assert_eq!(drawn_in(FontWeight::Medium, Thin::Light), FontWeight::Regular);
    assert_eq!(drawn_in(FontWeight::Medium, Thin::Strong), FontWeight::Light);
}

#[test]
fn nothing_else_of_the_look_moves() {
    let plain = FontConfig::default();
    let (off, thin) = (Look::of(&plain, &[]), Look::of(&FontConfig { thin: Thin::Strong, ..plain.clone() }, &[]));
    assert_eq!((off.line_height, off.ligatures, off.cell_width, off.thicken, &off.fallbacks), (thin.line_height, thin.ligatures, thin.cell_width, thin.thicken, &thin.fallbacks));
}
