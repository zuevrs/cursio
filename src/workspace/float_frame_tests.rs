//! The float as the window draws it (`float/frame.rs`, `build81`, f3): its frame over the panes, its slim head, its grips, what becomes of it
//! when the tab is narrow, and what it does while the person types under it. GPUI's test window and the real key map; what the pointer moves
//! over time (a head carried to a corner, the glide) is run by `pip_gui.sh` in the real window.

use super::float::model::{self, Grip, HEAD, SEE_THROUGH, SEE_THROUGH_MS, float_rect};
use super::float::{Corner, Hand};
use super::float_window_tests::{open, run, settle, with_a_float};
use super::popover_kit::{click, click_at, drawn, spots};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::time::Duration;

/// The window `width` points wide and 700 high, drawn.
fn sized(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

fn double_click_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        for count in [1, 2] {
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: count, first_mouse: false }
                    .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: count }.to_platform_input(),
                cx,
            );
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn panes_area(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Rect {
    run(cx, handle, view, |ws, window, _| ws.panes_area(window))
}

#[gpui_kit::test]
fn a_float_is_drawn_in_its_corner_over_the_panes_with_a_slim_head_and_the_pane_has_no_head_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    let area = panes_area(cx, handle, &view);
    // Mended to the new fact (rule 8, b5224): a float that pops out has the size of its tile, so the box that its frame is read against is the one the model gives for the
    // size that the float keeps, and not the one of a float that was never sized.
    let kept = cx.update(|cx| view.read(cx).float.get(view.read(cx).tabs[0].id, 2).expect("pane 2 floats").size);
    let want = float_rect(area, Corner::BottomRight, kept);
    let seen = spots(cx, handle, "float-");
    let [x, y, w, h] = seen["float-2"];
    // The box a script knows is the room inside the hairline of the frame (a name is a child of the element that carries it). Mended by design34 (rule 8, the reading and not the
    // fact): a box is read in whole points of a layout that snaps to half a point (the test window's scale is 2, and `{:.0}` rounds a half to the even), so a box is known to within
    // one point and no nearer; the margins of 12 happened to leave the fractions of this float inside half a point, the gutter of 8 leaves its top at 460.68 and reads 460.
    assert!(
        near(x, want.x + 1.0, 1.0) && near(y, want.y + 1.0, 1.0) && near(w, want.w - 2.0, 1.0) && near(h, want.h - 2.0, 1.0),
        "{:?}, wanted {want:?} inside a hairline",
        seen["float-2"]
    );
    // The head is 26 points under the hairline of the frame, and Return and Close are in it after the name that picks the float up.
    let head = seen["float-head-2"];
    assert!(near(head[3], HEAD, 0.5), "{head:?}");
    assert!(head[1] >= y - 0.5 && head[1] + head[3] <= y + HEAD + 2.0, "{head:?} in {:?}", seen["float-2"]);
    let (drag, back, close) = (seen["float-drag-2"], seen["float-return-2"], seen["float-close-2"]);
    assert!(drag[0] + drag[2] <= back[0] + 0.5 && back[0] + back[2] <= close[0] + 0.5, "{drag:?} {back:?} {close:?}");
    assert!(close[0] + close[2] <= x + w, "the buttons are inside the frame");
    // It is over the panes: the room it takes is the room of pane 3, which grew into the place that the pane left.
    cx.update(|cx| {
        let ws = view.read(cx);
        let under = ws.layout.rect_of(3).expect("pane 3 is laid out");
        assert!(want.x < under.right() && want.right() > under.x && want.y < under.bottom() && want.bottom() > under.y, "{want:?} over {under:?}");
        assert!(ws.layout.rect_of(2).is_none(), "the float is no rectangle of the split");
    });
    // The pane is drawn once, in its frame: the head of a pane of the split is not drawn for it.
    let panes = drawn(cx, handle, "pane-");
    for gone in ["pane-head-2", "pane-drag-2", "pane-close-2", "pane-float-2"] {
        assert!(!panes.contains(&gone.to_string()), "{gone} is drawn: {panes:?}");
    }
    assert!(panes.contains(&"pane-head-1".to_string()) && panes.contains(&"pane-head-3".to_string()), "{panes:?}");
}

#[gpui_kit::test]
fn a_click_in_the_float_goes_to_the_float_and_not_to_the_pane_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(1, window, cx));
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].focused, 1));
    let body = spots(cx, handle, "float-")["float-2"];
    click_at(cx, handle, body[0] + body[2] / 2.0, body[1] + body[3] * 0.7);
    settle(cx, handle);
    cx.update(|cx| assert_eq!(view.read(cx).tabs[0].focused, 2, "the click went to the float, not to pane 3 under it"));
}

