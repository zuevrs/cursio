//! The page keys of a Thread, in a window (`page_keys.rs`, `MessageScrollerState::page_key`): `PageUp` and `PageDown` take the list a page less the margin and glide
//! there in about 150 ms, a press while the move runs goes on from where it is, a key that is held goes at the pace of a held key, `Home` and `End` glide to the start
//! and to the end of the Thread, a key that has nowhere to go is not taken, and a window that wants no motion moves the list in the key's own frame. A press of the
//! key itself does not come to the Thread while the keyboard is in the field (the field's own page keys are bound deeper, which `tests/page_keys.rs` pins), so the
//! action is sent as the keymap sends it where the keyboard is on the Thread's own words; the field is the one place that a window test can give the keyboard to.
//! The numbers are read the way the scan reads them: from where the rows were drawn in each frame. The clock is the test's own, moved by hand.

use super::jump_glide::{Quiet, goes, measured, page_of, place, places, thread, top_of};
use super::prompt_walk::messages;
use super::scroll_scan::*;
use super::*;
use crate::actions::{ThreadEnd, ThreadPageDown, ThreadPageUp, ThreadStart};

/// The keyboard is in the field, where a person who writes has it.
fn keyboard_in_the_field(opened: &Opened, cx: &mut TestAppContext) {
    cx.update_window(opened.handle, |_, window, cx| {
        let focus = opened.view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    opened.draw(cx);
}

/// A key as the window hears it: the action, whichever the keymap said it.
fn press(opened: &Opened, cx: &mut TestAppContext, action: Box<dyn gpui_kit::Action>) {
    cx.update_window(opened.handle, |_, window, cx| window.dispatch_action(action, cx)).expect("the window is open");
}

/// Frames of the window, the clock gone on by each of `steps` (milliseconds) before each is drawn: how far the reader has gone towards the end by each of them, from
/// where `seen` was drawn. `seen` is the last frame when it returns.
fn gone(opened: &Opened, cx: &mut TestAppContext, seen: &mut Snap, steps: &[u64]) -> Vec<f32> {
    let mut by = 0.0;
    let mut track = Vec::new();
    for ms in steps {
        opened.pass(cx, Duration::from_millis(*ms));
        let now = opened.draw(cx);
        by -= seen.step_to(&now).scroll;
        *seen = now;
        track.push(by);
    }
    track
}

/// How far the reader went in each frame: the track of `gone` as the steps of it.
fn each(track: &[f32]) -> Vec<f32> {
    let mut last = 0.0;
    track
        .iter()
        .map(|at| {
            let by = at - last;
            last = *at;
            by
        })
        .collect()
}

/// A Thread that is open, with its rows known, the reader `above` points above its end and the keyboard in the field.
fn reader(cx: &mut TestAppContext, above: f32) -> Opened {
    let opened = thread(60).open(cx, BIG);
    measured(&opened, cx);
    opened.put(cx, Start::Above(above));
    keyboard_in_the_field(&opened, cx);
    opened
}

/// `PageDown` glides the rows a page less the margin: nothing in the frame that hears it, a third of it 17 ms later, nearly all of it at 50 ms, all of it by 150, and
/// never past it. The reader is above the end still, and the move is over.
#[gpui_kit::test]
fn page_down_glides_the_rows_a_page_less_the_margin_and_moves_none_in_the_frame_that_hears_it(cx: &mut TestAppContext) {
    let opened = reader(cx, 4000.0);
    let page = page_of(&opened, cx);
    assert!(page > 300.0 && page < 700.0, "a page is the height of the list less 36 points: {page}");
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageDown));
    let at_once = gone(&opened, cx, &mut seen, &[0]);
    assert!(at_once[0].abs() < 0.5, "the key itself moves no row, drawn in the same moment: {}", at_once[0]);
    let track = gone(&opened, cx, &mut seen, &[17, 16, 17, 17, 33, 50, 50, 100]);
    eprintln!("a page ({page} points): at 17, 33, 50, 67, 100, 150, 200, 300 ms the reader has gone {track:.1?}");
    assert!((0.2 * page..0.55 * page).contains(&track[0]), "17 ms after the key the rows have gone a third of the page: {}", track[0]);
    assert!(track[2] > 0.8 * page, "at 50 ms they are most of the way: {}", track[2]);
    assert!(track[4] > 0.97 * page, "at 100 ms nearly there: {}", track[4]);
    assert!((track[6] - page).abs() < 1.0 && (track[7] - page).abs() < 1.0, "at 200 ms they have gone the page, and stay: {track:?}");
    assert!(track.iter().all(|by| *by < page + 1.0), "none of the frames takes them past it: {track:?}");
    assert!(each(&track).iter().all(|by| *by > -0.5), "and none takes them back");
    let after = opened.read(cx);
    assert!(after.up && !after.follows, "the reader is still above the end, as he was");
    assert!(!goes(&opened, cx), "and the move is over: no more frames are asked for");
}

