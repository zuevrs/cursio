//! The jumps of a Thread, in a window (`MessageScrollerState::glide_to_item_at`, `glide_to_end`, `ChatView::glide_to`): the way to a message that the strip of the
//! history, a step of the Find and the keys between messages take, and the way back to the latest, glide in about 200 ms where they used to cut, and put the list on
//! the place exactly when they are over, where the cut puts it. A way of more than forty pages is put a page short of its end at once and that page is the glide. Where
//! motion is not wanted the list is where the jump took it before any frame is drawn, and a way over rows that were never drawn (their heights are not known, so
//! neither is the way) is a cut as it always was. The numbers are read from the list itself (`place`: points from the start of the rows). The clock is the test's
//! own, moved by hand.

use super::prompt_walk::{landed, long_turns, messages};
use super::scroll_scan::*;
use super::*;

/// The Thread of the tests: turns that are over, far more than the pane shows.
pub(super) fn thread(turns: usize) -> Scene {
    Scene { name: "jump", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// Every row is measured, as in a Thread that the reader has been through from its start to its end, and the reader is at the end again: the ways over its rows are
/// then known to the point. A list measures the rows that it draws and no others, and a Thread that was only opened has the rows near its two ends.
pub(super) fn measured(opened: &Opened, cx: &mut TestAppContext) {
    cx.update(|cx| opened.view.read(cx).list.read(cx).measure_every_row());
    opened.draw(cx);
    opened.to_the_end(cx);
}

/// Where the list stands, in points from the start of its rows.
pub(super) fn place(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| opened.view.read(cx).list.read(cx).place())
}

/// The row at the top of the list and how far into it the list is scrolled: where it stands, as the list says it.
pub(super) fn top_of(opened: &Opened, cx: &mut TestAppContext) -> (usize, f32) {
    let top = cx.update(|cx| opened.view.read(cx).list.read(cx).logical_scroll_top());
    (top.item_ix, f32::from(top.offset_in_item))
}

/// How far a page key takes the list.
pub(super) fn page_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| opened.view.read(cx).list.read(cx).page())
}

/// Whether the move of the list is on its way.
pub(super) fn goes(opened: &Opened, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| opened.view.read(cx).list.read(cx).wheel_goes())
}

/// Where the list stands in each frame that is drawn after the clock goes on by each of `steps` (milliseconds).
pub(super) fn places(opened: &Opened, cx: &mut TestAppContext, steps: &[u64]) -> Vec<f32> {
    steps
        .iter()
        .map(|ms| {
            opened.pass(cx, Duration::from_millis(*ms));
            opened.draw(cx);
            place(opened, cx)
        })
        .collect()
}

/// A window of `chat_window` (not an `Opened`: its clock is the process's) drawn until the jump that a press began is over: the clock goes on by more than any jump
/// takes (500 ms, a way of any length is done in 250) and the frames after it are drawn, so the list stands where the cut that the jump replaced put it. For a test of
/// where a press goes, which has no use for the path.
pub(super) fn let_the_jump_end(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for ms in [0, 500] {
        crate::widgets::advance_clock(Duration::from_millis(ms));
        for _ in 0..4 {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
            cx.run_until_parked();
        }
    }
}

/// Reduce motion asked for, and given back when the test ends, well or not (`widgets::ASKED_FOR_LESS` is the process's).
pub(super) struct Quiet;

