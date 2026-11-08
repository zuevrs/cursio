//! The trail of a cursor that jumped (`cursor_trail`, build186 l3) as a pane's window paints it. The test platform draws no picture, so what is read is what
//! the window was given to draw: the quads that are one cell in size and in the ink of the cursor, which are not where the cursor is. The geometry of a trail
//! is `trail.rs` and is pinned there as data; what is held here is that the window paints it, that it asks for a frame while it fades and for none at rest,
//! and that it is never painted where motion is not wanted.
use super::*;
use crate::cursor_kit::trail;

/// A jump of the cursor that is far in both ways: it was at row 0, column 3 after the three letters, and goes to row 9, column 19 (the program says it
/// one-based).
const JUMPS_FAR: &str = "\x1b[10;20H";
const FAR: (usize, usize) = (9, 19);
const AFTER_ABC: (usize, usize) = (0, 3);

/// Keys of a cursor that leaves a trail when it jumps and does not blink.
fn trailing() -> Keys {
    Keys { trail: true, ..Keys::default() }
}

/// A pane whose cursor leaves a trail: it is on, the window is in front and the pane has the keyboard. The first frame is drawn, so that the cursor has a
/// place that it can jump from.
fn trailing_pane(cx: &mut TestAppContext) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, trailing());
    pane.draw(cx);
    pane
}

/// The cells of the trail that the last frame was given, by place: (row, column, opacity). They are the quads that are one cell in size and in the ink of
/// the cursor, other than the cursor's own cell.
fn lit(pane: &Pane, cx: &mut TestAppContext) -> Vec<(usize, usize, f32)> {
    pane.draw(cx);
    let (cursor_x, cursor_y, w, h) = pane.cell(cx);
    let (origin_x, origin_y) = cx.update(|cx| {
        let geometry = pane.view.read(cx).geometry;
        (f32::from(geometry.bounds.origin.x), f32::from(geometry.bounds.origin.y))
    });
    let ink = pane.accent();
    let mut found = cx
        .update_window(pane.handle, |_, window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .iter()
                .filter_map(|quad| {
                    let fill = quad.background.as_solid()?;
                    let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                    let (quad_w, quad_h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                    let of_the_cursor = (fill.h, fill.s, fill.l) == (ink.h, ink.s, ink.l) && near(quad_w, w) && near(quad_h, h);
                    let at_the_cursor = near(x, cursor_x) && near(y, cursor_y);
                    if !of_the_cursor || at_the_cursor {
                        return None;
                    }
                    Some((((y - origin_y) / h).round() as usize, ((x - origin_x) / w).round() as usize, fill.a))
                })
                .collect::<Vec<_>>()
        })
        .expect("the window is open");
    found.sort_by_key(|cell| (cell.0, cell.1));
    found
}

/// The places of a trail, in the order that `lit` lists them.
fn places(cells: &[trail::Cell]) -> Vec<(usize, usize)> {
    let mut places: Vec<(usize, usize)> = cells.iter().map(|cell| (cell.row, cell.column)).collect();
    places.sort_unstable();
    places
}

/// Time goes by in steps of a millisecond for `span`, and a frame is drawn in each step in which a task of the cursor woke to ask for one. What comes back
/// is the time of each of those frames since the start.
fn frames_asked_in(cx: &mut TestAppContext, pane: &Pane, span: Duration) -> Vec<Duration> {
    let mut at = Duration::ZERO;
    let mut frames = Vec::new();
    while at < span {
        let before = pane.wakes(cx);
        pass(cx, ms(1));
        at += ms(1);
        if pane.wakes(cx) != before {
            frames.push(at);
            pane.draw(cx);
        }
    }
    frames
}

#[gpui_kit::test]
fn a_cursor_that_jumps_leaves_the_cells_it_crossed_each_at_its_strength_and_the_cell_beside_it_is_the_strongest(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    assert!(lit(&pane, cx).is_empty(), "the cursor has not moved: no trail");
    pane.feed(cx, JUMPS_FAR);
    let told = lit(&pane, cx);
    let wanted = trail::cells(AFTER_ABC, FAR);
    assert_eq!(wanted.len(), 16, "the longer way of the jump is 16 cells and the cell the cursor stands on is not one of them");
    assert_eq!(told.iter().map(|(row, column, _)| (*row, *column)).collect::<Vec<_>>(), places(&wanted), "the cells of the straight line, from where it was");
    for cell in &wanted {
        let alpha = told.iter().find(|(row, column, _)| (*row, *column) == (cell.row, cell.column)).expect("a cell of the trail").2;
        assert!((alpha - trail::STRENGTH * cell.weight).abs() < 1e-3, "{cell:?}: the first frame gives it {alpha}, its weight says {}", trail::STRENGTH * cell.weight);
    }
    let strongest = told.iter().map(|(_, _, alpha)| *alpha).fold(0.0, f32::max);
    assert!(strongest <= trail::STRENGTH + 1e-3 && strongest > 0.3, "the strongest is the cell beside the cursor, at its 35 in 100 and never more: {strongest}");
    let last = wanted.last().expect("a cell");
    assert!(told.iter().any(|(row, column, alpha)| (*row, *column) == (last.row, last.column) && (alpha - strongest).abs() < 1e-3), "and it is the one beside the cursor");
}

