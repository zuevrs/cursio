//! What the word `stroke_weight` of the settings does to a pane, asked of the terminal's own face: the word draws the pane as the older keys that it stands for drew it. The word and the file are
//! the engine's (`config`); what a pane is drawn with is the window's (`termfont`).

use crate::config::{Config, FontConfig};

fn font(text: &str) -> FontConfig {
    Config::parse(&format!("[font]\n{text}\n")).unwrap().font
}

// The terminal's drawing is a part of the window, so a build without it has no pane to compare.
#[cfg(feature = "gui")]
#[test]
fn a_pane_is_drawn_by_the_word_as_it_was_by_the_older_key_that_the_word_stands_for() {
    let look = |text: &str| crate::termfont::Look::of(&font(text), &[]);
    // Thinner is the lighter face that `thin = "light"` drew, Thicker is the second stroke of `thicken = "light"`, and Normal is neither.
    assert_eq!(look("stroke_weight = \"thinner\""), look("thin = \"light\""));
    assert_eq!(look("stroke_weight = \"thicker\""), look("thicken = \"light\""));
    assert_eq!(look("stroke_weight = \"normal\""), look(""));
    assert_ne!(look("stroke_weight = \"thinner\""), look(""));
    assert_ne!(look("stroke_weight = \"thicker\""), look(""));
}
