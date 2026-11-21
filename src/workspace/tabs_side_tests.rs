//! The list of the vertical tabs at the right edge of the window as well as the left (`tabs_side`, build187, b673). The first half is the geometry with no window in it:
//! where the cards stand (`tabs_side::room`) for a list at either edge, in windows of 410, 700 and 1440 points, and the proof that a list at the LEFT lays the window out
//! as it did before the list had a side. The second half is a window of GPUI's test platform: where the column, the bar, the panes and the panels stand, the palette
//! command, the drawer and the swipe that came from the left edge and come from the right one now, the width that each side keeps, the order of F6, and that a pane has its
//! head with the list on either side.
//!
//! Since design34 the margins of a window are the window's own and not the style's, and since build324 a window of Windows is laid as a Mac's is: every window lays its cards with the gutter of 8
//! in the Glass and in the Classic alike, and `GROUND` (the rim of 12) is what a window that is not laid as Rex's would have (`Margins::of(false, ..)`), which the first test and the ones that name
//! `GROUND` still pin.

use super::door_tests::{quiet_workspace, tab_of};
use super::focus_areas::Area;
use super::popover_kit::spots;
use super::one_surface::{GROUND, Margins};
use super::tabs_side::{FilesAt, crossing_x, dock_edge_x, files_width_at, first_left, room};
use super::*;
use crate::config::{SidebarSwipe, TabsHide, TabsLayout, TabsSide};
use crate::palette::Choice;
use crate::sidebar as model;
use crate::sidebar::hide::Cause;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

// ---- the geometry, with no window ----------------------------------------------------------------------------------------------------------

/// The one gutter of the Glass, in points (`design::GLASS_GUTTER`).
const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// Where the Files panel stands for a list at this side (build314, his A914e: one sidebar for each edge): at the edge the list is not at.
fn files_at(side: TabsSide) -> FilesAt {
    match side {
        TabsSide::Left => FilesAt::Right,
        TabsSide::Right => FilesAt::Left,
    }
}

/// The cards of a window as `Workspace::render` worked them out before the list had a side, the formulas as they stood: `left` is the width of a list at the left.
/// A list at the left must still lay the window out so, to the bit.
fn before(window: (f32, f32), left: f32, top: f32, docks: (f32, f32)) -> (Rect, Option<Rect>, Option<Rect>) {
    let (width, height) = window;
    let (sessions, files) = docks;
    let (beside_left, beside_right) = (if sessions > 0.0 { sessions + GAP } else { 0.0 }, if files > 0.0 { files + GAP } else { 0.0 });
    let tall = (height - top - INSET).max(0.0);
    (
        Rect::new(left + INSET + beside_left, top, (width - left - 2.0 * INSET - beside_left - beside_right).max(0.0), tall),
        (sessions > 0.0).then(|| Rect::new(left + INSET, top, sessions, tall)),
        (files > 0.0).then(|| Rect::new(width - INSET - files, top, files, tall)),
    )
}

#[test]
fn a_list_at_the_left_lays_the_window_out_as_it_did_before_the_list_had_a_side() {
    for width in [410.0, 700.0, 1440.0] {
        for list in [0.0, model::LEAST, model::WIDTH, model::MOST] {
            for docks in [(0.0, 0.0), (SESSIONS_WIDTH, 0.0), (0.0, FILES_WIDTH), (SESSIONS_WIDTH, FILES_WIDTH), (300.5, 410.25)] {
                let cards = room((width, 900.0), model::edges(list, TabsSide::Left), BAR_HEIGHT, docks, GROUND, files_at(TabsSide::Left));
                let (panes, sessions, files) = before((width, 900.0), list, BAR_HEIGHT, docks);
                let said = format!("{width} wide, list {list}, panels {docks:?}");
                assert_eq!(cards.panes, panes, "the panes: {said}");
                assert_eq!(cards.sessions, sessions, "the Sessions panel: {said}");
                assert_eq!(cards.files, files, "the Files panel: {said}");
            }
        }
    }
}

/// Mended to the new fact (build314, his A914e: "two right sidebars is not pretty", rule 8): this pin said that with the list at the right the Files panel stands BETWEEN the panes and the
/// list (the Sessions panel, the panes, the Files panel, the list). Each edge of the window has ONE sidebar now: the Files panel stands at the LEFT of the panes, after the Sessions panel
/// where that is drawn, and the list is alone at the right edge, with the panes up to it.
#[test]
fn a_list_at_the_right_stands_from_the_windows_edge_alone_and_the_files_panel_goes_to_the_left_of_the_panes() {
    let (window, list) = ((1440.0, 900.0), 240.0);
    let (sessions, files) = (SESSIONS_WIDTH, FILES_WIDTH);
    let cards = room(window, model::edges(list, TabsSide::Right), BAR_HEIGHT, (sessions, files), GROUND, FilesAt::Left);
    let (sessions_rect, files_rect) = (cards.sessions.expect("the Sessions panel is drawn"), cards.files.expect("the Files panel is drawn"));
    // From the window's left edge: the Sessions panel, the Files panel, the panes, and then the list, which ends at the window's right edge.
    assert_eq!(sessions_rect.x, INSET, "the Sessions panel keeps the margin at the window's own left edge, with no list there");
    assert_eq!(files_rect.x, sessions_rect.right() + GAP, "the Files panel is a gap after the Sessions panel");
    assert_eq!(cards.panes.x, files_rect.right() + GAP, "and the panes a gap after the Files panel");
    assert_eq!(cards.panes.x, INSET + sessions + GAP + files + GAP);
    assert_eq!(cards.panes.right(), window.0 - list - INSET, "the panes stand the margin short of the list, which is alone at the right edge");
    assert!(cards.panes.right() + INSET <= window.0 - list + 0.001, "so the panes and the list do not overlap");
    for rect in [sessions_rect, files_rect, cards.panes] {
        assert_eq!((rect.y, rect.h), (BAR_HEIGHT, window.1 - BAR_HEIGHT - INSET), "every card is as tall as the others: {rect:?}");
    }
    // Where the Sessions panel is not drawn (the list holds the Sessions as its last group, so it is none with the list shown), the Files panel is the first card at the window's left edge.
    let alone = room(window, model::edges(list, TabsSide::Right), BAR_HEIGHT, (0.0, files), GROUND, FilesAt::Left);
    let alone_files = alone.files.expect("the Files panel is drawn");
    assert_eq!((alone.sessions, alone_files.x, alone_files.w), (None, INSET, files));
    assert_eq!((alone.panes.x, alone.panes.right()), (INSET + files + GAP, window.0 - list - INSET));
    // With no panel the panes take the room between the margin and the list.
    let bare = room(window, model::edges(list, TabsSide::Right), BAR_HEIGHT, (0.0, 0.0), GROUND, FilesAt::Left);
    assert_eq!((bare.sessions, bare.files), (None, None));
    assert_eq!((bare.panes.x, bare.panes.right()), (INSET, window.0 - list - INSET));
}

