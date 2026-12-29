//! The width of a cell and the thicker text, as `[font]` says them (`cell_width`, `thicken`): what a file that says nothing gets, the forms a
//! person writes a width in, a word or a type that is none (a note and the usual one, never a refused file), a value outside what a pane may
//! have, and the template and the reference that carry both.

use super::*;
use crate::font_cells::{CellWidth, Thicken};

fn width_of(text: &str) -> CellWidth {
    Config::parse(&format!("[font]\ncell_width = {text}\n")).unwrap().font.cell_width
}

fn thicken_of(text: &str) -> Thicken {
    Config::parse(&format!("[font]\nthicken = {text}\n")).unwrap().font.thicken
}

#[test]
fn a_file_that_says_nothing_has_the_cell_the_panes_always_had_and_no_second_stroke() {
    for text in ["", "[font]\nsize = 13\n", TEMPLATE] {
        let font = Config::parse(text).unwrap().font;
        assert_eq!(font.cell_width, CellWidth::Percent(100.0), "{text:?}");
        assert!(font.cell_width.is_usual(), "{text:?}");
        assert_eq!(font.thicken, Thicken::Off, "{text:?}");
    }
    let font = Config::default().font;
    assert_eq!((font.cell_width, font.thicken), (CellWidth::Percent(100.0), Thicken::Off));
}

#[test]
fn a_width_is_read_in_the_forms_a_person_writes_it_in() {
    for (text, want) in [
        ("\"110%\"", CellWidth::Percent(110.0)),
        ("\"110 %\"", CellWidth::Percent(110.0)),
        ("110", CellWidth::Percent(110.0)),
        ("110.0", CellWidth::Percent(110.0)),
        ("\"92.5%\"", CellWidth::Percent(92.5)),
        ("\"+1pt\"", CellWidth::Points(1.0)),
        ("\"-0.5pt\"", CellWidth::Points(-0.5)),
        ("\"1.5 PT\"", CellWidth::Points(1.5)),
        ("\"2 points\"", CellWidth::Points(2.0)),
        ("\"100%\"", CellWidth::Percent(100.0)),
    ] {
        assert_eq!(width_of(text), want, "cell_width = {text}");
    }
}

#[test]
fn a_width_that_is_none_is_the_usual_one_and_the_rest_of_the_file_is_read() {
    // A ratio is not guessed at (1.1 could be 1.1 per cent or 110), a word is no width, and a list or a table is no value of one.
    for text in ["1.1", "0.9", "\"wide\"", "\"\"", "\"%\"", "true", "[110]", "{ a = 1 }", "nan", "inf", "-inf", "\"nan%\"", "\"inf%\"", "\"1e999pt\""] {
        let config = Config::parse(&format!("[font]\nsize = 15\ncell_width = {text}\nline_height = 1.2\n")).unwrap();
        assert_eq!(config.font.cell_width, CellWidth::Percent(100.0), "cell_width = {text}");
        assert_eq!((config.font.size, config.font.line_height), (15.0, 1.2), "the keys beside it are read: cell_width = {text}");
    }
}

#[test]
fn a_width_outside_what_a_pane_may_have_is_held_in_it() {
    assert_eq!(width_of("\"200%\""), CellWidth::Percent(130.0));
    assert_eq!(width_of("\"131%\""), CellWidth::Percent(130.0));
    assert_eq!(width_of("\"79%\""), CellWidth::Percent(80.0));
    assert_eq!(width_of("\"10%\""), CellWidth::Percent(80.0));
    assert_eq!(width_of("130"), CellWidth::Percent(130.0));
    assert_eq!(width_of("80"), CellWidth::Percent(80.0));
    assert_eq!(width_of("\"+500pt\""), CellWidth::Points(12.0));
    assert_eq!(width_of("\"-500pt\""), CellWidth::Points(-12.0));
    // Whatever it was held to, a cell of it is a cell: it fits whole columns in a pane of 800 points at any size of text.
    for text in ["\"200%\"", "\"10%\"", "\"+500pt\"", "\"-500pt\"", "\"97%\""] {
        let width = width_of(text);
        for size in [6.0f32, 9.0, 13.0, 24.0, 72.0] {
            let advance = size * 0.6;
            for scale in [1.0f32, 2.0, 3.0] {
                let cell = crate::font_cells::cell_box(advance, width, scale).width;
                let columns = crate::font_cells::columns(800.0, cell);
                assert!(cell.is_finite() && cell > 0.0, "{text} at {size} x{scale}: {cell}");
                assert!(columns >= 2, "{text} at {size} x{scale}: {columns}");
                assert!(columns as f32 * cell <= 800.0 + 1e-3 || columns == 2, "{text} at {size} x{scale}: {columns} columns of {cell} are over 800");
            }
        }
    }
}

#[test]
fn the_thicker_text_is_read_as_a_word_or_as_the_true_and_false_of_ghostty() {
    for (text, want) in [
        ("\"off\"", Thicken::Off),
        ("\"light\"", Thicken::Light),
        ("\"strong\"", Thicken::Strong),
        ("\"LIGHT\"", Thicken::Light),
        ("\"Strong\"", Thicken::Strong),
        ("true", Thicken::Light),
        ("false", Thicken::Off),
    ] {
        assert_eq!(thicken_of(text), want, "thicken = {text}");
    }
    for text in ["\"heavy\"", "\"\"", "3", "1.5", "[true]", "{ a = 1 }"] {
        let config = Config::parse(&format!("[font]\nthicken = {text}\nsize = 15\n")).unwrap();
        assert_eq!(config.font.thicken, Thicken::Off, "thicken = {text}");
        assert_eq!(config.font.size, 15.0, "the keys beside it are read: thicken = {text}");
    }
}

#[test]
fn the_template_and_the_reference_name_both_keys_and_the_lines_of_the_template_are_valid_when_they_are_turned_on() {
    // MENDED to the new fact (his A1163d): the template names `stroke_weight` where it named `thicken`; the older key is told in a comment, never as a line to turn on.
    for key in ["cell_width", "stroke_weight"] {
        let line = TEMPLATE.lines().find(|line| line.starts_with(&format!("# {key} = "))).unwrap_or_else(|| panic!("{key} is in the template"));
        // The line as a person turns it on: the `# ` taken off.
        let text = format!("[font]\n{}\n", &line[2..]);
        let font = Config::parse(&text).unwrap().font;
        assert_eq!((font.cell_width, font.thicken), (CellWidth::Percent(100.0), Thicken::Off), "{line}");
    }
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    assert!(reference.contains("`cell_width`") && reference.contains("`stroke_weight`"), "docs/REFERENCE.md names both keys");
}
