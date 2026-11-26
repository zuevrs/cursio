//! The page, in a window: a message that the reader sends from the end of the Thread rises to the top of the list like a new page, the
//! answer grows under it into a clear room, and nothing moves by itself while it grows (`chat_ui/page.rs`). The agent is told by hand: a
//! turn is the echo of the message, `Started`, and words that are said a few at a time; a frame is drawn between them, and the executor
//! runs between two steps (the text of a row is laid out by a task: a row that is told more words is as tall as it was until it has run).

use super::*;
use crate::chat::How;

fn turns(turns: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..turns {
        said.push(Event::User { text: format!("Question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Paragraph {n}: {}", "word ".repeat(30)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// What a test holds of its window.
struct Seen {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
    _clock: crate::widgets::TestStepClockGuard,
    _guard: WindowGuard,
}

/// A window of a pane that is `height` points tall, with a Thread of `turns` turns at rest (the list follows its end).
fn window_of(cx: &mut TestAppContext, height: f32, turns: usize) -> Seen {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, terminal, view) = chat_window(cx, true, self::turns(turns));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(height)));
        window.bounds_changed(cx);
        frames(&view, window, cx, 4);
    })
    .unwrap();
    Seen { handle, terminal, view, _clock: clock, _guard: guard }
}

/// `n` frames of the window.
fn frames(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, n: usize) {
    for _ in 0..n {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
}

impl Seen {
    fn frames(&self, cx: &mut TestAppContext, n: usize) {
        cx.update_window(self.handle, |_, window, cx| frames(&self.view, window, cx, n)).unwrap();
    }

    /// How many items the conversation has.
    fn items(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.terminal.read(cx).chat().expect("a conversation").items.len())
    }

    /// The conversation is told by hand: the view is told with it (inside a window's update the notice of the pane that it listens by
    /// comes after the step).
    fn hears(&self, events: &[Event], cx: &mut TestAppContext) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
            self.view.update(cx, |view, cx| view.sync(cx));
        });
    }

    /// The reader writes `words` in the field and sends them; the agent's side takes them in and begins to work. The message is the item
    /// after those that there were: its number.
    fn sends(&self, words: &str, cx: &mut TestAppContext) -> usize {
        let message = self.items(cx);
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
            assert_eq!(self.view.read(cx).draft(cx), "", "the words were sent");
        })
        .unwrap();
        self.hears(&[Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started], cx);
        self.arrives(cx);
        message
    }

    /// The row of a message has the time of its arrival (`Tempo::ARRIVE`, 120 ms on `widgets::now()`).
    fn arrives(&self, cx: &mut TestAppContext) {
        self.frames(cx, 2);
        cx.run_until_parked();
        crate::widgets::advance_clock(Duration::from_millis(150));
        self.frames(cx, 3);
    }

    /// The agent says a few words more (the first of them begin the answer, the rest go on with it), and the window draws them.
    fn says(&self, words: usize, first: bool, cx: &mut TestAppContext) {
        self.hears(&[Event::Said { text: "word ".repeat(words), fresh: first }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// The agent goes on with a paragraph of its own: a block more for the answer (from a certain length each block is a row of its own).
    fn says_a_paragraph(&self, words: usize, cx: &mut TestAppContext) {
        self.hears(&[Event::Said { text: format!("\n\n{}", "word ".repeat(words)), fresh: false }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// The time it takes to read what was said: a piece of words is let into view over 300 ms at most (`reveal::governor`), drawn a frame at a time as a
    /// window draws it. An answer is paced under a page too, since the reader is at the end there (b977), so a test that says a long answer in a hurry and
    /// waits for it to come to the foot lets the time of its reading go by, as the agent's own time does.
    fn reads(&self, cx: &mut TestAppContext) {
        for _ in 0..22 {
            let moment = Duration::from_millis(16);
            cx.executor().advance_clock(moment);
            crate::widgets::advance_clock(moment);
            self.frames(cx, 1);
        }
        self.frames(cx, 2);
    }

    /// A moment of the clocks that the motion of the window reads (the pill comes up over one).
    fn moment_passes(&self, ms: u64, cx: &mut TestAppContext) {
        let moment = Duration::from_millis(ms);
        cx.executor().advance_clock(moment);
        crate::widgets::advance_clock(moment);
        self.frames(cx, 3);
    }

    fn ends(&self, cx: &mut TestAppContext) {
        self.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// A turn of the wheel, `by` points: positive takes the reader up in the conversation.
    fn wheel(&self, by: f32, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: gpui_kit::point(px(430.0), px(300.0)),
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            });
            window.dispatch_event(event, cx);
            frames(&self.view, window, cx, 3);
        })
        .unwrap();
    }

    fn top_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).0)
    }

    fn bottom_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).1)
    }

    /// How far the end of the last row is below the box of the list: none when it is in sight, and none either when it was not drawn
    /// (its last block is below the box).
    fn below(&self, cx: &mut TestAppContext) -> Option<f32> {
        let last = self.items(cx) - 1;
        cx.update(|cx| self.view.read(cx).spans.borrow().end_of(last).map(|(below, _)| below))
    }

    fn follows(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_following_tail())
    }

    fn scrolled_up(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_scrolled_up())
    }

    fn holds(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).rest.page.holds())
    }

    fn kept(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).rest.page.kept())
    }

    fn why(&self, cx: &mut TestAppContext) -> Option<super::super::page::Why> {
        cx.update(|cx| self.view.read(cx).rest.page.why())
    }

    fn pill_allowed(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).pill_allowed(cx))
    }
}