#[gpui_kit::test]
fn the_trail_fades_over_160_ms_with_a_frame_at_each_step_and_none_after_the_last(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    pane.feed(cx, JUMPS_FAR);
    assert_eq!(lit(&pane, cx).len(), 16);
    assert!(pane.asleep(cx), "a task is asleep until the first step of the fade");
    let before = pane.wakes(cx);
    let wanted = trail::cells(AFTER_ABC, FAR);
    let mut last: Option<Vec<(usize, usize, f32)>> = None;
    let mut told = Vec::new();
    for step in 1..=10u64 {
        pass(cx, ms(16));
        let now = lit(&pane, cx);
        told.push((step * 16, now.len()));
        if step < 10 {
            for (row, column, alpha) in &now {
                let cell = wanted.iter().find(|cell| (cell.row, cell.column) == (*row, *column)).expect("a cell of the trail");
                let due = trail::alpha(cell.weight, ms(step * 16));
                assert!((alpha - due).abs() < 1e-3, "{step} steps: {row},{column} is given {alpha}, the fade says {due}");
            }
            if let Some(earlier) = &last {
                let (was, is): (f32, f32) = (earlier.iter().map(|cell| cell.2).sum(), now.iter().map(|cell| cell.2).sum());
                assert!(is < was, "{step} steps: the trail is fainter than a step before: {is} against {was}");
            }
            last = Some(now);
        }
    }
    assert_eq!(told.iter().map(|(_, count)| *count).collect::<Vec<_>>(), [16, 16, 16, 16, 16, 16, 16, 16, 16, 0], "nine frames with the trail, and at 160 ms it is gone: {told:?}");
    assert_eq!(pane.wakes(cx) - before, 10, "a frame at each step of 16 ms and the last at the end, ten in all");
    assert!(!pane.asleep(cx), "the fade is over and no task sleeps");
}

#[gpui_kit::test]
fn a_pane_at_rest_asks_for_no_frame_before_the_jump_and_none_after_the_trail_is_gone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    let before = pane.wakes(cx);
    for _ in 0..300 {
        pass(cx, ms(10));
    }
    assert_eq!(pane.wakes(cx), before, "nothing asked for a frame in three seconds");
    assert!(!pane.asleep(cx), "and no task sleeps");
    pane.feed(cx, JUMPS_FAR);
    lit(&pane, cx);
    let asked = frames_asked_in(cx, &pane, ms(3_000));
    assert_eq!(asked, (1..=10).map(|step| ms(step * 16)).collect::<Vec<_>>(), "the ten steps of the fade, and nothing in the rest of three seconds");
    assert!(!pane.asleep(cx), "no task sleeps once the trail is gone");
    assert!(lit(&pane, cx).is_empty());
}

#[gpui_kit::test]
fn a_walk_along_the_row_leaves_no_trail_and_the_fourth_cell_is_a_jump(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    // Typing a letter, Backspace and the arrows: one cell, and up to three.
    for (what, moves) in [("a letter", "d"), ("a backspace", "\x08"), ("three cells to the right", "\x1b[3C"), ("three cells to the left", "\x1b[3D")] {
        pane.feed(cx, moves);
        assert!(lit(&pane, cx).is_empty(), "{what}: the cursor walked");
        assert!(!pane.asleep(cx), "{what}: and nothing asks for a frame");
    }
    // The cursor is at row 0, column 3 again; four cells along its own row is a jump.
    pane.feed(cx, "\x1b[4C");
    let told = lit(&pane, cx);
    assert_eq!(told.iter().map(|(row, column, _)| (*row, *column)).collect::<Vec<_>>(), [(0, 3), (0, 4), (0, 5), (0, 6)], "from the fourth cell: the four cells it crossed");
    assert!(pane.asleep(cx));
}

#[gpui_kit::test]
fn another_row_is_a_jump_even_by_one_cell_of_column(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    // The Enter of a prompt: the cursor goes down a row and back to the first column.
    pane.feed(cx, "\r\n");
    let told = lit(&pane, cx);
    assert_eq!(told.iter().map(|(row, column, _)| (*row, *column)).collect::<Vec<_>>(), places(&trail::cells(AFTER_ABC, (1, 0))), "the cells between the end of the line and the next");
    assert!(!told.is_empty());
    // And straight down a row at the same column.
    for _ in 0..12 {
        pass(cx, ms(16));
        lit(&pane, cx);
    }
    assert!(lit(&pane, cx).is_empty(), "that trail is gone");
    pane.feed(cx, "\x1b[1B");
    let told = lit(&pane, cx);
    assert_eq!(told.iter().map(|(row, column, _)| (*row, *column)).collect::<Vec<_>>(), [(1, 0)], "one row down: the place the cursor left");
}

