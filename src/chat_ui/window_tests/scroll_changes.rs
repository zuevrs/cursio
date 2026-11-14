//! What the list does when something changes under a reader who does not move (`fix162_thread_scroll_jumps`, t3): the turn that is at work ends while
//! he is up, or at the end. The hand gives nothing in these runs, so no row may move by more than a point in a frame that has no ease of its own
//! (the room that goes when a turn is over eases out over `Tempo::LEAVE`, a run of frames, and is the one move the Thread allows itself here).
//! Each run is one line of the table of `scroll_scan` (`button` rows, the same columns as the buttons of `scroll_buttons`).
//!
//! Each run is a test of its own and holds the lock of the window tests once. They were one test that went through nine windows (b1501): the window tests of a process take
//! the lock one after another, a test that takes it in nine pieces waits for the whole queue nine times, and the gate, which deals its shards by how long a test keeps the
//! lock, charged it only its last piece. It takes 7 s alone and did not end in 120 s at a load of 43. Nine tests of the same runs cost the same alone, and each waits once.

use super::follow_and_line::hear;
use super::scroll_buttons::Move;
use super::scroll_scan::*;
use super::*;

/// One run: the window of `scene` at `pane`, the reader at `start`, the turn that is at work ends, and the rows are read.
fn the_turn_ends(cx: &mut TestAppContext, scene: &str, pane: (f32, f32), start: Start) {
    let opened = scene_named(scene).open(cx, pane);
    opened.put(cx, start);
    let scan = opened.scan_of(cx, |opened, cx| {
        let _ = hear(cx, opened.handle, &opened.terminal, &opened.view, vec![done()]);
    });
    let moved = Move::of(&scan);
    record(&moved.line(&format!("the turn ends, reader at {}", start.label()), scene, pane, &scan));
    // A reader who is up keeps every row where it is. A reader at the end sees the room go in ONE run of frames (the thought of
    // `tools_thought` shuts as well, which is what the Thread shows and is not the list's: it is told in the table and not held here).
    let fault = match start {
        Start::Above(_) if !moved.runs.is_empty() => Some(format!("the rows went {:+.1} in runs {:?}", moved.total(), moved.runs)),
        Start::End if scene == "at_work" && (moved.runs.len() != 1 || moved.bounces()) => Some(format!("the room went in runs {:?}", moved.runs)),
        _ => None,
    };
    if let Some(fault) = fault {
        panic!("the turn that ends moved rows it should not: {scene} {}x{}, reader at {}: {fault}", pane.0, pane.1, start.label());
    }
}

/// A test for each run of the table: its name, the scene, the pane and where the reader is.
macro_rules! each_run {
    ($($name:ident: $scene:literal, $pane:expr, $start:expr;)+) => {
        $(
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                the_turn_ends(cx, $scene, $pane, $start);
            }
        )+
    };
}

each_run! {
    the_turn_that_ends_at_work_in_a_big_pane_has_the_room_of_a_reader_at_the_end_go_in_one_run: "at_work", BIG, Start::End;
    the_turn_that_ends_at_work_in_a_big_pane_moves_no_row_under_a_reader_60_points_up: "at_work", BIG, Start::Above(60.0);
    the_turn_that_ends_at_work_in_a_big_pane_moves_no_row_under_a_reader_300_points_up: "at_work", BIG, Start::Above(300.0);
    the_turn_that_ends_at_work_in_a_small_pane_has_the_room_of_a_reader_at_the_end_go_in_one_run: "at_work", SMALL, Start::End;
    the_turn_that_ends_at_work_in_a_small_pane_moves_no_row_under_a_reader_60_points_up: "at_work", SMALL, Start::Above(60.0);
    the_turn_that_ends_at_work_in_a_small_pane_moves_no_row_under_a_reader_300_points_up: "at_work", SMALL, Start::Above(300.0);
    the_turn_that_ends_with_a_thought_in_a_big_pane_is_told_in_the_table_for_a_reader_at_the_end: "tools_thought", BIG, Start::End;
    the_turn_that_ends_with_a_thought_in_a_big_pane_moves_no_row_under_a_reader_60_points_up: "tools_thought", BIG, Start::Above(60.0);
    the_turn_that_ends_with_a_thought_in_a_big_pane_moves_no_row_under_a_reader_300_points_up: "tools_thought", BIG, Start::Above(300.0);
}