/// The two edges, side by side: the same widths take the same room whichever edge the Files panel stands at, so the panes are as wide at one edge as at the other and the panel is
/// asked for the same width. The panel is `files` wide and goes before or after the panes, by what `FilesAt` says; nothing else moves.
#[test]
fn the_files_panel_takes_the_same_room_at_either_edge_of_the_panes() {
    let (window, list) = ((1440.0, 900.0), 240.0);
    for (edges, margins) in [(model::edges(0.0, TabsSide::Left), GROUND), (model::edges(list, TabsSide::Left), GROUND), (model::edges(list, TabsSide::Right), GROUND), (model::edges(list, TabsSide::Right), Margins::of(true, model::edges(list, TabsSide::Right)))] {
        for docks in [(0.0, FILES_WIDTH), (SESSIONS_WIDTH, FILES_WIDTH), (0.0, 300.5)] {
            let (at_right, at_left) = (room(window, edges, BAR_HEIGHT, docks, margins, FilesAt::Right), room(window, edges, BAR_HEIGHT, docks, margins, FilesAt::Left));
            let said = format!("{edges:?} {docks:?}");
            assert_eq!(at_right.panes.w, at_left.panes.w, "the panes are as wide at either edge: {said}");
            assert_eq!(at_right.files.map(|rect| (rect.y, rect.w, rect.h)), at_left.files.map(|rect| (rect.y, rect.w, rect.h)), "the panel is as wide and as tall: {said}");
            assert_eq!(at_right.sessions, at_left.sessions, "the Sessions panel is where it was: {said}");
            let (right, left) = (at_right.files.expect("drawn"), at_left.files.expect("drawn"));
            assert!(left.right() <= at_left.panes.x - margins.between + 0.001 && right.x >= at_right.panes.right() + margins.between - 0.001, "the panel is before the panes at the left edge and after them at the right: {said}");
            assert_eq!(left.x, first_left(edges, margins, docks.0), "and begins where `first_left` says: {said}");
        }
    }
}

/// The pointer that takes the panel's edge makes it as wide as it is from where the panel begins (at the left of the panes) or to where it ends (at their right): the two are the same
/// arithmetic as `room`'s, in the other direction, so the edge follows the pointer to the point whichever edge the panel stands at.
#[test]
fn the_pointer_that_takes_the_files_edge_makes_the_panel_as_wide_as_the_room_says_at_either_edge() {
    let (width, list) = (1440.0, 240.0);
    for (side, margins) in [(TabsSide::Left, GROUND), (TabsSide::Right, GROUND), (TabsSide::Right, Margins::of(true, model::edges(list, TabsSide::Right))), (TabsSide::Left, Margins::of(true, model::edges(list, TabsSide::Left)))] {
        let edges = model::edges(list, side);
        for sessions in [0.0, SESSIONS_WIDTH] {
            let at = files_at(side);
            // A panel of this width is laid out by `room`; the pointer on the edge that faces the panes must give the same width back.
            for files in [200.0, FILES_WIDTH, 417.25] {
                let cards = room((width, 900.0), edges, BAR_HEIGHT, (sessions, files), margins, at);
                let panel = cards.files.expect("the panel is drawn");
                let pointer = match at {
                    FilesAt::Left => panel.right(),
                    FilesAt::Right => panel.x,
                };
                let said = format!("{side:?} {margins:?} sessions {sessions} files {files}");
                assert!((files_width_at(at, pointer, width, edges, margins, sessions) - files).abs() < 0.001, "the pointer on the panel's edge gives its width back: {said}");
                // A pointer 10 points further from the panel is 10 points wider.
                let further = match at {
                    FilesAt::Left => pointer + 10.0,
                    FilesAt::Right => pointer - 10.0,
                };
                assert!((files_width_at(at, further, width, edges, margins, sessions) - (files + 10.0)).abs() < 0.001, "and 10 points on is 10 points wider: {said}");
            }
        }
    }
}

/// The strip that is taken to resize a panel is across the gap between the panel and the panes: on the right side of a panel at the left of the panes (the Sessions panel and the
/// Files panel at the left edge) and on the left side of one at their right, its middle on the side that faces them, whichever panel it is.
#[test]
fn the_strip_to_resize_a_panel_stands_on_the_side_that_faces_the_panes() {
    let panel = Rect::new(100.0, 44.0, 300.0, 600.0);
    assert_eq!(dock_edge_x(panel, true), 395.0, "a panel at the left of the panes: its right side, 5 points in");
    assert_eq!(dock_edge_x(panel, false), 95.0, "a panel at their right: its left side, 5 points out");
    // The strip is 10 points wide, so it is centred on the panel's own edge at either side.
    assert_eq!(dock_edge_x(panel, true) + 5.0, panel.right());
    assert_eq!(dock_edge_x(panel, false) + 5.0, panel.x);
}

/// The panel that crosses to the other edge glides: the whole way back at the start, its own place at the end, on the list's one curve as the panes' own slide is (quick at first and
/// settling), and always between where it was and where it is.
#[test]
fn a_panel_that_crosses_to_the_other_edge_starts_where_it_was_and_ends_where_it_is() {
    let (from, to) = (1100.0, 8.0);
    assert_eq!(crossing_x(from, to, 0.0), from, "at the start it is where it stood");
    assert_eq!(crossing_x(from, to, 1.0), to, "at the end it is at its place");
    let mut last = from;
    for step in 1..=20 {
        let at = crossing_x(from, to, step as f32 / 20.0);
        assert!(at <= last + 0.001 && at >= to - 0.001, "it only comes closer, and never past its place: {at} after {last}");
        last = at;
    }
    // Mended to the new fact (his A1044a-b, rule 8): it was slow at both ends (under a tenth of the way at a tenth of the time); it is quick at first and settling now.
    let (early, late) = (crossing_x(from, to, 0.1), crossing_x(from, to, 0.9));
    assert!(from - early > (from - to) * 0.3 && late - to < (from - to) * 0.01, "quick at first and settled by the end: {early} {late}");
    assert_eq!(crossing_x(8.0, 1100.0, 0.0), 8.0, "the other way round: from the left edge to the right");
    assert_eq!(crossing_x(8.0, 1100.0, 1.0), 1100.0);
}

/// The three windows of the task, with both panels wanted at their widths, and each list at its edge: what stands where, in the order of the screen.
#[test]
fn nothing_overlaps_and_nothing_leaves_the_window_at_410_700_and_1440_points_with_either_side() {
    for width in [410.0, 700.0, 960.0, 1440.0] {
        let list = model::width(width, true, None);
        let mut by_side = Vec::new();
        for side in [TabsSide::Left, TabsSide::Right] {
            let taken = model::edges(list, side);
            let docks = files_panel::fit_docks(width - taken.list(), Some(SESSIONS_WIDTH), Some(FILES_WIDTH));
            let cards = room((width, 900.0), taken, BAR_HEIGHT, docks, GROUND, files_at(side));
            let mut spans = vec![("panes", cards.panes.x, cards.panes.right())];
            spans.extend(cards.sessions.map(|rect| ("sessions", rect.x, rect.right())));
            spans.extend(cards.files.map(|rect| ("files", rect.x, rect.right())));
            if list > 0.0 {
                // The list's own span: from 0 at the left, to the window's right edge at the right.
                let (from, to) = if taken.left > 0.0 { (0.0, list) } else { (width - list, width) };
                spans.push(("list", from, to));
            }
            spans.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (name, from, to) in &spans {
                assert!(*from >= 0.0 && *to <= width + 0.001 && to >= from, "{width} {side:?}: {name} {from}..{to} is inside the window");
            }
            for pair in spans.windows(2) {
                assert!(pair[1].1 >= pair[0].2 - 0.001, "{width} {side:?}: {} ({}..{}) overlaps {} ({}..{})", pair[0].0, pair[0].1, pair[0].2, pair[1].0, pair[1].1, pair[1].2);
            }
            // The list is the first of what is on the screen at the left and the last at the right.
            if list > 0.0 {
                let names: Vec<&str> = spans.iter().map(|span| span.0).collect();
                match side {
                    TabsSide::Left => assert_eq!(names.first(), Some(&"list"), "{width}: {names:?}"),
                    TabsSide::Right => assert_eq!(names.last(), Some(&"list"), "{width}: {names:?}"),
                }
            }
            by_side.push((cards.panes.w, cards.sessions.map(|rect| rect.w), cards.files.map(|rect| rect.w)));
        }
        assert_eq!(by_side[0], by_side[1], "{width}: the panes and the panels have the same room whichever edge the list stands at");
    }
}

