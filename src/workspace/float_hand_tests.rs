//! The one hand that pops a pane out and brings it back (`float/`, `build81`, `f2`): the key, the head's button, the line of the pane's menu,
//! the palette and a pane let go over a corner of another all end in the same code. GPUI's test window and the real key map; the pointer's
//! carry over a corner, from a press on a head to the drop, is run by `pip_gui.sh` in the real window.

use super::drop_preview::Zone;
use super::float::model::{self, float_rect};
use super::float::Corner;
use super::float_window_tests::{open, run, settle};
use super::popover_kit::{click, drawn, spots};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

/// The corner the pane `id` floats in, none when it is not a float.
fn corner_of(ws: &Workspace, id: PaneId) -> Option<Corner> {
    let tab = ws.tab_of_pane(id).and_then(|ix| ws.tabs.get(ix))?;
    ws.float.get(tab.id, id).map(|float| float.corner)
}

#[gpui_kit::test]
fn the_key_pops_the_pane_with_the_keyboard_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(2, window, cx));
    cx.simulate_keystrokes(handle, "ctrl-cmd-p");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(corner_of(ws, 2), Some(Corner::BottomRight), "the key popped the pane that had the keyboard out");
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 3]);
        assert_eq!(ws.tabs[0].focused, 2, "and it kept the keyboard");
    });
}

#[test]
fn a_pane_that_can_never_float_is_left_out_of_the_menu_and_a_tab_that_has_three_floats_keeps_its_line() {
    use super::float::{Hand, MAX_FLOATS, refusal};
    // The last tiled pane is the split of its tab: no change of the floats makes it a pane that can pop out.
    let split = Hand::Cannot(refusal(1, 0).expect("the last tiled pane is the split of its tab"));
    // Three floats are the most a tab keeps: one more is possible when one of them goes, so its line stays, greyed, and says why.
    let full = Hand::Cannot(refusal(2, MAX_FLOATS).expect("three floats are the most"));
    assert!(split.is_never());
    assert!(!full.is_never() && full.why_not().is_some());
    assert!(!Hand::PopOut.is_never() && !Hand::Return.is_never());
}

#[gpui_kit::test]
fn the_palette_offers_pop_out_for_a_tiled_pane_and_return_for_a_float_and_each_does_the_hand(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let offered = |cx: &mut TestAppContext| -> (bool, bool) {
        cx.update(|cx| {
            let entries = view.read(cx).palette_entries(cx);
            let has = |command: Command| entries.iter().any(|entry| entry.choice == Choice::Command(command));
            (has(Command::PopOutPane), has(Command::ReturnPaneToSplit))
        })
    };
    assert_eq!(offered(cx), (true, false), "a tiled pane is offered the pop out only");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::PopOutPane, window, cx));
    cx.update(|cx| assert_eq!(corner_of(view.read(cx), 1), Some(Corner::BottomRight), "the command pops out the pane that has the keyboard"));
    assert_eq!(offered(cx), (false, true), "a float is offered the return only");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::ReturnPaneToSplit, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty());
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3], "the command put it back where it left");
    });
    // The only pane of a tab cannot pop out, but its `Float pane` row is still listed, quiet and with its reason, so that its name
    // finds something (`float_new_pane_tests` holds that); it used to be left out. No float is out, so Return is not listed.
    run(cx, handle, &view, |ws, _, _| ws.active = 1);
    assert_eq!(offered(cx), (true, false));
    // The two lines are one key that toggles, whichever of them is offered.
    assert_eq!(Command::PopOutPane.shortcut(), Some("\u{2303}\u{2318}P"));
    assert_eq!(Command::ReturnPaneToSplit.shortcut(), Some("\u{2303}\u{2318}P"));
}

#[gpui_kit::test]
fn the_head_has_a_button_for_the_hand_and_it_does_what_the_key_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let buttons = spots(cx, handle, "pane-float-");
    let names: Vec<&String> = buttons.keys().collect();
    assert!(names.contains(&&"pane-float-1".to_string()) && names.contains(&&"pane-float-3".to_string()), "{names:?}");
    // It is a button of the size of the head's others, and sits after the two that split.
    let all = spots(cx, handle, "pane-");
    let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
    let [x, y, w, h] = all["pane-float-3"];
    assert!(near(w, controls::ICON_BUTTON) && near(h, controls::ICON_BUTTON), "{:?}", all["pane-float-3"]);
    let [sx, sy, sw, _] = all["pane-split-down-3"];
    assert!(near(y, sy), "on the line of the split buttons");
    assert!(x >= sx + sw - 0.5, "after the button that splits down: {x} {sx} {sw}");
    click(cx, handle, "pane-float-", "pane-float-3");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(corner_of(ws, 3), Some(Corner::BottomRight), "a click on the button popped the pane out");
        assert_eq!(ws.tabs[0].focused, 3, "and gave it the keyboard");
    });
    // The lone pane of a tab has no button: there is nothing to pop out of.
    run(cx, handle, &view, |ws, _, _| ws.active = 1);
    assert!(!spots(cx, handle, "pane-float-").contains_key("pane-float-4"));
}