#[gpui_kit::test]
fn the_setting_is_off_until_it_is_turned_on_and_a_jump_leaves_nothing_then(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    assert!(!Keys::default().trail, "off by default");
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys::default());
    pane.draw(cx);
    pane.feed(cx, JUMPS_FAR);
    assert!(lit(&pane, cx).is_empty(), "off: a jump leaves nothing");
    let before = pane.wakes(cx);
    for _ in 0..100 {
        pass(cx, ms(10));
    }
    assert_eq!(pane.wakes(cx), before, "and asks for no frame");
    assert!(!pane.asleep(cx));
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_a_jump_leaves_no_trail_and_nothing_asks_for_a_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    without_motion(cx, |cx| {
        let pane = trailing_pane(cx);
        pane.feed(cx, JUMPS_FAR);
        assert!(lit(&pane, cx).is_empty(), "the system asked for less motion: no trail is drawn");
        let before = pane.wakes(cx);
        for _ in 0..100 {
            pass(cx, ms(10));
        }
        assert_eq!(pane.wakes(cx), before, "and nothing asked for a frame in a second");
        assert!(!pane.asleep(cx), "no task sleeps");
    });
}

#[gpui_kit::test]
fn a_pane_without_the_keyboard_a_window_that_is_not_in_front_and_a_hidden_cursor_leave_no_trail(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let cases: [(&str, bool, bool, &str); 3] = [
        ("the pane has not the keyboard", false, true, ""),
        ("the window is not in front", true, false, ""),
        ("the program hid the cursor", true, true, HIDES),
    ];
    for (what, keyboard, front, printed) in cases {
        let pane = Pane::open(cx);
        pane.window_in_front(front);
        pane.keys(cx, trailing());
        pane.give_the_keyboard(cx, keyboard);
        pane.draw(cx);
        pane.feed(cx, printed);
        pane.feed(cx, JUMPS_FAR);
        assert!(lit(&pane, cx).is_empty(), "{what}: no trail");
        assert!(!pane.asleep(cx), "{what}: no task sleeps");
    }
    // A cursor that comes back into view has not jumped: the program shows it again at the place it is, and no trail runs from the old one.
    let pane = trailing_pane(cx);
    pane.feed(cx, HIDES);
    pane.draw(cx);
    pane.feed(cx, JUMPS_FAR);
    pane.feed(cx, "\x1b[?25h");
    assert!(lit(&pane, cx).is_empty(), "a cursor that was not drawn has no place to jump from");
}

#[gpui_kit::test]
fn a_new_jump_begins_the_trail_again_and_never_adds_to_the_one_that_is_fading(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    pane.feed(cx, JUMPS_FAR);
    lit(&pane, cx);
    for _ in 0..4 {
        pass(cx, ms(16));
        lit(&pane, cx);
    }
    assert!(!lit(&pane, cx).is_empty(), "64 ms into the first trail it is still there");
    // The cursor goes back where it came from: the new trail is the way back, at full strength, and the old one is not seen.
    pane.feed(cx, "\x1b[1;4H");
    let told = lit(&pane, cx);
    let wanted = trail::cells(FAR, AFTER_ABC);
    assert_eq!(told.iter().map(|(row, column, _)| (*row, *column)).collect::<Vec<_>>(), places(&wanted), "only the new trail: the cells of the way back");
    let strongest = told.iter().map(|(_, _, alpha)| *alpha).fold(0.0, f32::max);
    assert!((strongest - trail::STRENGTH).abs() < 1e-3, "at full strength again: {strongest}");
    // It is gone 160 ms after the second jump, not the first.
    for _ in 0..9 {
        pass(cx, ms(16));
        lit(&pane, cx);
    }
    assert!(!lit(&pane, cx).is_empty(), "144 ms after the second jump it is still there");
    pass(cx, ms(16));
    assert!(lit(&pane, cx).is_empty(), "and at 160 ms it is gone");
    assert!(!pane.asleep(cx));
}

#[gpui_kit::test]
fn the_setting_turned_off_while_a_trail_fades_takes_it_away_at_the_next_frame_and_calls_the_task_off(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = trailing_pane(cx);
    pane.feed(cx, JUMPS_FAR);
    assert!(!lit(&pane, cx).is_empty());
    assert!(pane.asleep(cx));
    pane.keys(cx, Keys::default());
    assert!(lit(&pane, cx).is_empty(), "off: the trail is gone in the first frame after it");
    assert!(!pane.asleep(cx), "and the task is called off");
}

#[gpui_kit::test]
fn a_trail_and_a_blink_ask_for_their_own_frames_and_the_trail_moves_no_timer_of_the_blink(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys { blink: CursorBlink::On, fade: false, trail: true, ..Keys::default() });
    pane.draw(cx);
    pane.feed(cx, JUMPS_FAR);
    lit(&pane, cx);
    let asked = frames_asked_in(cx, &pane, ms(1_100));
    let mut expected: Vec<Duration> = (1..=10).map(|step| ms(step * 16)).collect();
    expected.push(ms(1_060));
    assert_eq!(asked, expected, "the ten steps of the trail, then the blink's edge at the end of its first period, counted from the jump (the move made the cursor solid)");
}
