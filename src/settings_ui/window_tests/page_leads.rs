//! The lead of each page, as the window draws it (`design51`, his A835): under the title and in line with it, one line or two, over the page; none in a
//! window too low to leave the page its three rows or in the compact card; and the strip of pages of a narrow window is no taller than the table of
//! `rhythm` says, which is what the rule of the three rows counts on.

use super::welcome_settings::narrow;
use super::*;

#[gpui_kit::test]
fn every_page_says_its_lead_under_its_title_in_line_with_it_one_line_or_two_and_over_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    for page in Page::listed_pages() {
        click(cx, handle, &format!("page-{}", page.name()));
        let boxes = drawn(cx, handle);
        let (title, lead, body, close) = (boxes.at("settings-title"), boxes.at("settings-lead"), boxes.at("settings-body"), boxes.at("settings-close"));
        let name = page.title();
        assert!(same(lead.x, title.x), "{name}: the lead {lead:?} stands in line with the title {title:?}");
        assert!(lead.y >= title.bottom() - 1.0, "{name}: the lead {lead:?} is under the title {title:?}");
        assert!(
            lead.h >= rhythm::LEAD_LINE - 1.0 && lead.h <= rhythm::LEAD_LINES as f32 * rhythm::LEAD_LINE + 1.0,
            "{name}: the lead is one line or two and is {} high",
            lead.h
        );
        assert!(body.y - lead.bottom() >= rhythm::LEAD_FOOT, "{name}: the page {body:?} stands {} under the lead", body.y - lead.bottom());
        // Its box ends where the sign's does, and its own padding of `XL - MD` keeps the letters where the cards end; the sign stands over the title row only.
        assert!(same(lead.right(), close.right()), "{name}: the lead {lead:?} ends where the head's room ends, the sign is {close:?}");
        assert!(lead.right() > title.right(), "{name}: the lead has the width of the card and not of the title");
    }
}

#[gpui_kit::test]
fn the_close_sign_and_the_arrows_stand_where_they_stood_with_a_lead_under_the_title(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let (close, title) = (boxes.at("settings-close"), boxes.at("settings-title"));
    // The head's room over its title row is 14, and the sign (24 high) is centred on the row of 28: 16 from the head's top, as it was in a head of 56.
    let (back, forward) = (boxes.at("settings-back"), boxes.at("settings-forward"));
    assert!(same(back.middle(), close.middle()) && same(forward.middle(), close.middle()), "the arrows {back:?} {forward:?} and the sign {close:?} share a line");
    assert!(same(title.middle(), close.middle()), "the title {title:?} is centred on that line too");
    assert!(same(close.h, controls::ICON_BUTTON), "the close sign is {close:?}");
}

#[gpui_kit::test]
fn the_strip_of_pages_of_a_narrow_window_is_no_taller_than_the_table_says_and_the_page_keeps_three_rows(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    for (width, height) in [(560.0, 560.0), (700.0, 760.0), (759.0, 600.0)] {
        let boxes = narrow(cx, handle, width, height);
        let shape = card_shape(width, height);
        let (close, body) = (boxes.at("settings-close"), boxes.at("settings-body"));
        let pad = (shape.head - rhythm::TITLE_ROW) / 2.0;
        let head_top = close.y - (rhythm::TITLE_ROW - controls::ICON_BUTTON) / 2.0 - pad;
        let strip = head_top - shape.top;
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
    let shape = card_shape(700.0, 480.0);
    let close = boxes.at("settings-close");
    // 40 high head: the sign is centred on it.
    assert!(same(close.h, controls::ICON_BUTTON) && shape.head == 40.0, "the compact head is 40: {close:?}");
}

/// The first card of Appearance, Notifications and Shortcuts has the label that its page names it by (`FIRST_CARD` in each page's file): small, grey, outside the card and
/// the room of a label over it, and the card is close under it.
#[gpui_kit::test]
fn the_first_card_of_three_pages_has_its_label_over_it_with_the_card_close_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    for (page, label) in [(Page::Appearance, "theme-and-tabs"), (Page::Notifications, "banners-and-badge"), (Page::Shortcuts, "from-any-app")] {
        click(cx, handle, &format!("page-{}", page.name()));
        let boxes = drawn(cx, handle);
        let (head, card) = (boxes.at(&format!("settings-header-{label}")), boxes.at("settings-card-0"));
        assert!(same(head.h, rhythm::LABEL_LINE), "{}: the label is a line of {}: {head:?}", page.title(), rhythm::LABEL_LINE);
        assert!(same(card.y, head.bottom() + rhythm::LABEL_TO_CARD), "{}: the card is close under its label: {head:?} {card:?}", page.title());
    }
}

/// The three rows of Appearance that had no line under their title say what they are for, and the search reads the same words.
#[gpui_kit::test]
fn the_three_rows_of_appearance_that_had_no_line_say_what_they_are_for_and_the_search_reads_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    for (title, said) in [
        ("Color scheme", terminal_page::COLOR_SCHEME_ABOUT),
        ("Tabs", terminal_page::TABS_ABOUT),
        ("Interface size", terminal_page::INTERFACE_SIZE_ABOUT),
    ] {
        let found = cx.update(|cx| view.read(cx).found_rows(said));
        assert!(
            found.iter().any(|hit| hit.title == title && hit.detail.to_string() == said),
            "{said:?} finds `{title}` with the line that the row says; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}
