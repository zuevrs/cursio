//! The two font rows that change how a glyph sits in its cell, without a window: what each choice writes into `[font]`, read back from a file of
//! someone's own and from the template, with what a person wrote beside it left as it was. (The rows as they are drawn are the window tests of
//! `window_tests/font_cells.rs`.)

use super::*;
use crate::config::{CellWidth, StrokeWeight};
use crate::config_edit::{Change, Setting};

/// A file of someone's own: its comments, and the keys it has besides, must be what they were after any change of ours.
const OWN: &str = "# my own settings\ntheme = \"dark\"  # I like it so\n\n[font]\nsize = 14 # points\nline_height = 1.2\n\n[terminal]\n# history\nscrollback = 5000\n";

#[test]
fn each_row_writes_its_key_into_the_font_table_in_the_words_the_file_reads_back() {
    assert_eq!(
        Pick::FontCellWidth(CellWidth::Percent(110.0)).changes(),
        [Change::Set { table: "font", key: "cell_width", value: Setting::Text("110%".into()) }]
    );
    assert_eq!(
        Pick::FontCellWidth(CellWidth::Points(-1.0)).changes(),
        [Change::Set { table: "font", key: "cell_width", value: Setting::Text("-1pt".into()) }]
    );
    // MENDED to the new fact (his A1163d): the three rows of the weight, thicker text and thinner text are the one row `Stroke weight`: a press writes its word and takes the three older keys out.
    for (how, word) in [(StrokeWeight::Thinner, "thinner"), (StrokeWeight::Normal, "normal"), (StrokeWeight::Thicker, "thicker")] {
        assert_eq!(
            Pick::StrokeWeight(how).changes(),
            [
                Change::Set { table: "font", key: "stroke_weight", value: Setting::Text(word.into()) },
                Change::Unset { table: "font", key: "weight" },
                Change::Unset { table: "font", key: "thicken" },
                Change::Unset { table: "font", key: "thin" },
            ],
            "{word}"
        );
    }
}

#[test]
fn every_share_of_the_stepper_and_every_thickness_is_read_back_as_itself_from_a_file_that_began_as_either() {
    for start in [OWN, config::TEMPLATE, ""] {
        for share in (80..=130).step_by(5) {
            let width = CellWidth::Percent(share as f32);
            let text = crate::config_edit::apply(start, &Pick::FontCellWidth(width).changes()).unwrap();
            let font = Config::parse(&text).unwrap().font;
            assert_eq!(font.cell_width, width, "{share}: {text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("cell_width = ")).count(), 1, "the key is in the file once: {text}");
        }
        for how in StrokeWeight::ALL {
            let text = crate::config_edit::apply(start, &Pick::StrokeWeight(how).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().font.stroke_weight, Some(how), "{text}");
            assert_eq!(text.lines().filter(|line| line.trim_start().starts_with("stroke_weight = ")).count(), 1, "the key is in the file once: {text}");
        }
    }
}

#[test]
fn what_a_person_wrote_of_their_own_is_still_there_after_either_choice_and_the_other_keys_are_as_they_were() {
    let mut text = crate::config_edit::apply(OWN, &Pick::FontCellWidth(CellWidth::Percent(115.0)).changes()).unwrap();
    text = crate::config_edit::apply(&text, &Pick::StrokeWeight(StrokeWeight::Thicker).changes()).unwrap();
    assert!(text.contains("# my own settings") && text.contains("# I like it so") && text.contains("# history") && text.contains("scrollback = 5000"), "{text}");
    let (before, after) = (Config::parse(OWN).unwrap().font, Config::parse(&text).unwrap().font);
    assert_eq!((after.size, after.line_height, after.family.clone()), (before.size, before.line_height, before.family.clone()));
    assert_eq!((after.cell_width, after.stroke_weight), (CellWidth::Percent(115.0), Some(StrokeWeight::Thicker)));
}

#[test]
fn a_width_that_the_file_gives_in_points_is_shown_as_the_share_it_comes_to_and_a_press_writes_a_share() {
    // The page shows the share that a width in points comes to at the size of the text (an advance of six tenths of it), and its arrows move
    // to the next multiple of five of that: the file is written as a share from then on.
    let font = Config::parse("[font]\nsize = 10\ncell_width = \"+0.6pt\"\n").unwrap().font;
    assert_eq!(font.cell_width.approx_percent(font.size).round(), 110.0);
    let none = Config::parse("[font]\nsize = 10\ncell_width = \"+0pt\"\n").unwrap().font;
    assert!(none.cell_width.is_usual());
}
