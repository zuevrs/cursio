//! The palette's commands for the look of the terminal, that Rex Beta's palette sets by words where ours opened Settings (b5130 to b5141): the cursor's shape, the line round the pane in front,
//! the colours of a selection, the family and the size of the font, the spacing of its characters. Each is a list or a typed question that hands on the pick that the control of the same setting
//! on its page of Settings makes (`WorkspaceEvent::Setting`), so there is one door for each fact and no second store. Nothing here pins a word of the window: the rows are found by the command's
//! own title and the values are told apart by the pick each makes.

use super::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, settle, type_words, window_says};
use super::terminal_look::{colour_for, family_values, font_size_for, selection_said, size_words, spacing_for, spacing_words, SelectionPart};
use super::*;
use crate::config::{CellWidth, ColourSetting, CursorShapeSetting, FocusBorderStrength};
use crate::palette::Command;
use crate::selection_look::{self, Keys};
use gpui_kit::TestAppContext;

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

/// The command, and its page or question open.
fn run(cx: &mut TestAppContext, o: &Opened, command: Command) -> String {
    find_command(cx, o, command);
    press(cx, o, "enter");
    palette_says(cx, o)
}

// ---- b5133: the shape of the cursor ----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_cursor_style_list_lights_the_shape_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\ncursor_shape = \"bar\"\n");
    let said = run(cx, &o, Command::ChangeCursorStyle);
    assert!(said.starts_with("palette: values"), "the page of the values, and not Settings: {said}");
    assert!(said.contains("5 results"), "the five shapes of the row `Shape`: {said}");
    assert!(lit(&said).contains("CursorShape(Bar), in use"), "the shape in use is the one that is lit: {said}");
    press(cx, &o, "down");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::CursorShape(CursorShapeSetting::Underline)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
    let text = crate::config_edit::apply("", &Pick::CursorShape(CursorShapeSetting::Underline).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().terminal.cursor_shape, CursorShapeSetting::Underline, "what the pick writes is read back as the shape that was picked");
}

#[gpui_kit::test]
fn a_word_for_a_shape_finds_it_in_the_list(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeCursorStyle);
    type_words(cx, &o, "beam");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n"), "{said}");
    assert!(lit(&said).contains("CursorShape(Bar)"), "{said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::CursorShape(CursorShapeSetting::Bar)]);
}

// ---- b5130: the line round the pane in front -------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_strength_list_lights_the_strength_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "focus_border_strength = \"thin\"\n");
    let said = run(cx, &o, Command::ChangeActivePaneHighlightStrength);
    assert!(said.starts_with("palette: values"), "the page of the values: {said}");
    assert!(said.contains("3 results"), "the three words of the row `Strength of the line`: {said}");
    assert!(lit(&said).contains("FocusBorderStrength(Thin), in use"), "{said}");
    press(cx, &o, "down");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FocusBorderStrength(FocusBorderStrength::Normal)]);
    assert!(!list_is_open(cx, &o));
    let text = crate::config_edit::apply("", &Pick::FocusBorderStrength(FocusBorderStrength::Strong).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().focus_border_strength, FocusBorderStrength::Strong, "what the pick writes is read back");
}

#[gpui_kit::test]
fn a_word_for_a_strength_finds_it(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeActivePaneHighlightStrength);
    type_words(cx, &o, "thick");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n"), "{said}");
    assert!(lit(&said).contains("FocusBorderStrength(Strong)"), "{said}");
}

#[gpui_kit::test]
fn the_opacity_list_has_the_ten_tenths_and_lights_the_one_nearest_to_what_the_file_says(cx: &mut TestAppContext) {
    // A number of the range that is on no tenth: the row of Settings steps from the tenth nearest to it, and so does this list.
    let o = open(cx, "focus_border_opacity = 0.74\n");
    let said = run(cx, &o, Command::ChangeActivePaneHighlightOpacity);
    assert!(said.starts_with("palette: values"), "{said}");
    assert!(said.contains("10 results"), "every tenth from ten to a hundred percent: {said}");
    assert!(lit(&said).contains("FocusBorderOpacity(0.7), in use"), "{said}");
    press(cx, &o, "up");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FocusBorderOpacity(0.8)], "the row above is a tenth more of the colour");
    assert!(!list_is_open(cx, &o));
    let text = crate::config_edit::apply("", &Pick::FocusBorderOpacity(0.8).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().focus_border_opacity, 0.8, "what the pick writes is read back");
}

