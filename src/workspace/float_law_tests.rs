//! What a floating pane must never lose, as laws that hold for every room and every arrangement and not for one picture of them (`float/`): a float is never wholly outside its tab, a chip of the
//! strip is never lost or put out of order and never stands over the head of a float, putting floats away and showing them again is a round trip, a float docks back to the place it left or is told
//! why it cannot, and closing the last tiled pane of a tab that has floats loses none of them. Logic and the window's own probes: no test here reads a size, a colour or a word of a look.

use super::float::model::{HEAD, INSET, MAX_H_SHARE, MAX_W_SHARE, MIN_H, MIN_W, Size, float_rect};
use super::float::strip::{CHIP_GAP, CHIP_H, MORE_W, plan_at, row_at};
use super::float::{Corner, MAX_FLOATS, Refusal, refusal};
use super::float_minimize_tests::sized;
use super::float_window_tests::{open, run};
use super::popover_kit::spots;
use super::*;
use gpui_kit::TestAppContext;

/// Whether two boxes have a point in common.
fn crosses(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// The sizes a float can have: never sized, the least a person can drag it to, and the most that it takes.
fn sizes() -> [Option<Size>; 3] {
    [None, Some(Size { w: 0.05, h: 0.05 }), Some(Size { w: MAX_W_SHARE, h: MAX_H_SHARE })]
}

/// The tabs that a test is run for: the tab's room as the panes get it, at a point below the title and at the right of a sidebar, from a short and narrow tab to a wide and tall one.
fn rooms() -> Vec<Rect> {
    [(560.0, 420.0), (700.0, 500.0), (1000.0, 740.0), (1900.0, 1000.0), (3840.0, 2000.0)].into_iter().map(|(w, h)| Rect::new(260.0, 38.0, w, h)).collect()
}

/// Every box that up to two floats can have in a tab of `area`: none, one in each corner at each size, and two in two corners at every pair of sizes. Three floats leave no chip to put away.
fn drawn_sets(area: Rect) -> Vec<Vec<Rect>> {
    let mut sets: Vec<Vec<Rect>> = vec![Vec::new()];
    for (at, corner) in Corner::ALL.into_iter().enumerate() {
        for size in sizes() {
            sets.push(vec![float_rect(area, corner, size)]);
            for other in Corner::ALL.into_iter().skip(at + 1) {
                for other_size in sizes() {
                    sets.push(vec![float_rect(area, corner, size), float_rect(area, other, other_size)]);
                }
            }
        }
    }
    sets
}

#[test]
fn a_float_is_inside_the_tab_for_every_room_and_size() {
    for area in rooms() {
        for corner in Corner::ALL {
            for size in sizes() {
                let rect = float_rect(area, corner, size);
                let said = format!("{corner:?} {size:?} in {area:?} is {rect:?}");
                // Never out of the tab, never under the title or the strip above the panes, and the inset from every edge is kept.
                assert!(rect.x >= area.x + INSET - 0.01 && rect.right() <= area.right() - INSET + 0.01, "{said}");
                assert!(rect.y >= area.y + INSET - 0.01 && rect.bottom() <= area.bottom() - INSET + 0.01, "{said}");
                // The size is held between the least and the most (a tab too small for the least gives the most).
                assert!(rect.w <= area.w * MAX_W_SHARE + 0.01 && rect.h <= area.h * MAX_H_SHARE + 0.01, "{said}");
                assert!(rect.w >= MIN_W.min(area.w * MAX_W_SHARE) - 0.01 && rect.h >= MIN_H.min(area.h * MAX_H_SHARE) - 0.01, "{said}");
            }
        }
    }
}

#[gpui_kit::test]
fn the_floats_of_a_window_stay_inside_their_tab_at_every_width_and_none_is_lost_when_it_is_narrow(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
    });
    for width in [1800.0, 1000.0, 640.0, 480.0, 1400.0] {
        sized(cx, handle, width);
        let (area, docked) = run(cx, handle, &view, |ws, window, _| {
            let area = ws.panes_area(window);
            let mut docked = ws.float.docked_tree(&ws.tabs[0], area).leaves();
            docked.sort();
            (area, docked)
        });
        let seen = spots(cx, handle, "float-");
        let narrow = area.w < super::float::model::NARROW;
        for pane in [2, 3, 4] {
            match seen.get(&format!("float-{pane}")) {
                Some([x, y, w, h]) => {
                    assert!(!narrow, "a tab too narrow for floats draws no frame: {width} gave {area:?}");
                    assert!(*x >= area.x - 0.5 && x + w <= area.right() + 0.5 && *y >= area.y - 0.5 && y + h <= area.bottom() + 0.5, "float {pane} at {width}: {x} {y} {w} {h} in {area:?}");
                }
                None => assert!(narrow, "float {pane} is not drawn at {width} although the tab is {area:?}"),
            }
        }
        // A narrow tab docks its floats as tiles, so that none is lost with the room.
        assert_eq!(docked, vec![1, 2, 3, 4, 5], "every pane has a place at {width}");
    }
}

