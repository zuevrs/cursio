//! The glass under each pane (`pane_glass.rs`, the file's `pane_glass`): which panes are given a layer of glass of their own in a frame, and how clear each layer is. The rule is read without a
//! window (`plan`); a window of GPUI's test platform in the Glass reads what a frame asked of the system against the places the layout gave the cards. What the system draws with the layers (a view
//! under what GPUI paints) is not something a test can look at: the calls that make it are in `macos.rs`, and a window of a person's own is where it is seen.

use super::chrome_window_tests::scene;
use super::pane_glass::{Card, Layer, plan, tests::last};
use super::sidebar_hide_tests::{AT_THE_EDGE, MIDDLE, OVER_THE_PANES, draw, edit, motion, open_glass, pass, point_at, read};
use super::*;
use crate::config::{InterfaceStyle, TabsHide, TabsSide};
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn card(pane: PaneId, x: f32, cleared: f32, still: bool) -> Card {
    Card { pane, rect: Rect::new(x, 40.0, 300.0, 200.0), cleared, still }
}

#[test]
fn no_pane_has_a_layer_unless_the_switch_is_on_the_window_is_glass_and_the_panes_are_calm() {
    let cards = [card(1, 0.0, 0.0, true), card(2, 320.0, 0.0, true)];
    assert_eq!(plan(true, true, true, &cards).len(), 2, "all three are so: a layer for each pane");
    for (on, glass, calm) in [(false, true, true), (true, false, true), (true, true, false), (false, false, false)] {
        assert!(plan(on, glass, calm, &cards).is_empty(), "switch {on}, glass {glass}, calm {calm}");
    }
}

#[test]
fn a_layer_is_the_place_of_its_card_and_none_stands_under_a_card_that_is_carried_or_cleared_whole() {
    let cards = [card(1, 0.0, 0.0, true), card(2, 320.0, 0.25, true), card(3, 640.0, 0.0, false), card(4, 960.0, 1.0, true)];
    let layers = plan(true, true, true, &cards);
    assert_eq!(
        layers,
        vec![
            Layer { pane: 1, rect: cards[0].rect, alpha: 1.0 },
            Layer { pane: 2, rect: cards[1].rect, alpha: 0.75 },
        ],
        "the first as clear as its card is (not at all), the second three parts in four where its card is a part in four cleared; the third is in a box that a zoom carries and the fourth is cleared whole"
    );
}

/// The window is told its look and the switch, and drawn.
fn dress(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, style: InterfaceStyle, on: bool) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.pane_glass = on;
            ws.set_interface_style(style, window, cx);
        });
    })
    .expect("the window is open");
    draw(cx, handle);
}

#[gpui_kit::test]
fn in_the_glass_with_the_switch_on_every_pane_has_a_layer_at_the_place_of_its_card(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    dress(cx, handle, &workspace, InterfaceStyle::Glass, true);
    let panes = read(cx, &workspace, |ws| ws.layout.panes.clone());
    assert_eq!(panes.len(), 3, "three panes are laid out");
    let layers = last();
    assert_eq!(layers.len(), 3, "a layer for each: {layers:?}");
    // How clear the layer is (`alpha`) is no longer pinned at 1.0: a pane in a window that is not in front fades by 0.3 since 145b607f9, and the layer follows its card (`plan`
    // above holds the rule: a layer is as clear as its card is). A pin of how clear a card is is deleted when a deliberate change breaks it.
    for ((pane, rect), layer) in panes.iter().zip(&layers) {
        assert_eq!((layer.pane, layer.rect), (*pane, *rect), "the layer of pane {pane} is its card's place");
    }
}

#[gpui_kit::test]
fn with_the_switch_off_or_in_the_classic_look_no_pane_has_a_layer(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    dress(cx, handle, &workspace, InterfaceStyle::Glass, true);
    assert_eq!(last().len(), 2, "the Glass with the switch on has them");
    dress(cx, handle, &workspace, InterfaceStyle::Glass, false);
    assert!(last().is_empty(), "the switch off: the panes keep the one glass of the window");
    dress(cx, handle, &workspace, InterfaceStyle::Classic, true);
    assert!(last().is_empty(), "the Classic look has no glass to stand them on");
}

#[gpui_kit::test]
fn no_layer_stands_while_the_drawer_of_the_list_is_over_the_panes(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Auto);
    edit(cx, &workspace, |ws, _| ws.config.pane_glass = true);
    draw(cx, handle);
    assert_eq!(last().len(), 1, "the list hides and the pane has its layer");

    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    draw(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.drawer_is_drawn()), "the pointer at the edge brings the drawer");
    assert!(last().is_empty(), "the drawer cuts its strip out of the layer of the panes, and a view under the window would show through the cut");

    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    pass(cx, handle, 900);
    draw(cx, handle);
    assert!(!read(cx, &workspace, |ws| ws.drawer_is_drawn()), "the pointer left and the drawer went");
    assert_eq!(last().len(), 1, "the layer is under the pane again");
}

#[gpui_kit::test]
fn no_layer_stands_while_the_panes_slide_into_the_room_of_a_list_that_went(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Never);
    edit(cx, &workspace, |ws, _| ws.config.pane_glass = true);
    draw(cx, handle);
    assert_eq!(last().len(), 1, "the list stays and the pane has its layer");

    assert!(motion(cx, true), "the window moves");
    // The command is run and the window drawn with no time let to pass (`run` lets the slide end): the frame in which the slide begins.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(Command::HideTabList, window, cx));
    })
    .expect("the window is open");
    draw(cx, handle);
    assert!(last().is_empty(), "the panes are on their slide into the room that the list left, and a view that is moved between frames cannot follow a card inside one");
    pass(cx, handle, 800);
    draw(cx, handle);
    assert_eq!(last().len(), 1, "the slide is over and the layer is under the pane again");
}