/// `PageUp` glides the rows a page the other way.
#[gpui_kit::test]
fn page_up_glides_the_rows_a_page_towards_the_start(cx: &mut TestAppContext) {
    let opened = reader(cx, 1500.0);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageUp));
    let at_once = gone(&opened, cx, &mut seen, &[0]);
    assert!(at_once[0].abs() < 0.5, "the key moves nothing by itself: {}", at_once[0]);
    let track = gone(&opened, cx, &mut seen, &[17, 16, 17, 17, 33, 50, 50, 100]);
    eprintln!("a page up ({page} points): {track:.1?}");
    assert!((-0.55 * page..-0.2 * page).contains(&track[0]), "17 ms after the key the rows have gone a third of the page up: {}", track[0]);
    assert!((track[6] + page).abs() < 1.0 && (track[7] + page).abs() < 1.0, "at 200 ms they have gone the page up, and stay: {track:?}");
    assert!(track.iter().all(|by| *by > -page - 1.0), "none of the frames takes them past it: {track:?}");
    assert!(each(&track).iter().all(|by| *by < 0.5), "and none takes them back");
}

/// Where the rows above the first one in view were never drawn, a page up goes as far as the rows that are drawn (a row that was not drawn has no height, and
/// the list does not walk through it), which is the most of a page, and the key can be pressed again.
#[gpui_kit::test]
fn a_page_up_over_rows_that_were_never_drawn_goes_as_far_as_the_rows_that_are_drawn(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    opened.put(cx, Start::Above(1500.0));
    keyboard_in_the_field(&opened, cx);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageUp));
    let track = gone(&opened, cx, &mut seen, &[17, 33, 50, 100, 200]);
    let first = track[track.len() - 1];
    eprintln!("a page up over rows that were never drawn ({page} points): {first:.1}");
    assert!(first < -0.4 * page && first > -page - 1.0, "the rows went up by what is drawn above them, which is most of a page: {first}");
    press(&opened, cx, Box::new(ThreadPageUp));
    let again = gone(&opened, cx, &mut seen, &[17, 33, 50, 100, 200]);
    assert!(again[again.len() - 1] < -0.4 * page, "and the key goes on: {again:?}");
}