#[gpui_kit::test]
fn a_number_finds_its_tenth_in_the_opacity_list(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeActivePaneHighlightOpacity);
    type_words(cx, &o, "40");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n"), "{said}");
    assert!(lit(&said).contains("FocusBorderOpacity(0.4)"), "{said}");
}

/// What the window says once a strength is picked, in a window whose file says `config`.
fn said_after_a_strength(cx: &mut TestAppContext, config: &str) -> String {
    let o = open(cx, config);
    run(cx, &o, Command::ChangeActivePaneHighlightStrength);
    press(cx, &o, "down");
    press(cx, &o, "enter");
    window_says(cx, &o).expect("the window says what it did")
}

#[gpui_kit::test]
fn a_pick_while_the_line_is_off_is_written_and_says_that_it_will_not_show(cx: &mut TestAppContext) {
    let on = said_after_a_strength(cx, "");
    let off = said_after_a_strength(cx, "focus_border = false\n");
    assert!(off.starts_with(&on) && off.len() > on.len(), "the same words, and one more that tells why nothing changes on the panes: {on:?} then {off:?}");
}

// ---- b5132: the colours of a selection -------------------------------------------------------------------------------------------------------

#[test]
fn a_colour_is_a_hex_text_or_nothing_for_the_looks_own_and_anything_else_is_refused() {
    assert_eq!(colour_for(""), Ok(None));
    assert_eq!(colour_for("   "), Ok(None));
    assert_eq!(colour_for("#264f78"), Ok(Some(ColourSetting([0x26, 0x4f, 0x78]))));
    assert_eq!(colour_for(" 264F78 "), Ok(Some(ColourSetting([0x26, 0x4f, 0x78]))), "the page's own reading: no #, any case");
    assert_eq!(colour_for("#fff"), Ok(Some(ColourSetting([255, 255, 255]))));
    for typed in ["blue", "#12", "#gggggg", "26 4f 78", "#264f78 and more"] {
        assert!(colour_for(typed).is_err(), "{typed:?}");
    }
}

#[test]
fn what_a_colour_came_to_is_said_with_the_pages_own_sentence_where_it_is_left_out() {
    let colour = Some(ColourSetting([0x26, 0x4f, 0x78]));
    for part in [SelectionPart::Background, SelectionPart::Foreground] {
        let said = selection_said(part, colour, None);
        assert!(said.contains("#264f78"), "the colour is told: {said}");
        let own = selection_said(part, None, None);
        assert!(!own.contains('#'), "nothing typed is the look's own, and no colour is told: {own}");
    }
    let left = crate::selection_look::LeftOut { read: 1.2, least: 1.5, against: crate::selection_look::Against::Pane };
    let said = selection_said(SelectionPart::Background, colour, Some(left));
    assert!(said.ends_with(&left.words()), "the sentence that stands under the field on the page: {said}");
}

#[gpui_kit::test]
fn the_background_question_has_the_colour_in_use_in_its_line_and_return_hands_on_the_pick_of_the_pages_use_button(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\nselection_bg = \"#102030\"\n");
    let said = run(cx, &o, Command::ChangeSelectionBackground);
    assert!(said.starts_with("palette: question"), "the list became the question: {said}");
    assert!(said.contains("query \"#102030\""), "the line holds the colour in use: {said}");
    type_words(cx, &o, "#264f78");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SelectionBg(Some(ColourSetting([0x26, 0x4f, 0x78])))]);
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("#264f78")), "the window says what it did");
    let text = crate::config_edit::apply("", &Pick::SelectionBg(Some(ColourSetting([0x26, 0x4f, 0x78]))).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().terminal.selection_bg, Some(ColourSetting([0x26, 0x4f, 0x78])), "what the pick writes is read back");
}

#[gpui_kit::test]
fn the_foreground_question_writes_the_colour_of_the_text_and_not_the_fill(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let said = run(cx, &o, Command::ChangeSelectionForeground);
    assert!(said.starts_with("palette: question") && said.contains("query \"\""), "nothing in the line where the look's own is used: {said}");
    type_words(cx, &o, "#ffffff");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SelectionFg(Some(ColourSetting([255, 255, 255])))]);
}