#[gpui_kit::test]
fn return_and_close_in_the_head_of_a_float_do_what_they_say(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    click(cx, handle, "float-", "float-return-2");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "Return took it out of the floats");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3], "and put it where it left");
    });
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    click(cx, handle, "float-", "float-close-2");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty() && !ws.panes.contains_key(&2), "Close ended the pane");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
    });
    assert!(drawn(cx, handle, "float-").is_empty(), "and nothing of it is left on the screen");
}

#[gpui_kit::test]
fn a_double_press_on_the_head_returns_the_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    let name = spots(cx, handle, "float-")["float-drag-2"];
    double_click_at(cx, handle, name[0] + name[2] / 2.0, name[1] + name[3] / 2.0);
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty());
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3]);
    });
}

#[gpui_kit::test]
fn the_grips_resize_the_float_within_the_least_and_the_most_and_a_double_press_gives_the_size_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    // The grips are read on a float that was never sized: a float that pops out has the size of its tile (b5224), and one that comes from a tall pane is already as tall as a
    // float may be, so it has nowhere to grow down. Its size is put back to the first one, as a double press on a grip does it.
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("pane 2 floats").size = None;
    });
    sized(cx, handle, 1000.0);
    let area = panes_area(cx, handle, &view);
    let corner = spots(cx, handle, "float-grip-")["float-grip-corner-2"];
    let (x, y) = (corner[0] + corner[2] / 2.0, corner[1] + corner[3] / 2.0);
    let at = |x: f32, y: f32| gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let moved = |x: f32, y: f32| gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
    let size = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).float.get(view.read(cx).tabs[0].id, 2).expect("floating").size);
    // The float stands in the lower right: its inner corner is its upper left, so the pointer going up and to the left makes it bigger.
    run(cx, handle, &view, |ws, window, cx| {
        ws.grab_float(2, Grip::Corner, at(x, y), 1, window, cx);
        ws.drag_float(&moved(x - 100.0, y - 60.0), window, cx);
    });
    let (w, h) = model::size_in(area, size(cx));
    let first = float_rect(area, Corner::BottomRight, None);
    assert!(near(w, first.w + 100.0, 0.5) && near(h, first.h + 60.0, 0.5), "({w}, {h}): {}x{} and 100 by 60 more", first.w, first.h);
    run(cx, handle, &view, |ws, window, cx| ws.drag_float(&moved(x - 4000.0, y - 4000.0), window, cx));
    // Mended to the new fact (rule 8, b5224): the most is 55 per cent of the width and 60 of the height, no longer half of each.
    let (w, h) = model::size_in(area, size(cx));
    assert!(near(w, area.w * model::MAX_W_SHARE, 0.5) && near(h, area.h * model::MAX_H_SHARE, 0.5), "never over the most of the tab: ({w}, {h})");
    run(cx, handle, &view, |ws, window, cx| ws.drag_float(&moved(x + 4000.0, y + 4000.0), window, cx));
    // Mended to the new fact (rule 8, zone S9 of the Rex pass): the least is 240 across, as it is for a floating window of Rex Beta (it was 260, Tern's). A size is kept as a share of
    // the tab, and 240 read back through a share of some widths comes out a hair off in the last bit of an f32 (260 never did), so the least is read to a thousandth of a point.
    let (w, h) = model::size_in(area, size(cx));
    assert!(near(w, 240.0, 0.001) && near(h, 150.0, 0.001), "never under 240 by 150: ({w}, {h})");
    // Let go, and the pointer moving on does nothing.
    let kept = size(cx);
    run(cx, handle, &view, |ws, window, cx| {
        ws.let_go_of_float(cx);
        ws.drag_float(&moved(x - 90.0, y - 90.0), window, cx);
    });
    assert_eq!(size(cx), kept);
    // The edge across grows it in one way only, and a double press on a grip gives the first size back.
    run(cx, handle, &view, |ws, window, cx| {
        ws.grab_float(2, Grip::Across, at(x, y), 1, window, cx);
        ws.drag_float(&moved(x - 40.0, y + 500.0), window, cx);
        ws.let_go_of_float(cx);
    });
    let (w, h) = model::size_in(area, size(cx));
    // The width was the least, 240, and the edge moved 40 points: 280 (it was 300 from the least of 260).
    assert!(near(w, 280.0, 0.5) && near(h, 150.0, 0.5), "the edge across moved the width only: ({w}, {h})");
    run(cx, handle, &view, |ws, window, cx| ws.grab_float(2, Grip::Down, at(x, y), 2, window, cx));
    assert_eq!(size(cx), None, "a double press is the first size again");
}

