//! The sheet look of the panes in a window (b3440; `sheet_look.rs`, the arithmetic in `design/sheet.rs`): a choice of Settings (`pane_surface`) that takes the gutter out from between the panes
//! of a tab, makes each pane round only where the sheet is, draws a line on every seam and one round the whole, and takes a hand that holds a seam to the divider as a gap is held. What a
//! float or a panel does is what it did (they stay cards). GPUI's test window; the panes are stand-ins that the server does not know (nothing is spawned). The look is a choice of the whole
//! process, as the head's style is, so a test says it as Settings does (`apply_config`) and puts it back; no size or colour of the look is pinned here, only where things are in relation.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::config::{PaneSurface, SheetLines};
use crate::design::continuous::Radii;
use crate::layout::Rect;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::{drag_to, press_at as press, release_at as release};

/// The panes of the tests. Their numbers are far from the small ones that a new pane is given by the test server, which a stand-in pane must not share.
/// The corner of a card of the window, by its form.
const CARD_RADIUS: f32 = crate::design::Form::Card.corner().points();
const A: PaneId = 101;
const B: PaneId = 102;
const C: PaneId = 103;

/// What a test of the sheet holds while it runs: the look is a flag of the thread that draws, and it goes back to cards when the test ends, the way the tests of the head's style put
/// theirs back.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        crate::design::sheet::set_surface(PaneSurface::Cards);
    }
}

/// A tab of the panes `ids` in a row, with the panes standing as `surface` says, and a frame drawn, so that the window knows the layout it begins with.
fn open(cx: &mut TestAppContext, surface: PaneSurface, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Restore) {
    let restore = Restore;
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "sheet", window, cx);
        ws
    });
    choose(cx, handle, &view, |config| config.pane_surface = surface);
    (guard, handle, view, restore)
}

/// A choice of Settings as the window takes it (`apply_config`, where the file is read again), and the frames drawn with it.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, change: impl FnOnce(&mut Config)) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            change(&mut config);
            ws.apply_config(&config, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn rect_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(id)).expect("the pane is laid out")
}

/// A number of the layout (points) in the pixels that a probe tells its boxes in.
fn px_of(points: f32) -> f32 {
    f32::from(crate::scale::px(points))
}

/// Two numbers that are the same to the eye: a probe writes a box in whole pixels.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.5
}

#[gpui_kit::test]
fn the_panes_of_a_sheet_touch_and_the_cards_keep_the_gutter_between_them(cx: &mut TestAppContext) {
    for surface in [PaneSurface::Cards, PaneSurface::Sheet] {
        let (_guard, _handle, view, _restore) = open(cx, surface, &[A, B, C]);
        let rects = [A, B, C].map(|id| rect_of(cx, &view, id));
        for pair in rects.windows(2) {
            let between = pair[1].x - pair[0].right();
            match surface {
                PaneSurface::Sheet => assert!(between.abs() < 0.01, "two panes of a sheet touch: {between}"),
                PaneSurface::Cards => assert!((between - GAP).abs() < 0.01, "two cards have the gutter between them: {between}"),
            }
            assert!((pair[0].y - pair[1].y).abs() < 0.01 && (pair[0].h - pair[1].h).abs() < 0.01, "and they stand level: {pair:?}");
        }
        let covered = rects[2].right() - rects[0].x;
        let sum: f32 = rects.iter().map(|rect| rect.w).sum();
        match surface {
            PaneSurface::Sheet => assert!((sum - covered).abs() < 0.01, "the panes of a sheet fill the whole room between them: {sum} of {covered}"),
            PaneSurface::Cards => assert!((covered - sum - 2.0 * GAP).abs() < 0.01, "and the cards leave two gutters in it: {sum} of {covered}"),
        }
    }
}