#[test]
fn the_files_panel_gives_way_before_the_sessions_panel_and_the_list_never_does_at_either_side() {
    // The same rule at either edge (`fit_docks` is given the window less the list and knows no side): at 960 with the list there are 720 points for the panes and the
    // panels; the panes' least is 320, so the right panel goes, and the left one stays. At 700 neither has room, and at 1440 both do. At 410 there is no list at all.
    // This is the rule for a Sessions panel that IS wanted: where the list is on the screen the Sessions are its last group and no panel is wanted
    // (the window test below says what a window with the list draws).
    for side in [TabsSide::Left, TabsSide::Right] {
        for (width, want) in [(410.0, (false, false)), (700.0, (false, false)), (960.0, (true, false)), (1440.0, (true, true))] {
            let taken = model::edges(model::width(width, true, None), side);
            let (sessions, files) = files_panel::fit_docks(width - taken.list(), Some(SESSIONS_WIDTH), Some(FILES_WIDTH));
            assert_eq!((sessions > 0.0, files > 0.0), want, "{side:?} at {width}: sessions {sessions}, files {files}");
            let cards = room((width, 900.0), taken, BAR_HEIGHT, (sessions, files), GROUND, files_at(side));
            assert!(cards.panes.w >= PANES_LEAST - 0.001, "{side:?} at {width}: the panes keep {PANES_LEAST} points at the least, they have {}", cards.panes.w);
        }
    }
}

/// A window of a Mac, in the Glass and in the Classic (design34), lays its cards as Rex Beta's window does (`one_surface.rs`): the gutter of 8 at the right edge and the foot, between a panel and the panes, and at the left edge where no
/// list stands; where a list stands the card touches its edge (the column is the ground); a window with its list put away is one card with 8 on all four sides.
#[test]
fn on_a_mac_the_cards_keep_the_gutter_of_8_and_touch_the_list() {
    let window = (1440.0, 900.0);
    let docks = (SESSIONS_WIDTH, FILES_WIDTH);
    let list = 240.0;
    let at_left = model::edges(list, TabsSide::Left);
    let cards = room(window, at_left, BAR_HEIGHT, docks, Margins::of(true, at_left), FilesAt::Right);
    let (sessions, files) = (cards.sessions.expect("the Sessions panel is drawn"), cards.files.expect("the Files panel is drawn"));
    assert_eq!(sessions.x, list, "the Sessions panel touches the list's edge: the column is the ground");
    assert_eq!(cards.panes.x, sessions.right() + GUTTER, "the gutter between the Sessions panel and the panes");
    assert_eq!(files.x, cards.panes.right() + GUTTER, "the gutter between the panes and the Files panel");
    assert_eq!(files.right(), window.0 - GUTTER, "the Files panel keeps the gutter at the window's right edge");
    for rect in [sessions, cards.panes, files] {
        assert_eq!((rect.y, rect.bottom()), (BAR_HEIGHT, window.1 - GUTTER), "every card keeps the gutter at the foot: {rect:?}");
    }
    // A list at the right is the same seen in a mirror: the card at the window's left edge keeps the gutter, and the panes touch the list. Mended to the new fact (build314, his A914e,
    // rule 8): the Files panel stood between the panes and the list, with its right side on the list's edge; it is at the left of the panes now, after the Sessions panel, and the
    // list has the right edge to itself.
    let at_right = model::edges(list, TabsSide::Right);
    let mirrored = room(window, at_right, BAR_HEIGHT, docks, Margins::of(true, at_right), FilesAt::Left);
    let (sessions, files) = (mirrored.sessions.expect("drawn"), mirrored.files.expect("drawn"));
    assert_eq!(sessions.x, GUTTER, "the Sessions panel keeps the gutter at the window's left edge, where no list stands");
    assert_eq!(files.x, sessions.right() + GUTTER, "the Files panel is a gutter after the Sessions panel");
    assert_eq!(mirrored.panes.x, files.right() + GUTTER, "and the panes a gutter after the Files panel");
    assert_eq!(mirrored.panes.right(), window.0 - list, "the panes touch the list's edge");
    // With no Sessions panel (the list holds them) the Files panel keeps the gutter at the window's left edge.
    let files_alone = room(window, at_right, BAR_HEIGHT, (0.0, FILES_WIDTH), Margins::of(true, at_right), FilesAt::Left);
    assert_eq!(files_alone.files.expect("drawn").x, GUTTER, "the Files panel is the first card at the left edge");
    // A list that is put away leaves the card the whole window less the gutter on four sides, from the top too when the window is in one row (`cards_top`).
    let away = model::edges(0.0, TabsSide::Left);
    let whole = room(window, away, GUTTER, (0.0, 0.0), Margins::of(true, away), FilesAt::Right);
    assert_eq!(whole.panes, Rect::new(GUTTER, GUTTER, window.0 - 2.0 * GUTTER, window.1 - 2.0 * GUTTER));
    // The same window on a ground (the rim of 12 that every window had before Rex's gutter, and a window of Windows until build324) is what it always was.
    let ground = room(window, at_left, BAR_HEIGHT, docks, Margins::of(false, at_left), FilesAt::Right);
    assert_eq!(ground, room(window, at_left, BAR_HEIGHT, docks, GROUND, FilesAt::Right));
    assert_eq!(ground.panes.x, list + INSET + SESSIONS_WIDTH + GAP);
}

#[test]
fn on_a_mac_nothing_overlaps_and_nothing_leaves_the_window_with_either_side() {
    for width in [410.0, 700.0, 960.0, 1440.0] {
        let list = model::width(width, true, None);
        for side in [TabsSide::Left, TabsSide::Right] {
            let taken = model::edges(list, side);
            let margins = Margins::of(true, taken);
            let docks = files_panel::fit_docks_with(width - taken.list(), margins, Some(SESSIONS_WIDTH), Some(FILES_WIDTH));
            let cards = room((width, 900.0), taken, BAR_HEIGHT, docks, margins, files_at(side));
            let mut spans = vec![("panes", cards.panes.x, cards.panes.right())];
            spans.extend(cards.sessions.map(|rect| ("sessions", rect.x, rect.right())));
            spans.extend(cards.files.map(|rect| ("files", rect.x, rect.right())));
            spans.sort_by(|a, b| a.1.total_cmp(&b.1));
            let (from, to) = if taken.left > 0.0 { (taken.left, width) } else { (0.0, width - taken.right) };
            for (name, left, right) in &spans {
                assert!(*left >= from - 0.001 && *right <= to + 0.001, "{width} {side:?}: {name} {left}..{right} is inside {from}..{to}");
            }
            for pair in spans.windows(2) {
                assert!(pair[1].1 >= pair[0].2 - 0.001, "{width} {side:?}: {} overlaps {}", pair[0].0, pair[1].0);
            }
            assert!(cards.panes.w >= PANES_LEAST - 0.001, "{side:?} at {width}: the panes keep {PANES_LEAST} points at the least, they have {}", cards.panes.w);
            // The panels and the panes fill what the list and the gutters at the sides leave, to the point, with the gutter of 8 between each two cards.
            let used = cards.panes.w + docks.0 + docks.1;
            let between = GUTTER * ((docks.0 > 0.0) as u8 + (docks.1 > 0.0) as u8) as f32;
            assert!((used + between - (width - taken.list() - margins.across())).abs() < 0.001, "{width} {side:?}: {used} of the room is used and {between} is the gutter between the cards");
            for pair in spans.windows(2) {
                assert!((pair[1].1 - pair[0].2 - GUTTER).abs() < 0.001, "{width} {side:?}: the gutter between {} and {} is {}", pair[0].0, pair[1].0, pair[1].1 - pair[0].2);
            }
        }
    }
}