#[gpui_kit::test]
fn a_fourth_float_is_refused_in_words_and_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        for id in [1, 2, 3] {
            assert!(ws.pop_out(id, window, cx));
        }
    });
    let before = cx.update(|cx| view.read(cx).float.clone());
    // The button of the fourth pane is there, greyed, and a click on it does nothing. (Pane 4 is the one of the two that stand in the split
    // at the left, where the three floats leave the head of the pane free: a button under a float is a button nobody can press.)
    click(cx, handle, "pane-float-", "pane-float-4");
    settle(cx, handle);
    cx.update(|cx| assert_eq!(view.read(cx).float, before, "the greyed button changed nothing"));
    let why = cx.update(|cx| view.read(cx).float_hand(4).why_not());
    assert_eq!(why, Some("A tab keeps three floating panes at most"));
}

#[gpui_kit::test]
fn the_menu_has_the_line_and_its_words_follow_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let at = gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(1, at, window, cx))).unwrap();
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-float".to_string()), "{names:?}");
    cx.update(|cx| {
        let says = view.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()).unwrap_or_default();
        assert!(says.contains("Float pane"), "{says}");
    });
    // Chosen, the line pops the pane out and the menu is put away.
    click(cx, handle, "pane-menu-", "pane-menu-float");
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(corner_of(ws, 1), Some(Corner::BottomRight));
        assert!(ws.pane_menu.is_none());
    });
    // The same line of the float says Dock pane, and puts it back.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_pane_menu(1, at, window, cx))).unwrap();
    let names = drawn(cx, handle, "pane-menu-");
    assert!(names.contains(&"pane-menu-float-return".to_string()) && !names.contains(&"pane-menu-float".to_string()), "{names:?}");
    cx.update(|cx| {
        let says = view.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()).unwrap_or_default();
        assert!(says.contains("Dock pane") && !says.contains("Float pane"), "{says}");
    });
    click(cx, handle, "pane-menu-", "pane-menu-float-return");
    settle(cx, handle);
    cx.update(|cx| assert!(view.read(cx).float.is_empty(), "the line put the float back"));
    // The head's menu has it too.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_head_menu(2, at, window, cx))).unwrap();
    assert!(drawn(cx, handle, "pane-menu-").contains(&"pane-menu-float".to_string()));
}

#[gpui_kit::test]
fn a_pane_let_go_over_a_corner_pops_out_there_and_a_float_that_stood_there_makes_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4], &[5], &[6, 7]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.float_to(2, Corner::TopLeft, window, cx));
        assert_eq!(corner_of(ws, 2), Some(Corner::TopLeft), "it stands in the corner it was let go over, not in the first free one");
        // A second one over the same corner takes it, and the first goes to the first corner that is free: two never lie over each other.
        assert!(ws.float_to(3, Corner::TopLeft, window, cx));
        assert_eq!((corner_of(ws, 3), corner_of(ws, 2)), (Some(Corner::TopLeft), Some(Corner::BottomRight)));
        // A float let go over the corner of another float: the two change corners.
        assert!(ws.float_to(3, Corner::BottomRight, window, cx));
        assert_eq!((corner_of(ws, 3), corner_of(ws, 2)), (Some(Corner::BottomRight), Some(Corner::TopLeft)));
        // Over the corner it is in: nothing moves.
        assert!(ws.float_to(3, Corner::BottomRight, window, cx));
        assert_eq!((corner_of(ws, 3), corner_of(ws, 2)), (Some(Corner::BottomRight), Some(Corner::TopLeft)));
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 4], "the tiled panes are the ones that are left");
        // The only pane of another tab is not taken in by a drop (that closes its tab: Move to says so): nothing changes.
        assert!(!ws.float_to(5, Corner::TopRight, window, cx));
        assert_eq!(ws.tab_of_pane(5), Some(1));
        // A pane of a tab with company comes over, and pops out in the tab in front.
        assert!(ws.float_to(7, Corner::TopRight, window, cx));
        assert_eq!(ws.tab_of_pane(7), Some(0));
        assert_eq!(corner_of(ws, 7), Some(Corner::TopRight));
        assert_eq!(ws.tabs[2].root.leaves(), vec![6], "and the tab it came from keeps the other");
    });
}