#[gpui_kit::test]
fn a_sheet_has_a_line_on_each_seam_and_one_round_the_whole_and_cards_have_none_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Cards, &[A, B, C]);
    assert!(drawn(cx, handle, "sheet-").is_empty(), "cards draw nothing of a sheet: {:?}", drawn(cx, handle, "sheet-"));
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Sheet);
    let found = spots(cx, handle, "sheet-");
    for name in ["sheet-divider-0", "sheet-divider-1", "sheet-line-0", "sheet-line-1"] {
        assert!(found.contains_key(name), "{name} is drawn on a sheet of three panes; what is: {:?}", found.keys().collect::<Vec<_>>());
    }
    assert!(!found.contains_key("sheet-divider-2"), "two seams for three panes: {:?}", found.keys().collect::<Vec<_>>());
    // The line round the whole is what a card has round itself, and a card has none in a Light look of the Glass.
    let outlined = cx.update(|cx| view.read(cx).card_has_outline());
    assert_eq!(found.contains_key("sheet-ring"), outlined, "one line round the whole where a card has one round itself: {:?}", found.keys().collect::<Vec<_>>());
    if let Some(ring) = found.get("sheet-ring") {
        let all = [A, B, C].map(|id| rect_of(cx, &view, id));
        let cover = crate::design::sheet::cover(all).expect("three panes cover something");
        assert!(near(ring[0], px_of(cover.x)) && near(ring[1], px_of(cover.y)) && near(ring[2], px_of(cover.w)) && near(ring[3], px_of(cover.h)), "the ring is round all the panes: {ring:?} against {cover:?}");
    }
    // Each line stands on its seam, as long as the panes beside it, and is held by a strip that is wider than it.
    for (index, (left, right)) in [(A, B), (B, C)].into_iter().enumerate() {
        let (left, right) = (rect_of(cx, &view, left), rect_of(cx, &view, right));
        assert!(near(left.right(), right.x), "the two panes meet at the seam");
        let (line, strip) = (found[&format!("sheet-line-{index}")], found[&format!("sheet-divider-{index}")]);
        assert!(near(line[0] + line[2] / 2.0, px_of(left.right())), "line {index} is on its seam: {line:?} against {}", left.right());
        assert!(line[2] <= px_of(2.0), "and it is thin: {line:?}");
        assert!(near(line[1], px_of(left.y)) && near(line[3], px_of(left.h)), "as long as the panes beside it: {line:?} against {left:?}");
        assert!(strip[0] <= line[0] + 0.5 && strip[0] + strip[2] >= line[0] + line[2] - 0.5, "the strip that is taken hold of holds the line: {strip:?} {line:?}");
        assert!(strip[2] > line[2], "and is wider than it: {strip:?} {line:?}");
    }
    // The choice goes back as it came: the gutter is the panes' again and nothing of the sheet is drawn.
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Cards);
    assert!(drawn(cx, handle, "sheet-").is_empty(), "cards again: {:?}", drawn(cx, handle, "sheet-"));
    let (first, second) = (rect_of(cx, &view, A), rect_of(cx, &view, B));
    assert!((second.x - first.right() - GAP).abs() < 0.01, "and the gutter is back: {first:?} {second:?}");
}

#[gpui_kit::test]
fn the_lines_run_on_through_the_ground_to_the_edge_only_when_asked_to(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Sheet, &[A, B]);
    let pane = rect_of(cx, &view, A);
    let between = spots(cx, handle, "sheet-line-")["sheet-line-0"];
    assert!(near(between[1], px_of(pane.y)) && near(between[3], px_of(pane.h)), "between panes a line ends where its panes end: {between:?} against {pane:?}");
    choose(cx, handle, &view, |config| config.sheet_lines = SheetLines::TopAndBottom);
    let through = spots(cx, handle, "sheet-line-")["sheet-line-0"];
    assert!(through[1] < px_of(pane.y) - 1.0, "the line goes on above the panes: {through:?} against {pane:?}");
    assert!(through[1] + through[3] > px_of(pane.bottom()) + 1.0, "and below them: {through:?} against {pane:?}");
    assert!(near(through[0], between[0]) && near(through[2], between[2]), "and it stands where it did: {through:?} against {between:?}");
    // What is held is the seam between the panes: the part that goes on past the sheet belongs to what is there (the bar above, the foot below).
    let strip = spots(cx, handle, "sheet-divider-")["sheet-divider-0"];
    assert!(near(strip[1], px_of(pane.y)) && near(strip[3], px_of(pane.h)), "the strip does not follow the line past the sheet: {strip:?} against {pane:?}");
    choose(cx, handle, &view, |config| config.sheet_lines = SheetLines::BetweenPanes);
    let back = spots(cx, handle, "sheet-line-")["sheet-line-0"];
    assert!(near(back[1], between[1]) && near(back[3], between[3]), "and the choice goes back: {back:?} against {between:?}");
}

