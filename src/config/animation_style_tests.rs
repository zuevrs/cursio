//! The key `animation_style`: how the panes, the line round the pane in front and the list of tabs move. It is `snappy`, the way they always moved, unless the file says `natural` or `off`; a
//! word that is none of the three is told and not guessed at; a choice of Settings writes the key once; the template and the reference say it. What a window does with it is
//! `workspace/animation_style_window_tests.rs`; the springs are `design/springs_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn the_style_is_snappy_unless_the_file_says_a_word_and_a_word_that_is_none_is_told() {
    assert_eq!(Config::default().animation_style, AnimationStyle::Snappy);
    assert_eq!(Config::parse("").unwrap().animation_style, AnimationStyle::Snappy);
    for style in AnimationStyle::ALL {
        assert_eq!(Config::parse(&format!("animation_style = \"{}\"", style.word())).unwrap().animation_style, style);
    }
    for bad in ["animation_style = \"bouncy\"", "animation_style = true", "animation_style = 2", "animation_style = \"Natural\""] {
        assert!(Config::parse(bad).is_err(), "{bad}: a word that is none of the three is told, not guessed at");
    }
}

#[test]
fn the_three_words_are_each_their_own_and_reduce_motion_is_a_key_of_its_own() {
    let words: std::collections::BTreeSet<&str> = AnimationStyle::ALL.iter().map(|style| style.word()).collect();
    assert_eq!(words.len(), 3);
    let both = Config::parse("animation_style = \"natural\"\nreduce_motion = \"on\"").unwrap();
    assert_eq!((both.animation_style, both.reduce_motion), (AnimationStyle::Natural, ReduceMotion::On), "one does not write the other");
}

#[test]
fn the_template_says_the_key_in_a_comment_that_is_the_default() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# animation_style ")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().animation_style, AnimationStyle::Snappy, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("animation_style ")), "nothing is written until the person chooses");
}

#[test]
fn the_choices_write_the_key_once_and_are_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for style in AnimationStyle::ALL {
            let text = apply(start, &Pick::AnimationStyle(style).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().animation_style, style, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("animation_style = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_has_a_row_with_the_default_and_the_three_words() {
    let row = row_of("animation_style");
    for word in ["\"snappy\"", "\"natural\"", "\"off\"", "reduce_motion"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