/// Where the box of the conversation is: its top and its bottom.
fn list_box() -> (f32, f32) {
    let (_, y, _, height, ..) = crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn");
    (y, y + height)
}

/// The reader sends from the end of a Thread that is taller than the window, in a tall pane, and the turn begins: the page is up, and its
/// message has had its frames. The message is the item that is returned.
fn sent_from_the_end(seen: &Seen, cx: &mut TestAppContext) -> usize {
    assert!(seen.follows(cx), "the reader is at the end: the list follows it");
    seen.sends("Please do the next thing", cx)
}

#[gpui_kit::test]
fn a_message_sent_from_the_end_of_the_thread_is_at_the_top_of_the_list_and_the_answer_grows_under_it(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    let (list_top, _) = list_box();
    assert!(seen.holds(cx), "a message sent from the end of a Thread that is taller than the window has a page");
    let line = seen.top_of(message, cx);
    assert!((line - (list_top + S4)).abs() <= 3.0, "the message is at the top of the list: {line} for a list from {list_top}");
    assert!(!seen.follows(cx), "and the list does not follow the end under it");
    // The answer grows into the room, a few words at a time, until it comes to the bottom of the box.
    // Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the loop went on while the end was in sight and past it, with the page
    // holding the message at its line while the answer was longer than the room. The room is used up where the end comes to the foot, and there the page
    // lets go for the follow (`Held::outgrown`): the loop ends in the saying that does it, and what the page promised up to it is asserted as before.
    let (answer, mut end, mut said) = (message + 1, 0.0_f32, 0);
    while said < 60 {
        seen.says(28, said == 0, cx);
        seen.reads(cx);
        said += 1;
        if seen.why(cx) == Some(super::super::page::Why::Followed) {
            break;
        }
        let now = seen.bottom_of(answer, cx);
        assert!(now >= end - 0.5, "after {said} sayings the end of what was written went up, from {end} to {now}");
        end = now;
        assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "after {said} sayings the message moved to {}", seen.top_of(message, cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows the end (it would take the page back)");
        assert!(seen.holds(cx), "after {said} sayings the page was let go of: {:?}", seen.why(cx));
        if seen.below(cx).is_some_and(|below| below < 0.5) {
            assert!(!seen.pill_allowed(cx), "after {said} sayings the end is in sight: there is no way back to the latest to offer");
        }
        assert_eq!(cx.update(|cx| seen.view.read(cx).unread), 0, "nothing in the conversation is new to a reader who is at its end");
    }
    assert!(said > 10, "the room was a good deal of the window: {said} sayings fit in it");
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Followed), "the answer came to the foot: the page was let go of for the follow of its end");
    assert!(seen.follows(cx) && !seen.holds(cx), "and the list follows the end from there");
}