#[gpui_kit::test]
fn a_drag_on_the_seam_of_a_sheet_moves_it_as_a_drag_on_a_gap_does(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Sheet, &[A, B]);
    let (before_a, before_b) = (rect_of(cx, &view, A), rect_of(cx, &view, B));
    let strip = spots(cx, handle, "sheet-divider-")["sheet-divider-0"];
    let at = (strip[0] + strip[2] / 2.0, strip[1] + strip[3] / 2.0);
    let to = (at.0 + px_of(60.0), at.1);
    press(cx, handle, at);
    drag_to(cx, handle, to);
    let (a, b) = (rect_of(cx, &view, A), rect_of(cx, &view, B));
    assert!((a.w - before_a.w - 60.0).abs() <= 3.0, "the seam went along with the pointer: {before_a:?} then {a:?}");
    assert!((before_b.w - b.w - 60.0).abs() <= 3.0, "and the other side gave what the first took: {before_b:?} then {b:?}");
    assert!((b.x - a.right()).abs() < 0.01, "and the panes still touch: {a:?} {b:?}");
    // The strip is under the pointer now, and it blocks the mouse for what is under it, the window's own listeners for a move and a release among that: the strip carries them, so a drag goes
    // on moving the seam while the pointer is on the strip and a release there lets go of it.
    let nudged = (to.0 + px_of(3.0), to.1);
    drag_to(cx, handle, nudged);
    let after = rect_of(cx, &view, A);
    assert!((after.w - before_a.w - 63.0).abs() <= 1.5, "a move along the strip goes on moving the seam: {before_a:?} then {after:?}");
    release(cx, handle, nudged);
    assert!(cx.update(|cx| view.read(cx).drag.is_none()), "and a release on the strip lets go of the seam");
}

#[gpui_kit::test]
fn a_pane_of_a_sheet_is_round_only_at_the_corners_of_the_sheet_and_has_no_line_or_lift_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Sheet, &[A, B, C]);
    let shape = |cx: &mut TestAppContext, id: PaneId| cx.update(|cx| view.read(cx).card_shape(id));
    let (a, b, c) = (shape(cx, A), shape(cx, B), shape(cx, C));
    let round = CARD_RADIUS;
    assert_eq!(a.radii, Radii { top_left: round, top_right: 0.0, bottom_right: 0.0, bottom_left: round }, "the first of a row has its left corners");
    assert_eq!(b.radii, Radii { top_left: 0.0, top_right: 0.0, bottom_right: 0.0, bottom_left: 0.0 }, "the middle one none");
    assert_eq!(c.radii, Radii { top_left: 0.0, top_right: round, bottom_right: round, bottom_left: 0.0 }, "the last its right ones");
    assert!(!a.alone && !b.alone && !c.alone, "the line and the lift of a card belong to the sheet, once, for them all");
    // Cards are what they were: every corner round, and each its own line and lift.
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Cards);
    for id in [A, B, C] {
        assert_eq!(shape(cx, id), sheet_look::Shape::CARD, "a card is round at all four corners and has its own line and lift");
    }
}

#[gpui_kit::test]
fn a_tab_of_one_pane_is_the_whole_sheet_with_its_four_corners_and_no_seam(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Sheet, &[A]);
    let radii = cx.update(|cx| view.read(cx).card_shape(A).radii);
    assert_eq!(radii, Radii::all(CARD_RADIUS), "one pane has all four corners of the sheet");
    assert!(drawn(cx, handle, "sheet-divider-").is_empty() && drawn(cx, handle, "sheet-line-").is_empty(), "and nothing to part: {:?}", drawn(cx, handle, "sheet-"));
    let outlined = cx.update(|cx| view.read(cx).card_has_outline());
    assert_eq!(!drawn(cx, handle, "sheet-ring").is_empty(), outlined, "the line round the pane is the sheet's, where a card has one");
}