impl Quiet {
    pub(super) fn on(cx: &mut TestAppContext) -> Quiet {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        assert!(!crate::widgets::moves(), "the window asks for less motion");
        Quiet
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// The way to the item as a move.
fn glide_to(opened: &Opened, cx: &mut TestAppContext, item: usize) {
    cx.update(|cx| opened.view.update(cx, |view, cx| view.glide_to(item, cx)));
}

/// The way to the item as a cut, as it was: where the list stands the moment after it, nothing drawn.
fn cut_to(opened: &Opened, cx: &mut TestAppContext, item: usize) -> (usize, f32) {
    cx.update(|cx| opened.view.update(cx, |view, cx| view.reveal(item, cx)));
    top_of(opened, cx)
}

/// Where the list stands when the item is gone to by a cut and the frames after it are drawn: the place that a glide has to end on. The reader is back at the end
/// after it.
fn the_place_of(opened: &Opened, cx: &mut TestAppContext, item: usize) -> f32 {
    cut_to(opened, cx, item);
    opened.settle(cx, 300);
    let cut = place(opened, cx);
    opened.put(cx, Start::End);
    cut
}

/// The way to a message in a Thread whose rows are all known is a glide of about 200 ms: nothing in the moment that the jump is made, a quarter of the way in the
/// first frame, nearly all of it at 100 ms, and the list on the place that a cut puts it on at 300, with the message at the landing and the move over.
#[gpui_kit::test]
fn the_way_to_a_message_glides_in_about_two_hundred_milliseconds_and_ends_where_the_cut_ends(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    measured(&opened, cx);
    let ours = messages(cx, &opened.view);
    let target = ours[ours.len() / 3];
    let cut = the_place_of(&opened, cx, target);
    let from = place(&opened, cx);
    let way = cut - from;
    assert!(way < -2000.0, "the message is far up the Thread: {way}");
    glide_to(&opened, cx, target);
    assert!(goes(&opened, cx), "a move is begun");
    assert!((place(&opened, cx) - from).abs() < 0.5, "the jump moves nothing in the moment it is made");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100]);
    let gone: Vec<f32> = track.iter().map(|at| (at - from) / way).collect();
    eprintln!("a way of {way:.0} points: at 17, 33, 50, 67, 100, 150, 200, 300 ms it has gone {gone:.3?} of it");
    assert!((0.1..0.5).contains(&gone[0]), "17 ms after the jump the list has gone a quarter of the way: {}", gone[0]);
    assert!(gone[4] > 0.9, "at 100 ms nearly there: {}", gone[4]);
    assert!(gone.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "never turning back: {gone:?}");
    assert!(gone.iter().all(|at| *at < 1.001), "and never past it: {gone:?}");
    assert!((track[7] - cut).abs() < 1.0, "at 300 ms the list is where a cut puts it: {} for {cut}", track[7]);
    assert!(!goes(&opened, cx), "and the move is over");
    assert_eq!(landed(cx, &opened.view), vec![target], "the message stands at the landing");
}

/// The way to a message below the reader, which he has been through, glides too: the reader is up the Thread, as he is when he has read a screen or two back, and
/// the rows between were drawn on the way.
#[gpui_kit::test]
fn the_way_down_to_a_message_that_was_scrolled_through_glides_and_ends_where_the_cut_ends(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    opened.put(cx, Start::Above(3000.0));
    let ours = messages(cx, &opened.view);
    let target = ours[ours.len() - 8];
    let from = place(&opened, cx);
    let cut_top = cut_to(&opened, cx, target);
    opened.settle(cx, 300);
    let cut = place(&opened, cx);
    opened.put(cx, Start::Above(3000.0));
    let from_again = place(&opened, cx);
    assert!((from_again - from).abs() < 2.0, "the reader is where he was: {from_again} for {from}");
    assert!(cut - from > 800.0, "the message is a few screens below the reader: {}", cut - from);
    glide_to(&opened, cx, target);
    assert!(goes(&opened, cx), "a move is begun");
    let top = top_of(&opened, cx);
    assert_ne!(top, cut_top, "and the list is not on the message in the moment of the jump");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100]);
    assert!(track[0] > from + 20.0, "17 ms later the list is on its way down: {} from {from}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "never turning back: {track:?}");
    assert!((track[7] - cut).abs() < 1.5, "and ends where a cut puts it: {} for {cut}", track[7]);
    assert!(!goes(&opened, cx), "and the move is over");
}

