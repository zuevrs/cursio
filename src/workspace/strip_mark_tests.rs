//! The marks of each tab of the horizontal strip in the look a test starts with (`build133`, t1; the owner's picture 01 of 2026-11-04: a tab of several panes drew a
//! fan of up to three tiles, and in the narrow chip of a pinned tab the fan was cut by the chip and the pin spilled out of it; since build147 the strip draws a stack
//! of cards, and since m2 of A681 in every look, so these tests were mended to that NEW fact). The tab draws the card of the pane in front first (with the one dot that
//! says how the tab stands), the cards of the other panes behind it up to three, and a quiet `+N` after them when it holds more; the panes are on the card that comes
//! when the chip is rested on, and a press on a row of the card brings its pane in front. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9930;

pub(super) struct Scene {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) view: gpui_kit::Entity<Workspace>,
}

/// A window `width` points wide with two tabs: the first holds three panes (a shell, OpenCode and omp, as the owner's own did), the second one pane.
/// With `pinned` the first is pinned, and so is a compact chip.
pub(super) fn open(cx: &mut TestAppContext, width: f32, pinned: bool) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, FIRST + 1, FIRST + 2], "three", window, cx);
        tab_of(&mut ws, &[FIRST + 3], "one", window, cx);
        for (pane, program) in [(FIRST + 1, "opencode"), (FIRST + 2, "omp")] {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.process = Some(program.to_string()));
        }
        ws.tabs[0].pinned = pinned;
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, view }
}

pub(super) fn strip(cx: &mut TestAppContext, scene: &Scene) -> BTreeMap<String, [f32; 4]> {
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-");
    }
    spots(cx, scene.handle, "tab-")
}

pub(super) const WIDTHS: [f32; 3] = [410.0, 700.0, 1100.0];

#[gpui_kit::test]
fn a_tab_of_three_panes_draws_three_cards_and_no_plus(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let all = strip(cx, &scene);
        let drawn: Vec<&String> = all.keys().filter(|name| name.starts_with("tab-disc-0-")).collect();
        assert_eq!(drawn, ["tab-disc-0-0", "tab-disc-0-1", "tab-disc-0-2"], "at {width} points a card stands for each of the three panes: {:?}", all.keys().collect::<Vec<_>>());
        let front = all["tab-disc-0-0"];
        assert_eq!((front[2], front[3]), (crate::mark::stack::STRIP.w, crate::mark::stack::STRIP.h), "at {width} the card in front is the strip's 24 by 20");
        assert!(!all.contains_key("tab-more-0"), "at {width} three panes have no +N, the stack has a card for each: {:?}", all.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_tab_of_one_pane_is_the_front_card_alone_and_has_no_plus(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, false);
        let all = strip(cx, &scene);
        let tile = all["tab-disc-1-0"];
        assert_eq!((tile[2], tile[3]), (crate::mark::stack::STRIP.w, crate::mark::stack::STRIP.h), "at {width} the card of a one-pane tab is the strip's front card");
        assert!(!all.contains_key("tab-more-1"), "at {width} a tab of one pane has no +N");
        assert!(!all.contains_key("tab-disc-1-1"), "at {width} and no card behind its card");
        let chip = all["tab-1"];
        assert!(tile[0] >= chip[0] && tile[0] + tile[2] <= chip[0] + chip[2], "at {width} the tile is inside its chip: chip {chip:?}, tile {tile:?}");
    }
}

#[gpui_kit::test]
fn the_compact_pinned_chip_is_as_wide_as_its_stack_and_draws_every_card_whole(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let scene = open(cx, width, true);
        let all = strip(cx, &scene);
        let chip = all["tab-0"];
        assert_eq!(chip[2], tabs::pinned_width(crate::mark::stack::width(crate::mark::stack::STRIP, 3)), "at {width} a pinned tab of three panes is the compact chip that its stack needs");
        for card in 0..3 {
            let tile = *all.get(&format!("tab-disc-0-{card}")).unwrap_or_else(|| panic!("at {width} card {card} is drawn: {:?}", all.keys().collect::<Vec<_>>()));
            let fits = tile[0] >= chip[0] - 0.5 && tile[0] + tile[2] <= chip[0] + chip[2] + 0.5 && tile[1] >= chip[1] - 0.5 && tile[1] + tile[3] <= chip[1] + chip[3] + 0.5;
            assert!(fits, "at {width} card {card} lies whole inside the compact chip: chip {chip:?}, card {tile:?}");
        }
        // The chip is the marks and nothing else: the card says how many panes the tab holds.
        assert!(!all.contains_key("tab-more-0"), "at {width} the compact chip has no +N: {:?}", all.keys().collect::<Vec<_>>());
    }
}