#[gpui_kit::test]
fn the_pane_that_has_the_keyboard_has_its_line_over_a_sheet_even_at_the_defaults(cx: &mut TestAppContext) {
    // MENDED to the new fact: the line that a window has when the file says nothing is two points drawn over the panes as a sibling (`focus_border.rs`, the Settings pack b, part one), no longer the pane's
    // own border of one point, so cards have the line over them at the defaults as a sheet has, and the panes are not told apart by it.
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Cards, &[A, B]);
    assert_eq!(drawn(cx, handle, "pane-focus-line"), ["pane-focus-line"], "one line over the cards at the defaults");
    // A pane of a sheet has no border of its own, so the line is drawn over it, at the pane that has the keyboard, in the corners that the pane has.
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Sheet);
    let line = spots(cx, handle, "pane-focus-line")["pane-focus-line"];
    let pane = rect_of(cx, &view, A);
    // The probe of a line names the box inside the line's own border, so it is the pane's box taken in by the line's thickness on each side (`focus_border_window_tests`). MENDED to the new fact: the
    // thickness is the default strength's, two points since the Settings pack b, part one (it was `Thin`, the one point that the pane's own border had).
    let thick = px_of(crate::config::FocusBorderStrength::default().width());
    let inside = [px_of(pane.x) + thick, px_of(pane.y) + thick, px_of(pane.w) - 2.0 * thick, px_of(pane.h) - 2.0 * thick];
    assert!(line.iter().zip(inside).all(|(seen, wanted)| near(*seen, wanted)), "the line is round the pane in front: {line:?} against {inside:?}");
    // MENDED to the new fact: going back to cards leaves the one line over the panes, as at the start, where it used to be gone with the sheet.
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Cards);
    assert_eq!(drawn(cx, handle, "pane-focus-line"), ["pane-focus-line"], "and the cards have their one line again");
}

/// A Thread in each of the panes `ids`, as a window that has them would (the stand-in panes of `open` have none).
pub(super) fn give_threads(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ids: &[PaneId]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            for id in ids {
                let terminal = ws.panes[id].terminal.clone();
                let chat = cx.new(|cx| ChatView::new(terminal.clone(), ws.theme, "Menlo".into(), true, window, cx));
                ws.panes.get_mut(id).expect("a pane of the window").chat = Some(chat);
            }
            cx.notify();
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// b3936: the backdrop of a Thread lies over the card of its pane with the card's own corners, so the Thread is told them in every frame that its pane is drawn: round at all four on a card and, on a
/// sheet, only at the corners that are the sheet's (the Thread at the left of two has its left ones, the one at the right its right ones), and it is told again when the choice goes back.
#[gpui_kit::test]
fn the_backdrop_of_a_thread_has_the_corners_that_its_pane_has_on_a_sheet_and_all_four_on_cards(cx: &mut TestAppContext) {
    let (_guard, handle, view, _restore) = open(cx, PaneSurface::Cards, &[A, B]);
    give_threads(cx, handle, &view, &[A, B]);
    let told = |cx: &mut TestAppContext, id: PaneId| -> (Radii, Radii) {
        cx.update(|cx| {
            let ws = view.read(cx);
            (ws.card_radii(id), ws.panes[&id].chat.as_ref().expect("the pane has a Thread").read(cx).card_radii())
        })
    };
    let round = CARD_RADIUS;
    for id in [A, B] {
        let (card, thread) = told(cx, id);
        assert_eq!((card, thread), (Radii::all(round), Radii::all(round)), "on cards the Thread's backdrop is round at all four, as its card is");
    }
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Sheet);
    let (left_card, left) = told(cx, A);
    let (right_card, right) = told(cx, B);
    assert_eq!(left, left_card, "the Thread at the left of the sheet is told the corners that its pane has");
    assert_eq!(right, right_card, "and so is the one at the right");
    assert_eq!(left, Radii { top_left: round, top_right: 0.0, bottom_right: 0.0, bottom_left: round }, "the left Thread is round at the left corners of the sheet and square where it meets the other");
    assert_eq!(right, Radii { top_left: 0.0, top_right: round, bottom_right: round, bottom_left: 0.0 }, "the right one at the right corners");
    choose(cx, handle, &view, |config| config.pane_surface = PaneSurface::Cards);
    for id in [A, B] {
        assert_eq!(told(cx, id).1, Radii::all(round), "back on cards the Thread is round at all four again");
    }
}

/// His A1085g: what a card holds is clipped by a box one point inside the card's corners (`sheet_look::inside_the_border`) and not by the card's own box, whose line lies over the point of border
/// and which a renderer that clips at the padding edge would clip away. A corner that is square (a pane of a sheet is round only where the sheet is) stays square.
#[test]
fn what_a_card_holds_is_clipped_one_point_inside_its_corners_and_a_square_corner_stays_square() {
    let inside = super::sheet_look::inside_the_border(Radii { top_left: 10.0, top_right: 0.0, bottom_right: 10.0, bottom_left: 0.5 });
    assert_eq!((inside.top_left, inside.top_right, inside.bottom_right, inside.bottom_left), (9.0, 0.0, 9.0, 0.0));
}