#[gpui_kit::test]
fn no_way_back_to_the_latest_is_offered_while_the_end_of_the_answer_is_in_sight(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    sent_from_the_end(&seen, cx);
    for said in 0..4 {
        seen.says(28, said == 0, cx);
    }
    assert!(seen.below(cx).is_some_and(|below| below < 0.5), "the end of what was written is in the box");
    assert!(seen.scrolled_up(cx), "the list is not at its end for the kit (the room is under the answer)");
    // The pill comes up over a moment of the clock: it is waited for, and it does not come, because the reader is at the end.
    seen.moment_passes(400, cx);
    assert!(!crate::probe::all().contains("chat-latest"), "the reader is at the end of what was written: no pill is offered");
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): a long answer, said for as long as it takes to be longer than the whole window,
// held the message at its line to the end, the list never followed its end and the way back to the latest was offered under it. The room under the
// message is the room that there is: where the answer is longer than it the page lets go in the frame in which the end comes to the foot, the list
// follows the end from there, and the reader, who is at it, is offered no way back. Until that frame the follow does not take the page back, as before.
// (The study measured the follow back at 10 s of a stand-in that says 600 words at 40 a second.)
#[gpui_kit::test]
fn the_follow_does_not_take_the_page_back_while_the_answer_fits_and_has_the_end_when_it_does_not(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    let line = seen.top_of(message, cx);
    let mut handed = None;
    for said in 0..60 {
        seen.says(28, said == 0, cx);
        seen.reads(cx);
        if seen.why(cx) == Some(super::super::page::Why::Followed) {
            handed = Some(said);
            break;
        }
        assert!(!seen.follows(cx), "after {said} sayings the list follows its end before the room is used: {:?}", seen.why(cx));
        assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "after {said} sayings the message moved to {}", seen.top_of(message, cx));
    }
    let handed = handed.expect("the answer was longer than the window: the page was let go of for the follow of its end");
    assert!(handed > 10, "the room held a good deal of the answer: {handed} sayings");
    assert!(seen.follows(cx) && !seen.holds(cx), "the list follows the end from there");
    // The answer goes on, and the end of it stays at the foot.
    for said in 0..10 {
        seen.says(28, false, cx);
        seen.moment_passes(300, cx);
        let below = seen.below(cx);
        assert!(below.is_some_and(|below| below <= 0.5), "after {said} more sayings the end is {below:?} below the foot");
        assert!(seen.follows(cx), "after {said} more sayings the list does not follow its end");
    }
    // The page is let go of, so `pill_allowed` (which is about a page that reads its end) has nothing to say: the reader is at the end for the kit.
    assert!(!seen.scrolled_up(cx), "the reader is at the end of the answer: no way back to the latest is offered");
    assert!(!crate::probe::all().contains("chat-latest"), "and no pill is up");
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the paragraphs went on past the foot with the page holding the message at its
// line and the list never following. The follow that the page holds off is the kit's own (`motion::goes_to_end`: a row that comes while the end of the
// one before is no more than a row below the box), and it is held off still, so up to the paragraph that comes to the foot nothing follows and nothing
// moves; the paragraph that comes to it is what the page lets go of for the follow (`Why::Followed`), and that is the page's own call, not the kit's.
#[gpui_kit::test]
fn a_paragraph_that_begins_with_the_end_at_the_bottom_edge_does_not_take_the_page_back_before_the_room_is_used(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    let line = seen.top_of(message, cx);
    // The answer is said a paragraph at a time. Past 1,200 bytes each paragraph is a row of its own, and a row that comes while the end of the
    // one before is no more than a row below the box is what the list goes to the end for (`motion::goes_to_end`): the follow that the page holds off.
    let mut handed = false;
    for said in 0..30 {
        if said == 0 {
            seen.says(40, true, cx);
        } else {
            seen.says_a_paragraph(40, cx);
        }
        seen.reads(cx);
        if seen.why(cx) == Some(super::super::page::Why::Followed) {
            handed = true;
            break;
        }
        assert!(!seen.follows(cx), "after {said} paragraphs the list follows its end: {:?}", seen.why(cx));
        assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "after {said} paragraphs the message moved to {}", seen.top_of(message, cx));
        assert!(seen.holds(cx), "after {said} paragraphs the page was let go of: {:?}", seen.why(cx));
    }
    assert!(handed, "the answer was longer than the room: the page was let go of for the follow of its end");
    assert!(seen.follows(cx) && !seen.holds(cx), "the list follows the end from there");
}

