//! The glide of a cursor (`cursor_glide`) as a pane's window paints it. The test platform draws no picture, so what is read is what the window was given to draw: the quad that is one
//! cell in size and in the ink of the cursor, and where it lies between the two cells that the cursor went from and to. Where it lies is held to the arithmetic of the flight
//! (`glide.rs`, pinned as data in `glide_tests.rs`), and not to numbers of its own: what is held here is that the window paints the cursor where the arithmetic says, that it asks for a
//! frame while the flight is on its way and for none at rest, and that nothing glides where it must not.
use super::*;
use crate::cursor_kit::glide;
use std::time::Instant;

/// A jump of the cursor that is far in both ways: from row 0, column 3 after the three letters to row 9, column 19 (the program says it one-based).
const JUMPS_FAR: &str = "\x1b[10;20H";
const AFTER_ABC: (usize, usize) = (0, 3);

/// Keys of a cursor that glides and does not blink.
fn gliding() -> Keys {
    Keys { glide: true, ..Keys::default() }
}

/// A pane whose cursor glides: it is on, the window is in front and the pane has the keyboard. The first frame is drawn, so that the cursor has a place that it can go from.
fn gliding_pane(cx: &mut TestAppContext) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, gliding());
    pane.draw(cx);
    pane
}

/// The quads of the last frame that are one cell in size and in the ink of the cursor, as (row, column, opacity): the places in cells from the top left of the grid, whole numbers where
/// a quad lies on a cell and fractions where it is between two. The cursor's block is the one that is all there (opacity one), the cells of a trail are fainter.
fn inked(pane: &Pane, cx: &mut TestAppContext) -> Vec<(f32, f32, f32)> {
    pane.draw(cx);
    let (origin_x, origin_y, w, h) = cx.update(|cx| {
        let geometry = pane.view.read(cx).geometry;
        (f32::from(geometry.bounds.origin.x), f32::from(geometry.bounds.origin.y), f32::from(geometry.cell.width), f32::from(geometry.cell.height))
    });
    let ink = pane.accent();
    cx.update_window(pane.handle, |_, window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
                let (quad_w, quad_h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                let of_the_cursor = (fill.h, fill.s, fill.l) == (ink.h, ink.s, ink.l) && near(quad_w, w) && near(quad_h, h);
                of_the_cursor.then_some(((y - origin_y) / h, (x - origin_x) / w, fill.a))
            })
            .collect()
    })
    .expect("the window is open")
}

/// Where the last frame painted the cursor's block, as (row, column) in cells; none where no block was painted.
fn block_at(pane: &Pane, cx: &mut TestAppContext) -> Option<(f32, f32)> {
    let whole: Vec<_> = inked(pane, cx).into_iter().filter(|quad| quad.2 > 0.99).collect();
    assert!(whole.len() <= 1, "one block is painted at most: {whole:?}");
    whole.first().map(|quad| (quad.0, quad.1))
}

/// The cells of a trail that the last frame painted: the quads in the ink that are fainter than the block.
fn trail_cells(pane: &Pane, cx: &mut TestAppContext) -> usize {
    inked(pane, cx).into_iter().filter(|quad| quad.2 <= 0.99).count()
}

fn is_at(block: Option<(f32, f32)>, cell: (usize, usize)) -> bool {
    block.is_some_and(|(row, column)| near(row, cell.0 as f32) && near(column, cell.1 as f32))
}

/// How far one device pixel is along a row and along a column, in cells: the window paints a quad on whole pixels, so the block it paints may lie that far from the place that the arithmetic gives.
fn one_pixel(pane: &Pane, cx: &mut TestAppContext) -> (f32, f32) {
    cx.update_window(pane.handle, |_, window, cx| {
        let geometry = pane.view.read(cx).geometry;
        let scale = window.scale_factor();
        (1.0 / (f32::from(geometry.cell.height) * scale), 1.0 / (f32::from(geometry.cell.width) * scale))
    })
    .expect("the window is open")
}

