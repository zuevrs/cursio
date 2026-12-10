//! The card that sticks to the top of the Thread comes and goes while a reader walks through it, and no row moves for it: in Cursor the message is a row that sticks in its own
//! place, and here it is a card over the list (`cursor::sticky_card`) that is no row of it (`sticky_rows.rs`), so a frame in which it comes or goes must move the rows by what the hand
//! moved them by and by nothing else. The walk goes from the end of eight long turns to the top of the first and back, a pad's step of the same size in every frame, and in every
//! frame whose readout can be believed (`Step::reliable`) the rows went by the step and no row of the list went another way.

use super::prompt_walk::long_turns;
use super::scroll_scan::*;
use super::*;

/// How far a pad takes the reader in a frame.
const STEP: f32 = 24.0;

#[gpui_kit::test]
fn the_card_that_sticks_comes_and_goes_while_a_reader_walks_the_whole_thread_and_no_row_moves_for_it(cx: &mut TestAppContext) {
    let scene = Scene { name: "sticky_walk", history: long_turns(8), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, (840.0, 560.0));
    opened.put(cx, Start::End);
    let mut faults: Vec<String> = Vec::new();
    let (mut flips, mut believed) = (0, 0);
    let mut gone = [0.0_f32; 2];
    for (leg, way) in [1.0_f32, -1.0].into_iter().enumerate() {
        // The reader is at rest where the last leg left him (the end of the Thread has a bounce of its own to settle).
        let mut last = opened.settle(cx, 600);
        let (mut leg_faults, mut last_moved): (Vec<(usize, String)>, usize) = (Vec::new(), 0);
        for k in 0..800 {
            opened.wheel(cx, Wheel::Pixels(STEP * way));
            let now = opened.frame(cx);
            let step = last.step_to(&now);
            // The list has no more to give on this leg: the top of the Thread going up, and its end coming down.
            if step.scroll.abs() < 1.0 {
                break;
            }
            last_moved = k;
            gone[leg] += step.scroll.abs();
            if step.reliable {
                believed += 1;
                if (step.scroll - STEP * way).abs() > 1.0 || step.strays > 0 {
                    leg_faults.push((k, format!("leg {leg}, frame {k}: the rows went {:.1} for a hand of {:.1}, with {} strays; the card was {:?} and is {:?}", step.scroll, STEP * way, step.strays, last.sticky, now.sticky)));
                }
            }
            if last.sticky.is_some() != now.sticky.is_some() {
                flips += 1;
            }
            last = now;
        }
        // The last frames of a leg come to the end of the Thread, where the list gives the end back to a hand that is within `RETAKE` of it and has no more rows to give: they say nothing of the card.
        faults.extend(leg_faults.into_iter().filter(|(k, _)| k + 4 < last_moved).map(|(_, text)| text));
    }
    assert!(gone[0] > 3000.0 && gone[1] > 3000.0, "the walk went through the Thread both ways: {gone:?} points");
    assert!(flips >= 2 && believed >= 100, "the card came and went along the way ({flips} times), in frames that can be read ({believed})");
    assert!(faults.is_empty(), "{} frames moved the rows by more or less than the hand, the first ones:\n{}", faults.len(), faults.iter().take(8).cloned().collect::<Vec<_>>().join("\n"));
}