/// A grip pulled over the float itself, through the window's input as a person makes it (b5644). The frame of a float is opaque to the pointer, so the window's own listener of the
/// pointer's moves never heard a drag that went into the float, which is the way a float is made smaller: it stood still while the pointer went in. The ears of the resize
/// (`float_ears`) hear it, and the button coming up over the float.
#[gpui_kit::test]
fn a_grip_pulled_into_the_float_makes_it_narrower_and_the_button_up_over_the_float_lets_go_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    // The first size, as a double press on a grip gives it: a width with room to go in and out.
    run(cx, handle, &view, |ws, _, _| {
        let tab = ws.tabs[0].id;
        ws.float.get_mut(tab, 2).expect("pane 2 floats").size = None;
    });
    sized(cx, handle, 1000.0);
    let area = panes_area(cx, handle, &view);
    let first = float_rect(area, Corner::BottomRight, None);
    let width = |cx: &mut TestAppContext| cx.update(|cx| model::size_in(area, view.read(cx).float.get(view.read(cx).tabs[0].id, 2).expect("floating").size).0);
    let (drag, release) = (crate::testkit::steps::drag_to, crate::testkit::steps::release_at);
    // The float stands in the lower right, so its grip across is its left edge, and the pointer going right is going into the float.
    let across = spots(cx, handle, "float-grip-")["float-grip-across-2"];
    let (x, y) = (across[0] + across[2] / 2.0, across[1] + across[3] / 2.0);
    let at = |x: f32, y: f32| gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
    let moved = |x: f32, y: f32| gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
    // The press and the first moves come with no frame drawn between them, as a quick pull does: the ears are there before the press.
    crate::testkit::steps::send(cx, handle, vec![down.to_platform_input(), moved(x + 30.0, y).to_platform_input(), moved(x + 60.0, y).to_platform_input()]);
    assert!(near(width(cx), first.w - 60.0, 0.5), "the pointer went 60 points into the float and the float is that much narrower: {} from {}", width(cx), first.w);
    // On, out of the float and over the panes, past where it was pressed: that way was always heard, and the float is held to the pointer, not moved by each hearing of it.
    drag(cx, handle, (x - 100.0, y));
    assert!(near(width(cx), first.w + 100.0, 0.5), "{} from {}", width(cx), first.w);
    // In again, over the float, and the button comes up there: the resize is over, and a move over the panes after it (the window is told the button is still down) does nothing.
    drag(cx, handle, (x + 60.0, y));
    release(cx, handle, (x + 60.0, y));
    let kept = width(cx);
    assert!(near(kept, first.w - 60.0, 0.5), "{kept} from {}", first.w);
    drag(cx, handle, (x - 100.0, y));
    assert!(near(width(cx), kept, 0.5), "the grip was let go of: the float stays as it was left, {} and not {kept}", width(cx));
}

#[gpui_kit::test]
fn a_tab_narrower_than_520_points_docks_its_floats_and_gives_them_back_when_it_grows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    assert!(drawn(cx, handle, "float-").contains(&"float-2".to_string()));
    sized(cx, handle, 500.0);
    cx.update(|cx| {
        let ws = view.read(cx);
        let mut laid: Vec<PaneId> = ws.layout.panes.iter().map(|(id, _)| *id).collect();
        laid.sort();
        assert_eq!(laid, vec![1, 2, 3], "while the tab is narrow the float is one of the panes of its layout");
        assert!(ws.float.get(ws.tabs[0].id, 2).is_some(), "it is still a float for the window");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3], "and the tab's own tree is not touched");
    });
    assert!(drawn(cx, handle, "float-").is_empty(), "no frame is drawn over a tab that is that narrow");
    assert!(drawn(cx, handle, "pane-head-").contains(&"pane-head-2".to_string()), "the docked pane has the head of a pane of the split");
    sized(cx, handle, 1000.0);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.layout.panes.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![1, 3]);
    });
    assert!(drawn(cx, handle, "float-").contains(&"float-2".to_string()), "it is back in its corner");
}

#[gpui_kit::test]
fn the_pane_under_a_float_wears_a_ring_only_while_the_float_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    assert_eq!(drawn(cx, handle, "float-ring-"), vec!["float-ring-3".to_string()], "the float has the keyboard: pane 3 is its owner");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(1, window, cx));
    assert!(drawn(cx, handle, "float-ring-").is_empty(), "the keyboard went to a pane of the split");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    assert_eq!(drawn(cx, handle, "float-ring-").len(), 1);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.return_to_split(2, window, cx)));
    assert!(drawn(cx, handle, "float-ring-").is_empty(), "it is gone with the float");
}

