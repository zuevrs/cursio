//! Settings, Rail: the miniature of the window with the rail on it stands over the rows of the page and says where the rail stands (`miniature.rs`, `rail_page.rs`): the edge and how far along it, from what the
//! file says of the edge and what the window last told the page of the real rail (`SettingsView::set_rail_place`), and whether it shows. Where the rail is off it is drawn dimmed where it would stand, so that the
//! page has something to say even when the real one is not on the screen. It is read from the line that scripts read (`Scene::said`) and from which side and which half of the picture the rail is drawn in, so no
//! size, colour or gap is pinned. Only the Rail page puts the rail on the picture.

use super::*;
use crate::config::{RailShow, RailSide};

/// What the window's owner does with a pick (it writes it to the config and tells the window), done by hand: the pick is only heard here.
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, change: impl Fn(&mut Config)) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            change(&mut view.config);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// What the window tells the page of its rail.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, side: RailSide, at: f64) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_rail_place(side, at, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The line that says what the miniature of the rail is, as a script reads it.
fn rail_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.trim_start().strip_prefix("rail miniature: ").map(str::to_string)).expect("the page says what the miniature of the rail is")
}

#[gpui_kit::test]
fn the_rail_is_on_the_edge_the_file_names_half_way_down_until_the_window_says_where_it_is(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.rail.side = RailSide::Left;
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &config);
    drawn(cx, handle);
    assert!(rail_is(cx, &view).ends_with(", rail when behind, left edge, 50% down"), "{}", rail_is(cx, &view));
    // What the file says of the edge and of whether the rail shows is the picture's from the same frame.
    write(cx, handle, &view, |config| {
        config.rail.side = RailSide::Right;
        config.rail.show = RailShow::Always;
    });
    assert!(rail_is(cx, &view).ends_with(", rail always, right edge, 50% down"), "{}", rail_is(cx, &view));
    // What the window says of the real rail is what it is drawn at: the edge it was dragged to, and how far along it.
    told(cx, handle, &view, RailSide::Left, 0.2);
    assert!(rail_is(cx, &view).ends_with(", rail always, left edge, 20% down"), "{}", rail_is(cx, &view));
    // A place that is told again replaces the one before, and one beyond an end is the end.
    told(cx, handle, &view, RailSide::Right, 7.0);
    assert!(rail_is(cx, &view).ends_with(", rail always, right edge, 100% down"), "{}", rail_is(cx, &view));
}

#[gpui_kit::test]
fn the_rail_is_drawn_on_its_side_and_higher_the_nearer_it_is_to_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    for (side, at) in [(RailSide::Left, 0.1), (RailSide::Right, 0.1), (RailSide::Left, 0.9), (RailSide::Right, 0.9)] {
        told(cx, handle, &view, side, at);
        let boxes = drawn(cx, handle);
        let (picture, rail) = (boxes.at("miniature"), boxes.at("miniature-rail"));
        let on_the_left = rail.x + rail.w / 2.0 < picture.x + picture.w / 2.0;
        assert_eq!(on_the_left, side == RailSide::Left, "{side:?}: the rail is on the edge that the window says: {picture:?} {rail:?}");
        assert!(rail.x >= picture.x - 0.5 && rail.right() <= picture.right() + 0.5 && rail.y >= picture.y - 0.5 && rail.bottom() <= picture.bottom() + 0.5, "{side:?} {at}: the rail is inside the picture");
        let down = (rail.middle() - picture.y) / picture.h;
        assert_eq!(down < 0.5, at < 0.5, "{side:?} {at}: the rail is in the half of the edge that the window says: {down}");
    }
    // Further down is lower on the picture.
    told(cx, handle, &view, RailSide::Right, 0.0);
    let high = drawn(cx, handle).at("miniature-rail").y;
    told(cx, handle, &view, RailSide::Right, 1.0);
    let low = drawn(cx, handle).at("miniature-rail").y;
    assert!(high < low, "{high} {low}");
}

#[gpui_kit::test]
fn a_rail_that_is_off_is_still_drawn_where_it_would_stand_and_the_words_say_it_is_off(cx: &mut TestAppContext) {
    let off = Config { rail: crate::config::RailConfig { show: RailShow::Never, side: RailSide::Left, ..Default::default() }, ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &off);
    told(cx, handle, &view, RailSide::Left, 0.75);
    assert!(drawn(cx, handle).has("miniature-rail"), "the place of a rail that is off is seen");
    assert!(rail_is(cx, &view).ends_with(", rail off, left edge, 75% down"), "{}", rail_is(cx, &view));
}

#[gpui_kit::test]
fn only_the_rail_page_puts_the_rail_on_the_picture(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("miniature") && boxes.has("miniature-rail"), "the Rail page has the window with the rail on it");
    // The rail page keeps its three rows in the first card and the fold's in the second: the picture is no card of rows.
    assert!(boxes.has("settings-card-0") && boxes.has("settings-card-1") && !boxes.has("settings-card-2"));
    for page in [Page::Appearance, Page::General, Page::Agents] {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("miniature-rail"), "{page:?} has no rail on its picture");
        assert_eq!(boxes.has("miniature"), page == Page::Appearance, "{page:?}: only the Appearance page has the window to show");
    }
}