// ---- a window --------------------------------------------------------------------------------------------------------------------------

/// The window lock of a test of this file, with the clock of the widgets held (what `sidebar_hide_tests::Held` is): `open` turns the process's flag for motion to "asked
/// for less" so that nothing glides unless a test asks, and the flag outlives the test's app, so the lock gives it back when the test ends, well or not.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// What a window of a test is opened with.
struct Setup {
    width: f32,
    layout: TabsLayout,
    hide: TabsHide,
    side: TabsSide,
    /// Both panels beside the panes are open.
    panels: bool,
}

/// A window with two tabs, the tabs in the list or the strip, the list shown or hidden, at the side that `setup` says.
fn open(cx: &mut TestAppContext, setup: Setup) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let guard = Held { _lock: crate::probe::lock_window(), _clock: clock };
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(setup.width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = setup.layout;
                ws.config.tabs_hide = setup.hide;
                ws.config.tabs_side = setup.side;
                ws.config.sidebar_swipe = SidebarSwipe::Always;
                ws.files.open = setup.panels;
                ws.files.sessions.open = setup.panels;
                for n in 0..2u32 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    // The window is in front, as the edge wants it, and the front pane has the keyboard, as it has in a real window.
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let scene = (guard, handle, view);
    motion(cx, false);
    settle(cx);
    scene
}

/// A window of 860 points with the list shown and nothing else open, on `side`.
fn plain(cx: &mut TestAppContext, side: TabsSide) -> Scene {
    open(cx, Setup { width: 860.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side, panels: false })
}

/// Time passes for what eases in (the column that comes or goes), and what was asked away from the window comes back.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The window drawn once.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What the system says about motion, as the window is told it (`widgets::moves()`): the flag is the process's, and a test that turns it holds the window lock.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The window is made `width` points wide, and drawn again.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
    draw(cx, handle);
}

/// Events through the window's real input path, and a frame after them.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, events: Vec<PlatformInput>) {
    cx.update_window(handle, |_, window, cx| {
        for event in events {
            window.dispatch_event(event, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn here(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The pointer is at (`x`, `y`) of the window with no button down.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(x, y), pressed_button: None, modifiers: Modifiers::none() })]);
}

/// A swipe of two fingers across the trackpad, `total` points in six steps from `at`, and time for the window to ease and be drawn again.
fn swipe(cx: &mut TestAppContext, handle: AnyWindowHandle, at: f32, total: f32) {
    let event = |phase: TouchPhase, across: f32| {
        PlatformInput::Scroll(ScrollEvent {
            position: here(at, MIDDLE),
            delta: ScrollDelta::Pixels(here(across, 0.0)),
            modifiers: Modifiers::none(),
            touch_phase: phase,
            source: ScrollSource::Pointer,
        })
    };
    draw(cx, handle);
    send(cx, handle, vec![event(TouchPhase::Started, 0.0)]);
    for _ in 0..6 {
        send(cx, handle, vec![event(TouchPhase::Moved, total / 6.0)]);
    }
    send(cx, handle, vec![event(TouchPhase::Ended, 0.0)]);
    settle(cx);
    draw(cx, handle);
}

/// The middle of the window's height, where the pointer and the fingers are.
const MIDDLE: f32 = 300.0;
/// Where the pointer rests to bring the drawer (inside the edge of six points) and where a swipe begins to bring the list from the edge.
const AT_THE_EDGE: f32 = 2.0;
const SWIPE_FROM_THE_EDGE: f32 = 6.0;
/// A point over the list at rest (it is `model::WIDTH` wide).
const OVER_THE_LIST: f32 = 120.0;

fn read<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&Workspace) -> R) -> R {
    cx.update(|cx| f(workspace.read(cx)))
}

fn edit<R>(cx: &mut TestAppContext, workspace: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Context<Workspace>) -> R) -> R {
    cx.update(|cx| workspace.update(cx, f))
}

/// The first pane of the tab in front, where the last frame laid it out.
fn first_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rect {
    read(cx, workspace, |ws| ws.layout.panes.first().map(|(_, rect)| *rect)).expect("a pane is laid out")
}

/// The config is told a layout, a hiding and a side, as `apply_config` is when the shell has saved the pick.
fn set_config(cx: &mut TestAppContext, workspace: &Entity<Workspace>, hide: TabsHide, side: TabsSide) {
    edit(cx, workspace, |ws, cx| {
        let config = Config { tabs_hide: hide, tabs_side: side, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    settle(cx);
}

/// What the window asks of its shell from now on: the settings that came out of it.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Pick>>> {
    let picks: Rc<RefCell<Vec<Pick>>> = Rc::default();
    let log = picks.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) | WorkspaceEvent::RailPick(pick) = event {
                log.borrow_mut().push(pick.clone());
            }
        })
        .detach();
    });
    picks
}

/// The palette's row of the command now, if it is offered: its title.
fn offered(cx: &mut TestAppContext, workspace: &Entity<Workspace>, command: Command) -> Option<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command)).map(|entry| entry.title))
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(command, window, cx));
    })
    .expect("the window is open");
    settle(cx);
}

fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.hiding.drawer.is_up())
}

fn away(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.sidebar.away)
}

/// The names that a frame drew, for a message that says what was there.
fn names(seen: &std::collections::BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

#[gpui_kit::test]
fn a_list_at_the_right_stands_at_the_windows_right_edge_and_the_panes_have_the_rest(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = plain(cx, TabsSide::Right);
    draw(cx, handle);
    let list = model::WIDTH;
    let seen = spots(cx, handle, "");
    assert_eq!(seen["sidebar"], [860.0 - list, 0.0, list, 700.0], "the column is as tall as the window, from its right edge in: {:?}", names(&seen));
    let pane = first_pane(cx, &workspace);
    // Mended to the new fact by design34 (rule 8): a Mac's window lays its cards as one gutter of 8 all round and none beside the list in either style (it was the rim of 12
    // in the Classic, which kept it beside the list too), so the panes keep the gutter at the left and the card touches the list's edge.
    assert_eq!((pane.x, pane.right()), (GUTTER, 860.0 - list), "the panes keep the gutter at the left and touch the list's edge");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), list, "the layout's column is the list's width, as at the left");
    // The head of the list is the same head in a mirror: the button that puts the list away stands at the window's edge. (The layout button that stood before it, towards the panes,
    // is gone: fix417, his A852, rule 8.)
    let hide = seen["side-hide"];
    assert!(hide[0] >= 860.0 - list && hide[0] + hide[2] <= 860.0 + 0.01, "the hide button is in the list's head: {hide:?}");
    assert!(!seen.contains_key("tabs-layout"), "and no layout button is drawn: {:?}", names(&seen));
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): the bar kept the lights and the Sessions button at its left for a list at the right (the panel
    // opened at the left); the Sessions are the list's last group at either edge now and no button of the window opens them, so the bar has none.
    assert!(!seen.contains_key("sessions"), "the Sessions are the list's own group, no button of the bar: {:?}", names(&seen));
    // The list says where it is for a script, in words only when it is the right.
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(said.starts_with("sidebar: 240 wide at the right, 0 unread\n"), "{said}");
}

