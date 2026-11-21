//! The strip of chips along the foot of a tab (`float/strip.rs`, `b681`, f2): it is drawn from one place and only while a float is put away, its
//! chips stand in ONE row, clear of the floats that are drawn and of the pile of parked panes, and the chips that have no room are one `+N` chip
//! whose press lists them. GPUI's test window; a scripted run has no motion, so the move of a chip that comes in is pinned as arithmetic in
//! `strip.rs` and seen in the real window by `float_minimize_gui.sh`.

use super::float::strip::{CHIP_H, CHIP_W};
use super::float_minimize_tests::{names, sized};
use super::float_window_tests::{Scene, open, run, settle};
use super::popover_kit::{click, drawn, spots};
use super::*;
use gpui_kit::TestAppContext;

/// Five panes in one tab, three of them floats that are all put away: the chips of the panes 2, 3 and 4, in that order.
fn three_put_away(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        assert_eq!(ws.minimize_all_floats(window, cx), 3);
    });
    scene
}

/// Whether two boxes (x, y, width, height) have a point in common.
fn crosses(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// What the float layer has drawn of the strip: its box, its chips and its `+N` chip.
fn strip_parts(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) -> Vec<String> {
    names(cx, handle).into_iter().filter(|name| name.starts_with("float-strip") || name.starts_with("float-chip")).collect()
}

#[gpui_kit::test]
fn the_strip_is_drawn_only_while_a_float_is_put_away_and_its_chips_stand_in_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    sized(cx, handle, 1000.0);
    assert!(strip_parts(cx, handle).is_empty(), "a tab with no float has no strip");
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
    });
    assert!(strip_parts(cx, handle).is_empty(), "floats that are drawn are no strip");
    run(cx, handle, &view, |ws, window, cx| assert_eq!(ws.minimize_all_floats(window, cx), 3));
    let seen = spots(cx, handle, "float-");
    let strip = seen["float-strip"];
    let chips = [2, 3, 4].map(|pane| seen[&format!("float-chip-{pane}")]);
    // One row: one top and the height of one chip (a probe tells the box inside the hairline round a chip, a point on each side), one chip after the
    // other in the order the floats popped out, and the strip holds them.
    assert!(chips.iter().all(|chip| (chip[1] - chips[0][1]).abs() < 0.5 && (chip[3] - (CHIP_H - 2.0)).abs() < 0.5), "{chips:?}");
    assert!(chips.windows(2).all(|pair| pair[0][0] + pair[0][2] <= pair[1][0] + 0.5), "{chips:?}");
    assert!(chips.iter().all(|chip| chip[0] >= strip[0] - 0.5 && chip[0] + chip[2] <= strip[0] + strip[2] + 0.5), "{strip:?} holds {chips:?}");
    assert!((strip[3] - CHIP_H).abs() < 0.5, "the strip is one chip high: {strip:?}");
    assert!(!seen.contains_key("float-strip-more"), "three chips have room in 1000 points: {:?}", seen.keys().collect::<Vec<_>>());
    // A press on each chip brings its float back, and the strip goes with the last of them.
    for pane in [2, 3, 4] {
        click(cx, handle, "float-", &format!("float-chip-{pane}"));
        settle(cx, handle);
        cx.update(|cx| assert!(!view.read(cx).float.is_minimized(view.read(cx).tabs[0].id, pane), "the chip of {pane} brought its float back"));
    }
    assert!(strip_parts(cx, handle).is_empty(), "no chip is left, so no strip: {:?}", names(cx, handle));
}

#[gpui_kit::test]
fn the_chips_drawn_are_30_high_and_8_apart_the_numbers_of_the_taskbar_of_rex_beta(cx: &mut TestAppContext) {
    // His A1046d. Written out as numbers because the test above reads `CHIP_H` and would follow the constant to any value. The probe of a chip tells the box inside its hairline, one
    // point in on each side: 28 high, and the origins of two chips are a width and a gap apart all the same.
    let (_guard, handle, _view) = three_put_away(cx);
    sized(cx, handle, 1000.0);
    let seen = spots(cx, handle, "float-");
    let strip = seen["float-strip"];
    let chips = [2, 3, 4].map(|pane| seen[&format!("float-chip-{pane}")]);
    assert!((strip[3] - 30.0).abs() < 0.5, "the strip is one chip of 30 points: {strip:?}");
    assert!(chips.iter().all(|chip| (chip[3] - 28.0).abs() < 0.5), "28 inside the hairline of a chip of 30: {chips:?}");
    for pair in chips.windows(2) {
        assert!((pair[1][0] - pair[0][0] - (CHIP_W + 8.0)).abs() < 0.5, "a chip, then a gap of 8 points, then the next: {chips:?}");
    }
}

#[gpui_kit::test]
fn the_strip_is_the_one_of_the_tab_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.minimize_float(2, window, cx));
    });
    assert!(names(cx, handle).contains(&"float-chip-2".to_string()));
    run(cx, handle, &view, |ws, window, cx| ws.select_tab_at(1, window, cx));
    assert!(strip_parts(cx, handle).is_empty(), "the chips of a tab that is behind stay behind: {:?}", names(cx, handle));
    run(cx, handle, &view, |ws, window, cx| ws.select_tab_at(0, window, cx));
    assert!(names(cx, handle).contains(&"float-chip-2".to_string()), "and they are there when its tab comes back");
}