#[gpui_kit::test]
fn a_message_sent_from_scrolled_up_is_where_it_is_today(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    cx.update(|cx| seen.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(3, cx))));
    seen.frames(cx, 3);
    assert!(seen.scrolled_up(cx), "the reader scrolled up");
    let message = seen.sends("A word from the middle of the Thread", cx);
    assert!(!seen.holds(cx), "a message sent from scrolled up has no page");
    assert!(seen.follows(cx), "the list goes to the end, as it did, and follows it");
    let (list_top, _) = list_box();
    assert!(seen.top_of(message, cx) > list_top + 150.0, "the message is at the end, not at the top: {}", seen.top_of(message, cx));
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579: «когда пишешь сообщение - надо чтобы сдвигалось все как в курсоре»): a Thread
// whose whole conversation was in sight had no page to turn, and the message came under what there was. A message goes to the top of the list in every
// Thread, as Cursor's does: what there was is above it, one scroll away.
#[gpui_kit::test]
fn a_thread_that_is_shorter_than_the_window_has_a_page_too(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 2);
    let message = seen.sends("A word in a short Thread", cx);
    assert!(seen.holds(cx), "a message sent into a Thread whose whole conversation is in sight has a page, as any other");
    let (list_top, _) = list_box();
    assert!((seen.top_of(message, cx) - (list_top + S4)).abs() <= 3.0, "the message is at the top of the list: {}", seen.top_of(message, cx));
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): a pane of 600 points had no room to keep under the end, and the list went to the
// end. The room is what the pane has left under the message, and a low pane has it too: the message is at the top and the answer grows under it.
#[gpui_kit::test]
fn a_pane_that_is_not_tall_has_a_page_too(cx: &mut TestAppContext) {
    let seen = window_of(cx, 600.0, 16);
    let message = seen.sends("A word in a low pane", cx);
    assert!(seen.holds(cx), "a pane of 600 points has a page as a tall one has");
    assert!(!seen.follows(cx), "the list does not go to the end under it");
    let (list_top, _) = list_box();
    assert!((seen.top_of(message, cx) - (list_top + S4)).abs() <= 3.0, "the message is at the top of the list: {}", seen.top_of(message, cx));
}

#[gpui_kit::test]
fn when_the_turn_ends_inside_the_room_the_room_stays_and_nothing_jumps(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    for said in 0..8 {
        seen.says(30, said == 0, cx);
    }
    let answer = message + 1;
    let (line, end) = (seen.top_of(message, cx), seen.bottom_of(answer, cx));
    let (_, list_bottom) = list_box();
    assert!(end < list_bottom - 100.0, "the answer is shorter than the room: it ends at {end} in a list that ends at {list_bottom}");
    seen.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
    for frame in 0..30 {
        seen.frames(cx, 1);
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(16));
        assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "frame {frame} after the end: the message moved to {}", seen.top_of(message, cx));
        assert!((seen.bottom_of(answer, cx) - end).abs() <= 1.5, "frame {frame} after the end: the end of the answer moved to {}", seen.bottom_of(answer, cx));
    }
    assert!(seen.holds(cx) && seen.kept(cx), "the room is kept: {:?}", seen.why(cx));
    assert!(!seen.follows(cx), "and the list does not follow an end that was not left");
}