/// Time goes by in steps of a millisecond until the flight from `from` to `to`, which began in the frame that was drawn last, has run its time and a little longer. A frame is drawn in each
/// step in which a task of the cursor woke to ask for one, and its block must lie where the arithmetic of the flight says it does. What comes back is the time of each of those
/// frames since the flight began.
fn fly(cx: &mut TestAppContext, pane: &Pane, from: (usize, usize), to: (usize, usize)) -> Vec<Duration> {
    let began = Instant::now();
    let flight = glide::Flight::begin(glide::Spot::of(from), to, began);
    let (tall, wide) = one_pixel(pane, cx);
    let mut at = Duration::ZERO;
    let mut frames = Vec::new();
    while at < flight.time() + ms(20) {
        let before = pane.wakes(cx);
        pass(cx, ms(1));
        at += ms(1);
        if pane.wakes(cx) != before {
            frames.push(at);
            let want = flight.at(began + at);
            let got = block_at(pane, cx).expect("the block is painted");
            assert!(
                (got.0 - want.row).abs() <= tall && (got.1 - want.column).abs() <= wide,
                "{from:?} to {to:?}, {at:?}: the block is at {got:?} and the arithmetic says {want:?}, to within a pixel of {tall} by {wide}"
            );
        }
    }
    frames
}

#[gpui_kit::test]
fn a_letter_typed_makes_the_cursor_glide_to_the_next_cell_a_frame_at_each_step_and_ends_on_the_cell(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    assert!(is_at(block_at(&pane, cx), AFTER_ABC), "at rest it is on its cell");
    pane.feed(cx, "d");
    assert!(is_at(block_at(&pane, cx), AFTER_ABC), "in the frame that sees the move it is where it was: the flight begins there");
    let frames = fly(cx, &pane, AFTER_ABC, (0, 4));
    assert_eq!(frames, [16, 32, 48, 50].map(ms), "a frame at each step of the flight, and the last at its end");
    assert!(is_at(block_at(&pane, cx), (0, 4)), "it ends exactly on the cell");
    assert!(!pane.asleep(cx), "and nothing is asleep for it");
    let before = pane.wakes(cx);
    assert!(frames_asked_in(cx, &pane, ms(3_000)).is_empty() && pane.wakes(cx) == before, "a flight that is over asks for nothing");
}

/// Time goes by in steps of a millisecond for `span`, and what comes back is the time of each step in which a task of the cursor woke to ask for a frame.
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
fn a_pane_at_rest_asks_for_no_frame_with_the_glide_on_and_holds_no_timer(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    let before = pane.wakes(cx);
    assert!(frames_asked_in(cx, &pane, ms(5_000)).is_empty(), "five seconds of nothing ask for nothing");
    assert_eq!(pane.wakes(cx), before);
    assert!(!pane.asleep(cx), "and no task is asleep for the cursor");
    // Not even after the cursor has moved and come to rest again.
    pane.feed(cx, "d");
    pane.draw(cx);
    fly(cx, &pane, AFTER_ABC, (0, 4));
    let after = pane.wakes(cx);
    assert!(frames_asked_in(cx, &pane, ms(5_000)).is_empty() && pane.wakes(cx) == after && !pane.asleep(cx));
}

#[gpui_kit::test]
fn a_new_letter_while_the_cursor_is_on_its_way_begins_from_where_it_is_and_nothing_is_queued(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.feed(cx, "d");
    pane.draw(cx);
    // Twenty milliseconds on its way to the fifth cell, a letter comes: the cursor is to go to the sixth.
    pass(cx, ms(20));
    let here = block_at(&pane, cx).expect("the block is painted");
    assert!(here.1 > 3.0 && here.1 < 4.0 && near(here.0, 0.0), "on its way: {here:?}");
    pane.feed(cx, "e");
    let there = block_at(&pane, cx).expect("the block is painted");
    assert!(near(there.0, here.0) && near(there.1, here.1), "the frame that sees the new letter has the block where it was seen the frame before, and does not jump: {here:?} then {there:?}");
    // From there it goes to the sixth cell and ends there: the fifth is not finished first. It never goes back, whatever it was at.
    let mut before = there.1;
    let mut asked = 0;
    for _ in 0..200 {
        let woke = pane.wakes(cx);
        pass(cx, ms(1));
        if pane.wakes(cx) != woke {
            asked += 1;
            let now = block_at(&pane, cx).expect("the block is painted").1;
            assert!(now >= before - 1e-4 && now <= 5.0 + 1e-4, "it goes the one way, to the sixth cell and no farther: {before} then {now}");
            before = now;
        }
    }
    assert!(asked > 0 && is_at(block_at(&pane, cx), (0, 5)), "and it ends on the sixth cell: {before}");
}

