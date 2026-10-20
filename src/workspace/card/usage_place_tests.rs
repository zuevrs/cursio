//! Where the card of the Usage foot stands and how it is put away (`usage_card::layer`): the window's own placement, proved at 140 percent (the most that the interface has),
//! in a window too short for the card, at another width of the panel, in the form of the vertical tabs, and in a window narrower than the
//! card; it never covers the foot, so that a press on the foot is a press on the foot; and it is put away by Esc, by a press anywhere else
//! (the edge of the panel is anywhere else: the card does not follow a drag of it, it is gone before the drag begins) and by the keyboard
//! going elsewhere, and it is not put away by a press on itself.

use super::panel_foot_tests::{Layout, Scaled, told};
use super::usage_card::{EDGE, GAP};
use super::usage_card_tests::{is_open, opened, settle};
use super::*;
use crate::workspace::popover_kit::{click, click_at, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Opens the card of a panel that has been put away.
fn reopen(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    click(cx, handle, "card-usage", "card-usage");
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_card_stands_on_the_foot_and_never_over_it_at_every_scale_up_to_140_panel_width_form_and_window_height(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    for &scale in &[100u32, 140] {
        for &panel in &[244.0_f32, 340.0] {
            for &in_sidebar in &[false, true] {
                for &height in &[836.0_f32, 560.0] {
                    let at = format!("scale {scale}%, panel {panel}, sidebar {in_sidebar}, window {height}");
                    let _guard = crate::probe::lock_window();
                    let mut layout = Layout::new((1280.0, height)).scaled(scale);
                    layout.panel.0 = panel;
                    layout.in_sidebar = in_sidebar;
                    layout.left = 24.0;
                    let factor = layout.factor();
                    let (handle, _host) = opened(cx, &layout, |_| {});
                    let boxes = spots(cx, handle, "card-");
                    let of = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {at}: {:?}", boxes.keys().collect::<Vec<_>>()));
                    let (card, block, foot) = (of("card-usage-card"), of("card-usage-block"), of("card-usage"));
                    // Where the foot is, the card is: its left edge is the foot's block's (so the width and the form of the panel carry it).
                    assert!((card[0] - block[0]).abs() <= 1.0, "the card is not at the foot's left edge at {at}: {card:?}, {block:?}");
                    // Its bottom edge is a point or two over the top of the block, and so over the foot, whatever the scale.
                    let bottom = card[1] + card[3];
                    let gap = crate::scale::lens(GAP);
                    assert!((bottom - (block[1] - gap)).abs() <= 1.0, "the card does not stand on the foot at {at}: bottom {bottom}, block top {}", block[1]);
                    assert!(bottom <= foot[1] + 0.5, "the card is over the foot at {at}: {card:?}, {foot:?}");
                    // It is inside the window, with its margin, and as wide as the design says at this scale.
                    let edge = crate::scale::lens(EDGE);
                    assert!(card[0] >= edge - 1.0 && card[1] >= edge - 1.0 && card[0] + card[2] <= 1280.0 - edge + 1.0, "the card is not in the window at {at}: {card:?}");
                    assert!((card[2] - 320.0 * factor).abs() <= 1.0, "the card is not 320 points wide at {at}: {}", card[2]);
                }
            }
        }
    }
}

#[gpui_kit::test]
fn in_a_window_too_short_for_the_card_it_scrolls_and_stays_inside_the_window(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    for &scale in &[100u32, 140] {
        let at = format!("scale {scale}%");
        let _guard = crate::probe::lock_window();
        let layout = Layout::new((1280.0, 520.0)).scaled(scale);
        let (handle, host) = opened(cx, &layout, |_| {});
        let boxes = spots(cx, handle, "card-");
        let card = boxes["card-usage-card"];
        let edge = crate::scale::lens(EDGE);
        // Not taller than the room over the foot, and inside the window at the top and at the bottom.
        assert!(card[1] >= edge - 1.0, "the card goes out of the window at the top at {at}: {card:?}");
        assert!(card[1] + card[3] <= boxes["card-usage"][1], "the card is over the foot at {at}: {card:?}");
        // It has more than it shows, and says so with a scroll: its last row is cut at rest and whole at the end of the scroll.
        let more = cx.update(|cx| f32::from(host.read(cx).ws.read(cx).files.card.usage.scroll.max_offset().y));
        assert!(more > 20.0, "the card does not scroll at {at} (max offset {more})");
        let last = boxes.get("card-usage-folder-2").copied();
        assert!(last.is_none_or(|last| last[1] + last[3] > card[1] + card[3] + 0.5), "the last row is not cut at rest at {at}: {last:?} in {card:?}");
        cx.update_window(handle, |_, window, cx| {
            let ws = host.read(cx).ws.clone();
            ws.update(cx, |ws, _| ws.files.card.usage.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-more))));
            window.render_frame(cx);
        })
        .expect("the window is open");
        let boxes = spots(cx, handle, "card-");
        let (card, last) = (boxes["card-usage-card"], boxes["card-usage-folder-2"]);
        assert!(last[1] >= card[1] - 0.5 && last[1] + last[3] <= card[1] + card[3] + 0.5, "the last row is not whole at the end of the scroll at {at}: {last:?} in {card:?}");
    }
}