#[gpui_kit::test]
fn a_wheel_after_the_turn_takes_the_kept_room_and_the_rows_go_where_the_reader_takes_them(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    for said in 0..6 {
        seen.says(30, said == 0, cx);
    }
    seen.ends(cx);
    assert!(seen.kept(cx), "the turn ended inside the room: {:?}", seen.why(cx));
    let before = seen.top_of(message, cx);
    seen.wheel(80.0, cx);
    let after = seen.top_of(message, cx);
    assert!(!seen.holds(cx), "the reader moved the list: the page is his");
    assert!(after - before > 40.0 && after - before < 200.0, "the rows went by what the wheel said: {before} to {after}");
    for frame in 0..10 {
        seen.frames(cx, 1);
        assert!((seen.top_of(message, cx) - after).abs() <= 0.5, "frame {frame} after the wheel: the rows were moved by the room that is left, to {}", seen.top_of(message, cx));
    }
}

#[gpui_kit::test]
fn a_wheel_in_the_middle_of_the_turn_takes_the_page_and_the_answer_goes_on_below(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    for said in 0..4 {
        seen.says(30, said == 0, cx);
    }
    let before = seen.top_of(message, cx);
    seen.wheel(80.0, cx);
    let after = seen.top_of(message, cx);
    assert!(!seen.holds(cx), "the reader moved the list in the middle of the turn: the page is his");
    assert!(after - before > 40.0 && after - before < 200.0, "the rows went by what the wheel said: {before} to {after}");
    // The answer goes on: it does not take him back to the end, and nothing under him moves for the room.
    for said in 0..10 {
        seen.says(30, false, cx);
        assert!((seen.top_of(message, cx) - after).abs() <= 0.5, "after {said} more sayings the rows moved to {}", seen.top_of(message, cx));
        assert!(!seen.follows(cx), "after {said} more sayings the list follows its end");
    }
}

#[gpui_kit::test]
fn a_message_sent_after_a_page_has_the_page_and_the_one_before_is_let_go_of(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let first = sent_from_the_end(&seen, cx);
    for said in 0..5 {
        seen.says(30, said == 0, cx);
    }
    seen.ends(cx);
    assert!(seen.kept(cx), "the turn ended inside the room: {:?}", seen.why(cx));
    // The end of the answer is in sight under the kept room: it is the end of the Thread, and the reader is at it.
    let second = seen.sends("And one more thing", cx);
    let (list_top, _) = list_box();
    assert!(seen.holds(cx), "the second message has its page: {:?}", seen.why(cx));
    assert!((seen.top_of(second, cx) - (list_top + S4)).abs() <= 3.0, "and it is at the top: {}", seen.top_of(second, cx));
    assert!(cx.update(|cx| seen.view.read(cx).spans.borrow().span_of(first).is_none()), "and the first is above it, out of sight");
}

#[gpui_kit::test]
fn a_thread_that_is_cut_or_switched_lets_go_of_the_page(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    sent_from_the_end(&seen, cx);
    seen.says(30, true, cx);
    assert!(seen.holds(cx));
    // Another session is opened in the pane: the conversation begins again.
    let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }];
    events.extend(turns(3));
    seen.hears(&events, cx);
    assert!(!seen.holds(cx), "a Thread that began again has no message of the one that was: it is let go of when the conversation is read, not a frame later");
    seen.frames(cx, 3);
    assert!(!seen.holds(cx), "and none comes back");
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Switched));
}

#[gpui_kit::test]
fn a_thread_that_began_again_with_more_items_than_the_message_has_is_let_go_of_for_that_and_not_for_where_a_row_is(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    seen.says(30, true, cx);
    assert!(seen.holds(cx));
    // The other conversation has a row for the number of the message too: the geometry of the list would let go of the page for a reason
    // of its own (the row is somewhere else) and the call that says the Thread is another one is what the page is let go of for.
    let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }];
    events.extend(turns(message / 3 + 6));
    seen.hears(&events, cx);
    assert!(seen.items(cx) > message + 1, "the new conversation has an item of the number of the message");
    assert!(!seen.holds(cx), "the page is not held for a message that is not in the conversation");
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Switched));
}