#[gpui_kit::test]
fn a_newline_glides_along_the_line_and_down_to_the_next_row(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.feed(cx, "\r\n");
    assert!(is_at(block_at(&pane, cx), AFTER_ABC), "the flight begins where the cursor was");
    let frames = fly(cx, &pane, AFTER_ABC, (1, 0));
    assert!(frames.len() >= 3, "a move of more than a cell takes more than a frame: {frames:?}");
    assert!(is_at(block_at(&pane, cx), (1, 0)), "and it ends on the first cell of the next row");
}

#[gpui_kit::test]
fn a_newline_after_a_long_line_is_a_jump_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    // Twelve letters more: one flight along the row, which is let to end.
    pane.feed(cx, "defghijklmno");
    pane.draw(cx);
    frames_asked_in(cx, &pane, ms(500));
    pane.feed(cx, "\r\n");
    assert!(is_at(block_at(&pane, cx), (1, 0)), "on the first cell of the next row in the frame that sees the move: no block is swept back across the line");
    assert!(!pane.asleep(cx), "no task is asleep for it");
    assert!(frames_asked_in(cx, &pane, ms(500)).is_empty(), "and no frame is asked for");
}

#[gpui_kit::test]
fn a_jump_of_many_rows_shows_no_glide_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.feed(cx, JUMPS_FAR);
    assert!(is_at(block_at(&pane, cx), (9, 19)), "the block is on its cell in the frame that sees the jump");
    assert!(!pane.asleep(cx), "no task is asleep for it");
    assert!(frames_asked_in(cx, &pane, ms(500)).is_empty(), "and no frame is asked for");
}

#[gpui_kit::test]
fn a_move_that_the_glide_shows_leaves_no_trail_and_a_jump_that_it_does_not_show_leaves_one_as_before(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys { trail: true, glide: true, ..Keys::default() });
    pane.draw(cx);
    pane.feed(cx, "\r\n");
    pane.draw(cx);
    assert_eq!(trail_cells(&pane, cx), 0, "the cursor's way is the glide; the trail would draw it a second time");
    fly(cx, &pane, AFTER_ABC, (1, 0));
    assert_eq!(trail_cells(&pane, cx), 0);
    pane.feed(cx, JUMPS_FAR);
    pane.draw(cx);
    assert!(trail_cells(&pane, cx) > 0, "a jump that the glide does not show leaves its trail, as it did");
}

#[gpui_kit::test]
fn with_the_key_off_a_move_is_a_jump_as_it_always_was(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.draw(cx);
    pane.feed(cx, "d");
    assert!(is_at(block_at(&pane, cx), (0, 4)), "on the next cell in the frame that sees the move");
    assert!(!pane.asleep(cx));
    assert!(frames_asked_in(cx, &pane, ms(500)).is_empty());
}

#[gpui_kit::test]
fn the_key_turned_off_while_the_cursor_is_on_its_way_puts_it_on_its_cell_at_the_next_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.feed(cx, "d");
    pane.draw(cx);
    pass(cx, ms(16));
    let on_its_way = block_at(&pane, cx).expect("the block is painted");
    assert!(on_its_way.1 > 3.0 && on_its_way.1 < 4.0, "{on_its_way:?}");
    pane.keys(cx, Keys::default());
    assert!(is_at(block_at(&pane, cx), (0, 4)), "on its cell, at once");
    assert!(!pane.asleep(cx), "and with nothing asleep for it");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_cursor_is_on_its_cell_in_the_frame_that_sees_the_move(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    without_motion(cx, |cx| {
        pane.feed(cx, "d");
        assert!(is_at(block_at(&pane, cx), (0, 4)), "the system asked for less motion");
        assert!(!pane.asleep(cx));
    });
}