#[gpui_kit::test]
fn a_list_at_the_left_is_where_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = plain(cx, TabsSide::Left);
    draw(cx, handle);
    let list = model::WIDTH;
    let seen = spots(cx, handle, "");
    assert_eq!(seen["sidebar"], [0.0, 0.0, list, 700.0]);
    let pane = first_pane(cx, &workspace);
    // Mended to the new fact by design34 (rule 8; see the test above): the card touches the list's edge and keeps the gutter of 8 at the right (it was the rim of 12 at both).
    assert_eq!((pane.x, pane.right()), (list, 860.0 - GUTTER));
    // Mended to the new fact by build297_sessions_in_the_list (his A857, rule 8): the Sessions are the list's last group (`Earlier`, opened in place), no button of its head, so
    // the head keeps the hide button and has no Sessions button.
    let hide = seen["side-hide"];
    assert!(hide[0] < list, "the hide button is in the head of the list: {hide:?}");
    assert!(!seen.contains_key("sessions"), "and the head has no Sessions button: {:?}", names(&seen));
    let said = cx.update(|cx| workspace.read(cx).describe_sidebar(cx));
    assert!(said.starts_with("sidebar: 240 wide, 0 unread\n"), "a list at the left reads as it always did: {said}");
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_the_side_means_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Setup { width: 860.0, layout: TabsLayout::Horizontal, hide: TabsHide::Never, side: TabsSide::Right, panels: false });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 0.0, "there is no column");
    assert!(!read(cx, &workspace, |ws| ws.list_at_right()), "and nothing is at the right");
    // Mended to the new fact by design34 (rule 8): the gutter of 8, not the rim of 12.
    assert_eq!(first_pane(cx, &workspace).x, GUTTER, "the panes have the room of the window");
    let seen = spots(cx, handle, "");
    assert!(!seen.contains_key("sidebar") && !seen.contains_key("side-list"), "no list is drawn: {:?}", names(&seen));
    assert_eq!(offered(cx, &workspace, Command::TabsSide), None, "the palette does not offer the side of a list that is not there");
}

#[gpui_kit::test]
fn the_command_says_the_side_it_goes_to_and_writes_the_one_key(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = plain(cx, TabsSide::Left);
    assert_eq!(offered(cx, &workspace, Command::TabsSide).as_deref(), Some("Put the tab list on the right"));
    let picks = listen(cx, &workspace);
    run(cx, handle, &workspace, Command::TabsSide);
    assert_eq!(*picks.borrow(), [Pick::TabsSide(TabsSide::Right)], "one word for the file, and the layout of the tabs is not touched");
    set_config(cx, &workspace, TabsHide::Never, TabsSide::Right);
    assert_eq!(offered(cx, &workspace, Command::TabsSide).as_deref(), Some("Put the tab list on the left"), "the title says where the next press goes");
    picks.borrow_mut().clear();
    run(cx, handle, &workspace, Command::TabsSide);
    assert_eq!(*picks.borrow(), [Pick::TabsSide(TabsSide::Left)]);
}

#[gpui_kit::test]
fn a_change_of_the_side_moves_the_list_and_each_side_keeps_the_width_it_was_given(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = plain(cx, TabsSide::Right);
    draw(cx, handle);
    // The edge of the list at the right is its LEFT edge: the pointer 300 points from the window's right edge makes it 300 wide.
    let seen = spots(cx, handle, "");
    let edge = seen["side-edge"];
    assert!(edge[0] >= 860.0 - model::WIDTH && edge[0] < 860.0 - model::WIDTH + 12.0, "the edge that is taken is the one beside the panes: {edge:?}");
    let (x, y) = crate::probe::centre("side-edge").expect("the edge is drawn");
    send(cx, handle, vec![PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: here(x, y), modifiers: Modifiers::none(), click_count: 1, first_mouse: false })]);
    send(cx, handle, vec![PlatformInput::MouseMove(MouseMoveEvent { position: here(860.0 - 300.0, y), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::none() })]);
    send(cx, handle, vec![PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: here(860.0 - 300.0, y), modifiers: Modifiers::none(), click_count: 1 })]);
    settle(cx);
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| (ws.sidebar.width, ws.sidebar.width_right)), (None, Some(300.0)), "the right list kept its width, and the left one's is untouched");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 300.0);
    let seen = spots(cx, handle, "");
    assert_eq!(seen["sidebar"], [860.0 - 300.0, 0.0, 300.0, 700.0]);
    // The width the right list was given is saved under its own key, and the left key is not written.
    let saved = cx.update(|cx| workspace.read(cx).state(cx));
    assert_eq!((saved.sidebar_width, saved.sidebar_width_right), (None, Some(300.0)));
    // At the left the list is the width it never had taken to anything, and put back at the right it finds its 300.
    set_config(cx, &workspace, TabsHide::Never, TabsSide::Left);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), model::WIDTH, "the left edge was never taken anywhere");
    set_config(cx, &workspace, TabsHide::Never, TabsSide::Right);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(860.0)), 300.0);
}

#[gpui_kit::test]
fn the_pointer_at_the_right_edge_brings_the_drawer_of_a_list_at_the_right_and_the_left_edge_brings_nothing(cx: &mut TestAppContext) {
    let width = 860.0;
    let (_guard, handle, workspace) = open(cx, Setup { width, layout: TabsLayout::Vertical, hide: TabsHide::Auto, side: TabsSide::Right, panels: false });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(width)), 0.0, "the layout has no column while the list hides");
    let begin = first_pane(cx, &workspace);
    // Mended to the new fact by design34 (rule 8): the gutter of 8 at both sides, not the rim of 12.
    assert_eq!((begin.x, begin.right()), (GUTTER, width - GUTTER), "the panes have the whole window");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "the left edge is the edge of nothing: the list stands at the right");
    point_at(cx, handle, width - AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace), "the right edge brings it");
    assert_eq!(read(cx, &workspace, |ws| ws.sidebar.hiding.drawer.cause()), Some(Cause::Pointer), "the pointer brought it, so the pointer going away takes it");
    let seen = spots(cx, handle, "");
    assert_eq!(seen["tabs-drawer"], [width - model::WIDTH, 0.0, model::WIDTH, 700.0], "the drawer is as high as the window and comes out of its right edge");
    assert_eq!(first_pane(cx, &workspace), begin, "the panes did not move for it");
    // The pointer in the drawer keeps it; at the other side of the window it does not.
    point_at(cx, handle, width - OVER_THE_LIST, MIDDLE);
    assert!(up(cx, &workspace));
    point_at(cx, handle, 2.0 * OVER_THE_LIST, MIDDLE);
    assert!(up(cx, &workspace), "400 ms have not passed");
    cx.executor().advance_clock(Duration::from_millis(450));
    crate::widgets::advance_clock(Duration::from_millis(450));
    cx.run_until_parked();
    draw(cx, handle);
    assert!(!up(cx, &workspace), "the pointer left it and 450 ms went by");
}

#[gpui_kit::test]
fn a_change_of_the_side_lets_go_of_a_drawer_that_the_old_edge_brought(cx: &mut TestAppContext) {
    let width = 860.0;
    let (_guard, handle, workspace) = open(cx, Setup { width, layout: TabsLayout::Vertical, hide: TabsHide::Auto, side: TabsSide::Left, panels: false });
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(up(cx, &workspace));
    set_config(cx, &workspace, TabsHide::Auto, TabsSide::Right);
    assert!(!up(cx, &workspace), "the drawer of the old edge is let go when the list goes to the other");
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    assert!(!up(cx, &workspace), "and the old edge brings nothing now");
}