/// Mended to the new fact (`build120_thread_calm`, t1): a thought is ONE line while it is thought and one line after it, so nothing folds when
/// the answer begins and nothing comes up under the page. It was a thought of some lines that folded to its first line over a moment, and the
/// end of the content came up by all that it gave up; the page is held through the answer as before, and the thought is as tall at the end.
#[gpui_kit::test]
fn a_thought_that_folds_nothing_when_the_answer_begins_does_not_take_the_page(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    let line = seen.top_of(message, cx);
    // The agent thinks first, for some lines of words (the row is one line while the thought goes on), and then begins its answer.
    seen.hears(&[Event::Thought { text: "I need to look at how the loader reads a session. ".repeat(18) }], cx);
    seen.frames(cx, 3);
    cx.run_until_parked();
    seen.frames(cx, 3);
    assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "the thought grew under the message: {}", seen.top_of(message, cx));
    let thought = message + 1;
    let open = seen.bottom_of(thought, cx) - seen.top_of(thought, cx);
    seen.hears(&[Event::Said { text: "The answer begins here, ".repeat(6), fresh: true }], cx);
    for frame in 0..60 {
        seen.frames(cx, 1);
        cx.run_until_parked();
        crate::widgets::advance_clock(Duration::from_millis(16));
        assert!((seen.top_of(message, cx) - line).abs() <= 1.5, "frame {frame} of the answer: the message moved to {}", seen.top_of(message, cx));
        assert!(!seen.follows(cx), "frame {frame} of the answer: the list follows its end: {:?}", seen.why(cx));
    }
    assert!(seen.holds(cx), "the page holds through the answer: {:?}", seen.why(cx));
    let after = seen.bottom_of(thought, cx) - seen.top_of(thought, cx);
    assert!((after - open).abs() <= 1.0, "the thought folded nothing: {open} tall and then {after}");
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the list stood at the message while the answer ran on below the box, and a reader
// who scrolled on, down, found the question in the pinned bar. The list follows the end of an answer that is longer than the room, so the reader is at
// the end of it and the question is far above; it is a turn of the wheel UP that takes him into the middle of the answer, and there the pinned bar has
// the question, as it has for any answer that is read from the middle.
#[gpui_kit::test]
fn a_reader_who_scrolls_up_into_a_long_answer_finds_the_question_in_the_pinned_bar(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = sent_from_the_end(&seen, cx);
    for said in 0..60 {
        seen.says(30, said == 0, cx);
        // The words of an answer that is being written come into view by the clock (`reveal`), a few at a time, and its task runs when the
        // executor is let to: time goes by for them, as it does in a window.
        seen.moment_passes(120, cx);
        cx.run_until_parked();
    }
    seen.ends(cx);
    for _ in 0..12 {
        cx.run_until_parked();
        seen.moment_passes(100, cx);
    }
    assert!(seen.follows(cx) && !seen.holds(cx), "the answer was longer than the room: the list follows its end, and the page is let go of");
    let answer = message + 1;
    let tall = seen.bottom_of(answer, cx) - seen.top_of(answer, cx);
    assert!(tall > list_box().1 - list_box().0 + 420.0, "the answer is longer than the box and a turn of the wheel: {tall} tall");
    seen.wheel(420.0, cx);
    assert!(!seen.follows(cx), "the reader went up: the end is not followed any more");
    let names = crate::probe::all();
    assert!(
        names.contains("chat-sticky-prompt"),
        "the question went off the top and the pinned bar takes it, as it does for any answer that is read from the middle: {}",
        names.lines().filter(|line| line.contains("chat-")).take(30).collect::<Vec<_>>().join(" | ")
    );
}
