//! `font.thin`, the text drawn lighter than its weight: off for a file that says nothing, the words and the true and false that `thicken` reads, a value that is none is `off` with a note and never a
//! refused file, one key under `[font]` when the setting writes it, a weight taken down on the scale of the text system and held at its least, and the template and the reference that carry the key.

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

#[test]
fn the_setting_writes_one_key_under_font_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[font]\nsize = 15\nthicken = \"light\"\n"] {
        let before = Config::parse(start).unwrap();
        for how in [Thin::Light, Thin::Strong] {
            let text = apply(start, &Pick::FontThin(how).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.font.thin, how);
            assert_eq!((config.font.size, config.font.thicken, config.font.weight), (before.font.size, before.font.thicken, before.font.weight), "the font is as it was");
            assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
            let back = apply(&text, &Pick::FontThin(Thin::Off).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().font.thin, Thin::Off);
            assert_eq!(keys(&back), 1, "the same key is changed in place");
        }
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_and_the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# thin = ")).expect("thin is in the template");
    // The line as a person turns it on: the `# ` taken off.
    let font = Config::parse(&format!("[font]\n{}\n", &line[2..])).unwrap().font;
    assert_eq!(font.thin, Thin::Off, "{line}");
    let reference = include_str!("../../docs/REFERENCE.md");
    assert!(reference.contains("`thin`"), "docs/REFERENCE.md names the key");
}
