//! The Thread while the agent writes, and the way back to the latest pressed in the middle of it. The stand-in of the stream: a Thread of finished turns with a message just sent, and
//! an answer that is written a few words in every third frame (50 ms of the window's clock), read by a person who stands at its end, 40 points above it and 400 above it. The window is
//! drawn by hand one frame at a time, and what each frame says is where the rows stand (`scroll_scan`): a row that is on the screen moves by what the reader moved the list by or by
//! what grew under it, and by nothing else; the decisions of the list (follows its end, the way back is offered) do not change on a tick of the stream; and a press on the way back
//! ends on the end and goes on following it, once, with no frame in which the rows went the wrong way and none in which the end was taken by all that was written meanwhile.
//! The lines of the table go to the file that `CURSIO_SCAN_TSV` names, as the scan's do.

use super::scroll_scan::*;
use super::*;

/// Finished turns before the run: far more rows than the box holds, so that the reader has room to go up.
const TURNS: usize = 24;

/// What the agent says of itself to the window, by hand.
fn hears(cx: &mut TestAppContext, opened: &Opened, told: Vec<Event>) {
    cx.update(|cx| {
        opened.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        opened.view.update(cx, |view, cx| view.sync(cx));
    });
}

/// A Thread with a message just sent from its end and an answer that has begun: the list follows its end, and the agent is at work.
fn start(cx: &mut TestAppContext) -> Opened {
    let scene = Scene { name: "arrow_stream", history: finished(TURNS), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, BIG);
    opened.send(cx, "Please go through the rows of the list, one by one");
    opened.settle(cx, 600);
    hears(cx, &opened, vec![said(format!("Here is what I found in the rows. {}", "word ".repeat(30)), true)]);
    opened.settle(cx, 300);
    opened
}

/// One frame of the screen while the agent writes: in every third frame it says a few words more, then the clocks go on and the window draws.
fn beat(cx: &mut TestAppContext, opened: &Opened, tick: usize, words: usize) -> Snap {
    if tick.is_multiple_of(3) {
        hears(cx, opened, vec![said("word ".repeat(words), false)]);
    }
    opened.frame(cx)
}

/// How the rows moved from each frame to the next: down is positive, which is the reader going up.
fn scrolls(snaps: &[Snap]) -> Vec<f32> {
    snaps.windows(2).map(|pair| pair[0].step_to(&pair[1]).scroll).collect()
}

/// A decision that the list makes, as the window says it.
fn decisions(snap: &Snap) -> String {
    format!("follows {}, scrolled up {}, the way back drawn {}", snap.follows, snap.up, snap.pill)
}

/// Wherever the reader stands, a tick of the stream moves no row by itself and changes none of the list's decisions: where the list does not follow its end the rows stand, where it
/// does they only go up by what was written, and the list follows or does not follow, and offers the way back or does not, in every frame as it did in the first.
#[gpui_kit::test]
fn a_stream_changes_no_decision_and_moves_no_row_wherever_the_reader_stands(cx: &mut TestAppContext) {
    for place in [Start::End, Start::Above(40.0), Start::Above(400.0)] {
        let opened = start(cx);
        opened.put(cx, place);
        let first = opened.draw(cx);
        let mut snaps = vec![first.clone()];
        for tick in 0..42 {
            snaps.push(beat(cx, &opened, tick, 12));
        }
        let moves = scrolls(&snaps);
        record(&format!("stream\t{}\t{}\t{}", place.label(), decisions(&first), moves.iter().map(|by| format!("{by:+.1}")).collect::<Vec<_>>().join(" ")));
        for (frame, snap) in snaps.iter().enumerate() {
            assert_eq!(decisions(snap), decisions(&first), "{}: frame {frame} of the stream decides otherwise than the first did", place.label());
        }
        let strays: Vec<(usize, f32)> = moves
            .iter()
            .enumerate()
            .filter(|(_, by)| if first.follows { **by > 1.0 } else { by.abs() > 1.0 })
            .map(|(frame, by)| (frame + 1, *by))
            .collect();
        assert!(strays.is_empty(), "{}: the rows moved otherwise than by what was written, in the frames {strays:?} (down is positive)", place.label());
    }
}

/// A press on the way back while the answer is written ends on the end and goes on following it: the list follows within a second of the press, in every frame after that, the way back
/// is gone, and no frame took the rows the wrong way on the move.
#[gpui_kit::test]
fn a_press_on_the_way_back_while_the_answer_is_written_ends_on_the_end_and_follows_it(cx: &mut TestAppContext) {
    for above in [40.0, 400.0] {
        let opened = start(cx);
        opened.put(cx, Start::Above(above));
        let before = opened.draw(cx);
        assert!(before.up && before.pill && !before.follows, "{above} points up: {}", decisions(&before));
        opened.press(cx, "chat-latest");
        let mut snaps = vec![before];
        for tick in 0..70 {
            snaps.push(beat(cx, &opened, tick, 16));
        }
        let moves = scrolls(&snaps);
        let landed = snaps.iter().position(|snap| snap.follows);
        record(&format!("press\t{above}\tlanded at frame {landed:?}\t{}", moves.iter().map(|by| format!("{by:+.1}")).collect::<Vec<_>>().join(" ")));
        let landed = landed.unwrap_or_else(|| panic!("{above} points up: the list does not follow its end 70 frames after the press: {}", decisions(snaps.last().expect("frames"))));
        assert!(landed <= 45, "{above} points up: the list follows its end from frame {landed}, which is {} ms after the press", landed * 17);
        assert!(snaps[landed..].iter().all(|snap| snap.follows), "{above} points up: the list let go of its end again after it was put on it");
        let last = snaps.last().expect("frames");
        assert!(!last.up && !last.pill, "{above} points up: a second press is wanted: {}", decisions(last));
        assert!(moves.iter().all(|by| *by <= 1.0), "{above} points up: rows went down in a move to the end: {moves:?}");
    }
}

/// A block of words that is written while the way back glides is taken in by the move: the end that the move goes to is where the end is, and the frame that puts the list on it moves
/// the rows by a few lines at most, where the end that the move began with would have left it short by all of the block.
#[gpui_kit::test]
fn what_is_written_while_the_way_back_glides_is_taken_in_and_no_frame_takes_the_end_by_all_of_it(cx: &mut TestAppContext) {
    let opened = start(cx);
    opened.put(cx, Start::Above(500.0));
    let before = opened.draw(cx);
    assert!(before.up && before.pill && !before.follows, "500 points up: {}", decisions(&before));
    opened.press(cx, "chat-latest");
    let mut snaps = vec![before];
    for tick in 0..45 {
        if tick == 3 {
            hears(cx, &opened, vec![said("word ".repeat(180), false)]);
        }
        snaps.push(opened.frame(cx));
    }
    let moves = scrolls(&snaps);
    let landed = snaps.iter().position(|snap| snap.follows).unwrap_or_else(|| panic!("the list does not follow its end 45 frames after the press: {}", decisions(snaps.last().expect("frames"))));
    let put = moves[landed - 1].abs();
    record(&format!("press_block\t500\tlanded at frame {landed}\tput {put:.1}\t{}", moves.iter().map(|by| format!("{by:+.1}")).collect::<Vec<_>>().join(" ")));
    assert!(put <= 66.0, "the frame that put the list on its end moved the rows by {put} points, which is more than three lines: {moves:?}");
    assert!(snaps[landed..].iter().all(|snap| snap.follows), "the list let go of its end again after it was put on it");
}
