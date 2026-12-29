//! `font.thin`, the text drawn lighter than its weight: off for a file that says nothing, the words and the true and false that `thicken` reads, a value that is none is `off` with a note and never a
//! refused file, a weight taken down on the scale of the text system and held at its least, the key that Settings no longer writes (the row `Stroke weight` takes it out; his A1163d), and the template and
//! the reference that carry the key.

use super::*;
use crate::config_edit::{Pick, apply};
use crate::font_cells::Thin;

fn thin_of(text: &str) -> Thin {
    Config::parse(&format!("[font]\nthin = {text}\n")).unwrap().font.thin
}

#[test]
fn a_file_that_says_nothing_draws_the_weight_it_says() {
    for text in ["", "[font]\nsize = 13\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().font.thin, Thin::Off, "{text:?}");
    }
    assert_eq!(Config::default().font.thin, Thin::Off);
}

#[test]
fn it_is_read_as_a_word_or_as_the_true_and_false_of_thicken() {
    for (text, want) in [("\"off\"", Thin::Off), ("\"light\"", Thin::Light), ("\"strong\"", Thin::Strong), ("\"LIGHT\"", Thin::Light), ("\" Strong \"", Thin::Strong), ("true", Thin::Light), ("false", Thin::Off)] {
        assert_eq!(thin_of(text), want, "thin = {text}");
    }
    for text in ["\"thin\"", "\"\"", "3", "1.5", "[true]", "{ a = 1 }"] {
        let config = Config::parse(&format!("[font]\nthin = {text}\nsize = 15\n")).unwrap();
        assert_eq!(config.font.thin, Thin::Off, "thin = {text}");
        assert_eq!(config.font.size, 15.0, "the keys beside it are read: thin = {text}");
    }
}

#[test]
fn a_weight_goes_down_on_the_scale_and_is_held_at_the_least_a_weight_may_be() {
    for number in (FONT_WEIGHTS.0..=FONT_WEIGHTS.1).step_by(10) {
        let (weight, _) = FontWeight::from_number(f64::from(number)).unwrap();
        assert_eq!(weight.lighter(0), weight, "{number}: no step is the weight itself");
        for by in [Thin::Light.steps(), Thin::Strong.steps()] {
            let lighter = weight.lighter(by);
            assert_eq!(lighter.number(), number.saturating_sub(by).max(FONT_WEIGHTS.0), "{number} lighter by {by}");
        }
    }
    assert!(Thin::Light.steps() > 0 && Thin::Strong.steps() > Thin::Light.steps() && Thin::Off.steps() == 0, "each word is a step further than the one before");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("thin ") || line.trim_start().starts_with("thin=")).count()
}

// MENDED to the new fact (his A1163d, "the same thing twice"): Settings has no row of `thin` and never writes it; a press of the `Stroke weight` takes it out of a file that has it, with the keys that
// say the same, and nothing else of the file moves.
#[test]
fn the_setting_takes_the_key_out_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[font]\nsize = 15\nthin = \"light\"\nthicken = \"light\"\nweight = \"medium\"\n"] {
        let before = Config::parse(start).unwrap();
        for how in crate::config::StrokeWeight::ALL {
            let text = apply(start, &Pick::StrokeWeight(how).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.font.thin, Thin::Off, "{how:?}");
            assert_eq!(config.font.stroke_weight, Some(how));
            assert_eq!(config.font.size, before.font.size, "the font is as it was");
            assert_eq!(keys(&text), 0, "the key is not written, and is taken out of a file that has it:\n{text}");
        }
    }
}

#[test]
fn the_template_tells_the_key_in_a_comment_and_the_reference_names_it() {
    // MENDED to the new fact (his A1163d): the template has no line of `thin` to turn on, and tells it in the comment of `stroke_weight`.
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("# thin = ")), "the template has no line for the older key");
    assert!(TEMPLATE.lines().any(|line| line.starts_with('#') && line.contains("thicken and thin")), "the template tells the older key in a comment");
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    assert!(reference.contains("`thin`"), "docs/REFERENCE.md names the key");
}