#[gpui_kit::test]
fn a_swipe_across_a_list_at_the_right_puts_it_away_and_one_from_its_edge_brings_it_back(cx: &mut TestAppContext) {
    let width = 860.0;
    let (_guard, handle, workspace) = plain(cx, TabsSide::Right);
    // The fingers going left over the list is the way a list at the right is pulled IN: nothing happens to it.
    swipe(cx, handle, width - OVER_THE_LIST, -150.0);
    assert!(!away(cx, &workspace), "the wrong way: it stays");
    // The fingers going right over it push it out of the window's right edge.
    swipe(cx, handle, width - OVER_THE_LIST, 150.0);
    assert!(away(cx, &workspace), "across it, towards the edge it stands at: it is put away");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(width)), 0.0, "and the panes have its room");
    assert!(crate::probe::centre("side-show").is_some(), "the bar has the button that brings the list back");
    // From the left edge a swipe brings nothing; from the right edge, going left, it does.
    swipe(cx, handle, SWIPE_FROM_THE_EDGE, 150.0);
    assert!(away(cx, &workspace), "the left edge is not the list's");
    swipe(cx, handle, width - SWIPE_FROM_THE_EDGE, -150.0);
    assert!(!away(cx, &workspace), "the fingers going left from the right edge bring it back");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(width)), model::WIDTH);
}

#[gpui_kit::test]
fn the_files_panel_stands_at_the_left_of_the_panes_with_the_list_alone_at_the_right_and_the_sessions_are_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Setup { width: 1440.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    let (sessions, files) = read(cx, &workspace, |ws| ws.files.drawn.get());
    // Mended to the new fact by build297_sessions_in_the_list (his A857, rule 8): a list that is on the screen holds the Sessions as the body of its last group, so no panel of
    // them stands at the left of the panes (it was 244 wide), and the panes begin at the window's own gutter.
    assert!(sessions == 0.0 && files > 0.0, "the Sessions have no panel with the list, and the Files panel has room at 1440: {sessions} {files}");
    assert!(read(cx, &workspace, |ws| ws.files.card.in_list.get()), "the Sessions are the body of the list's group");
    let pane = first_pane(cx, &workspace);
    let panel = read(cx, &workspace, |ws| ws.card_room((1440.0, 700.0)).files).expect("the Files panel is drawn");
    // Mended to the new fact (build314, his A914e, rule 8; design34 had the gutter of 8 and the touch of the list before it): the panes were the first thing at the window's left edge
    // and the Files panel stood between them and the list. Each edge has one sidebar now: the Files panel is the first card at the left edge, the panes follow it, and they touch the
    // list, which is alone at the right edge.
    assert_eq!((panel.x, panel.w), (GUTTER, files), "the Files panel is the first thing at the window's left edge");
    assert_eq!(pane.x, GUTTER + files + GAP, "the panes follow it");
    assert_eq!(pane.right(), 1440.0 - model::WIDTH, "and touch the list, which is alone at the right edge");
    let area = cx.update_window(handle, |_, window, cx| workspace.read(cx).panes_area(window)).expect("the window is open");
    assert_eq!((area.x, area.right()), (pane.x, pane.right()), "what a pane that is to join the tab is told is the room of the panes, from the same place");
    // At 960 the panes have 720 points for them and the Files panel: it has its room, as no panel of the Sessions shares it.
    resize_to(cx, handle, 960.0);
    let (sessions, files) = read(cx, &workspace, |ws| ws.files.drawn.get());
    assert!(sessions == 0.0 && files > 0.0, "at 960 the panel at the right still has room: {sessions} {files}");
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(960.0)), model::WIDTH, "and the list does not give way");
    // At 700 the Files panel has no room, and the list is still there.
    resize_to(cx, handle, 700.0);
    assert_eq!(read(cx, &workspace, |ws| ws.files.drawn.get()), (0.0, 0.0));
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(700.0)), model::WIDTH);
    // Under 480 there is no list at either side: the tabs are along the top.
    resize_to(cx, handle, 410.0);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(410.0)), 0.0);
}

/// The side of the list is flipped with no time passing and the window is drawn once (`set_config` lets 600 ms go by, which is longer than any glide).
fn flip(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, side: TabsSide) {
    edit(cx, workspace, |ws, cx| {
        let config = Config { tabs_side: side, ..ws.config.clone() };
        ws.apply_config(&config, cx);
    });
    draw(cx, handle);
}

/// build314 (his A914e: "when the tab list goes to the right there are two right sidebars, not pretty"): each edge of the window has ONE sidebar. With the list at the left the Files and
/// Changes panel is at the right, as it always was, and its button is at the right end of the bar; with the list at the right the panel is at the LEFT of the panes, the list is alone at
/// the right edge and the panes touch it, and the button stands at the left end of the bar over its panel. Read in the window's own boxes, in a window of 1100 and one of 960 points.
#[gpui_kit::test]
fn each_edge_has_one_sidebar_the_files_panel_and_its_button_stand_at_the_edge_the_list_is_not_at(cx: &mut TestAppContext) {
    for width in [1100.0, 960.0] {
        for side in [TabsSide::Left, TabsSide::Right] {
            let (guard, handle, workspace) = open(cx, Setup { width, layout: TabsLayout::Vertical, hide: TabsHide::Never, side, panels: true });
            draw(cx, handle);
            let what = format!("{side:?} at {width}");
            let seen = spots(cx, handle, "");
            let (at, room, drawn, said) = read(cx, &workspace, |ws| (ws.files.at.get(), ws.card_room((width, 700.0)), ws.files.drawn.get(), ws.describe_panels()));
            assert_eq!(at, files_at(side), "{what}: the panel is at the edge the list is not at");
            assert!(drawn.0 == 0.0 && drawn.1 > 0.0, "{what}: the Sessions are in the list and the Files panel has room: {drawn:?}");
            let panel = room.files.expect("the panel is drawn");
            let (list, button) = (seen["sidebar"], seen["files"]);
            match side {
                TabsSide::Left => {
                    assert_eq!(list[0], 0.0, "{what}: the list is at the left edge");
                    assert_eq!((room.panes.x, panel.right()), (list[2], width - GUTTER), "{what}: the panes touch the list and the panel is at the right edge");
                    assert_eq!(room.panes.right() + GUTTER, panel.x, "{what}: a gutter between them");
                    assert!(button[0] > width / 2.0, "{what}: the button is at the right end of the bar: {button:?}");
                    assert!(!said.contains("at the left"), "{what}: a list at the left reads as it always did: {said}");
                }
                TabsSide::Right => {
                    assert_eq!(list[0] + list[2], width, "{what}: the list ends at the window's right edge");
                    assert_eq!((panel.x, room.panes.right()), (GUTTER, width - list[2]), "{what}: the panel is the first card at the left edge and the panes touch the list");
                    assert_eq!(panel.right() + GUTTER, room.panes.x, "{what}: a gutter between the panel and the panes");
                    assert!(panel.right() < list[0], "{what}: no second column beside the list at its edge");
                    assert!(button[0] > 0.0 && button[0] >= panel.x && button[0] + button[2] <= panel.right() + 0.5, "{what}: the button is at the left end of the bar, over its panel: {button:?} {panel:?}");
                    assert!(said.contains(" wide at the left"), "{what}: a script reads the edge from the panels' line: {said}");
                }
            }
            drop(guard);
        }
    }
}