/// `Home` takes the list to the first row, gliding, and `End` takes it to the end and the list follows its end again. The ways are more than a pane in a frame, so
/// the rows of two frames have none in common and the reader's place is read from the list.
#[gpui_kit::test]
fn home_and_end_glide_to_the_start_and_to_the_end_of_the_thread(cx: &mut TestAppContext) {
    let opened = reader(cx, 2500.0);
    let from = place(&opened, cx);
    press(&opened, cx, Box::new(ThreadStart));
    assert!(goes(&opened, cx), "the key begins a move");
    assert!((place(&opened, cx) - from).abs() < 0.5, "the key moves nothing by itself");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100, 200]);
    eprintln!("Home from {from:.0} points: at 17, 33, 50, 67, 100, 150, 200, 300, 500 ms: {track:.0?}");
    assert!(track[0] < from - 20.0, "17 ms later the rows are on their way to the start: {} from {from}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0] + 0.001), "and never turn back: {track:?}");
    assert!(from > 2000.0, "the way is long: {from}");
    assert_eq!(top_of(&opened, cx), (0, 0.0), "the list stands on its first row, to the point");
    assert!(opened.read(cx).up, "the reader is at the start, away from the end");
    assert!(!goes(&opened, cx), "and the move is over");

    press(&opened, cx, Box::new(ThreadEnd));
    assert!(goes(&opened, cx), "the key begins a move");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100, 200, 300]);
    eprintln!("End from the start: at 17, 33, 50, 67, 100, 150, 200, 300, 500, 800 ms: {track:.0?}");
    assert!(track[0] > 20.0, "17 ms later the rows are on their way to the end: {}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "and never turn back: {track:?}");
    let end = opened.read(cx);
    assert!(end.follows && !end.up, "the reader is at the end, and the list follows it");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// `End` is the way to the end of the Thread whether the rows above were drawn or not: the rows below the reader were drawn on his way up.
#[gpui_kit::test]
fn end_glides_to_the_end_from_a_thread_that_was_only_opened(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    opened.put(cx, Start::Above(2500.0));
    keyboard_in_the_field(&opened, cx);
    let from = place(&opened, cx);
    press(&opened, cx, Box::new(ThreadEnd));
    assert!(goes(&opened, cx), "the key begins a move");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100, 200, 300]);
    assert!(track[0] > from + 20.0, "17 ms later the rows are on their way to the end: {} from {from}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "and never turn back: {track:?}");
    assert!(opened.read(cx).follows, "the list follows its end");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// A second press while the move runs the same way goes on from where it is and is not queued after it: both pages are given, to the point, and the move is over
/// about 150 ms after the second press, where a queue would end it near 300.
#[gpui_kit::test]
fn a_second_press_while_the_page_glides_goes_on_from_where_it_is_and_is_not_queued_after_it(cx: &mut TestAppContext) {
    let opened = reader(cx, 4000.0);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageDown));
    let first = gone(&opened, cx, &mut seen, &[17, 23]);
    assert!(first[1] > 0.5 * page && first[1] < page, "40 ms after the first press the rows are on their way: {}", first[1]);
    press(&opened, cx, Box::new(ThreadPageDown));
    let same = gone(&opened, cx, &mut seen, &[0]);
    assert!(same[0].abs() < 0.5, "the second press moves no row in the moment it comes: {}", same[0]);
    let track = gone(&opened, cx, &mut seen, &[17, 33, 50, 50, 100, 100]);
    // The time after the second press: 17, 50, 100, 150, 250 and 350 ms.
    let total = first[1] + same[0] + track[5];
    eprintln!("two presses 40 ms apart ({page} points each): 17, 50, 100, 150, 250, 350 ms after the second: {:.1?}", track.iter().map(|by| first[1] + by).collect::<Vec<_>>());
    assert!((total - 2.0 * page).abs() < 1.0, "both pages are given, to the point, and no more: {total} for {}", 2.0 * page);
    assert!(first[1] + track[3] > 1.97 * page, "about 150 ms after the second press the rows are there: {}", first[1] + track[3]);
    assert!(track.iter().all(|by| first[1] + by < 2.0 * page + 1.0), "none of the frames goes past them: {track:?}");
}

/// A press the other way lets go of what was left and turns the rows from where they are: they never go on past where the press found them.
#[gpui_kit::test]
fn a_press_the_other_way_turns_the_glide_from_where_the_rows_are(cx: &mut TestAppContext) {
    let opened = reader(cx, 4000.0);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageDown));
    let first = gone(&opened, cx, &mut seen, &[17, 23]);
    let turning = first[1];
    press(&opened, cx, Box::new(ThreadPageUp));
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100]);
    assert!(track[0].abs() < 0.5, "the press moves no row in the moment it comes: {}", track[0]);
    assert!(track.iter().all(|by| *by <= 0.5), "the rows are never taken on past where they were at the press: {track:?}");
    assert!(each(&track).iter().all(|by| *by < 0.5), "they go back and keep going");
    let end = track[track.len() - 1];
    assert!((end + page).abs() < 1.5, "and end a page back from where they were turned (which was {turning} on): {end}");
}

/// A key that is held repeats at the keyboard's rate, and the pages go at the pace of a held key and not at the rate of the keyboard: twelve repeats thirty
/// milliseconds apart are about four pages and not twelve.
#[gpui_kit::test]
fn a_key_that_is_held_goes_at_the_pace_of_a_held_key_and_not_a_page_for_each_repeat(cx: &mut TestAppContext) {
    let opened = reader(cx, 5000.0);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    let mut total = 0.0;
    let mut at = 0.0;
    for _ in 0..12 {
        press(&opened, cx, Box::new(ThreadPageDown));
        at = gone(&opened, cx, &mut seen, &[30])[0];
        total += at;
    }
    total += gone(&opened, cx, &mut seen, &[100, 100, 100, 100])[3];
    let pages = total / page;
    eprintln!("twelve repeats 30 ms apart: {pages:.2} pages (the last repeat's frame: {at:.0} points)");
    assert!((3.0..6.0).contains(&pages), "a held key goes about four pages in this time, a page for each repeat would be twelve: {pages}");
}

