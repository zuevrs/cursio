//! A mouse wheel that Windows is set to turn "one screen at a time" over a Thread (`scroller/screen_wheel.rs`, `wheel::screens`). The backend of the window says four billion lines for a notch of such a wheel
//! (`WHEEL_PAGESCROLL` is `u32::MAX`, said as lines), and what a notch is for the list is a page, as the page keys take it: one notch moves the rows a page and stops, a second goes on from where the move is,
//! a notch back turns it, a wheel with a finer step adds its parts up to the page, and where motion is not wanted the page is given at once. What a wheel says in lines is moved as it was (`wheel_glide.rs`),
//! and the pane goes by its own page whatever its height. The input is the window's own (`dispatch_event`) and the clock is the test's, moved by hand; the numbers are read the way `scroll_scan` reads them.

use super::scroll_scan::*;
use super::*;
// GPUI's own `px`, not the interface's scaled one that `super::*` brings: a wheel's delta and the places of an event are real points.
use gpui_kit::{ScrollDelta, point, px};

/// A notch of a wheel that the system turns one screen at a time, as the backend of the window says it: the setting is `u32::MAX` lines.
const SCREEN: f32 = u32::MAX as f32;

/// The Thread of the tests: turns that are over, far more than the pane shows.
fn thread(turns: usize) -> Scene {
    Scene { name: "screens", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// A turn of the wheel over the middle of the list, as the window gets it.
fn dispatch(opened: &Opened, cx: &mut TestAppContext, delta: ScrollDelta) {
    let at = opened.read(cx);
    let (x, y) = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
    cx.update_window(opened.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: point(px(x), px(y)),
                delta,
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            }),
            cx,
        )
    })
    .expect("the window is open");
}

/// `count` screens of the wheel towards the end of the Thread where it is more than nothing (the reader goes on), and towards its start where it is less: a notch of Windows says a screen with a minus when the
/// rows go on.
fn screens(opened: &Opened, cx: &mut TestAppContext, count: f32) {
    dispatch(opened, cx, ScrollDelta::Lines(point(0.0, -count * SCREEN)));
}

/// A wheel that counts in lines turns `lines` of them, towards the end of the Thread where it is more than nothing.
fn notches(opened: &Opened, cx: &mut TestAppContext, lines: f32) {
    dispatch(opened, cx, ScrollDelta::Lines(point(0.0, -lines)));
}

/// What a notch of lines counts: a line of the window.
fn line_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update_window(opened.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open")
}

/// How far a page key takes the list in this window: the height of its box less the margin (`MessageScrollerState::page`).
fn page_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    let view = opened.view.clone();
    cx.update(|cx| view.read(cx).list.read(cx).page())
}

/// Whether the move of a wheel is on its way.
fn goes(opened: &Opened, cx: &mut TestAppContext) -> bool {
    let view = opened.view.clone();
    cx.update(|cx| view.read(cx).list.read(cx).wheel_goes())
}

/// Frames of the window, the clocks gone on by each of `steps` (milliseconds) before each is drawn: how far the reader has gone towards the end by each of them, from where `seen` was drawn. `seen` is the last
/// frame when it returns.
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
fn each(track: &[f32], first: f32) -> Vec<f32> {
    let mut last = first;
    track
        .iter()
        .map(|at| {
            let by = at - last;
            last = *at;
            by
        })
        .collect()
}

/// Reduce motion asked for, and given back when the test ends, well or not (`widgets::ASKED_FOR_LESS` is the process's).
struct Calm;

impl Calm {
    fn on(cx: &mut TestAppContext) -> Calm {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        assert!(!crate::widgets::moves(), "the window asks for less motion");
        Calm
    }
}

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// A notch of a wheel that is set to one screen at a time glides the rows a page towards the end and stops: the move does not give the list the whole of the room that it has (which is what four billion
/// lines of the window ask for) and does not jump the rows in the frame that hears it.
#[gpui_kit::test]
fn a_notch_of_a_wheel_set_to_a_screen_at_a_time_glides_the_rows_a_page_towards_the_end_and_not_to_the_end_of_the_thread(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    let above = opened.put(cx, Start::Above(1500.0));
    let page = page_of(&opened, cx);
    assert!(above > 1400.0 && page > 200.0 && page < above - 400.0, "the reader is far above the end ({above}) and a page ({page}) is a part of the way");
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    let at_once = gone(&opened, cx, &mut seen, &[0]);
    assert!(at_once[0].abs() < 0.5, "the event itself moves no row, drawn in the same moment: {}", at_once[0]);
    let track = gone(&opened, cx, &mut seen, &[17, 16, 17, 17, 33, 50, 50, 100, 100]);
    eprintln!("a screen ({page} points): at 17, 33, 50, 67, 100, 150, 200, 300, 400 ms the reader has gone {track:.1?}");
    assert!(track[0] > 0.0, "the rows answer the hand in the first frame after it: {}", track[0]);
    assert!(track.iter().all(|by| *by < page + 1.0), "none of the frames takes the rows past the page: {track:?}");
    assert!((track[track.len() - 1] - page).abs() < 1.5, "the rows went the page and stay: {} for {page}", track[track.len() - 1]);
    assert!(each(&track, 0.0).iter().all(|by| *by > -0.5), "and none takes them back");
    let after = opened.read(cx);
    assert!(after.up && !after.follows, "the reader is still above the end, and the list does not follow it");
    assert!(!goes(&opened, cx), "and the move is over: no more frames are asked for");
}

