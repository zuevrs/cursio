//! What the timers of the window ask of the disk is read from memory: what a held adapter would be started against (`kept_stamp`) and whether the program of an agent that sleeps is there
//! (`binary_available`). A disk that does not answer holds the question for seconds, and the window, which asks about once a second, is held by none of it: what has not come in yet is read as "no
//! change" and as "not missing", never as the thing that would let go of an adapter or say that a program is not installed.

use super::kept_stamp::kept_stamp;
use super::kept_stamp::stand_in::{DeadDisk, HELD_FOR, SAID};
use super::warm::{Held, State};
use super::warm_watch::stamp_now_of;
use crate::sessions::Product;
use crate::testkit::{slack_below, slack_for};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[test]
fn what_a_holder_would_be_started_against_is_none_at_once_while_the_disk_holds_the_question_and_comes_in_after() {
    let _dead = DeadDisk::under_the_adapters();
    let agent = vec!["bounded-presses-agent".to_string()];
    let folder = Path::new("/bounded-presses/project");
    let began = Instant::now();
    let said: Vec<Option<u64>> = (0..20).map(|_| kept_stamp(Product::Cursor, &agent, "tools", folder)).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "twenty reads waited {took:?} for a disk that holds a question for {HELD_FOR:?}");
    assert!(said.iter().all(Option::is_none), "before the first answer nothing is known: {said:?}");
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while kept_stamp(Product::Cursor, &agent, "tools", folder).is_none() {
        assert!(Instant::now() < until, "the number never came in");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(kept_stamp(Product::Cursor, &agent, "tools", folder), Some(SAID), "the number that the disk said is read from memory");
}

fn held(product: Product, folder: &Path, stamp: u64) -> Held {
    Held { product, folder: folder.to_path_buf(), began: Duration::ZERO, state: State::Starting, stamp, alive: true, for_last: false }
}

#[test]
fn a_holder_whose_number_has_not_come_in_is_no_change_and_a_number_that_came_is_judged() {
    let folder = PathBuf::from("/bounded-presses/project");
    let holders = [held(Product::Cursor, &folder, 7)];
    let unknown = [(Product::Cursor, folder.clone(), None)];
    assert_eq!(stamp_now_of(&unknown, &holders, Product::Cursor, &folder), 7, "nobody having looked is no change: the holder stands as it was started");
    let same = [(Product::Cursor, folder.clone(), Some(7))];
    assert_eq!(stamp_now_of(&same, &holders, Product::Cursor, &folder), 7);
    let other = [(Product::Cursor, folder.clone(), Some(9))];
    assert_eq!(stamp_now_of(&other, &holders, Product::Cursor, &folder), 9, "a number that came in and is another is a change, and the holder is let go of");
    assert_eq!(stamp_now_of(&[], &[], Product::Cursor, &folder), 0, "an agent that no holder is kept for has none");
}

#[cfg(feature = "offscreen")]
mod window {
    use super::super::ended_place_judges_tests::{Place, scene};
    use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
    use crate::testkit::{slack_below, slack_for};
    use gpui_kit::TestAppContext;
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    const AGENT: &str = "bounded-presses-sleeping-agent";

    #[gpui_kit::test]
    fn the_look_at_a_screen_that_sleeps_is_not_held_by_a_folder_that_does_not_answer_and_a_program_not_known_yet_is_not_missing(cx: &mut TestAppContext) {
        // The window is made first, as its first look is waited for (`agents::first_look`): the folder is dead from the moment that the screen sleeps.
        let (_guard, _handle, ws) = scene(cx, Place::ThisMac, HashSet::new());
        let _dead = DeadFolder::in_path();
        let here = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).binary_available(AGENT));
        let began = Instant::now();
        let said: Vec<bool> = (0..20).map(|_| here(cx)).collect();
        let took = began.elapsed();
        assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "twenty looks waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
        assert!(said.iter().all(|available| *available), "a program that the folders have not answered for is not said to be missing");
        let until = Instant::now() + slack_for(Duration::from_secs(30));
        while here(cx) {
            assert!(Instant::now() < until, "the answer of the folders never came in");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