#[gpui_kit::test]
fn nothing_typed_gives_the_colour_back_to_the_look(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\nselection_bg = \"#102030\"\nselection_fg = \"#ffffff\"\n");
    run(cx, &o, Command::ChangeSelectionBackground);
    press(cx, &o, "backspace");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SelectionBg(None)], "the key comes out of the file as the page's Reset takes it");
    o.heard.borrow_mut().clear();
    run(cx, &o, Command::ChangeSelectionForeground);
    press(cx, &o, "backspace");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SelectionFg(None)]);
}

#[gpui_kit::test]
fn a_text_that_is_no_colour_is_asked_again_with_what_was_typed_and_writes_nothing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeSelectionBackground);
    type_words(cx, &o, "blue");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("query \"blue\""), "asked again, with what was typed: {said}");
    type_words(cx, &o, "#fff");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SelectionBg(Some(ColourSetting([255, 255, 255])))], "and it can be mended and sent");
}

#[gpui_kit::test]
fn a_fill_that_cannot_be_told_from_the_pane_is_written_and_the_notice_says_what_the_page_says_under_its_field(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let ground = cx.update(|cx| o.view.read(cx).theme.term.bg);
    let hex = format!("#{:02x}{:02x}{:02x}", ground.r, ground.g, ground.b);
    run(cx, &o, Command::ChangeSelectionBackground);
    type_words(cx, &o, &hex);
    press(cx, &o, "enter");
    assert_eq!(o.heard.borrow().len(), 1, "the colour is written as the page writes it, and not used where it would not read: {:?}", o.heard.borrow());
    let colour = ColourSetting::from_text(&hex).unwrap();
    let terminal = crate::config::TerminalConfig { selection_bg: Some(colour), ..Default::default() };
    let verdict = cx.update(|cx| selection_look::verdict(&Keys::of(&terminal), &o.view.read(cx).theme.term));
    let left = verdict.fill_left_out.expect("a fill that is the colour of the pane is left out");
    let said = window_says(cx, &o).expect("the window says what it did");
    assert!(said.ends_with(&left.words()), "{said}");
}

// ---- b5139: the size of the text typed -------------------------------------------------------------------------------------------------------

#[test]
fn a_size_is_a_number_of_points_in_the_range_of_the_stepper() {
    for (typed, want) in [("14", 14.0), ("13.5", 13.5), (" 14 ", 14.0), ("14pt", 14.0), ("14 pt", 14.0), ("14 points", 14.0), ("14px", 14.0), ("13.54", 13.5), ("13.56", 13.6), ("9", 9.0), ("32", 32.0), ("8.96", 9.0)] {
        assert_eq!(font_size_for(typed), Ok(want), "{typed:?}");
    }
    assert_eq!((crate::settings_ui::TEXT_SIZES.0, crate::settings_ui::TEXT_SIZES.1), (9.0, 32.0), "the range of the stepper: if it moves, so does the question");
    assert_eq!((size_words(14.0), size_words(13.5)), ("14".to_string(), "13.5".to_string()));
}

#[test]
fn what_is_no_size_or_is_out_of_the_range_is_refused_with_a_reason() {
    for typed in ["", "   ", "pt", "big", "1 4", "14%", "nan", "inf", "-inf", "1e999", "14em"] {
        assert!(font_size_for(typed).is_err(), "{typed:?}");
    }
    for typed in ["8", "8.9", "32.1", "33", "100", "-14", "0", "1e3"] {
        assert!(font_size_for(typed).is_err(), "{typed:?} is out of the range");
    }
    for typed in ["x".repeat(3000), "7".repeat(3000) + "z"] {
        let why = font_size_for(&typed).unwrap_err();
        assert!(why.chars().count() < 80, "a long line is not told back whole: {} chars", why.chars().count());
    }
}

#[test]
fn every_size_the_stepper_offers_is_a_number_that_makes_it_again_and_is_written_and_read_back() {
    let (least, most) = crate::settings_ui::TEXT_SIZES;
    let mut size = least;
    while size <= most {
        let back = font_size_for(&size_words(size)).unwrap();
        assert_eq!(back, size, "{size}");
        let text = crate::config_edit::apply("", &Pick::FontSize(back).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().font.size, size, "{size} in {text}");
        size += 0.5;
    }
}