#[test]
fn the_strip_loses_no_chip_whatever_stands_in_its_row() {
    let heads = super::one_row::PANE_EDGE + crate::design::pane_head().height;
    for area in rooms() {
        for strip_corner in Corner::ALL {
            let band = row_at(area, strip_corner, heads);
            for avoid in drawn_sets(area) {
                for count in 1..=(MAX_FLOATS - avoid.len()) {
                    let said = format!("{count} chips at {strip_corner:?} in {area:?} with floats at {avoid:?}");
                    let plan = plan_at(area, count, &avoid, strip_corner, heads).unwrap_or_else(|| panic!("the strip lost its chips: {said}"));
                    let hidden = plan.more.map_or(0, |(hidden, _)| hidden);
                    assert_eq!(plan.chips.len() + hidden, count, "every chip is drawn or counted in the `+N` chip: {said}");
                    // In the order of the chips, from the end of the corner towards the other end, the `+N` chip after them, and a gap of air between two.
                    let mut boxes = plan.chips.clone();
                    boxes.extend(plan.more.map(|(_, rect)| rect));
                    for pair in boxes.windows(2) {
                        let (first, second) = if strip_corner.at_left() { (pair[0], pair[1]) } else { (pair[1], pair[0]) };
                        assert!(first.right() + CHIP_GAP <= second.x + 0.01, "the chips are in order and apart: {boxes:?} for {said}");
                    }
                    // Inside the row, and the row inside the band along the edge.
                    assert!(boxes.iter().all(|rect| rect.x >= -0.01 && rect.right() <= plan.row.w + 0.01 && rect.h == CHIP_H), "{boxes:?} in {:?} for {said}", plan.row);
                    assert!(plan.row.x >= band.x - 0.01 && plan.row.right() <= band.right() + 0.01 && (plan.row.y - band.y).abs() < 0.01, "{:?} in {band:?} for {said}", plan.row);
                    assert!(plan.more.is_none_or(|(_, rect)| rect.w == MORE_W), "{said}");
                    // The way out of a float is its head: no chip stands over one, whatever the row had to stand over to be there.
                    for float in &avoid {
                        let head = Rect::new(float.x, float.y, float.w, HEAD);
                        for chip in &boxes {
                            let at = Rect::new(plan.row.x + chip.x, plan.row.y + chip.y, chip.w, chip.h);
                            assert!(!crosses(at, head), "a chip {at:?} stands over the head {head:?} of a float: {said}");
                        }
                    }
                }
            }
        }
    }
}

#[gpui_kit::test]
fn a_float_put_away_under_two_wide_floats_still_has_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    sized(cx, handle, 1000.0);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        let tab = ws.tabs[0].id;
        // The two floats that stay drawn are as wide as a float may be, one in each corner of the foot: no stretch of it is left between them.
        for (pane, corner) in [(2, Corner::BottomLeft), (3, Corner::BottomRight)] {
            let float = ws.float.get_mut(tab, pane).expect("a float");
            float.corner = corner;
            float.size = Some(Size { w: MAX_W_SHARE, h: 0.4 });
        }
        assert!(ws.minimize_float(4, window, cx));
    });
    let area = run(cx, handle, &view, |ws, window, _| ws.panes_area(window));
    let seen = spots(cx, handle, "float-");
    let chip = *seen.get("float-chip-4").unwrap_or_else(|| panic!("the float that was put away has no chip; what is drawn: {:?}", seen.keys().collect::<Vec<_>>()));
    assert!(chip[0] >= area.x - 0.5 && chip[0] + chip[2] <= area.right() + 0.5 && chip[1] >= area.y - 0.5 && chip[1] + chip[3] <= area.bottom() + 0.5, "the chip is in the panes: {chip:?} in {area:?}");
    // The chip is the way back, and it does not stand over the head of either float that is drawn.
    for head in ["float-head-2", "float-head-3"] {
        let head = seen[head];
        assert!(!crosses(Rect::new(chip[0], chip[1], chip[2], chip[3]), Rect::new(head[0], head[1], head[2], head[3])), "{chip:?} stands over {head:?}");
    }
    run(cx, handle, &view, |ws, window, cx| assert_eq!(ws.show_all_floats(4, window, cx), 1, "the chip's menu brings it back"));
    let seen = spots(cx, handle, "float-");
    assert!(seen.contains_key("float-4") && !seen.contains_key("float-chip-4"), "{:?}", seen.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn put_away_and_show_all_is_a_round_trip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5]]);
    let (tab, before) = run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        let tab = ws.tabs[0].id;
        // One float has a size of its own and is put away by hand: Minimize all and Show all leave it as it is.
        ws.float.get_mut(tab, 3).expect("a float").size = Some(Size { w: 0.3, h: 0.5 });
        assert!(ws.minimize_float(3, window, cx));
        (tab, ws.float.of(tab).to_vec())
    });
    assert_eq!(before.iter().map(|float| float.pane).collect::<Vec<_>>(), vec![2, 3, 4], "the floats are in the order they popped out");
    run(cx, handle, &view, |ws, window, cx| assert_eq!(ws.toggle_all_floats(window, cx), 2, "the two that are drawn are put away"));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.of(tab).iter().all(|float| float.minimized), "every float of the tab is away");
        assert!(ws.float.drawn(tab).next().is_none());
        assert!(!ws.float.is_minimized(tab, ws.tabs[0].focused), "the keyboard is never in a pane that is not drawn");
    });
    run(cx, handle, &view, |ws, window, cx| assert_eq!(ws.toggle_all_floats(window, cx), 2, "the next press brings back those two"));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.float.of(tab), before.as_slice(), "the same floats in the same boxes and order, and the one put away by hand still away");
    });
    // The other way back, the row of a chip's menu, brings every float back, the one put away by hand too, each to the box it had.
    run(cx, handle, &view, |ws, window, cx| {
        assert_eq!(ws.minimize_all_floats(window, cx), 2);
        assert_eq!(ws.show_all_floats(3, window, cx), 3);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let want: Vec<_> = before.iter().map(|float| super::float::Float { minimized: false, ..*float }).collect();
        assert_eq!(ws.float.of(tab), want.as_slice());
    });
}

