//! The mark of work is the creature of the app's mark (the pebble with its two eyes), alive in ONE loop of two seconds at the most: the eyes look to one side, then to the other, and shut for a
//! blink, while the outline of the body never changes. The mark in front of the live line is read here by the pose of its eyes (the name of a box inside it), as a SEQUENCE in time and never as a
//! size or a gap: the table of the loop as data and the other places that draw it are in `work_motion.rs`. Where motion is not wanted the creature stands still, looking ahead, in the box that it
//! turns in.

use super::follow_and_line::began;
use super::glyph_field::without_motion;
use super::thought_line::{Drawn, at_rest, message};
use super::*;
use crate::chat::Event;
use crate::widgets;
use std::time::Duration;

fn at_send() -> Vec<Event> {
    vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// The boxes of a frame drawn `ms` of the clock after the last.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// How the eyes of the mark stand in a frame, from the name of the box that tells it.
fn pose_of(boxes: &Drawn) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-mark-eyes-")).map(str::to_string)
}

#[gpui_kit::test]
fn the_eyes_of_the_creature_look_one_side_then_the_other_and_blink_in_one_loop_of_two_seconds_at_the_most(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // Eight seconds in steps of 50 ms: what the eyes do, as the poses they stand in and from when.
        let mut poses: Vec<(u64, String)> = Vec::new();
        for step in 0..=160u64 {
            let boxes = at(window, cx, if step == 0 { 0 } else { 50 });
            let pose = pose_of(&boxes).unwrap_or_else(|| panic!("the mark tells how its eyes stand: {:?}", boxes.keys().filter(|key| key.starts_with("chat-live-mark")).collect::<Vec<_>>()));
            if poses.last().is_none_or(|(_, last)| *last != pose) {
                poses.push((step * 50, pose));
            }
        }
        let names: Vec<&str> = poses.iter().map(|(_, pose)| pose.as_str()).collect();
        for pose in ["ahead", "left", "right", "shut"] {
            assert!(names.contains(&pose), "the eyes are {pose} at some time: {names:?}");
        }
        // From one look to the left to the next, which is a loop: the eyes go to the right once and shut once, the right before the blink or the blink before the right, and the whole is two
        // seconds or less.
        let first = poses.iter().position(|(_, pose)| pose == "left").expect("a look to the left");
        let next = poses[first + 1..].iter().position(|(_, pose)| pose == "left").map(|at| at + first + 1).expect("another look to the left: the loop goes on");
        let one = &poses[first..next];
        assert_eq!(one.iter().filter(|(_, pose)| pose == "right").count(), 1, "one look to the right in a loop: {one:?}");
        assert_eq!(one.iter().filter(|(_, pose)| pose == "shut").count(), 1, "one blink in a loop: {one:?}");
        let lasts = poses[next].0 - poses[first].0;
        assert!(lasts <= 2_000, "a loop lasts {lasts} ms, which is more than two seconds: {one:?}");
        // The loop is the same every time it comes.
        let again: Vec<&str> = poses[first..].iter().map(|(_, pose)| pose.as_str()).take(one.len() * 2).collect();
        let loop_names: Vec<&str> = one.iter().map(|(_, pose)| pose.as_str()).collect();
        assert_eq!(&again[..loop_names.len()], &again[loop_names.len()..], "the second loop is the first: {again:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_creature_stands_still_looking_ahead_in_the_box_it_moves_in_where_motion_is_not_wanted(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
    })
    .unwrap();
    super::strip_narrow::settle(cx, handle);
    let turning = cx
        .update_window(handle, |_, window, cx| {
            let boxes = at(window, cx, 0);
            *boxes.get("chat-live-mark-turning").unwrap_or_else(|| panic!("the mark turns where motion is wanted: {:?}", boxes.keys().filter(|key| key.starts_with("chat-live-mark")).collect::<Vec<_>>()))
        })
        .unwrap();
    without_motion(cx, |cx| {
        cx.update_window(handle, |_, window, cx| {
            for ms in [0, 175, 1, 350, 700, 1_750] {
                let boxes = at(window, cx, ms);
                assert!(boxes.contains_key("chat-live-mark-still") && !boxes.contains_key("chat-live-mark-turning"), "{ms} ms: it stands still");
                assert_eq!(pose_of(&boxes).as_deref(), Some("ahead"), "{ms} ms: and looks ahead, whatever the clock says");
                let still = boxes["chat-live-mark-still"];
                assert!(
                    (still.0 - turning.0).abs() < 0.01 && (still.1 - turning.1).abs() < 0.01 && (still.2 - turning.2).abs() < 0.01 && (still.3 - turning.3).abs() < 0.01,
                    "{ms} ms: in the box of the mark that turns: {still:?} and {turning:?}"
                );
            }
        })
        .unwrap();
    });
}

#[gpui_kit::test]
fn the_creature_is_one_mark_on_the_live_line_and_on_no_row_of_work_that_says_it_by_itself(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let speaking = at(window, cx, 0);
        assert_eq!(speaking.keys().filter(|name| name.starts_with("chat-live-mark-eyes-")).count(), 1, "one creature, with one pair of eyes: {:?}", speaking.keys().filter(|key| key.starts_with("chat-live-mark")).collect::<Vec<_>>());
        super::thought_line::tell(window, cx, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
        for ms in [0, 300, 2_000] {
            let boxes = at(window, cx, ms);
            assert!(pose_of(&boxes).is_none() && !boxes.keys().any(|name| name.starts_with("chat-live-mark")), "{ms} ms: a row that shimmers by itself has no creature in front of it");
        }
    })
    .unwrap();
}
