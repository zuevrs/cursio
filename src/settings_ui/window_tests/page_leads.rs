//! The lead of each page, as the window draws it (`design51`, his A835): under the title and in line with it, one line or two, over the page; none in a
//! window too low to leave the page its three rows or in the compact card; and the strip of pages of a narrow window is no taller than the table of
//! `rhythm` says, which is what the rule of the three rows counts on.

use super::welcome_settings::narrow;
use super::*;

/// The Cursio plugins page opened its body with a line whose first sentence is the lead that the head says under the title: it was printed twice, one over the other (his A1163d, "the same thing twice").
/// The body goes on from the lead where the head has said it, and says the whole line where the head does not.
#[gpui_kit::test]
fn the_plugins_page_says_its_first_sentence_once_under_the_title_and_not_again_over_its_rows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let lead = crate::settings_ui::page_leads::lead_of(Page::Plugins);
    assert!(!lead.is_empty() && tr!(crate::settings_ui::plugins_page::LEAD).starts_with(lead), "the lead is the first sentence of the page's own line: {lead:?}");
    let drawn_lead = drawn(cx, handle).has("settings-lead");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            assert_eq!(view.lead_shown.get(), drawn_lead, "the frame says whether the head says the lead");
            view.lead_shown.set(true);
            let line = view.plugins_lead_line();
            assert!(!line.is_empty() && !line.starts_with(lead) && tr!(crate::settings_ui::plugins_page::LEAD).ends_with(line), "with the lead under the title the body goes on from it: {line:?}");
            view.lead_shown.set(false);
            assert_eq!(view.plugins_lead_line(), tr!(crate::settings_ui::plugins_page::LEAD), "with no lead under the title the body says the whole line");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_strip_of_pages_of_a_narrow_window_is_no_taller_than_the_table_says_and_the_page_keeps_three_rows(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    for (width, height) in [(560.0, 560.0), (700.0, 760.0), (759.0, 600.0)] {
        let boxes = narrow(cx, handle, width, height);
        // MENDED to the new fact (his A1148c): the strip is a card of its own over the page's, with the window's margin over it and between the two, not a part of the one card of the
        // sheet; the head's top is the title row's less the head's padding, and the strip is what lies between the margins.
        let shape = window_shape(width, height);
        let (title, body) = (boxes.at("settings-title"), boxes.at("settings-body"));
        let pad = (shape.head - rhythm::TITLE_ROW) / 2.0;
        let head_top = title.middle() - rhythm::TITLE_ROW / 2.0 - pad;
        let strip = head_top - 2.0 * MARGIN;
        assert!(strip <= rhythm::NARROW_STRIP, "{width} x {height}: the strip is {strip} high and the table says {}", rhythm::NARROW_STRIP);
        assert!(
            body.h - rhythm::BODY_TOP >= rhythm::THREE_ROWS,
            "{width} x {height}: the page shows {} under the body's top and three rows want {}",
            body.h - rhythm::BODY_TOP,
            rhythm::THREE_ROWS
        );
        assert_eq!(boxes.has("settings-lead"), shape.lead, "{width} x {height}: the lead is drawn where the shape says it has room");
    }
}

/// The row `Interface size` of Appearance, which had no line under its title, says what it is for, and the search reads the same words. It was one of two such rows: the other, `Tabs`, is gone
/// (the one row that says where the tabs stand is `Tab position`, whose line says the place it is at).
#[gpui_kit::test]
fn the_row_of_appearance_that_had_no_line_says_what_it_is_for_and_the_search_reads_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    let (title, said) = ("Interface size", terminal_page::INTERFACE_SIZE_ABOUT);
    let found = cx.update(|cx| view.read(cx).found_rows(said));
    assert!(
        found.iter().any(|hit| hit.title == title && hit.detail == said),
        "{said:?} finds `{title}` with the line that the row says; what it finds: {:?}",
        found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
    );
}