#[gpui_kit::test]
fn a_programs_own_screen_shows_no_glide_and_the_screen_it_leaves_shows_none_in_its_first_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.feed(cx, "\x1b[?1049h");
    pane.draw(cx);
    pane.feed(cx, "xyz");
    assert!(is_at(block_at(&pane, cx), (0, 6)), "an editor's cursor is where the program put it, in the frame that sees it");
    assert!(!pane.asleep(cx), "no flight on a screen that the program draws all of");
    pane.feed(cx, "\x1b[?1049l");
    assert!(is_at(block_at(&pane, cx), AFTER_ABC), "back on the ordinary screen, the cursor is where it was, with no flight from the program's screen");
    assert!(!pane.asleep(cx));
    pane.feed(cx, "d");
    pane.draw(cx);
    assert!(pane.asleep(cx), "the first move on the ordinary screen glides again");
}

#[gpui_kit::test]
fn a_cursor_that_is_outlined_or_hidden_shows_no_glide(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // The pane has not the keyboard: the outline stands still on its cell.
    let pane = gliding_pane(cx);
    pane.give_the_keyboard(cx, false);
    pane.feed(cx, "d");
    let outline = pane.cursor_quads(cx);
    assert_eq!(outline.len(), 1, "an outline is drawn: {outline:?}");
    assert!(!pane.asleep(cx), "an outline asks for nothing");
    // A program hides the cursor while it is on its way: nothing is drawn, and it does not come back flying.
    pane.give_the_keyboard(cx, true);
    pane.feed(cx, "e");
    pane.draw(cx);
    assert!(pane.asleep(cx), "on its way");
    pane.feed(cx, HIDES);
    assert!(block_at(&pane, cx).is_none(), "a cursor that the program hid is not drawn");
    assert!(!pane.asleep(cx), "and its flight is called off");
}

#[gpui_kit::test]
fn a_window_that_is_away_shows_no_glide(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    pane.window_in_front(false);
    pane.feed(cx, "d");
    assert!(is_at(block_at(&pane, cx), (0, 4)), "the cursor is on its cell in the frame that sees the move");
    assert!(!pane.asleep(cx));
}

#[gpui_kit::test]
fn the_cursor_is_solid_while_it_is_on_its_way_where_it_blinks(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys { blink: CursorBlink::On, fade: false, glide: true, ..Keys::default() });
    pane.draw(cx);
    // The blink has gone dark by a second; a move makes the cursor solid for another period, and the flight is painted whole.
    pass(cx, ms(1_100));
    assert!(block_at(&pane, cx).is_none(), "the cursor is dark");
    pane.feed(cx, "d");
    pane.draw(cx);
    pass(cx, ms(16));
    let block = block_at(&pane, cx).expect("the block is painted while it is on its way");
    assert!(block.1 > 3.0 && block.1 < 4.0, "{block:?}");
}

#[gpui_kit::test]
fn the_frames_a_flight_costs_are_one_a_step_while_it_is_on_its_way_and_none_at_rest(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = gliding_pane(cx);
    // A second at rest.
    let before = pane.wakes(cx);
    let at_rest = frames_asked_in(cx, &pane, ms(1_000)).len();
    assert_eq!((at_rest, pane.wakes(cx) - before), (0, 0), "no frame at rest");
    // One letter: the flight asks for a frame at each step of 16 ms and one at its end.
    pane.feed(cx, "d");
    pane.draw(cx);
    let one_letter = frames_asked_in(cx, &pane, ms(1_000)).len();
    // A second of typing at twenty-five letters a second: a letter every 40 ms, each one a new flight from where the cursor is.
    let before = pane.wakes(cx);
    let mut typing = 0;
    for step in 0..1_000u64 {
        if step % 40 == 0 {
            pane.feed(cx, "x");
            pane.draw(cx);
        }
        let woke = pane.wakes(cx);
        pass(cx, ms(1));
        if pane.wakes(cx) != woke {
            typing += 1;
            pane.draw(cx);
        }
    }
    assert_eq!(typing, pane.wakes(cx) - before);
    assert!(typing <= 63, "no more than a frame every 16 ms in a second: {typing}");
    let rest = frames_asked_in(cx, &pane, ms(1_000)).len();
    assert!(rest <= 4, "the last flight ends in its own few frames, and then nothing: {rest}");
    eprintln!("glide frame cost: {at_rest} frames in a second at rest; {one_letter} for one letter (a flight of one cell); {typing} in a second of typing 25 letters; {rest} in the second after");
}
