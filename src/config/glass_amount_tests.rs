//! `glass_amount`: nothing unless the file says a whole number of steps, a number outside the steps is read as the nearest end of them, a word or a fraction is a mistake of the file, one key at the
//! top of the file when the setting writes it, and documented in the reference and in the template with the same default.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_nothing_unless_the_file_says_a_number() {
    assert_eq!(Config::default().glass_amount, GlassAmount(0));
    assert_eq!(Config::parse("").unwrap().glass_amount, GlassAmount(0));
    for steps in GlassAmount::LEAST..=GlassAmount::MOST {
        assert_eq!(Config::parse(&format!("glass_amount = {steps}\n")).unwrap().glass_amount, GlassAmount(steps));
    }
    // The style is the other key's: asking for an amount does not choose one.
    assert_eq!(Config::parse("glass_amount = 2\n").unwrap().interface_style, Config::parse("").unwrap().interface_style);
}

#[test]
fn a_number_outside_the_steps_is_the_nearest_end_and_a_word_or_a_fraction_is_a_mistake_of_the_file() {
    assert_eq!(Config::parse("glass_amount = 9\n").unwrap().glass_amount, GlassAmount(GlassAmount::MOST));
    assert_eq!(Config::parse("glass_amount = -100\n").unwrap().glass_amount, GlassAmount(GlassAmount::LEAST));
    for text in ["glass_amount = \"more\"", "glass_amount = 1.5", "glass_amount = true", "glass_amount = \"2\""] {
        assert!(Config::parse(text).is_err(), "{text}");
    }
}

#[test]
fn the_steps_of_the_stepper_go_one_at_a_time_and_stop_at_the_ends() {
    let mut at = GlassAmount(GlassAmount::LEAST);
    assert_eq!(at.stepped(false), at, "nothing is under the least");
    for steps in GlassAmount::LEAST + 1..=GlassAmount::MOST {
        at = at.stepped(true);
        assert_eq!(at, GlassAmount(steps));
    }
    assert_eq!(at.stepped(true), at, "nothing is over the most");
    assert_eq!(GlassAmount(0).shown(), "0", "no step is a plain zero");
    assert!(GlassAmount(1).shown().starts_with('+') && GlassAmount(-1).shown().starts_with('-'), "a step says which way it goes");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("glass_amount")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ndensity = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        for steps in [-4, -1, 1, 4] {
            let text = apply(start, &Pick::GlassAmount(steps).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.glass_amount, GlassAmount(steps));
            assert_eq!(config.interface_style, before.interface_style, "the style is the other key's");
            assert_eq!(config.density, before.density, "the rows are as they were");
            assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
            assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
            let back = apply(&text, &Pick::GlassAmount(0).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().glass_amount, GlassAmount(0));
            assert_eq!(keys(&back), 1, "the same key is changed in place");
        }
        let past = apply(start, &Pick::GlassAmount(40).changes()).unwrap();
        assert_eq!(Config::parse(&past).unwrap().glass_amount, GlassAmount(GlassAmount::MOST), "a number past the end is written as the end that it is read as");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `glass_amount` | `0` |"), "docs/REFERENCE.md has a row for glass_amount with its default");
    assert!(TEMPLATE.contains("# glass_amount = 0"), "the template has the key, commented out, with today's number");
}
