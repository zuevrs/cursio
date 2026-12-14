//! A window whose PATH holds a folder that does not answer is not held by it: its ended Thread is drawn in the one frame, with the words of a Thread whose program is there (what the window says
//! while it does not know is "as before", never "not installed"), and it is judged again by the folders' answer when that comes in. The folder is the stand-in that holds each question for seconds.

use super::ended_place_judges_tests::{How, Place, happens, scene, seen, why_of};
use super::popover_kit;
use crate::chat_states::Why;
use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use crate::testkit::{slack_below, slack_for};
use gpui_kit::TestAppContext;
use std::collections::HashSet;
use std::time::{Duration, Instant};

#[gpui_kit::test]
fn an_ended_thread_is_drawn_in_one_frame_whatever_a_folder_of_the_path_does_and_is_judged_again_when_the_folders_answer(cx: &mut TestAppContext) {
    // What a Thread whose program is there says and offers: the words of a window that does not know yet are these.
    let (why_there, drawn_there) = seen(cx, Place::ThisMac, true, false, How::NeverSpoke);
    assert_ne!(why_there, Some(Why::NotInstalled), "the program is there");

    // The window is made first, as its first look is waited for (`agents::first_look`): the folder is dead from the moment that its Thread ends.
    let (_guard, handle, ws) = scene(cx, Place::ThisMac, HashSet::new());
    let _dead = DeadFolder::in_path();
    let began = Instant::now();
    happens(cx, handle, &ws, How::NeverSpoke);
    let why = why_of(cx, &ws);
    let drawn = popover_kit::drawn(cx, handle, "chat-");
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "the window waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert_eq!(why, why_there, "a program that nobody has looked for yet is not missing");
    assert_eq!(drawn, drawn_there, "and the Thread says and offers what it does where the program is");

    // The folders answer that none has it: the Thread that was judged in the dark is judged again.
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while why_of(cx, &ws) != Some(Why::NotInstalled) {
        assert!(Instant::now() < until, "the answer of the folders never reached the Thread");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!popover_kit::drawn(cx, handle, "chat-ended-").contains(&"chat-ended-terminal".to_string()), "the agent's own screen is not offered where the program is not");
}