/// A window too narrow for the panel beside the list (800 points: the panes keep 320, the list 240) puts the panel away, and the list stays: the panel gives way first, at either edge,
/// and its button still stands at the edge the setting says.
#[gpui_kit::test]
fn the_panel_gives_way_before_the_list_in_a_narrow_window_and_its_button_stays_at_its_edge(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (guard, handle, workspace) = open(cx, Setup { width: 800.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side, panels: true });
        draw(cx, handle);
        let seen = spots(cx, handle, "");
        let drawn = read(cx, &workspace, |ws| ws.files.drawn.get());
        assert_eq!(drawn, (0.0, 0.0), "{side:?}: the panel has no room at 800 and the list is not asked to give way");
        assert!(seen.contains_key("sidebar"), "{side:?}: the list is still there");
        let button = seen["files"];
        match side {
            TabsSide::Left => assert!(button[0] > 400.0, "{side:?}: the button is at the right end: {button:?}"),
            TabsSide::Right => assert!(button[0] < 400.0, "{side:?}: the button is at the left end: {button:?}"),
        }
        drop(guard);
    }
}

/// Where there is no list at an edge to be the second sidebar, the panel stays at the right: the tabs along the top, a window under 480 points (the strip has the tabs, no list at any
/// edge), and a window of a Mac in one row (the list is put away, the first card at the left wears the window's buttons, which only the Sessions panel is made to do). A list that
/// hides in a drawer is still at its edge: the setting decides and not what is drawn, so the panel does not jump to the other edge each time the drawer comes.
#[gpui_kit::test]
fn the_panel_stays_at_the_right_where_there_is_no_list_to_make_two_sidebars_and_does_not_jump_with_the_drawer(cx: &mut TestAppContext) {
    let (guard, handle, workspace) = open(cx, Setup { width: 860.0, layout: TabsLayout::Horizontal, hide: TabsHide::Never, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.files_edge(860.0)), FilesAt::Right, "the tabs along the top: there is no list, whatever the key says");
    drop(guard);
    let (guard, handle, workspace) = open(cx, Setup { width: 410.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.files_edge(410.0)), FilesAt::Right, "under 480 points there is no list at either edge");
    drop(guard);
    let (guard, handle, workspace) = open(cx, Setup { width: 1100.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.files_edge(1100.0)), FilesAt::Left);
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.away = true;
        cx.notify();
    });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.files_edge(1100.0)), FilesAt::Right, "a Mac window in one row keeps the panel at the right");
    assert!(!read(cx, &workspace, |ws| ws.describe_panels()).contains("at the left"));
    drop(guard);
    let (_guard, handle, workspace) = open(cx, Setup { width: 1100.0, layout: TabsLayout::Vertical, hide: TabsHide::Auto, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.side_width(1100.0)), 0.0, "the list is in its drawer, not in the layout");
    assert_eq!(read(cx, &workspace, |ws| ws.files_edge(1100.0)), FilesAt::Left, "and the panel stays at the left, where it will be when the drawer is put away for good");
}

/// A flip of the list's side moves the open panel across. Where motion is not wanted it is at its new place in the first frame and nothing glides; where it is wanted it glides from
/// where it stood for the time the panes' own slide takes (`widgets::MOTION`), is drawn over the panes while it does, has no edge to take for that moment, and is a plain card again after.
#[gpui_kit::test]
fn a_flip_of_the_side_moves_the_open_panel_across_and_it_glides_only_where_motion_is_wanted(cx: &mut TestAppContext) {
    let width = 1100.0;
    let (_guard, handle, workspace) = open(cx, Setup { width, layout: TabsLayout::Vertical, hide: TabsHide::Never, side: TabsSide::Left, panels: true });
    draw(cx, handle);
    let stood = |cx: &mut TestAppContext| read(cx, &workspace, |ws| ws.card_room((width, 700.0)).files).expect("the panel is drawn");
    let at_the_right = stood(cx);
    assert_eq!(at_the_right.right(), width - GUTTER);
    // With motion off (what `open` leaves) it is across in the first frame, and nothing glides.
    flip(cx, handle, &workspace, TabsSide::Right);
    let at_the_left = stood(cx);
    assert_eq!(at_the_left.x, GUTTER, "the panel is at the left edge in the first frame");
    assert!(read(cx, &workspace, |ws| ws.crossing_now()).is_none(), "no glide where motion is not wanted");
    assert!(spots(cx, handle, "files-").contains_key("files-edge"), "and its edge is there");
    // With motion on the way back glides: from the left edge, where it stood, to the right one.
    assert!(motion(cx, true), "the window is told that motion is wanted");
    flip(cx, handle, &workspace, TabsSide::Left);
    assert_eq!(stood(cx), at_the_right, "it is laid out where it ends");
    let crossing = read(cx, &workspace, |ws| ws.crossing_now()).expect("it glides");
    assert_eq!(crossing.from, at_the_left.x, "from where it stood");
    assert!(!spots(cx, handle, "files-").contains_key("files-edge"), "its edge is not drawn while it glides");
    // The time of the glide goes by: it is a plain card again, with its edge.
    let time = Duration::from_millis(300);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.crossing_now()).is_none(), "the glide is over");
    assert!(spots(cx, handle, "files-").contains_key("files-edge"), "and its edge is back");
    assert_eq!(stood(cx), at_the_right);
}

/// The edge of the panel at the left of the panes is taken on its right side, across the gap that faces the panes, and the pointer makes the panel as wide as it is from the left edge:
/// to the right is wider (it is to the left for the panel at the right).
#[gpui_kit::test]
fn the_edge_of_the_panel_at_the_left_is_on_its_right_side_and_the_pointer_to_the_right_makes_it_wider(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, Setup { width: 1100.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side: TabsSide::Right, panels: true });
    draw(cx, handle);
    let begins = read(cx, &workspace, |ws| ws.card_room((1100.0, 700.0)).files).expect("the panel is drawn");
    let seen = spots(cx, handle, "files-");
    let edge = seen["files-edge"];
    assert!((edge[0] + edge[2] / 2.0 - begins.right()).abs() <= 1.0 && edge[2] == 10.0, "the strip is centred on the panel's right side and 10 points wide: {edge:?} {begins:?}");
    let (x, y) = crate::probe::centre("files-edge").expect("the edge is drawn");
    cx.update_window(handle, |_, window, cx| window.drag(here(x, y), here(x + 60.0, y), cx)).expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
    let wider = read(cx, &workspace, |ws| ws.files.drawn.get().1);
    assert!((wider - (begins.w + 60.0)).abs() < 1.5, "60 points to the right is 60 wider: {} to {wider}", begins.w);
    let moved = read(cx, &workspace, |ws| ws.card_room((1100.0, 700.0)).files).expect("the panel is drawn");
    assert_eq!(moved.x, begins.x, "its left side stays at the window's edge");
    let (x, y) = crate::probe::centre("files-edge").expect("the edge is drawn");
    cx.update_window(handle, |_, window, cx| window.drag(here(x, y), here(x - 80.0, y), cx)).expect("the window is open");
    cx.run_until_parked();
    draw(cx, handle);
    let narrower = read(cx, &workspace, |ws| ws.files.drawn.get().1);
    assert!((narrower - (wider - 80.0)).abs() < 1.5, "and 80 to the left is 80 narrower: {wider} to {narrower}");
}

