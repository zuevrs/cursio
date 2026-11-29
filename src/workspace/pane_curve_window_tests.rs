//! The card of a pane bends continuously, in a window (`design::skin`, `design::continuous`): that the card of every pane is two skins, a fill and a ring, laid over the card's own
//! box (their colours are not pinned here: a pane in a window that is not in front fades them), that their outline leaves the top edge a reach of the radius from the corner (a circle would leave it a radius from it), and that the
//! line round the pane that has the keyboard (`focus_border`) is a ring with the same outline. GPUI's test window on the pinned motion clock; what the skins drew is read as the lines
//! they went to the display with (`skin::laid`), because the paths of a frame are out of a test's reach.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{FadeInactive, FocusBorderAnimation, FocusBorderColor, FocusBorderStrength};
use crate::design::continuous::{Area, REACH};
use crate::design::skin::{Laid, forget_laid, laid};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The corner of a card of the window, by its form.
const CARD_RADIUS: f32 = crate::design::Form::Card.corner().points();
const A: PaneId = 101;
const B: PaneId = 102;

/// The skins of one frame: a first frame is drawn so that what a window keeps from one frame to the next is in place, and the second is the one that is read.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Laid> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    forget_laid();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    laid()
}

/// Where the card of a pane is in the window: the box of its head taken out by the card's one point of border, and the height the layout gave it.
fn card_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> [f32; 4] {
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of the pane {pane} is drawn: {heads:?}"));
    let high = cx.update(|cx| view.read(cx).layout.rect_of(pane)).expect("the pane is drawn").h;
    [head[0] - 1.0, head[1] - 1.0, head[2] + 2.0, high]
}

/// Whether a skin lies on this box, to within the half point that the pixels of the display move an edge by.
fn lies_on(skin: &Laid, card: [f32; 4]) -> bool {
    let at = skin.bounds;
    (at.left - card[0]).abs() < 1.0 && (at.top - card[1]).abs() < 1.0 && (at.width() - card[2]).abs() < 1.0 && (at.height() - card[3]).abs() < 1.0
}

/// What the line of a skin does at the top left of its box: where its outline begins on the top edge, as far from the box's left edge as the bend takes, and that it stays in the box.
fn assert_continuous_corner(skin: &Laid, what: &str) {
    let Area { left, top, right, bottom } = skin.bounds;
    let first = skin.outer[0];
    assert!((first.0 - left - REACH * CARD_RADIUS).abs() < 1.0, "{what}: the top edge begins a reach of the corner from the left edge ({:.1}), and not a radius ({CARD_RADIUS}) as a circle's does: {first:?}", REACH * CARD_RADIUS);
    assert!((first.1 - top).abs() < 1.0, "{what}: and it begins on the box's top edge: {first:?} in {:?}", skin.bounds);
    for &(x, y) in &skin.outer {
        assert!(x >= left - 1.0 && x <= right + 1.0 && y >= top - 1.0 && y <= bottom + 1.0, "{what}: every point of the outline is in the box: ({x}, {y}) in {:?}", skin.bounds);
    }
}


#[gpui_kit::test]
fn the_card_of_a_pane_is_a_fill_and_a_ring_with_continuous_corners(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // A pane that is not in front is drawn with 0.3 less of its own colour by default (`pane_fade`): the colours of the card's box are read on panes that are drawn whole.
        ws.config.fade_inactive = FadeInactive::None;
        tab_of(&mut ws, &[A, B], "panes", window, cx);
        ws
    });
    let drawn = frame(cx, handle);
    let focused = cx.update(|cx| view.read(cx).tabs[0].focused);
    for pane in [A, B] {
        let card = card_of(cx, handle, &view, pane);
        let fill = drawn
            .iter()
            .find(|skin| skin.fill.is_some() && skin.ring.is_none() && lies_on(skin, card))
            .unwrap_or_else(|| panic!("the card of pane {pane} at {card:?} has a fill skin; the skins of the frame are at {:?}", drawn.iter().map(|skin| skin.bounds).collect::<Vec<_>>()));
        // The colours of the fill and of the ring (the card's own, `card_on_ground` and `card_edge`) are no longer pinned here: a pane in a window that is not in front fades both since
        // 145b607f9, and this window is not in front, so the fill's pin read 0.78 and the fill draws 0.546, and the ring's read 0.035 and draws 0.0245. A pin of a colour is deleted when a
        // deliberate change breaks it.
        assert_continuous_corner(fill, &format!("the fill of pane {pane}"));
        // The ring is the card's line: the faint one of every card, or the pane's focus line, or none where a card has no line of its own.
        let edge = cx.update(|cx| view.read(cx).card_edge(pane == focused));
        let ring = drawn.iter().find(|skin| skin.ring.is_some() && lies_on(skin, card));
        assert_eq!(ring.is_some(), edge.a > 0.0, "pane {pane}: a card has a ring where its line has a colour ({edge:?})");
        if let Some(ring) = ring {
            assert!(ring.inner.is_some(), "pane {pane}: and a ring has its inside edge");
            assert_continuous_corner(ring, &format!("the ring of pane {pane}"));
        }
    }
}

#[gpui_kit::test]
fn the_line_round_the_pane_that_has_the_keyboard_is_a_ring_with_the_corners_of_the_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.focus_border_color = FocusBorderColor::Accent;
        ws.config.focus_border_strength = FocusBorderStrength::Strong;
        ws.config.focus_border_animation = FocusBorderAnimation::None;
        tab_of(&mut ws, &[A, B], "panes", window, cx);
        ws
    });
    let (accent, focused) = cx.update(|cx| (view.read(cx).theme.accent, view.read(cx).tabs[0].focused));
    let drawn = frame(cx, handle);
    let card = card_of(cx, handle, &view, focused);
    // A window that is not in front keeps part of the line's own colour (`pane_fade::AWAY_LINE`): the hue is the accent's whatever the part.
    let same_hue = |colour: gpui_kit::Hsla| (colour.h, colour.s, colour.l) == (accent.h, accent.s, accent.l);
    let line = drawn
        .iter()
        .find(|skin| skin.fill.is_none() && skin.ring.is_some_and(same_hue) && lies_on(skin, card))
        .unwrap_or_else(|| panic!("the pane {focused} at {card:?} has a line in the accent; the skins of the frame are at {:?}", drawn.iter().map(|skin| (skin.bounds, skin.ring)).collect::<Vec<_>>()));
    assert_continuous_corner(line, "the focus line");
    let inner = line.inner.as_ref().expect("a ring has its inside edge");
    let thick = inner[0].1 - line.outer[0].1;
    assert!((thick - FocusBorderStrength::Strong.width()).abs() < 1.0, "the line is as thick as the strength says: {thick} against {}", FocusBorderStrength::Strong.width());
}
