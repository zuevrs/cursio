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
    }
    // A window that has the room is as it was: the list is eight rows and a half and the card does not move.
    cx.simulate_window_resize(handle, size(px(1000.0), px(800.0)));
    cx.run_until_parked();
    let list = spots(cx, handle, "palette-")["palette-list"];
    assert_eq!(list[3], 8.5 * 32.0 + 16.0, "a window with room shows the list whole: {list:?}");
}
