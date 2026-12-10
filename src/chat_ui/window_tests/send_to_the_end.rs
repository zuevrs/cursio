//! A message that is sent goes to the end of the Thread like every other row, and the list does nothing else for it (`latest`; Cursor's `submitChat` ends in `triggerScrollToBottom`).
//! The list follows its end in every frame from the press of Send, the way back to the latest is offered in none of them, no room is left under the message to take it to the top of
//! the pane (what stands under the last row is the line of the agent at work and the list's own `END`, whatever the height of the pane), a Thread that fits its pane keeps the rows
//! above the message where they were, and a wheel that turns right after the send moves every row by what the hand moved it by (the rule of `scroll_proof`, asked in the state in
//! which the owner's recording went wrong).

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::live_line::ROOM;

/// The width of the panes, as the scan's own.
const WIDTH: f32 = 840.0;
/// Three heights of a pane: one that is low, one that a window opens at and one that is as tall as a screen.
const HEIGHTS: [f32; 3] = [600.0, 900.0, 1300.0];

/// A Thread whose rows reach far beyond every pane above.
fn long_thread() -> Scene {
    Scene { name: "send_to_the_end", history: finished(40), later: Vec::new(), front: true, find: false }
}

#[gpui_kit::test]
fn a_message_that_is_sent_stands_at_the_end_of_the_thread_with_no_room_under_it_in_a_pane_of_every_height(cx: &mut TestAppContext) {
    for height in HEIGHTS {
        // One window at a time: a window holds the lock of the process until it is dropped.
        let opened = long_thread().open(cx, (WIDTH, height));
        opened.put(cx, Start::End);
        opened.send(cx, "Please go through the rows of the list");
        // Every frame from the press on, for a second: the list follows its end and the way back is offered in none of them.
        for k in 0..60 {
            let snap = opened.frame(cx);
            assert!(snap.follows && !snap.up, "{height}: frame {k}: the list follows its end after a send");
            assert!(!snap.pill, "{height}: frame {k}: no way back is offered to a reader who is at the end");
        }
        let snap = opened.settle(cx, 600);
        let last = snap.rows.iter().map(|(item, ..)| *item).max().expect("rows were drawn");
        let (_, top, bottom) = *snap.rows.iter().find(|(item, ..)| *item == last).expect("the last row was drawn");
        let gap = snap.bottom - bottom;
        assert!(
            (-1.0..=ROOM + END + 1.0).contains(&gap),
            "{height}: the message ends {gap:.1} points over the foot of the list, and only the line ({ROOM}) and the list's own room ({END}) may stand there"
        );
        assert!(top > snap.top + (snap.bottom - snap.top) / 2.0, "{height}: the message is in the lower half of the list: it was not taken to the top ({top:.1} in a list from {:.1} to {:.1})", snap.top, snap.bottom);
    }
}

#[gpui_kit::test]
fn a_message_sent_into_a_thread_that_fits_its_pane_does_not_take_the_list_to_the_top(cx: &mut TestAppContext) {
    for height in HEIGHTS {
        let scene = Scene { name: "send_to_the_end_short", history: finished(1), later: Vec::new(), front: true, find: false };
        let opened = scene.open(cx, (WIDTH, height));
        let before = opened.settle(cx, 300);
        opened.send(cx, "A second question");
        let after = opened.settle(cx, 900);
        assert!(!after.up, "{height}: the list is not scrolled for a message");
        let first = before.rows.iter().map(|(item, ..)| *item).min().expect("rows were drawn");
        let (was, now) = (before.top_of(first).expect("the first row was drawn"), after.top_of(first).expect("the first row is still drawn"));
        // What the message and the line under it add to a short Thread may lift the rows by their own height, never by the way to the top of the list.
        let list = after.bottom - after.top;
        assert!(now >= after.top - 1.0 && was - now < list / 4.0, "{height}: the first row stood {was:.1} from the top of the window and stands {now:.1} after the message in a list {list:.1} tall: the list went to the top for it");
    }
}

#[gpui_kit::test]
fn a_hand_that_turns_the_wheel_right_after_a_send_moves_every_row_by_what_it_moved_it_by_in_a_pane_of_every_height(cx: &mut TestAppContext) {
    let mut faults: Vec<String> = Vec::new();
    for height in HEIGHTS {
        let opened = long_thread().open(cx, (WIDTH, height));
        opened.put(cx, Start::End);
        opened.send(cx, "Please go through the rows of the list");
        opened.settle(cx, 900);
        for by in [2.0, 8.0, 40.0, 80.0] {
            let hand = Wheel::Pixels(by);
            let scan = opened.scan(cx, hand);
            let (moved, after) = (scan.moved_in_the_frame(), scan.moved_afterwards());
            // A hand of up to four points from the exact end is taken back by the list once it has been off for a quarter of a second (`Wheel::afterwards`); a longer one stays where it put the rows.
            if (moved - by).abs() > 1.0 || (after - hand.afterwards()).abs() > 1.0 {
                faults.push(format!("{height}, hand {by}: the rows went {moved:.1} in the frame that heard it ({by:.1} wanted) and {after:.1} after it ({:.1} wanted)", hand.afterwards()));
            }
            opened.put(cx, Start::End);
        }
    }
    assert!(faults.is_empty(), "a wheel right after a send did not move the list by what the hand moved it by:\n{}", faults.join("\n"));
}