/// The keys go over the areas in the order they are on the screen (F6): with the list at the right the panel of the files and the changes is the first from the left, then the panes,
/// then the list; with the list at the left it is the list, the panes and the panel.
#[gpui_kit::test]
fn the_keyboard_goes_over_the_files_panel_first_where_it_stands_at_the_left(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (guard, handle, workspace) = open(cx, Setup { width: 1100.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side, panels: true });
        // The Changes are an area with no folder too (`areas_shown`); the quiet window has none.
        edit(cx, &workspace, |ws, cx| {
            ws.files.card.view = card::View::Changes;
            cx.notify();
        });
        draw(cx, handle);
        let shown = cx.update_window(handle, |_, window, cx| workspace.read(cx).areas_shown(window, cx)).expect("the window is open");
        let want = match side {
            TabsSide::Left => vec![Area::Rail, Area::Panes, Area::Files],
            TabsSide::Right => vec![Area::Files, Area::Panes, Area::Rail],
        };
        assert_eq!(shown, want, "{side:?}: F6 goes from the left of the screen to the right");
        drop(guard);
    }
}

/// The button that a person hid is a line of the one menu where it would stand, at the left end of the bar with the list at the right as at the right end with it at the left, and the
/// line wears the sign of the edge its panel is at.
#[gpui_kit::test]
fn a_files_button_that_was_hidden_is_a_line_of_the_menu_with_the_sign_of_its_panels_edge(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (guard, handle, workspace) = open(cx, Setup { width: 1100.0, layout: TabsLayout::Vertical, hide: TabsHide::Never, side, panels: true });
        edit(cx, &workspace, |ws, cx| {
            ws.config.bar_buttons_hidden = Some(vec!["files".to_string()]);
            cx.notify();
        });
        draw(cx, handle);
        let seen = spots(cx, handle, "");
        assert!(!seen.contains_key("files"), "{side:?}: the person hid it: {:?}", names(&seen));
        let (away, facts) = cx.update(|cx| (workspace.read(cx).bar_away.borrow().clone(), workspace.read(cx).more_facts(cx)));
        assert!(away.contains(&"files"), "{side:?}: it is a line of the one menu: {away:?}");
        assert_eq!(facts.files_left, side == TabsSide::Right, "{side:?}: the line knows where the panel stands");
        let lines = super::bar_menu::more_lines(&facts);
        let line = lines.iter().find(|line| line.key == "files").expect("the line is there");
        assert_eq!(line.icon, if side == TabsSide::Right { assets::PANEL_LEFT } else { assets::PANEL_RIGHT }, "{side:?}: the sign of the edge");
        drop(guard);
    }
}

/// The bar whose files button stands at the left has none at its right end and leaves its room to the others: the project and the board survive in every room where they did with the
/// button there, and in some where they did not. A button the person hid is not said by `bar_draws_at`: where the button would stand is `render_bar`'s to tell (`hid_here`).
#[test]
fn the_bar_with_its_files_button_at_the_left_has_none_at_the_right_and_leaves_its_room_to_the_others() {
    use super::bar::{bar_draws, bar_draws_at};
    use crate::chrome_buttons::Hidden;
    let nothing = Hidden::default();
    let mut gained = false;
    for room in (0..900).step_by(5).map(|room| room as f32) {
        let (here, there) = (bar_draws(room, &nothing, false, true), bar_draws_at(true, false, room, &nothing, false, true));
        assert!(!there.files && !there.away.contains(&"files"), "{room}: the button is not the right side's and not a line of the menu while it is drawn at the left: {there:?}");
        assert!(there.project >= here.project && there.board >= here.board && there.palette >= here.palette, "{room}: no button of the right side is lost for it: {here:?} {there:?}");
        gained |= (there.project && !here.project) || (there.board && !here.board);
    }
    assert!(gained, "the room that the button takes at the right is the others' now, in some width");
    // The other way round (the button at the right) is the old rule, to the bit.
    for room in (0..900).step_by(5).map(|room| room as f32) {
        assert_eq!(bar_draws(room, &nothing, false, true), bar_draws_at(false, false, room, &nothing, false, true), "{room}");
    }
}

#[gpui_kit::test]
fn the_keyboard_goes_over_the_areas_in_the_order_they_are_on_the_screen_for_either_side(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (guard, handle, workspace) = plain(cx, side);
        draw(cx, handle);
        let shown = cx.update_window(handle, |_, window, cx| workspace.read(cx).areas_shown(window, cx)).expect("the window is open");
        let want = match side {
            TabsSide::Left => [Area::Rail, Area::Panes],
            TabsSide::Right => [Area::Panes, Area::Rail],
        };
        assert_eq!(shown, want, "{side:?}: F6 goes from the left of the screen to the right");
        // One window at a time: the lock of the first is let go before the second is opened.
        drop(guard);
    }
}

/// Pane heads are shown whatever side the list is at (Rex's `Right Side` has them always, and ours is the one window that has no setting for it). Mended to the new fact by
/// design34 (rule 8): on a Mac the head stands INSIDE its card at the top with the list at either side, in either style (the pin said "in the bar's row over its card" for the
/// left, which was design22's place for it and was the place of a window of Windows until build324, which lays its heads as a Mac does now, `head_row_tests`); the bar's buttons stand over the right end of the head instead.
#[gpui_kit::test]
fn a_pane_has_its_head_with_the_list_at_either_side(cx: &mut TestAppContext) {
    for side in [TabsSide::Left, TabsSide::Right] {
        let (guard, handle, workspace) = plain(cx, side);
        draw(cx, handle);
        let seen = spots(cx, handle, "");
        let pane = first_pane(cx, &workspace);
        let head = seen.get("pane-head-100").copied().unwrap_or_else(|| panic!("{side:?}: the pane has its head; drawn: {:?}", names(&seen)));
        assert!(head[0] >= pane.x - 0.01 && head[0] + head[2] <= pane.right() + 0.01, "{side:?}: the head is inside the pane's width: {head:?} in {pane:?}");
        assert!(head[1] >= pane.y - 0.01 && head[1] < pane.y + 60.0, "{side:?}: and at its top: {head:?} in {pane:?}");
        drop(guard);
    }
}

/// Where the bar's row and the list at the right meet (fix275, the owner's to change by a word): the head of the pane at the top stays INSIDE its card, under the bar, as it does with
/// the tabs along the top, and no head stands in the bar's row, so the right edge keeps the look of its own pictures. Since design34 this is so on a Mac in either style, which has no
/// head in the bar's row at all (the bar's buttons stand over the head of the card at the window's right edge); a window of Windows laid a head there until build324 (`head_row.rs`).
#[gpui_kit::test]
fn with_the_list_at_the_right_the_head_of_the_pane_at_the_top_stays_in_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = plain(cx, TabsSide::Right);
    // Two frames, as the heads of the bar's row are laid against what the first one found: with the list at the right there are none to find.
    spots(cx, handle, "");
    let seen = spots(cx, handle, "");
    let card = first_pane(cx, &workspace);
    assert_eq!(card.y, bar_row(), "the card begins under the bar's row, where it always did");
    assert!(!read(cx, &workspace, |ws| ws.heads_are_in_the_bar()), "no head stands in the bar's row with the list at the right");
    let head = seen.get("pane-head-100").copied().unwrap_or_else(|| panic!("the pane has its head; drawn: {:?}", names(&seen)));
    let (edge, height) = (super::one_row::PANE_EDGE, crate::design::pane_head().height);
    assert_eq!([head[1], head[3]], [card.y + edge, height], "the head is the first thing inside the card, not the bar's row: {head:?} in {card:?}");
    assert!(head[0] >= card.x && head[0] + head[2] <= card.right() + 0.01, "and inside the card's width: {head:?} in {card:?}");
    assert_eq!(seen["pane-body-100"][1], card.y + edge + height, "the Thread begins under the head, which has its room: {:?}", seen["pane-body-100"]);
}