#[gpui_kit::test]
fn the_size_question_has_the_size_in_use_in_its_line_and_the_window_and_the_file_follow_the_answer(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let now = cx.update(|cx| o.view.read(cx).font_size);
    let said = run(cx, &o, Command::ChangeFontSize);
    assert!(said.starts_with("palette: question"), "{said}");
    assert!(said.contains(&format!("query \"{}\"", size_words(now))), "the line holds the size in use: {said}");
    type_words(cx, &o, "15.5pt");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontSize(15.5)], "the pick that the page's stepper makes");
    assert_eq!(cx.update(|cx| o.view.read(cx).font_size), 15.5, "the window that was zoomed away from the default follows at once, as Actual size does");
    assert!(!list_is_open(cx, &o));
    assert!(window_says(cx, &o).is_some_and(|said| said.contains("15.5")), "the window says what it did");
}

#[gpui_kit::test]
fn a_size_out_of_the_range_is_asked_again_and_escape_leaves_without_writing(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let now = cx.update(|cx| o.view.read(cx).font_size);
    run(cx, &o, Command::ChangeFontSize);
    type_words(cx, &o, "40");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("query \"40\""), "asked again with what was typed: {said}");
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty() && cx.update(|cx| o.view.read(cx).font_size) == now, "and nothing was written or changed");
}

// ---- b5141: how far apart the characters are -------------------------------------------------------------------------------------------------

#[test]
fn a_spacing_is_the_percentage_the_page_shows_or_a_move_or_points_and_nothing_moved_is_the_fonts_own() {
    for (typed, want) in [
        // The share that the row `Cell width` shows, taken as it is told.
        ("110%", CellWidth::Percent(110.0)),
        (" 95 % ", CellWidth::Percent(95.0)),
        ("107.6%", CellWidth::Percent(108.0)),
        ("80%", CellWidth::Percent(80.0)),
        ("130%", CellWidth::Percent(130.0)),
        ("100%", CellWidth::default()),
        // A move from the font's own, as it was always taken: with a sign, or small enough to be no share.
        ("10%", CellWidth::Percent(110.0)),
        ("+10%", CellWidth::Percent(110.0)),
        ("+30%", CellWidth::Percent(130.0)),
        ("-5%", CellWidth::Percent(95.0)),
        ("\u{2212}5%", CellWidth::Percent(95.0)),
        (" 10 % ", CellWidth::Percent(110.0)),
        ("-20%", CellWidth::Percent(80.0)),
        ("30%", CellWidth::Percent(130.0)),
        ("12.4%", CellWidth::Percent(112.0)),
        ("1", CellWidth::Points(1.0)),
        ("1pt", CellWidth::Points(1.0)),
        ("+1 pt", CellWidth::Points(1.0)),
        ("-0.5pt", CellWidth::Points(-0.5)),
        ("1.26px", CellWidth::Points(1.3)),
        ("12", CellWidth::Points(12.0)),
        ("-12 points", CellWidth::Points(-12.0)),
        ("0", CellWidth::default()),
        ("0%", CellWidth::default()),
        ("-0pt", CellWidth::default()),
        ("0.04", CellWidth::default()),
    ] {
        assert_eq!(spacing_for(typed), Ok(want), "{typed:?}");
    }
}

#[test]
fn what_is_no_spacing_or_is_out_of_the_range_is_refused_with_a_reason() {
    for typed in ["", "   ", "%", "pt", "wide", "1 0", "10%%", "--5", "nan", "inf", "-inf", "1e999", "10em"] {
        assert!(spacing_for(typed).is_err(), "{typed:?}");
    }
    // MENDED to the new fact: `130%` is the widest share that the page shows, no more a move of 130 that is out of the range; what is refused now is next to the ends of both readings.
    for typed in ["31%", "-21%", "79%", "131%", "+95%", "-80%", "1000%", "12.1", "-12.1", "13pt", "100", "1e3"] {
        assert!(spacing_for(typed).is_err(), "{typed:?} is out of the range");
    }
    // What refuses a share tells the range of the page's own numbers, the least and the most of it.
    let why = spacing_for("131%").unwrap_err();
    assert!(why.contains("80") && why.contains("130"), "{why}");
    for typed in ["x".repeat(3000), "7".repeat(3000) + "z"] {
        let why = spacing_for(&typed).unwrap_err();
        assert!(why.chars().count() < 80, "a long line is not told back whole: {} chars", why.chars().count());
    }
}