#[gpui_kit::test]
fn a_float_turns_see_through_over_the_cursor_of_the_pane_under_it_while_keys_are_typed_and_is_clear_after_a_moment(cx: &mut TestAppContext) {
    // The motion clock is pinned and moves only by what this test advances it by. The float reads `widgets::now()` for the last key, and on the
    // wall's clock the 200 ms that are left between the 1.3 s waited and the 1.5 s of the see-through are the test thread's own: a machine that
    // did not run it for that long between a key and a look (a load of 100 does) found the float clear where it should still be see-through.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        let tab = ws.tabs[0].id;
        // Over the upper left of the tab, where pane 1 has its cursor.
        ws.float.get_mut(tab, 2).expect("floating").corner = Corner::TopLeft;
        ws.focus_pane(1, window, cx);
    });
    let area = panes_area(cx, handle, &view);
    let rect = float_rect(area, Corner::TopLeft, None);
    let clear = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).float_clearness(&view.read(cx).tabs[0], &[rect], cx));
    assert_eq!(clear(cx), vec![1.0], "nothing is typed");
    // `run` settles the window, which moves the clock by 600 ms: a key is typed without it, so that the times of this test are its own.
    let key = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |ws, cx| ws.float_key(cx)));
    key(cx);
    assert_eq!(clear(cx), vec![SEE_THROUGH], "a key in pane 1 under the float: it is see-through at once");
    let wait = Duration::from_millis(SEE_THROUGH_MS - 200);
    cx.executor().advance_clock(wait);
    crate::widgets::advance_clock(wait);
    assert_eq!(clear(cx), vec![SEE_THROUGH], "and stays so while the last key is lately");
    key(cx);
    cx.executor().advance_clock(wait);
    crate::widgets::advance_clock(wait);
    assert_eq!(clear(cx), vec![SEE_THROUGH], "a later key waits for another 1.5 s");
    let wait = Duration::from_millis(400);
    cx.executor().advance_clock(wait);
    crate::widgets::advance_clock(wait);
    assert_eq!(clear(cx), vec![1.0], "1.5 s after the last key it is clear again");
    // The float that has the keyboard is where the person types: it is never see-through.
    run(cx, handle, &view, |ws, window, cx| {
        ws.focus_pane(2, window, cx);
        ws.float_key(cx);
    });
    assert_eq!(clear(cx), vec![1.0]);
}

#[gpui_kit::test]
fn a_float_goes_with_its_tab_and_is_not_drawn_when_another_tab_is_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_float(cx);
    sized(cx, handle, 1000.0);
    assert!(drawn(cx, handle, "float-").contains(&"float-2".to_string()));
    run(cx, handle, &view, |ws, _, _| ws.active = 1);
    assert!(drawn(cx, handle, "float-").is_empty(), "tab 1 has none and tab 0 is not in front");
    run(cx, handle, &view, |ws, _, _| ws.active = 0);
    assert!(drawn(cx, handle, "float-").contains(&"float-2".to_string()), "it is where it was");
}

#[gpui_kit::test]
fn the_key_with_the_keyboard_in_a_float_brings_that_float_back_and_the_pane_it_floats_over_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    cx.simulate_keystrokes(handle, "ctrl-cmd-p");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.get(ws.tabs[0].id, 2).is_some(), "the key popped the pane that had the keyboard out");
        assert_eq!(ws.tabs[0].focused, 2, "and it kept the keyboard");
    });
    // The key is heard from the float's own view now that the float is drawn: it brings the float back and not the pane under it.
    cx.simulate_keystrokes(handle, "ctrl-cmd-p");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty(), "the same key put it back");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3]);
        assert_eq!(ws.tabs[0].focused, 2);
        assert_eq!(ws.float_hand(3), Hand::PopOut);
    });
}

#[gpui_kit::test]
fn a_miniature_of_a_tab_has_its_floats_in_their_corners_over_its_panes(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = with_a_float(cx);
    cx.update(|cx| {
        let ws = view.read(cx);
        let picture = Rect::new(0.0, 0.0, 300.0, 187.0);
        let minis = ws.float.miniatures(&ws.tabs[0], picture);
        assert_eq!(minis.len(), 1);
        assert_eq!(minis[0].0, 2);
        assert!(minis[0].1.right() <= picture.right() && minis[0].1.bottom() <= picture.bottom(), "{:?}", minis[0].1);
        // Mended to the new fact: a float is as tall as its tile (`float_size_of_tile`), so it may reach above the middle of the picture; it is in the lower right corner when it lies
        // against the right and the bottom edge.
        let (mini, edge) = (minis[0].1, picture.w * 0.1);
        assert!(mini.x > picture.w / 2.0 && mini.right() > picture.right() - edge && mini.bottom() > picture.bottom() - edge, "the lower right corner of the picture: {mini:?}");
    });
}

#[test]
fn a_float_is_solid_in_every_scheme_and_is_the_colour_of_a_pane() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let fill = super::float::frame::float_fill(&theme);
        assert_eq!(fill.a, 1.0, "{}: the text of the pane under a float must not show through it", scheme.id);
        let pane = crate::theme::over(theme.card, theme.ground);
        assert!((crate::theme::contrast(fill, pane) - 1.0).abs() < 0.01, "{}: it is the colour a pane of the split shows", scheme.id);
    }
}
