//! `font.bold_italic`, which of the bold and italic faces of the font a pane draws a program's bold and italic text in: both for a file that says nothing, the four words and the true and
//! false of a switch, a value that is none is `both` with a note and never a refused file, one key under `[font]` when the setting writes it, and the template and the reference that carry
//! the key. What a pane draws for each word is `termfont/bold_italic_tests.rs`.

use super::*;
use crate::config_edit::{Pick, apply};
use crate::font_cells::BoldItalic;

fn of(text: &str) -> BoldItalic {
    Config::parse(&format!("[font]\nbold_italic = {text}\n")).unwrap().font.bold_italic
}

#[test]
fn a_file_that_says_nothing_draws_the_faces_a_program_asks_for() {
    for text in ["", "[font]\nsize = 13\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().font.bold_italic, BoldItalic::Both, "{text:?}");
    }
    assert_eq!(Config::default().font.bold_italic, BoldItalic::Both);
}

#[test]
fn it_is_read_as_a_word_or_as_the_true_and_false_of_a_switch() {
    for (text, want) in [
        ("\"both\"", BoldItalic::Both),
        ("\"bold\"", BoldItalic::Bold),
        ("\"italic\"", BoldItalic::Italic),
        ("\"neither\"", BoldItalic::Neither),
        // `drawn` (his A1163d: the faces made by hand where a family has none, which the switch `force_styles` said).
        ("\"drawn\"", BoldItalic::Drawn),
        ("\" Drawn \"", BoldItalic::Drawn),
        ("\"BOLD\"", BoldItalic::Bold),
        ("\" Italic \"", BoldItalic::Italic),
        ("\"none\"", BoldItalic::Neither),
        ("true", BoldItalic::Both),
        ("false", BoldItalic::Neither),
    ] {
        assert_eq!(of(text), want, "bold_italic = {text}");
    }
    for text in ["\"underline\"", "\"\"", "3", "1.5", "[true]", "{ a = 1 }"] {
        let config = Config::parse(&format!("[font]\nbold_italic = {text}\nsize = 15\n")).unwrap();
        assert_eq!(config.font.bold_italic, BoldItalic::Both, "bold_italic = {text}");
        assert_eq!(config.font.size, 15.0, "the keys beside it are read: bold_italic = {text}");
    }
}

#[test]
fn each_word_says_which_of_the_two_faces_a_pane_may_use() {
    let faces: Vec<(BoldItalic, bool, bool)> = BoldItalic::ALL.iter().map(|how| (*how, how.bold(), how.italic())).collect();
    assert_eq!(
        faces,
        [
            (BoldItalic::Both, true, true),
            (BoldItalic::Bold, true, false),
            (BoldItalic::Italic, false, true),
            (BoldItalic::Neither, false, false),
            // MENDED to the new fact (his A1163d): `drawn` is both faces, made by hand where the family has none.
            (BoldItalic::Drawn, true, true),
        ]
    );
    for how in BoldItalic::ALL {
        assert_eq!(BoldItalic::from_word(how.word()), Some(how), "{} reads back", how.word());
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("bold_italic ") || line.trim_start().starts_with("bold_italic=")).count()
}

#[test]
fn the_setting_writes_one_key_under_font_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[font]\nsize = 15\nthin = \"light\"\n"] {
        let before = Config::parse(start).unwrap();
        for how in [BoldItalic::Bold, BoldItalic::Italic, BoldItalic::Neither, BoldItalic::Drawn] {
            let text = apply(start, &Pick::FontBoldItalic(how).changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            assert_eq!(config.font.bold_italic, how);
            assert_eq!((config.font.size, config.font.thin, config.font.weight), (before.font.size, before.font.thin, before.font.weight), "the font is as it was");
            assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
            let back = apply(&text, &Pick::FontBoldItalic(BoldItalic::Both).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().font.bold_italic, BoldItalic::Both);
            assert_eq!(keys(&back), 1, "the same key is changed in place");
        }
    }
}

#[test]
fn the_template_and_the_reference_name_the_key_and_the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# bold_italic = ")).expect("bold_italic is in the template");
    let table = TEMPLATE.find("[font]").expect("the template has the table");
    assert!(TEMPLATE.find(line).unwrap() > table, "the key is in the [font] table");
    // The line as a person turns it on: the `# ` taken off.
    let font = Config::parse(&format!("[font]\n{}\n", &line[2..])).unwrap().font;
    assert_eq!(font.bold_italic, BoldItalic::Both, "{line}");
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[font]` |")).expect("the [font] row of docs/REFERENCE.md");
    assert!(row.contains("`bold_italic`"), "docs/REFERENCE.md names the key: {row}");
    for how in BoldItalic::ALL {
        assert!(row.contains(&format!("`{}`", how.word())), "and the word {}", how.word());
    }
}