#[test]
fn the_range_of_a_spacing_is_the_one_the_file_holds_a_width_to() {
    // What the question lets through is what `font.cell_width` keeps as it is written: a width that the file would move into its range is refused here, and one that it keeps is let through unchanged.
    for typed in ["-20%", "30%", "12", "-12", "0", "10%", "-0.5pt", "80%", "110%", "130%"] {
        let width = spacing_for(typed).unwrap();
        assert_eq!(width.within(), width, "{typed:?} is inside the range of the file");
    }
    for typed in ["31%", "-21%", "12.1", "-12.1"] {
        assert!(spacing_for(typed).is_err(), "{typed:?}");
        let width = if typed.ends_with('%') { CellWidth::Percent(100.0 + typed.trim_end_matches('%').parse::<f32>().unwrap()) } else { CellWidth::Points(typed.parse().unwrap()) };
        assert_ne!(width.within(), width, "{typed:?} is outside the range of the file");
    }
    // A share that is typed as the page counts it: the one past either end is refused, as the file would move it.
    for share in [79.0_f32, 131.0] {
        assert!(spacing_for(&format!("{share}%")).is_err(), "{share}%");
        assert_ne!(CellWidth::Percent(share).within(), CellWidth::Percent(share), "{share}% is outside the range of the file");
    }
}

// MENDED to the new fact: a spacing is told in the one unit of the page's row (a percentage of the font's own width, 100 for the font's own), where it was told as a move or in points. What is told is
// still what can be typed again, and a width that the file keeps in points is told as the share that the page shows for it.
#[test]
fn every_spacing_that_is_told_can_be_typed_again_and_is_written_and_read_back() {
    let size = 13.0;
    for width in [CellWidth::default(), CellWidth::Percent(110.0), CellWidth::Percent(95.0), CellWidth::Percent(80.0), CellWidth::Percent(130.0)] {
        let told = spacing_words(width, size);
        assert_eq!(spacing_for(&told), Ok(width), "{width:?} is told as {told:?}");
        for start in [crate::config::TEMPLATE, ""] {
            let text = crate::config_edit::apply(start, &Pick::FontCellWidth(width).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().font.cell_width, width, "{width:?} in {text}");
        }
    }
    for width in [CellWidth::Points(1.0), CellWidth::Points(-0.5), CellWidth::Points(12.0)] {
        let told = spacing_words(width, size);
        let share = width.approx_percent(size).round();
        assert!(told.ends_with('%') && !told.contains("pt"), "{width:?} is told in percent, not in points: {told:?}");
        assert_eq!(told, format!("{share}%"), "and it is the share that the page shows for it");
        if (80.0..=130.0).contains(&share) {
            assert_eq!(spacing_for(&told), Ok(CellWidth::Percent(share)), "{told:?} typed again is that share");
        } else {
            assert!(spacing_for(&told).is_err(), "{told:?} is past the range of a width and is asked again, not written");
        }
    }
    assert_eq!(spacing_words(CellWidth::default(), size), spacing_words(CellWidth::Points(0.0), size), "the font's own is told in one way");
}

#[gpui_kit::test]
fn the_spacing_question_has_the_spacing_in_use_in_its_line_and_return_hands_on_the_pick_of_the_pages_stepper(cx: &mut TestAppContext) {
    let o = open(cx, "[font]\ncell_width = \"+1pt\"\n");
    let said = run(cx, &o, Command::ChangeCharacterSpacing);
    assert!(said.starts_with("palette: question"), "{said}");
    // A width that the file keeps in points is in the line as the share that the row of the page shows for it, never in points.
    let font = Config::parse("[font]\ncell_width = \"+1pt\"\n").unwrap().font;
    let share = format!("{:.0}%", font.cell_width.approx_percent(font.size).round());
    assert!(said.contains(&format!("query \"{share}\"")), "the line holds the spacing in use: {said}");
    type_words(cx, &o, "10%");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontCellWidth(CellWidth::Percent(110.0))]);
    assert!(!list_is_open(cx, &o));
    assert!(window_says(cx, &o).is_some(), "the window says what it did");
}

