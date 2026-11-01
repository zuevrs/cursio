//! What the list does when something changes under a reader who does not move (`fix162_thread_scroll_jumps`, t3): the turn that is at work ends while
//! he is up, or at the end. The hand gives nothing in these runs, so no row may move by more than a point in a frame that has no ease of its own
//! (the room that goes when a turn is over eases out over `Tempo::LEAVE`, a run of frames, and is the one move the Thread allows itself here).
//! Each run is one line of the table of `scroll_scan` (`button` rows, the same columns as the buttons of `scroll_buttons`).

use super::follow_and_line::hear;
use super::scroll_buttons::Move;
use super::scroll_scan::*;
use super::*;

#[gpui_kit::test]
fn the_turn_that_ends_moves_no_row_under_a_reader_who_is_up_and_the_room_goes_in_one_run(cx: &mut TestAppContext) {
    let mut faults: Vec<String> = Vec::new();
    for (scene, pane) in [("at_work", BIG), ("at_work", SMALL), ("tools_thought", BIG)] {
        for start in [Start::End, Start::Above(60.0), Start::Above(300.0)] {
            // One window at a time: a window holds the lock of the process until it is dropped.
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
                faults.push(format!("{scene} {}x{}, reader at {}: {fault}", pane.0, pane.1, start.label()));
            }
        }
    }
    assert!(faults.is_empty(), "the turn that ends moved rows it should not:\n{}", faults.join("\n"));
}