#[gpui_kit::test]
fn a_pane_carried_over_the_corner_of_another_shows_where_the_float_would_stand_and_a_drop_pops_it_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, cx| {
        let rect = ws.layout.rect_of(2).expect("pane 2 is laid out");
        let area = super::drop_preview::area_of(&ws.layout).expect("the panes have a room");
        let tile = ws.layout.rect_of(1).expect("pane 1 is laid out");
        ws.lift_pane(1);
        // Over the top right corner of the right pane: the zone is that corner, and the box is the float in the corner of the TAB.
        let over = gpui_kit::point(gpui_kit::px(rect.right() - 6.0), gpui_kit::px(rect.y + 6.0));
        ws.carry_over(over, cx);
        assert_eq!(ws.drop_look.at, Some((2, Zone::Float(Corner::TopRight))));
        let (shown, radius) = ws.drop_look.drawn(widgets::now(), false).expect("a box is shown");
        // Mended to the new fact (rule 8, b5224): a pane that is tiled pops out at the size of its tile, so the box that promises the float is that size.
        assert_eq!(shown, float_rect(area, Corner::TopRight, Some(model::size_of_tile(area, tile))), "the box is the float where it would stand");
        assert_eq!(radius, crate::design::Form::Panel.corner().points(), "with the float's own corners");
        // Over the top left corner of the same pane the nearest corner of the tab is the top left one only where the pane touches it: here the
        // pane is the right half, so its left corner is in the middle of the tab, and it is the nearer side that is taken.
        let over = gpui_kit::point(gpui_kit::px(rect.x + 6.0), gpui_kit::px(rect.y + 6.0));
        ws.carry_over(over, cx);
        let Some((2, Zone::Float(corner))) = ws.drop_look.at else { panic!("{:?}", ws.drop_look.at) };
        assert_eq!(corner, Corner::TopLeft);
        // Over the middle of the pane it is the swap, as it was.
        let over = gpui_kit::point(gpui_kit::px(rect.x + rect.w / 2.0), gpui_kit::px(rect.y + rect.h / 2.0));
        ws.carry_over(over, cx);
        assert_eq!(ws.drop_look.at, Some((2, Zone::Swap)));
    });
    run(cx, handle, &view, |ws, window, cx| {
        let rect = ws.layout.rect_of(2).expect("pane 2 is laid out");
        let area = super::drop_preview::area_of(&ws.layout).expect("the panes have a room");
        // The drop: the corner of the pane maps to the nearest corner of the tab.
        let want = model::tab_corner_for(area, rect, Corner::TopRight);
        assert_eq!(want, Corner::TopRight);
        let tile = ws.layout.rect_of(1).expect("pane 1 is laid out");
        ws.drop_pane_on_corner(1, 2, Corner::TopRight, window, cx);
        assert_eq!(corner_of(ws, 1), Some(Corner::TopRight));
        // The float that the drop makes is the one that the box promised: the size of the tile it came out of.
        let kept = ws.float.get(ws.tabs[ws.active].id, 1).expect("pane 1 floats").size;
        assert_eq!(kept, Some(model::size_of_tile(area, tile)), "the drop makes the float that the box showed");
        ws.put_down_pane();
    });
}

#[gpui_kit::test]
fn a_float_that_is_carried_is_moved_where_a_pane_of_the_split_would_pop_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    run(cx, handle, &view, |ws, _, _| {
        let corner = Zone::Float(Corner::TopLeft);
        ws.lift_pane(1);
        assert!(!ws.carried_is_float(), "a pane of the split is carried");
        let of_the_split = corner.word_for(ws.carried_is_float());
        ws.put_down_pane();
        ws.lift_pane(2);
        assert!(ws.carried_is_float(), "a float is carried");
        assert_ne!(corner.word_for(ws.carried_is_float()), of_the_split, "a float that is let go in a corner is moved there, and is not popped out a second time");
        ws.put_down_pane();
    });
}

#[gpui_kit::test]
fn a_card_of_the_pile_is_dealt_beside_a_pane_by_its_corner_and_never_popped_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.is_parked(2));
    });
    run(cx, handle, &view, |ws, _, cx| {
        let rect = ws.layout.rect_of(3).expect("pane 3 is laid out");
        ws.lift_pane(2);
        assert!(!ws.carried_may_float(), "a card has no tab to float in");
        let over = gpui_kit::point(gpui_kit::px(rect.right() - 6.0), gpui_kit::px(rect.bottom() - 6.0));
        ws.carry_over(over, cx);
        let Some((3, zone)) = ws.drop_look.at else { panic!("{:?}", ws.drop_look.at) };
        assert!(matches!(zone, Zone::Beside(_)), "a corner is a band for a card, as before: {zone:?}");
        // The pane's zones have the bands and the middle and no corners.
        assert_eq!(ws.drop_zones(3, rect, cx).len(), 5);
        ws.put_down_pane();
    });
}

#[gpui_kit::test]
fn a_tab_that_holds_three_floats_offers_a_fourth_pane_no_corners(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        for id in [2, 3, 4] {
            assert!(ws.pop_out(id, window, cx));
        }
    });
    run(cx, handle, &view, |ws, _, cx| {
        let rect = ws.layout.rect_of(1).expect("pane 1 is laid out");
        ws.lift_pane(5);
        assert!(!ws.carried_may_float());
        assert_eq!(ws.drop_zones(1, rect, cx).len(), 5, "the bands and the middle");
        // A float that is carried may go to a corner (it changes places) however many its tab holds.
        ws.put_down_pane();
        ws.lift_pane(2);
        assert!(ws.carried_may_float());
        ws.put_down_pane();
    });
}