#[gpui_kit::test]
fn a_spacing_that_cannot_be_read_is_asked_again_with_what_was_typed_and_zero_gives_the_fonts_own_back(cx: &mut TestAppContext) {
    let o = open(cx, "[font]\ncell_width = \"110%\"\n");
    run(cx, &o, Command::ChangeCharacterSpacing);
    type_words(cx, &o, "wide");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "{:?}", o.heard.borrow());
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("query \"wide\""), "asked again, with what was typed: {said}");
    type_words(cx, &o, "0");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontCellWidth(CellWidth::default())], "and zero is the width the font gives");
}

// ---- b5138: the family of the font -----------------------------------------------------------------------------------------------------------

#[test]
fn the_families_are_the_ones_found_with_the_one_in_use_ticked_even_where_the_machine_lacks_it() {
    let found = || ["Menlo", "Monaco", "SF Mono", "JetBrains Mono"].map(String::from).to_vec();
    let values = family_values("monaco", found());
    assert_eq!(values.len(), 4, "the family in use is one of those found, and is not listed twice");
    let on: Vec<&str> = values.iter().filter(|value| value.on).map(|value| value.label.as_str()).collect();
    assert_eq!(on, ["Monaco"], "the case of what the file says is not the case of the family");
    for value in &values {
        assert_eq!(value.pick, Pick::FontFamily(value.label.clone()), "a pick writes the name the row shows");
        assert!(value.words.is_empty(), "a list of this length is found by the names only");
    }
    let values = family_values("Zed Mono", found());
    assert_eq!(values.len(), 5, "a family that is set and is not found is listed too, so that what is in use can be seen and kept");
    assert_eq!(values.iter().filter(|value| value.on).map(|value| value.label.as_str()).collect::<Vec<_>>(), ["Zed Mono"]);
    assert!(family_values("", found()).iter().all(|value| !value.on), "a file that names no family has none ticked");
    // The family of the system's own Terminal is first where the machine has it, as on the chips of the Terminal page.
    if let Some(own) = crate::os_fonts::fonts().mono.first()
        && found().iter().any(|name| name.eq_ignore_ascii_case(own))
    {
        assert!(family_values("", found())[0].label.eq_ignore_ascii_case(own));
    }
}

#[gpui_kit::test]
fn the_font_command_lists_the_monospaced_fonts_found_with_the_family_in_use_lit_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[font]\nfamily = \"Fira Code\"\n");
    let said = run(cx, &o, Command::ChangeTerminalFont);
    assert!(said.starts_with("palette: values"), "the list opens when the fonts are found: {said}");
    assert!(lit(&said).contains("FontFamily(\"Fira Code\"), in use"), "{said}");
    press(cx, &o, "down");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontFamily("Courier New".to_string())]);
    assert!(!list_is_open(cx, &o), "the page is gone");
    let text = crate::config_edit::apply("", &Pick::FontFamily("Courier New".to_string()).changes()).unwrap();
    assert_eq!(Config::parse(&text).unwrap().font.family, "Courier New", "what the pick writes is read back");
}

#[gpui_kit::test]
fn a_name_finds_its_family_in_the_list_and_escape_leaves_without_a_pick(cx: &mut TestAppContext) {
    let o = open(cx, "");
    run(cx, &o, Command::ChangeTerminalFont);
    type_words(cx, &o, "jetbrains");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n") && lit(&said).contains("FontFamily(\"JetBrains Mono\")"), "{said}");
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty(), "and picks nothing: {:?}", o.heard.borrow());
}

#[gpui_kit::test]
fn a_palette_that_the_person_opened_while_the_fonts_were_looked_for_is_left_as_it_is(cx: &mut TestAppContext) {
    let o = open(cx, "");
    // The fonts are asked for and, before the window can hear that they were found, another question is open: it stays.
    cx.update_window(o.handle, |_, window, cx| {
        o.view.update(cx, |ws, cx| {
            ws.open_font_families(window, cx);
            ws.run_command(Command::ChangeLineHeight, window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, o.handle);
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question"), "the question of the line height is what the person has: {said}");
    assert!(o.heard.borrow().is_empty());
}
