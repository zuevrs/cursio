//! The three keys of the sheet look of the panes (b3440): `pane_surface` (cards, as the window has always had them, or one sheet cut by lines), `sheet_lines` (how far the lines of a
//! sheet go) and `sheet_line_tone` (which way they are pushed from the surface). Each is as it was unless the file says, a word that is none of the choices is told and not guessed at,
//! the choice of Settings writes its key once and leaves the rest of the file as the person wrote it, and the reference has the row. The windows that read them have their own tests.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.starts_with(&format!("{key} = "))).count()
}

#[test]
fn the_panes_are_cards_with_lines_between_them_and_the_automatic_tone_unless_the_file_says_otherwise() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("font_size = 14\n").unwrap()] {
        assert_eq!(config.pane_surface, PaneSurface::Cards);
        assert_eq!(config.sheet_lines, SheetLines::BetweenPanes);
        assert_eq!(config.sheet_line_tone, SheetLineTone::Automatic);
    }
    assert!(!PaneSurface::Cards.is_sheet() && PaneSurface::Sheet.is_sheet());
}

#[test]
fn each_word_of_each_key_reads_back_and_says_itself() {
    for (word, surface) in [("cards", PaneSurface::Cards), ("sheet", PaneSurface::Sheet)] {
        assert_eq!(Config::parse(&format!("pane_surface = \"{word}\"")).unwrap().pane_surface, surface);
        assert_eq!(surface.word(), word);
    }
    for (word, lines) in [("between_panes", SheetLines::BetweenPanes), ("top_and_bottom", SheetLines::TopAndBottom)] {
        assert_eq!(Config::parse(&format!("sheet_lines = \"{word}\"")).unwrap().sheet_lines, lines);
        assert_eq!(lines.word(), word);
    }
    for (word, tone) in [("automatic", SheetLineTone::Automatic), ("darker", SheetLineTone::Darker), ("lighter", SheetLineTone::Lighter)] {
        assert_eq!(Config::parse(&format!("sheet_line_tone = \"{word}\"")).unwrap().sheet_line_tone, tone);
        assert_eq!(tone.word(), word);
    }
    assert_eq!(PaneSurface::ALL.len(), 2);
    assert_eq!(SheetLines::ALL.len(), 2);
    assert_eq!(SheetLineTone::ALL.len(), 3);
}

#[test]
fn a_word_that_is_none_of_the_choices_is_told_and_not_guessed_at() {
    for bad in ["pane_surface = \"flat\"", "pane_surface = true", "sheet_lines = \"all\"", "sheet_lines = 3", "sheet_line_tone = \"dodge\"", "sheet_line_tone = \"Darker\""] {
        assert!(Config::parse(bad).is_err(), "{bad} is a mistake of the file");
    }
}

#[test]
fn the_template_says_each_key_in_a_comment_at_its_default_and_writes_none_of_them() {
    for (key, default) in [("pane_surface", "cards"), ("sheet_lines", "between_panes"), ("sheet_line_tone", "automatic")] {
        let said: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).collect();
        assert_eq!(said.len(), 1, "{key} is said once in the template");
        assert_eq!(said[0], format!("# {key} = \"{default}\""), "and at its default");
        let line = format!("{}\n", &said[0][2..]);
        assert_eq!(Config::parse(&line).unwrap(), Config::default(), "the template's line is the default: {line}");
        assert_eq!(lines_of(TEMPLATE, key), 0, "nothing is written until a choice is pressed");
    }
}

#[test]
fn a_choice_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for surface in PaneSurface::ALL {
            let written = apply(start, &Pick::PaneSurface(surface).changes()).unwrap();
            assert_eq!(Config::parse(&written).unwrap().pane_surface, surface, "{written}");
            assert_eq!(lines_of(&written, "pane_surface"), 1, "{written}");
        }
        for lines in SheetLines::ALL {
            let written = apply(start, &Pick::SheetLines(lines).changes()).unwrap();
            assert_eq!(Config::parse(&written).unwrap().sheet_lines, lines, "{written}");
            assert_eq!(lines_of(&written, "sheet_lines"), 1, "{written}");
        }
        for tone in SheetLineTone::ALL {
            let written = apply(start, &Pick::SheetLineTone(tone).changes()).unwrap();
            assert_eq!(Config::parse(&written).unwrap().sheet_line_tone, tone, "{written}");
            assert_eq!(lines_of(&written, "sheet_line_tone"), 1, "{written}");
        }
    }
    // Pressed one after the other the three are three lines, and a change is made in place.
    let mut text = String::new();
    for pick in [Pick::PaneSurface(PaneSurface::Sheet), Pick::SheetLines(SheetLines::TopAndBottom), Pick::SheetLineTone(SheetLineTone::Darker), Pick::PaneSurface(PaneSurface::Cards)] {
        text = apply(&text, &pick.changes()).unwrap();
    }
    let config = Config::parse(&text).unwrap();
    assert_eq!((config.pane_surface, config.sheet_lines, config.sheet_line_tone), (PaneSurface::Cards, SheetLines::TopAndBottom, SheetLineTone::Darker), "{text}");
    for key in ["pane_surface", "sheet_lines", "sheet_line_tone"] {
        assert_eq!(lines_of(&text, key), 1, "{key} in\n{text}");
    }
}

#[test]
fn a_choice_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n";
    let written = apply(start, &Pick::PaneSurface(PaneSurface::Sheet).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true"] {
        assert!(written.contains(kept), "{kept} is gone from\n{written}");
    }
    assert_eq!(Config::parse(&written).unwrap().pane_surface, PaneSurface::Sheet);
}

#[test]
fn the_reference_has_a_row_for_each_key_that_names_each_of_its_words() {
    let surface = row_of("pane_surface");
    for word in ["`\"cards\"`", "`\"sheet\"`", "float"] {
        assert!(surface.contains(word), "the row of pane_surface does not say {word}: {surface}");
    }
    let lines = row_of("sheet_lines");
    for word in ["`\"between_panes\"`", "`\"top_and_bottom\"`"] {
        assert!(lines.contains(word), "the row of sheet_lines does not say {word}: {lines}");
    }
    let tone = row_of("sheet_line_tone");
    for word in ["`\"automatic\"`", "`\"darker\"`", "`\"lighter\"`", "blend"] {
        assert!(tone.contains(word), "the row of sheet_line_tone does not say {word}: {tone}");
    }
}
