//! The width of a cell and the thicker text in what comes from Ghostty: `adjust-cell-width` (a share added, or pixels added, which Cursio
//! takes as points) and `font-thicken`, brought as `font.cell_width` and `font.stroke_weight` (the word Thicker), written by the same picks as the Settings window,
//! and said, with a reason, where a value is not one that Cursio draws.

use super::*;
use crate::config::{CellWidth, Config, Thicken};

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

fn skipped(imported: &Imported) -> Vec<String> {
    imported.skipped.iter().map(|one| one.what.clone()).collect()
}

#[test]
fn a_share_that_ghostty_adds_to_the_cell_comes_as_that_share_of_the_font_width() {
    for (said, want) in [("10%", 110.0), ("-10%", 90.0), ("+5%", 105.0), ("0.5%", 100.5), ("25%", 125.0), ("30 %", 130.0)] {
        let imported = ghostty(&format!("adjust-cell-width = {said}\n"));
        assert_eq!(imported.cell_width, Some(CellWidth::Percent(want)), "{said}");
        assert!(skipped(&imported).is_empty(), "{said}: {:?}", imported.skipped);
        assert!(!imported.is_empty(), "{said}: a width is something that came");
        assert!(imported.comes().iter().any(|(label, _)| *label == "Cell width"), "{said}: {:?}", imported.comes());
    }
}

#[test]
fn a_width_that_changes_nothing_brings_nothing() {
    for said in ["0%", "0", "-0", "+0%", "0.0"] {
        let imported = ghostty(&format!("adjust-cell-width = {said}\n"));
        assert_eq!(imported.cell_width, None, "{said}");
        assert!(imported.is_empty(), "{said}: nothing came");
    }
}

#[test]
fn pixels_come_as_points_and_the_note_says_so() {
    for (said, want) in [("2", 2.0), ("-1", -1.0), ("1.5", 1.5)] {
        let imported = ghostty(&format!("adjust-cell-width = {said}\n"));
        assert_eq!(imported.cell_width, Some(CellWidth::Points(want)), "{said}");
        let note = imported.notes.iter().find(|note| note.contains("pixels")).unwrap_or_else(|| panic!("{said}: {:?}", imported.notes));
        assert!(note.contains("points"), "{note}");
    }
}

#[test]
fn a_width_outside_what_cursio_draws_is_held_to_it_and_said() {
    let wide = ghostty("adjust-cell-width = 80%\n");
    assert_eq!(wide.cell_width, Some(CellWidth::Percent(130.0)));
    assert!(wide.notes.iter().any(|note| note.contains("80 to 130 per cent") && note.contains("130%")), "{:?}", wide.notes);
    let narrow = ghostty("adjust-cell-width = -60%\n");
    assert_eq!(narrow.cell_width, Some(CellWidth::Percent(80.0)));
    assert!(narrow.notes.iter().any(|note| note.contains("80%")), "{:?}", narrow.notes);
    let far = ghostty("adjust-cell-width = 400\n");
    assert_eq!(far.cell_width, Some(CellWidth::Points(12.0)));
}

#[test]
fn a_width_that_is_no_width_is_skipped_with_its_reason_and_nothing_else_is_lost() {
    for said in ["wide", "10px", "%", "nan", "inf%", "1e999", "--5%"] {
        let imported = ghostty(&format!("font-size = 13\nadjust-cell-width = {said}\nfont-thicken = true\n"));
        assert_eq!(imported.cell_width, None, "{said}");
        assert!(skipped(&imported).iter().any(|what| what.starts_with("cell width")), "{said}: {:?}", imported.skipped);
        assert_eq!(imported.font_size, Some(13.0), "{said}: the keys beside it come");
        assert_eq!(imported.thicken, Some(Thicken::Light), "{said}");
    }
}

#[test]
fn thicker_text_comes_as_the_word_thicker_and_needs_no_note_since_the_row_has_no_second_strength() {
    // MENDED to the new fact (his A1163d): Settings has one row of how thick the strokes are, Thinner, Normal and Thicker, so the thicker text of the other terminal is the word Thicker and there is no
    // stronger one to tell of in a note.
    let on = ghostty("font-thicken = true\n");
    assert_eq!(on.thicken, Some(Thicken::Light));
    assert!(on.notes.is_empty(), "{:?}", on.notes);
    assert!(!on.is_empty());
    assert!(on.comes().contains(&("Stroke weight", "thicker".to_string())), "{:?}", on.comes());
    assert_eq!(ghostty("font-thicken = TRUE\n").thicken, Some(Thicken::Light));
    for said in ["false", "no", "", "maybe"] {
        let off = ghostty(&format!("font-thicken = {said}\n"));
        assert_eq!(off.thicken, None, "{said:?}");
        assert!(off.is_empty(), "{said:?}");
        assert!(off.notes.is_empty(), "{said:?}: {:?}", off.notes);
    }
}

#[test]
fn both_are_written_by_the_picks_of_the_settings_window_and_read_back() {
    let imported = ghostty("adjust-cell-width = 10%\nfont-thicken = true\nfont-size = 14\n").finish();
    let written = plan(&imported);
    let text = config_edit::apply("", &written.changes).unwrap();
    let font = Config::parse(&text).unwrap().font;
    assert_eq!(font.cell_width, CellWidth::Percent(110.0), "{text}");
    assert_eq!(font.stroke(), crate::config::StrokeWeight::Thicker, "{text}");
    assert_eq!(font.size, 14.0, "{text}");
    assert!(text.contains("cell_width = \"110%\"") && text.contains("stroke_weight = \"thicker\"") && !text.contains("thicken"), "{text}");
    // Pixels are written as points, the way the file says a width in points.
    let points = ghostty("adjust-cell-width = 2\n").finish();
    let text = config_edit::apply("", &plan(&points).changes).unwrap();
    assert!(text.contains("cell_width = \"+2pt\""), "{text}");
    assert_eq!(Config::parse(&text).unwrap().font.cell_width, CellWidth::Points(2.0));
    // The report and the JSON of `cursio import` say both.
    let report = report(&imported, Path::new("/tmp/x/config"));
    assert!(report.contains("Cell width") && report.contains("110%") && report.contains("Stroke weight") && report.contains("thicker"), "{report}");
    let value = json_of(&imported, Path::new("/tmp/x/config"));
    assert_eq!(value["font"]["cell_width"], "110%");
    assert_eq!(value["font"]["thicken"], "light");
    let none = json_of(&ghostty("font-size = 12\n").finish(), Path::new("/tmp/x/config"));
    assert!(none["font"]["cell_width"].is_null() && none["font"]["thicken"].is_null(), "{none}");
}

#[test]
fn the_other_terminals_say_nothing_of_either() {
    // Alacritty and WezTerm have no key that this reads; a file that names a setting of the same words in their own tongue is not Ghostty's.
    let alacritty = alacritty::parse_toml("[font]\nsize = 12\n", &|_| None);
    assert_eq!((alacritty.cell_width, alacritty.thicken), (None, None));
    let wezterm = wezterm::parse("return { font_size = 12 }");
    assert_eq!((wezterm.cell_width, wezterm.thicken), (None, None));
}