/// What the notch did before it was a page, through the same window with `screens` held back (`wheel::Before`): the glide is asked for four billion lines of the window, which are more than the room that the list has,
/// and the one notch takes the reader to the very end of a Thread that he was 1 500 points above, which is more than twice the page. This is the fault that the page mends.
#[gpui_kit::test]
fn counted_in_lines_a_notch_of_such_a_wheel_took_the_reader_to_the_very_end_of_the_thread(cx: &mut TestAppContext) {
    let _before = crate::wheel::Before::held();
    let opened = thread(30).open(cx, BIG);
    let above = opened.put(cx, Start::Above(1500.0));
    let page = page_of(&opened, cx);
    assert!(above > 1400.0 && page > 200.0 && page < above - 400.0, "the reader is far above the end ({above}) and a page ({page}) is a part of the way");
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100, 100, 200, 200]);
    let end = track[track.len() - 1];
    eprintln!("a notch counted in lines ({page} points to a page): the reader went {end:.1} of the {above:.1} that were to the end: {track:.1?}");
    assert!(end > above - 60.0, "the one notch took the reader to the end of the Thread, or within the padding of it: {end} of {above}");
    assert!(end > page + 300.0, "which is a great deal more than the page: {end} for {page}");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// The notch the other way, from the exact end of the Thread, takes the rows a page up; the sign of the wheel is the whole of the way.
#[gpui_kit::test]
fn a_notch_the_other_way_of_such_a_wheel_takes_the_rows_a_page_up_from_the_end_of_the_thread(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::End);
    assert!(opened.read(cx).follows, "the list follows its end");
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    screens(&opened, cx, -1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100]);
    eprintln!("a screen up from the end ({page} points): {track:.1?}");
    assert!(track[0].abs() < 0.5, "the event moves nothing by itself: {}", track[0]);
    assert!(track.iter().all(|by| *by > -(page + 1.0)), "no frame takes the rows by more than the page: {track:?}");
    assert!((track[track.len() - 1] + page).abs() < 1.5, "the rows went the page up, to the point: {} for {page}", track[track.len() - 1]);
    let up = opened.read(cx);
    assert!(up.up && !up.follows, "the reader is above the end, and the list does not follow it");
    // A second one goes a second page up, and one back takes the reader down by one page.
    screens(&opened, cx, -1.0);
    let more = gone(&opened, cx, &mut seen, &[0, 17, 17, 33, 50, 100, 100, 100]);
    assert!((more[more.len() - 1] + page).abs() < 1.5, "a second screen is a second page: {more:?}");
    screens(&opened, cx, 1.0);
    let back = gone(&opened, cx, &mut seen, &[0, 17, 17, 33, 50, 100, 100, 100]);
    assert!((back[back.len() - 1] - page).abs() < 1.5, "and a notch the other way is a page back: {back:?}");
}

/// A second notch while the page runs the same way goes on from where it is and is not queued after it: the two are two pages, and the move is over about 150 ms after the second.
#[gpui_kit::test]
fn a_second_screen_while_the_page_runs_goes_on_from_where_it_is_and_is_not_queued_after_it(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(2500.0));
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    let first = gone(&opened, cx, &mut seen, &[17, 23]);
    assert!(first[1] > 0.2 * page && first[1] < 0.9 * page, "40 ms after the first notch the rows are on their way: {} of {page}", first[1]);
    screens(&opened, cx, 1.0);
    let same = gone(&opened, cx, &mut seen, &[0]);
    assert!(same[0].abs() < 0.5, "the second notch moves no row in the moment it comes: {}", same[0]);
    let track = gone(&opened, cx, &mut seen, &[10, 17, 33, 50, 90, 100, 100, 100]);
    let total = first[1] + same[0] + track[track.len() - 1];
    assert!((total - 2.0 * page).abs() < 1.5, "both pages are given, to the point, and no more: {total} for {}", 2.0 * page);
    assert!(track.iter().all(|by| first[1] + by < 2.0 * page + 1.0), "none of the frames goes past them: {track:?}");
}