#[gpui_kit::test]
fn every_float_docks_back_where_it_came_from(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4]]);
    for pane in [1, 2, 3, 4] {
        run(cx, handle, &view, |ws, window, cx| {
            assert!(ws.pop_out(pane, window, cx), "pane {pane} floats");
            assert_eq!(ws.tabs[0].root.leaves().len(), 3);
            assert!(ws.return_to_split(pane, window, cx), "pane {pane} docks");
        });
        cx.update(|cx| {
            let ws = view.read(cx);
            assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3, 4], "pane {pane} is back between the neighbours it left");
            assert!(ws.float.is_empty());
            assert_eq!(ws.tabs[0].focused, pane, "and has the keyboard");
        });
    }
}

#[test]
fn every_refusal_of_the_hand_is_a_plain_sentence() {
    let mut told: Vec<Refusal> = Vec::new();
    for tiled in 0..=4 {
        for floats in 0..=MAX_FLOATS + 1 {
            if let Some(why) = refusal(tiled, floats).filter(|why| !told.contains(why)) {
                told.push(why);
            }
        }
    }
    assert_eq!(told.len(), 2, "one reason for the last tiled pane and one for a full tab, and no other: {told:?}");
    for why in told.into_iter().map(Refusal::words) {
        let first = why.chars().next().expect("words");
        assert!(first.is_uppercase() && !why.ends_with('.') && !why.contains(['_', '{', '}', ':']), "a sentence with no code in it and no full stop: {why:?}");
    }
    assert!(refusal(2, MAX_FLOATS - 1).is_none() && refusal(5, 0).is_none(), "a tab that can take a float is not refused");
}

#[gpui_kit::test]
fn closing_every_tiled_pane_in_turn_loses_no_float(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5], &[6]]);
    run(cx, handle, &view, |ws, window, cx| {
        for pane in [2, 3, 4] {
            assert!(ws.pop_out(pane, window, cx));
        }
        // Panes 2 and 4 are put away, pane 3 is drawn.
        assert!(ws.minimize_float(2, window, cx));
        assert!(ws.minimize_float(4, window, cx));
    });
    let mut left = vec![1, 2, 3, 4, 5];
    for closed in [5, 1, 3, 2] {
        run(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(closed, window, cx));
        left.retain(|pane| *pane != closed);
        cx.update(|cx| {
            let ws = view.read(cx);
            assert_eq!(ws.tabs.len(), 2, "the tab does not end with its last tiled pane");
            let mut panes = ws.float.panes(&ws.tabs[0]);
            panes.sort();
            assert_eq!(panes, left, "after pane {closed} the tab still has every other pane, tiled or floating");
            assert!(!ws.tabs[0].root.leaves().is_empty(), "and it has a split to stand in");
            for pane in &left {
                assert!(ws.panes.contains_key(pane), "pane {pane} still runs");
            }
        });
    }
}
