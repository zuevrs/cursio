//! The two rows of the Terminal page that say how the panes of a tab stand (b3440): `Panes stand on` (cards, or one sheet) and `Sheet lines` (between panes, or on to the top and bottom of
//! the window, and under it the tone of the lines: automatic, darker, lighter; it was a row of its own until the pack of fewer rows). One row each under the line round the pane in front, with the
//! words that say what it does; a press on a word picks it (`Pick::PaneSurface`, `Pick::SheetLines`, `Pick::SheetLineTone`, which write one key each); the row under the first is not drawn while the
//! panes are cards (`hung.rs`).
//! What a window does with the words is `workspace/sheet_look_window_tests.rs`; what a pick writes is `config/pane_sheet_tests.rs`. Nothing is started and nothing is written.

use super::thinking_switch::page_down_to;
use super::*;
use crate::config::{PaneSurface, SheetLineTone, SheetLines};

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_terminal_page_has_the_two_rows_after_the_line_round_the_pane_in_front_with_words_that_say_what_each_does(cx: &mut TestAppContext) {
    // Mended to the new fact (a row that waits on a switch that is off is not drawn): the row under `Panes stand on` is drawn while the panes are a sheet, so the page is opened with them one.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("pane_surface = \"sheet\"\n").unwrap());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Terminal, window, cx));
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            for title in ["Panes stand on", "Sheet lines"] {
                assert_eq!(titles.iter().filter(|seen| **seen == title).count(), 1, "one row, titled {title}: {titles:?}");
            }
            // Mended to the NEW fact (fewer rows): the tone of the lines is a control of the row of the lines, and no row of its own.
            assert!(!titles.contains(&"Sheet line tone"), "{titles:?}");
            let last = titles.iter().position(|title| *title == "Focus follows mouse").expect("the last row of the panes is there");
            assert_eq!(titles.get(last + 1), Some(&"Panes stand on"), "the surface stands after the rows of the panes: {titles:?}");
            assert_eq!(titles.get(last + 2), Some(&"Sheet lines"), "the lines, with their tone, right after it: {titles:?}");
            let words_of = |title: &str| rows.iter().find(|row| row.title == title).and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            // The word `cards` is no longer pinned under `Sheet lines`: the sentence does not say that it does nothing while the panes are cards, for the row is not drawn then.
            // deleted pin: the words `Automatic`, `Darker` and `Lighter` under the row of the tone; the row is gone and its caption's tip says them.
            let says: [(&str, &[&str]); 2] = [("Panes stand on", &["gap", "one surface", "thin lines"]), ("Sheet lines", &["Between panes", "top and bottom"])];
            for (title, said) in says {
                let detail = words_of(title);
                for word in said {
                    assert!(detail.contains(word), "the words under {title} say {word}: {detail}");
                }
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn each_word_of_each_row_is_drawn_and_a_press_on_it_picks_it(cx: &mut TestAppContext) {
    // Mended to the new fact: the rows of the lines are drawn while the panes are a sheet, so the file says the sheet, and the word that is another than the chosen one of the surface is the cards.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("pane_surface = \"sheet\"\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    let boxes = page_down_to(cx, handle, &view, "pane-surface-sheet");
    for name in [
        "settings-row-panes-stand-on",
        "pane-surface-cards",
        "pane-surface-sheet",
        "settings-row-lines-of-a-sheet",
        "sheet-lines-between-panes",
        "sheet-lines-top-to-bottom",
        "sheet-line-tone-automatic",
        "sheet-line-tone-darker",
        "sheet-line-tone-lighter",
    ] {
        assert!(boxes.has(name), "{name} is drawn; what is: {:?}", boxes.0.keys().filter(|name| name.contains("sheet") || name.contains("surface")).collect::<Vec<_>>());
    }
    // The file says the sheet, between panes and automatic: a press on each other word picks it, and on the cards too.
    for (name, pick) in [
        ("pane-surface-cards", Pick::PaneSurface(PaneSurface::Cards)),
        ("sheet-lines-top-to-bottom", Pick::SheetLines(SheetLines::TopAndBottom)),
        ("sheet-line-tone-darker", Pick::SheetLineTone(SheetLineTone::Darker)),
        ("sheet-line-tone-lighter", Pick::SheetLineTone(SheetLineTone::Lighter)),
    ] {
        page_down_to(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&pick), "{name}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each press");
}

// Mended to the new fact (a row that waits on a switch that is off is not drawn): the reading said `(dimmed: the panes are cards)` for the two rows that did nothing while the panes were cards; the rows are not
// drawn then, and the page's titles say so.
#[gpui_kit::test]
fn the_page_reads_back_what_the_file_comes_to_and_leaves_out_the_row_that_does_nothing_while_the_panes_are_cards(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    drawn(cx, handle);
    assert!(said(cx, &view).contains("pane surface: cards, lines between_panes tone automatic\n"), "the file says nothing: cards\n{}", said(cx, &view));
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(titles.contains(&"Panes stand on") && !titles.contains(&"Sheet lines"), "the row under is not drawn: {titles:?}");
    for (file, said_so, rows_stand) in [
        ("pane_surface = \"sheet\"\n", "pane surface: sheet, lines between_panes tone automatic\n", true),
        ("pane_surface = \"sheet\"\nsheet_lines = \"top_and_bottom\"\nsheet_line_tone = \"lighter\"\n", "pane surface: sheet, lines top_and_bottom tone lighter\n", true),
        // What a person chose for a sheet stays in the file while the panes are cards, and the reading says it.
        ("sheet_lines = \"top_and_bottom\"\n", "pane surface: cards, lines top_and_bottom tone automatic\n", false),
    ] {
        show(cx, handle, &view, &Config::parse(file).expect("a file"));
        drawn(cx, handle);
        assert!(said(cx, &view).contains(said_so), "{file:?} comes to {said_so:?}\n{}", said(cx, &view));
        let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
        assert_eq!(titles.contains(&"Sheet lines"), rows_stand, "{file:?}: {titles:?}");
    }
    // What a pick writes is read back as the same word by the page.
    for pick in [Pick::PaneSurface(PaneSurface::Sheet), Pick::SheetLines(SheetLines::TopAndBottom), Pick::SheetLineTone(SheetLineTone::Darker)] {
        let written = crate::config_edit::apply("", &pick.changes()).unwrap();
        show(cx, handle, &view, &Config::parse(&written).unwrap());
        drawn(cx, handle);
        let word = match pick {
            Pick::PaneSurface(surface) => format!("pane surface: {}", surface.word()),
            Pick::SheetLines(lines) => format!("lines {}", lines.word()),
            Pick::SheetLineTone(tone) => format!("tone {}", tone.word()),
            _ => unreachable!("the three picks of the surface"),
        };
        assert!(said(cx, &view).contains(&word), "{written}\n{}", said(cx, &view));
    }
}