/// The way back to the latest, which is what the pill of the foot does, glides too and ends with the list at the end of the Thread, following it.
#[gpui_kit::test]
fn the_way_back_to_the_latest_glides_and_the_list_follows_its_end_when_it_is_over(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    opened.put(cx, Start::Above(2500.0));
    let from = place(&opened, cx);
    assert!(opened.read(cx).pill, "the way back to the latest is up");
    opened.press(cx, "chat-latest");
    assert!(goes(&opened, cx), "the press begins a move");
    assert!((place(&opened, cx) - from).abs() < 0.5, "the press moves nothing in its own moment");
    let first = places(&opened, cx, &[17]);
    assert!(first[0] > from + 100.0, "17 ms later the list is on its way down: {} from {from}", first[0]);
    assert!(!opened.read(cx).follows, "it does not follow its end before it is there");
    let mut track = first;
    track.extend(places(&opened, cx, &[16, 17, 17, 33, 50, 50, 100]));
    assert!(track.windows(2).all(|pair| pair[1] >= pair[0] - 0.001), "never turning back: {track:?}");
    opened.settle(cx, 300);
    let end = opened.read(cx);
    assert!(end.follows && !end.up && !end.pill, "the list is at its end, follows it, and the way back is gone");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// A hit of the Find on a message far up the Thread glides to it, as the way to a message does, and ends where the cut to it ends.
#[gpui_kit::test]
fn a_find_that_hits_a_message_far_up_glides_to_it_and_ends_where_the_cut_ends(cx: &mut TestAppContext) {
    let opened = Scene { name: "find", history: finished(60), later: Vec::new(), front: true, find: true }.open(cx, BIG);
    measured(&opened, cx);
    let from = place(&opened, cx);
    cx.update_window(opened.handle, |_, window, cx| {
        opened.view.update(cx, |view, cx| {
            view.find_type("Answer 33:", window, cx);
            view.find_changed(cx);
        });
    })
    .expect("the window is open");
    let item = cx.update(|cx| opened.view.read(cx).find.item()).expect("the Find has a match");
    assert!(goes(&opened, cx), "the hit begins a move");
    assert!((place(&opened, cx) - from).abs() < 0.5, "the hit moves nothing in its own moment");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100, 200]);
    eprintln!("a hit of the find ({from:.0} points from the start): at 17, 33, 50, 67, 100, 150, 200, 300, 500 ms: {track:.0?}");
    assert!(track[0] < from - 50.0, "17 ms later the list is on its way up: {} from {from}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0] + 0.001), "never turning back: {track:?}");
    assert!(!goes(&opened, cx), "the move is over");
    let there = place(&opened, cx);
    opened.put(cx, Start::End);
    let cut = the_place_of(&opened, cx, item);
    assert!((there - cut).abs() < 1.5, "the list ended where a cut to the message puts it: {there} for {cut}");
}

/// A tick of the strip of the history takes the Thread to its message as a move, and the strip's flash of that message is as it was.
#[gpui_kit::test]
fn a_tick_of_the_strip_of_the_history_glides_to_its_message(cx: &mut TestAppContext) {
    // Mended to the new fact (his direction of 2026-12-02, b4725; rule 8): the strip stands in the margin beside the column and is not drawn where that margin cannot hold it
    // (`history_rail::room_beside`), and `BIG`, 840 across, has none; the window is as wide as a Thread that has the strip (it was `BIG`, where the strip took room from the words).
    let opened = thread(60).open(cx, (1100.0, BIG.1));
    measured(&opened, cx);
    let ours = messages(cx, &opened.view);
    let from = place(&opened, cx);
    // Mended to the new fact (the strip draws a window of the messages that follows the one that is read, `history_rail::window`): at the end of sixty messages the first has no tick, so the
    // first message that has one is the one that is pressed.
    let tick = (0..ours.len()).find(|n| crate::probe::centre(&format!("history-tick-{n}")).is_some()).expect("the strip draws a tick of some message");
    opened.press(cx, &format!("history-tick-{tick}"));
    assert!(goes(&opened, cx), "the press begins a move");
    assert!((place(&opened, cx) - from).abs() < 0.5, "the press moves nothing in its own moment");
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100, 200]);
    assert!(track[0] < from - 50.0, "17 ms later the list is on its way up: {} from {from}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0] + 0.001), "never turning back: {track:?}");
    assert!(!goes(&opened, cx), "the move is over");
    assert_eq!(landed(cx, &opened.view), vec![ours[tick]], "the message of the tick stands at the landing");
}

