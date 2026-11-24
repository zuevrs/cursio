//! `terminal.resize_anchors_bottom`, `resize_slides_rows` and `resize_rewrap`, what a pane does while its size is dragged: the last line anchored and the text dissolved for a file that says
//! nothing, the lines left to jump, the two switches read as a plain true or false, the three words of the choice and the true and false of a switch for it, a value that is none is the
//! default with a note and never a refused file, one key under `[terminal]` for each when the setting writes it, and the template and the reference that carry the keys. What a pane does
//! with each is `view/resize_glide_tests.rs` and `view/resize_window_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};
use crate::resize_look::{ResizeLook, ResizeRewrap};

fn rewrap_of(text: &str) -> ResizeRewrap {
    Config::parse(&format!("[terminal]\nresize_rewrap = {text}\n")).unwrap().terminal.resize_rewrap
}

#[test]
fn a_file_that_says_nothing_anchors_the_bottom_dissolves_a_re_wrap_and_lets_the_rows_jump() {
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        let terminal = Config::parse(text).unwrap().terminal;
        assert_eq!((terminal.resize_anchors_bottom, terminal.resize_slides_rows, terminal.resize_rewrap), (true, false, ResizeRewrap::CrossFade), "{text:?}");
    }
    let usual = Config::default().terminal;
    assert_eq!(ResizeLook::of(&usual), ResizeLook { anchors: true, slides: false, rewrap: ResizeRewrap::CrossFade });
    assert_eq!(ResizeLook::default(), ResizeLook::OFF, "a pane that was never told anything smooths nothing");
    assert!(!ResizeLook::OFF.any());
}

#[test]
fn the_two_switches_are_read_as_true_and_false_and_the_keys_beside_them_are_read() {
    let on = Config::parse("[terminal]\nresize_slides_rows = true\nresize_anchors_bottom = false\nscrollback = 500\n").unwrap().terminal;
    assert!(on.resize_slides_rows && !on.resize_anchors_bottom && on.scrollback == 500);
    let look = ResizeLook::of(&on);
    assert_eq!((look.anchors, look.slides, look.any()), (false, true, true));
}

#[test]
fn the_choice_is_read_as_a_word_or_as_the_true_and_false_of_a_switch() {
    for (text, want) in [
        ("\"off\"", ResizeRewrap::Off),
        ("\"cross-fade\"", ResizeRewrap::CrossFade),
        ("\"Cross-Fade\"", ResizeRewrap::CrossFade),
        ("\"crossfade\"", ResizeRewrap::CrossFade),
        ("\"cross_fade\"", ResizeRewrap::CrossFade),
        ("\" off \"", ResizeRewrap::Off),
        ("true", ResizeRewrap::CrossFade),
        ("false", ResizeRewrap::Off),
    ] {
        assert_eq!(rewrap_of(text), want, "resize_rewrap = {text}");
    }
    for text in ["\"glide\"", "\"\"", "3", "1.5", "[true]", "{ a = 1 }"] {
        let config = Config::parse(&format!("[terminal]\nresize_rewrap = {text}\nscrollback = 500\n")).unwrap();
        assert_eq!(config.terminal.resize_rewrap, ResizeRewrap::CrossFade, "resize_rewrap = {text}");
        assert_eq!(config.terminal.scrollback, 500, "the keys beside it are read: resize_rewrap = {text}");
    }
    for how in ResizeRewrap::ALL {
        assert_eq!(ResizeRewrap::from_word(how.word()), Some(how), "{} reads back", how.word());
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(&format!("{key} ")) || line.trim_start().starts_with(&format!("{key}="))).count()
}

#[test]
fn each_setting_writes_one_key_under_terminal_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 500\nsmooth_scroll = true\n"] {
        let before = Config::parse(start).unwrap();
        let cases = [
            (Pick::ResizeAnchorsBottom(false), "resize_anchors_bottom", Pick::ResizeAnchorsBottom(true)),
            (Pick::ResizeSlidesRows(true), "resize_slides_rows", Pick::ResizeSlidesRows(false)),
            (Pick::ResizeRewrap(ResizeRewrap::Off), "resize_rewrap", Pick::ResizeRewrap(ResizeRewrap::CrossFade)),
        ];
        for (pick, key, back) in cases {
            let text = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(
                (config.terminal.scrollback, config.terminal.smooth_scroll, config.terminal.recent_paths),
                (before.terminal.scrollback, before.terminal.smooth_scroll, before.terminal.recent_paths),
                "the terminal is as it was"
            );
            assert_eq!(keys(&text, key), 1, "one key is written, never two:\n{text}");
            let restored = apply(&text, &back.changes()).unwrap();
            assert_eq!(keys(&restored, key), 1, "the same key is changed in place");
            assert_eq!(ResizeLook::of(&Config::parse(&restored).unwrap().terminal), ResizeLook::of(&before.terminal), "and the way back is the way it was");
        }
        let all = apply(start, &Pick::ResizeRewrap(ResizeRewrap::CrossFade).changes()).unwrap();
        assert!(all.contains("resize_rewrap = \"cross-fade\""), "both words are written, the default too:\n{all}");
    }
}

#[test]
fn the_template_and_the_reference_name_the_keys_and_the_lines_of_the_template_are_valid_when_turned_on() {
    let table = TEMPLATE.find("[terminal]").expect("the template has the table");
    for key in ["resize_anchors_bottom", "resize_slides_rows", "resize_rewrap"] {
        let line = TEMPLATE.lines().find(|line| line.starts_with(&format!("# {key} = "))).unwrap_or_else(|| panic!("{key} is in the template"));
        assert!(TEMPLATE.find(line).unwrap() > table, "{key} is in the [terminal] table");
        // The line as a person turns it on: the `# ` taken off.
        assert!(Config::parse(&format!("[terminal]\n{}\n", &line[2..])).is_ok(), "{line}");
    }
    let reference = include_str!("../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    for key in ["resize_anchors_bottom", "resize_slides_rows", "resize_rewrap"] {
        assert!(row.contains(&format!("`{key}`")), "docs/REFERENCE.md names {key}");
    }
    // The words of the choice, as the file has them in quotes, in the paragraph that says what the choice is.
    let said = &row[row.find("`resize_rewrap` is").expect("the reference says what the choice is")..];
    for how in ResizeRewrap::ALL {
        assert!(said.contains(&format!("\"{}\"", how.word())), "and the word {}", how.word());
    }
}
