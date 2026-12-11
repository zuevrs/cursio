//! The lead of each page, as the window draws it (`design51`, his A835): under the title and in line with it, one line or two, over the page; none in a
//! window too low to leave the page its three rows or in the compact card; and the strip of pages of a narrow window is no taller than the table of
//! `rhythm` says, which is what the rule of the three rows counts on.

use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn every_page_says_its_lead_under_its_title_in_line_with_it_one_line_or_two_and_over_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // The pages that stand behind the fold `Advanced` have a row in the list once it is open.
    open_list_fold(cx, &view);
    for page in Page::listed_pages() {
        click(cx, handle, &format!("page-{}", page.name()));
        let boxes = drawn(cx, handle);
        let (title, lead, body, window) = (boxes.at("settings-title"), boxes.at("settings-lead"), boxes.at("settings-body"), boxes.at("settings-card"));
        let name = page.title();
        assert!(same(lead.x, title.x), "{name}: the lead {lead:?} stands in line with the title {title:?}");
        assert!(lead.y >= title.bottom() - 1.0, "{name}: the lead {lead:?} is under the title {title:?}");
        assert!(
            lead.h >= rhythm::LEAD_LINE - 1.0 && lead.h <= rhythm::LEAD_LINES as f32 * rhythm::LEAD_LINE + 1.0,
            "{name}: the lead is one line and is {} high",
            lead.h
        );
        assert!(body.y - lead.bottom() >= rhythm::LEAD_FOOT, "{name}: the page {body:?} stands {} under the lead", body.y - lead.bottom());
        // MENDED to the NEW fact: the room of a window wider than the column (`calm::PAGE_MOST`) is the head's padding at both sides, so the lead no longer ends at the window's margin; the pin of
        // that exact end (a size of the look) is DELETED, and what stays is that the lead never runs past the room that the window leaves.
        assert!(lead.right() <= window.right() - MARGIN - controls::MD + 0.5, "{name}: the lead {lead:?} runs past the head's room, the window is {window:?}");
        assert!(lead.right() > title.right(), "{name}: the lead has the width of the card and not of the title");
    }
}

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

/// MENDED to the new fact (his A1148c): the close sign and its size (24 high, 16 from the head's top) were the sheet's; the window closes by the system's own button, Escape and
/// the key that opened it, so there is no sign to share a line with. What stands is that the arrows and the title are on one line, Back before Forward.
#[gpui_kit::test]
fn the_arrows_and_the_title_stand_on_one_line_with_a_lead_under_the_title_and_the_window_has_no_close_sign(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let title = boxes.at("settings-title");
    let (back, forward) = (boxes.at("settings-back"), boxes.at("settings-forward"));
    assert!(same(back.middle(), title.middle()) && same(forward.middle(), title.middle()), "the arrows {back:?} {forward:?} and the title {title:?} share a line");
    assert!(back.right() <= forward.x + 0.5 && forward.right() <= title.x, "Back, Forward, then the title: {back:?} {forward:?} {title:?}");
    assert!(!boxes.has("settings-close"), "the window is put away by its own button; the sign is the sheet's");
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

#[gpui_kit::test]
fn the_compact_card_has_no_lead_and_the_head_it_always_had(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = narrow(cx, handle, 700.0, 480.0);
    assert!(!boxes.has("settings-lead"), "no lead in the compact card");
    let shape = window_shape(700.0, 480.0);
    // MENDED to the new fact (his A1148c): the head is still the 40 it always was; what showed it (the close sign centred in it) is the sheet's, so the arrows and the title stand on one line in it.
    let (title, back) = (boxes.at("settings-title"), boxes.at("settings-back"));
    assert!(same(back.middle(), title.middle()) && shape.head == 40.0, "the compact head is 40 and the arrows are on the title's line: {back:?} {title:?}");
}

/// The first card of Appearance and Shortcuts has the label that its page names it by (`FIRST_CARD` in each page's file): small, grey, outside the card and
/// the room of a label over it, and the card is close under it. (The Notifications page lost its label, its first card is the page itself: that line of the table is out.)
#[gpui_kit::test]
fn the_first_card_of_two_pages_has_its_label_over_it_with_the_card_close_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    // MENDED to the new fact (the Appearance page made calm): the first card of Appearance has no label over it, the five rows a person comes for stand under the page's lead.
    {
        let (page, label) = (Page::Shortcuts, "anywhere");
        click(cx, handle, &format!("page-{}", page.name()));
        let boxes = drawn(cx, handle);
        let (head, card) = (boxes.at(&format!("settings-header-{label}")), boxes.at("settings-card-0"));
        assert!(same(head.h, rhythm::LABEL_LINE), "{}: the label is a line of {}: {head:?}", page.title(), rhythm::LABEL_LINE);
        assert!(same(card.y, head.bottom() + rhythm::LABEL_TO_CARD), "{}: the card is close under its label: {head:?} {card:?}", page.title());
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
