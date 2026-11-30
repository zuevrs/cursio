//! The one search in a window that is low: its card begins a seventh of the window's height under the top and its list was always as tall as eight rows and a half, so a window
//! under about 540 points high had the foot of the card, with the keys it says, under the window's edge (700 x 500 by 20 points, 1200 x 420 by 89, 800 x 290 by 216).

use crate::palette::{Entry, Go, Palette, Sources};
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{arrived, spots, window};
use gpui_kit::{TestAppContext, px, size};

#[gpui_kit::test]
fn the_card_of_the_one_search_and_its_foot_stand_inside_a_low_window(cx: &mut TestAppContext) {
    // Eighty tabs, asked for by their prefix: more rows than the list can show, so it is as tall as it ever is.
    let (_guard, handle, _view) = window(cx, |window, cx| {
        let entries: Vec<Entry> = (0..80).map(|n| Entry::tab(n, &format!("tab {n}"), None)).collect();
        Palette::new(Go { entries, sources: Sources::default(), recent: Vec::new(), query: "#".into(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    // The card's foot is read against the window's edge, to the point: the palette has arrived (it rises on its way in) before any read.
    arrived(cx, handle, "palette-");
    for (width, height) in [(700.0, 500.0), (1200.0, 420.0), (800.0, 290.0)] {
        cx.simulate_window_resize(handle, size(px(width), px(height)));
        cx.run_until_parked();
        let boxes = spots(cx, handle, "palette-");
        let card = boxes["palette-card"];
        let foot = boxes["palette-foot-close"];
        let list = boxes["palette-list"];
        assert!(card[1] + card[3] <= height, "at {width} x {height} the card lies from {} to {}, under the window's edge", card[1], card[1] + card[3]);
        assert!(foot[1] + foot[3] <= height, "at {width} x {height} the foot's `esc close` lies from {} to {}, under the window's edge", foot[1], foot[1] + foot[3]);
        assert!(list[3] >= 1.5 * 32.0, "at {width} x {height} the list keeps a row and a half to say that there is more: {list:?}");
        assert_ends_on_a_whole_row(&boxes, &format!("{width} x {height}"));
    }
    // A window that has the room ends the list on a whole row too: the foot never cuts one. (Mended: the list was eight rows and a half on purpose, which cut the ninth by the foot's line,
    // and a pin of its height, 8.5 rows and the padding, is deleted: it is a size, and the rule that replaced it is that no row is cut.)
    cx.simulate_window_resize(handle, size(px(1000.0), px(800.0)));
    cx.run_until_parked();
    assert_ends_on_a_whole_row(&spots(cx, handle, "palette-"), "1000 x 800");
}

/// No row of the list straddles the list's foot: each is whole above it or begins at it. A list of more rows than it shows is a scroll long, and at the top of it the last row in sight ends where
/// the list does.
fn assert_ends_on_a_whole_row(boxes: &std::collections::BTreeMap<String, [f32; 4]>, window: &str) {
    let list = boxes["palette-list"];
    let foot = list[1] + list[3];
    let rows: Vec<(&String, &[f32; 4])> = boxes.iter().filter(|(name, _)| name.starts_with("palette-tab-")).collect();
    assert!(rows.len() >= 2, "at {window} the list shows rows of its own: {boxes:?}");
    for (name, row) in &rows {
        assert!(row[1] + row[3] <= foot + 0.5 || row[1] >= foot - 0.5, "at {window} {name} {row:?} is cut by the list's foot at {foot}");
    }
    assert!(rows.iter().any(|(_, row)| (row[1] + row[3] - foot).abs() <= 8.5), "at {window} a row ends at the list's foot, within its padding: {rows:?} against {foot}");
}