/// A notch the other way, 40 ms into a page, lets go of what was left and turns the rows from where they are: they are never taken on past where they were at the turn, and end one page back from it.
#[gpui_kit::test]
fn a_notch_back_while_the_page_runs_turns_the_rows_from_where_they_are(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(2500.0));
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    let begun = gone(&opened, cx, &mut seen, &[17, 23]);
    let turning = begun[1];
    assert!(turning > 0.2 * page && turning < 0.9 * page, "40 ms after the first notch the rows are on their way: {turning} of {page}");
    screens(&opened, cx, -1.0);
    let back = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100]);
    assert!(back[0].abs() < 0.5, "the notch moves no row in the moment it comes: {}", back[0]);
    assert!(back.iter().all(|by| *by <= 0.5), "the rows are never taken on past where they were at the turn: {back:?}");
    assert!(each(&back, 0.0).iter().all(|by| *by < 0.5), "they go back and keep going");
    assert!((back[back.len() - 1] + page).abs() < 1.5, "and end one page back from where they were turned (which was {turning} on): {}", back[back.len() - 1]);
}

/// Where motion is not wanted (Reduce motion) the page is given at once, as a page key gives it, and no frame is asked for: the band under the glide did not take the notch for four billion lines.
#[gpui_kit::test]
fn where_motion_is_not_wanted_a_notch_of_such_a_wheel_moves_the_rows_a_page_at_once_and_not_to_the_end(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(1500.0));
    let page = page_of(&opened, cx);
    let calm = Calm::on(cx);
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    let heard = gone(&opened, cx, &mut seen, &[0]);
    assert!((heard[0] - page).abs() < 1.5, "the rows go the page at once: {} for {page}", heard[0]);
    let after = gone(&opened, cx, &mut seen, &[17, 50, 100, 200]);
    assert!(after.iter().all(|by| by.abs() < 0.5), "and nothing moves after it: {after:?}");
    assert!(!goes(&opened, cx), "no move is begun");
    screens(&opened, cx, -1.0);
    let back = gone(&opened, cx, &mut seen, &[0]);
    assert!((back[0] + page).abs() < 1.5, "a notch the other way is a page back, at once: {}", back[0]);
    drop(calm);
}

/// A wheel with a finer step than a notch says a part of one many times (a hundred and twentieth of a notch is one unit of its 120): the parts of a screen that it says add up to the page, in the order that they
/// come and none of them lost, and the rows never go back for one of them.
#[gpui_kit::test]
fn a_hundred_and_twenty_units_of_a_fine_wheel_that_is_set_to_a_screen_at_a_time_are_one_page(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(1500.0));
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    let (mut total, mut backwards) = (0.0_f32, 0.0_f32);
    for unit in 0..120 {
        dispatch(&opened, cx, ScrollDelta::Lines(point(0.0, -SCREEN / 120.0)));
        opened.pass(cx, Duration::from_millis(8));
        if unit % 2 == 1 {
            let now = opened.draw(cx);
            let by = -seen.step_to(&now).scroll;
            total += by;
            backwards = backwards.min(by);
            seen = now;
        }
    }
    let rest = gone(&opened, cx, &mut seen, &[17, 17, 33, 50, 100, 100, 100]);
    total += rest[rest.len() - 1];
    eprintln!("120 units of a screen: {total:.2} points for a page of {page:.2}");
    assert!((total - page).abs() < 1.5, "the parts add up to the page: {total} for {page}");
    assert!(backwards > -0.5, "no frame took the rows back: {backwards}");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// At the end of the Thread a notch towards the end has nowhere to take the rows: nothing moves, the list keeps following its end, and no move is begun. It is not given to a handler under the glide either, which
/// would be asked for four billion lines.
#[gpui_kit::test]
fn a_notch_of_such_a_wheel_at_the_end_of_the_thread_moves_nothing(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::End);
    let mut seen = opened.draw(cx);
    screens(&opened, cx, 1.0);
    screens(&opened, cx, 3.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 50, 100, 200]);
    assert!(track.iter().all(|by| by.abs() < 0.5), "nothing moves: {track:?}");
    assert!(opened.read(cx).follows, "the list follows its end still");
    assert!(!goes(&opened, cx), "no move is begun");
}

/// What a wheel says in lines is lines, up to the most that the system's own setting takes (a hundred lines for a notch): a notch of three and one of thirty are moved as they were, whatever the page of the list is.
#[gpui_kit::test]
fn a_notch_that_counts_in_lines_is_still_lines_and_not_a_page_even_at_thirty_of_them(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(2500.0));
    let (line, page) = (line_of(&opened, cx), page_of(&opened, cx));
    let mut seen = opened.draw(cx);
    for lines in [3.0_f32, 30.0] {
        notches(&opened, cx, lines);
        let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100]);
        let moved = track[track.len() - 1];
        eprintln!("{lines} lines of {line} points: the reader went {moved:.1} (a page is {page:.1})");
        assert!((moved - lines * line).abs() < 1.0, "{lines} lines went {moved} points, and are {} of the window's lines", lines * line);
    }
    assert!((30.0 * line - page).abs() > 20.0, "the number of lines of this test is not the page by chance ({} for {page})", 30.0 * line);
}