#[gpui_kit::test]
fn the_chips_stand_clear_of_the_floats_that_are_drawn_and_on_the_line_of_their_foot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    // The floats pop out to the bottom right, the bottom left and the top right: the one in the top right is put away.
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        assert!(ws.minimize_float(4, window, cx));
    });
    sized(cx, handle, 1000.0);
    let seen = spots(cx, handle, "float-");
    let chip = seen["float-chip-4"];
    for float in ["float-2", "float-3"] {
        let frame = seen[float];
        assert!(!crosses(chip, frame), "{float} {frame:?} is over the chip {chip:?}");
        // Mended by design34 (rule 8, the reading and not the fact): the two feet are one line in the layout (the test of `float/strip.rs` pins it exactly), and each box is read
        // in whole points of a layout that snaps to half a point, so the two readings of one line are within a point of each other; the margins of 12 left them within half a point.
        assert!((chip[1] + chip[3] - (frame[1] + frame[3])).abs() <= 1.0, "the chip {chip:?} and {float} {frame:?} share the line at the foot");
    }
}

#[gpui_kit::test]
fn the_chips_stand_clear_of_the_pile_of_parked_panes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3] {
            assert!(ws.pop_out(pane, window, cx));
        }
        assert_eq!(ws.minimize_all_floats(window, cx), 2);
        assert!(ws.park_pane(5, window, cx));
    });
    sized(cx, handle, 1000.0);
    let pile = spots(cx, handle, "park-").get("park-pile").copied().expect("the pile of parked panes is drawn");
    let seen = spots(cx, handle, "float-");
    for pane in [2, 3] {
        let chip = seen[&format!("float-chip-{pane}")];
        assert!(!crosses(chip, pile), "the chip of {pane}, {chip:?}, is under the pile, {pile:?}");
    }
}

#[gpui_kit::test]
fn what_has_no_room_is_one_more_chip_in_the_same_row_and_its_menu_lists_the_hidden_panes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three_put_away(cx);
    // The window is narrowed until the row has no room for the three chips.
    let mut width = 1000.0;
    let seen = loop {
        sized(cx, handle, width);
        let seen = spots(cx, handle, "float-");
        if seen.contains_key("float-strip-more") {
            break seen;
        }
        assert!(width > 260.0, "no `+N` chip at any width: {:?}", seen.keys().collect::<Vec<_>>());
        width -= 20.0;
    };
    let all = [2, 3, 4];
    let shown: Vec<PaneId> = all.into_iter().filter(|pane| seen.contains_key(&format!("float-chip-{pane}"))).collect();
    let hidden: Vec<PaneId> = all.into_iter().filter(|pane| !shown.contains(pane)).collect();
    assert!(!hidden.is_empty(), "the `+N` chip stands for a chip that has no room");
    assert_eq!(shown, all[..shown.len()].to_vec(), "the chips that stand are the first ones, and the rest are the `+N`");
    let more = seen["float-strip-more"];
    for pane in &shown {
        let chip = seen[&format!("float-chip-{pane}")];
        assert!((chip[1] - more[1]).abs() < 0.5 && chip[0] + chip[2] <= more[0] + 0.5, "{chip:?} and then {more:?}: one row");
    }
    assert!((seen["float-strip"][3] - CHIP_H).abs() < 0.5, "never a second row: {:?}", seen["float-strip"]);
    // Its press lists the panes that are hidden, one line each, and a line brings its pane back.
    click(cx, handle, "float-", "float-strip-more");
    settle(cx, handle);
    let mut lines = drawn(cx, handle, "pane-menu-");
    lines.sort();
    let mut wanted: Vec<String> = hidden.iter().map(|pane| format!("pane-menu-float-show-{pane}")).collect();
    // Mended to the new fact (b2272): three floats are put away, so the menu starts with `Show all` (a line that brings every one back).
    wanted.push("pane-menu-float-show-all".to_string());
    wanted.sort();
    assert_eq!(lines, wanted, "a line for each pane that has no chip, and Show all");
    click(cx, handle, "pane-menu-", &format!("pane-menu-float-show-{}", hidden[0]));
    settle(cx, handle);
    cx.update(|cx| {
        let ws = view.read(cx);
        let tab = ws.tabs[0].id;
        let first = hidden[0];
        assert!(!ws.float.is_minimized(tab, first), "the line brought its pane back");
        assert_eq!(ws.float.minimized(tab).count(), 2, "and only that one");
        assert_eq!(ws.tabs[0].focused, first);
        assert!(ws.pane_menu.is_none());
    });
}

#[test]
fn the_strip_is_drawn_from_one_place_and_nothing_else_names_its_parts() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    crate::inbound_doors_tests::walk(&src, &mut files);
    assert!(files.len() > 500, "the walk of src finds the program's files; it found {}", files.len());
    let (mut calls, mut parts) = (Vec::new(), Vec::new());
    for file in files {
        let path = file.to_string_lossy().replace('\\', "/");
        if path.contains("tests.rs") || path.contains("/tests/") || path.contains("/window_tests/") || path.contains("_tests/") {
            continue;
        }
        let place = path.rsplit("/src/").next().unwrap_or(&path).to_string();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for (at, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if code.contains(".render_float_strip(") {
                calls.push(format!("{place}:{}", at + 1));
            }
            if code.contains("\"float-strip") || code.contains("\"float-chip") {
                parts.push(format!("{place}:{}", at + 1));
            }
        }
    }
    assert_eq!(calls.len(), 1, "the strip is drawn from one place: {calls:?}");
    assert!(calls[0].starts_with("workspace/float/frame.rs:"), "and that place is `render_floats`: {calls:?}");
    assert!(!parts.is_empty() && parts.iter().all(|place| place.starts_with("workspace/float/strip.rs:")), "only `strip.rs` names the parts of the strip: {parts:?}");
}