/// A key that has nowhere to go (the list is at the end that way) is not taken: nothing moves and no frame is asked for.
#[gpui_kit::test]
fn a_page_key_that_has_nowhere_to_go_moves_nothing_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    opened.put(cx, Start::End);
    keyboard_in_the_field(&opened, cx);
    let mut seen = opened.draw(cx);
    press(&opened, cx, Box::new(ThreadPageDown));
    let track = gone(&opened, cx, &mut seen, &[0, 17, 50, 100]);
    assert!(track.iter().all(|by| by.abs() < 0.5), "nothing moves at the end: {track:?}");
    assert!(!goes(&opened, cx), "no move is begun");
    assert!(opened.read(cx).follows, "and the list follows its end still");
    // A window holds the lock of the windows until it is dropped: the second one is opened after the first is gone.
    drop(opened);
    let short = Scene { name: "short", history: finished(1), later: Vec::new(), front: true, find: false }.open(cx, BIG);
    keyboard_in_the_field(&short, cx);
    let mut seen = short.draw(cx);
    for action in [Box::new(ThreadPageDown) as Box<dyn gpui_kit::Action>, Box::new(ThreadPageUp), Box::new(ThreadStart)] {
        press(&short, cx, action);
    }
    let track = gone(&short, cx, &mut seen, &[0, 17, 50, 100]);
    assert!(track.iter().all(|by| by.abs() < 0.5), "a Thread that fits the pane has nothing to scroll: {track:?}");
    assert!(!goes(&short, cx), "and no move is begun");
}

/// A window that wants no motion (Reduce motion) moves the rows by the page in the key's own frame, as it did for a notch: no frame is asked for, and the list is
/// where the key took it before any frame is drawn.
#[gpui_kit::test]
fn where_motion_is_not_wanted_a_page_key_moves_the_rows_at_once(cx: &mut TestAppContext) {
    let opened = reader(cx, 4000.0);
    let page = page_of(&opened, cx);
    let quiet = Quiet::on(cx);
    let mut seen = opened.draw(cx);
    let before = place(&opened, cx);
    press(&opened, cx, Box::new(ThreadPageDown));
    let after = place(&opened, cx);
    assert!((after - before - page).abs() < 1.0, "the list is where the key took it before any frame is drawn: {before} to {after} for a page of {page}");
    let heard = gone(&opened, cx, &mut seen, &[0]);
    assert!((heard[0] - page).abs() < 1.0, "the rows go the page at once: {}", heard[0]);
    let later = gone(&opened, cx, &mut seen, &[17, 50, 100, 200]);
    assert!(later.iter().all(|by| by.abs() < 0.5), "and nothing moves after it: {later:?}");
    assert!(!goes(&opened, cx), "no move is on its way");
    drop(quiet);
}

/// A hand that takes the list while a jump runs (a page key here) takes the end of the jump away: the reader is where the hand took him.
#[gpui_kit::test]
fn a_page_key_in_the_middle_of_a_jump_takes_the_end_of_the_jump_away(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    measured(&opened, cx);
    let ours = messages(cx, &opened.view);
    let target = ours[ours.len() / 3];
    keyboard_in_the_field(&opened, cx);
    let from = place(&opened, cx);
    cx.update(|cx| opened.view.update(cx, |view, cx| view.glide_to(target, cx)));
    opened.pass(cx, Duration::from_millis(33));
    opened.draw(cx);
    let turning = place(&opened, cx);
    assert!(turning < from - 300.0, "the jump is on its way up: {turning} from {from}");
    press(&opened, cx, Box::new(ThreadPageDown));
    opened.settle(cx, 600);
    let page = page_of(&opened, cx);
    let at = place(&opened, cx);
    assert!((at - (turning + page)).abs() < 2.0, "the list went the page from where the key found it, and not on to the message: {at} for {}", turning + page);
    assert!(!goes(&opened, cx), "and the move is over");
}