/// A way of more than forty pages is put a page short of its end in the moment that the jump is made, and the last page is the glide: the reader sees an
/// arrival and not a blur, and the move never has the length of the Thread.
#[gpui_kit::test]
fn a_way_of_more_than_forty_pages_is_put_a_page_short_and_the_last_page_glides(cx: &mut TestAppContext) {
    let scene = Scene { name: "far", history: long_turns(40), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, BIG);
    measured(&opened, cx);
    let page = page_of(&opened, cx);
    let first = messages(cx, &opened.view)[0];
    let (height, rows) = cx.update(|cx| opened.view.read(cx).list.read(cx).extent());
    let pages = (rows - height) / page;
    assert!(pages > 41.0, "the way is more than forty pages: {pages}");
    let cut = the_place_of(&opened, cx, first);
    let from = place(&opened, cx);
    glide_to(&opened, cx, first);
    assert!(goes(&opened, cx), "a move is begun");
    let at_once = place(&opened, cx);
    assert!((at_once - (cut + page)).abs() < 3.0, "in the moment of the jump the list stands a page short of its place: {at_once} for {} (from {from})", cut + page);
    let track = places(&opened, cx, &[17, 16, 17, 17, 33, 50, 50, 100]);
    eprintln!("a way of {pages:.0} pages: the last page, at 17, 33, 50, 67, 100, 150, 200, 300 ms: {track:.0?}");
    assert!(track[0] < at_once - 0.1 * page, "17 ms later the last page is on its way: {} from {at_once}", track[0]);
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0] + 0.001), "the page goes one way: {track:?}");
    assert!((track[7] - cut).abs() < 1.0, "and ends on the place of the first message: {} for {cut}", track[7]);
    assert_eq!(landed(cx, &opened.view), vec![first], "with the message at the landing");
    assert!(!goes(&opened, cx), "and the move is over");
}

/// A way over rows that were never drawn has no length that is known (a row that was not drawn has no height), and the jump is a cut, as it always was: the list is on
/// the message in the moment of the jump, and no move is begun.
#[gpui_kit::test]
fn a_way_over_rows_that_were_never_drawn_is_put_on_at_once_as_it_always_was(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    let ours = messages(cx, &opened.view);
    let target = ours[ours.len() / 3];
    let cut_top = cut_to(&opened, cx, target);
    opened.put(cx, Start::End);
    glide_to(&opened, cx, target);
    assert!(!goes(&opened, cx), "no move is begun");
    assert_eq!(top_of(&opened, cx), cut_top, "the list is on the message before any frame is drawn");
}

/// Where motion is not wanted (Reduce motion, a scripted run) a jump puts the list on its place before any frame is drawn, as it always did: a script that reads
/// the place right after the jump sees the end of it, and no move is begun.
#[gpui_kit::test]
fn where_motion_is_not_wanted_a_jump_puts_the_list_on_its_place_at_once(cx: &mut TestAppContext) {
    let opened = thread(60).open(cx, BIG);
    measured(&opened, cx);
    let ours = messages(cx, &opened.view);
    let target = ours[ours.len() / 3];
    let cut_top = cut_to(&opened, cx, target);
    opened.put(cx, Start::End);
    let quiet = Quiet::on(cx);
    opened.draw(cx);
    glide_to(&opened, cx, target);
    assert!(!goes(&opened, cx), "no move is begun");
    assert_eq!(top_of(&opened, cx), cut_top, "the list is on the message before any frame is drawn");
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.glide_to_end(cx))));
    assert!(cx.update(|cx| opened.view.read(cx).list.read(cx).is_following_tail()), "and the way back to the latest follows the end before any frame");
    assert!(!goes(&opened, cx), "no move is begun");
    drop(quiet);
}