#[gpui_kit::test]
fn a_window_narrower_than_the_card_has_a_narrower_card_inside_it_and_a_taller_window_has_the_card_as_tall_as_it_is(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _guard = crate::probe::lock_window();
    let mut layout = Layout::new((300.0, 900.0));
    layout.left = 40.0;
    let (handle, _host) = opened(cx, &layout, |_| {});
    let boxes = spots(cx, handle, "card-");
    let card = boxes["card-usage-card"];
    let edge = crate::scale::lens(EDGE);
    assert!(card[0] >= edge - 1.0 && card[0] + card[2] <= 300.0 - edge + 1.0, "the card is not inside a window of 300: {card:?}");
    assert!(card[2] < 320.0 && card[2] >= 280.0, "the card is not narrowed to the window: {card:?}");
    drop(_guard);
    // A window that is tall enough has the card at the height of what is in it, and it does not scroll.
    let _guard = crate::probe::lock_window();
    let (handle, host) = opened(cx, &Layout::new((1280.0, 1600.0)), |_| {});
    let boxes = spots(cx, handle, "card-");
    assert!(boxes["card-usage-card"][3] < 700.0, "the card is as tall as the window: {:?}", boxes["card-usage-card"]);
    assert_eq!(cx.update(|cx| f32::from(host.read(cx).ws.read(cx).files.card.usage.scroll.max_offset().y)), 0.0);
}

#[gpui_kit::test]
fn the_card_is_put_away_by_esc_by_a_press_anywhere_else_and_on_the_edge_of_the_panel_and_by_the_keyboard_going_elsewhere_but_not_by_a_press_on_itself(
    cx: &mut TestAppContext,
) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    let _guard = crate::probe::lock_window();
    let layout = Layout::new((1280.0, 836.0));
    let (handle, host) = opened(cx, &layout, |_| {});
    assert!(is_open(cx, &host));
    // Esc, which the card has the keyboard for.
    cx.simulate_keystrokes(handle, "escape");
    assert!(!is_open(cx, &host), "Esc puts the card away");
    // A press anywhere else: the middle of the window. It does only that: no row under it was pressed.
    reopen(cx, handle);
    assert!(is_open(cx, &host));
    click_at(cx, handle, 900.0, 300.0);
    assert!(!is_open(cx, &host), "a press elsewhere puts the card away");
    // A press on the card itself (its heading) does not.
    reopen(cx, handle);
    let card = spots(cx, handle, "card-")["card-usage-card"];
    click_at(cx, handle, card[0] + 20.0, card[1] + 12.0);
    assert!(is_open(cx, &host), "a press on the card does not put it away");
    // A press on the edge of the panel (its right side, where the drag that sizes it begins) is a press anywhere else: above the card it is on
    // the layer under it, and the card is gone before a drag could begin; where the card stands over the edge it is a press on the card. The
    // edge never moves with a card beside it.
    let card = spots(cx, handle, "card-")["card-usage-card"];
    assert!(card[1] > 6.0, "there is room over the card for a press: {card:?}");
    click_at(cx, handle, layout.left + layout.panel.0 - 2.0, card[1] - 4.0);
    assert!(!is_open(cx, &host), "a press on the panel's edge puts the card away");
    // The keyboard goes elsewhere (to the pane, as it does when the palette opens or a tab is switched): the card goes with it.
    reopen(cx, handle);
    assert!(is_open(cx, &host));
    cx.update_window(handle, |_, window, cx| {
        let ws = host.read(cx).ws.clone();
        ws.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(!is_open(cx, &host), "the keyboard that leaves the card puts it away");
    // And a card that is put away gives the keyboard back to the pane that had it.
    reopen(cx, handle);
    cx.simulate_keystrokes(handle, "escape");
    let pane_has_it = cx
        .update_window(handle, |_, window, cx| {
            let ws = host.read(cx).ws.read(cx);
            ws.focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window))
        })
        .expect("the window is open");
    assert!(pane_has_it, "Esc gives the keyboard back to the pane");
}

#[gpui_kit::test]
fn in_the_window_itself_the_foot_is_in_the_panel_and_esc_puts_the_card_away_with_the_keyboard_back_in_the_pane(cx: &mut TestAppContext) {
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71)]);
    let (_guard, handle, view) = crate::workspace::popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        super::panel_foot_tests::seed_panel(&mut ws, 6);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    assert!(spots(cx, handle, "card-").contains_key("card-usage"), "the foot is not in the window's panel");
    reopen(cx, handle);
    assert!(cx.update(|cx| view.read(cx).files.card.usage_open()), "a press on the foot opens the card in the window");
    cx.simulate_keystrokes(handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).files.card.usage_open()), "Esc puts the card away in the window");
    let pane_has_it = cx
        .update_window(handle, |_, window, cx| view.read(cx).focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window)))
        .expect("the window is open");
    assert!(pane_has_it, "the pane has the keyboard again");
}
