//! The page, in a window, when the reader moves the list by a little after a short answer (`fix5_thread_polish`, audit row F3-3). The
//! answer of a message that got a page is shorter than the room under it, so the end of what was said is in plain view under the
//! message with blank room below it. A small turn of the wheel lets go of the page (the list is the reader's now) but the room stays as it
//! was while he is up in the Thread, and the end of the answer stays in sight: that is still the end for him, so no `Latest` pill is
//! offered for it and the next message rises to the top again, as it did before the wheel.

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
    _guard: WindowGuard,
}

/// A window of a pane that is `height` points tall, with a Thread of `turns` turns at rest (the list follows its end).
fn window_of(cx: &mut TestAppContext, height: f32, turns: usize) -> Seen {
    let (guard, handle, terminal, view) = chat_window(cx, true, self::turns(turns));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(height)));
        window.bounds_changed(cx);
        frames(&view, window, cx, 4);
    })
    .unwrap();
    Seen { handle, terminal, view, _guard: guard }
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

    fn items(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.terminal.read(cx).chat().expect("a conversation").items.len())
    }

    /// The conversation is told by hand: the view is told with it.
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
        })
        .unwrap();
        self.hears(&[Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started], cx);
        // The row of a message has the time of its arrival (the real clock's: a row's box does not read a stepped one).
        self.frames(cx, 2);
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(150));
        self.frames(cx, 3);
        message
    }

    /// The agent says a few words more, and the window draws them.
    fn says(&self, words: usize, first: bool, cx: &mut TestAppContext) {
        self.hears(&[Event::Said { text: "word ".repeat(words), fresh: first }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    fn ends(&self, cx: &mut TestAppContext) {
        self.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// A moment of the clocks that the motion of the window reads (the pill comes up over one).
    fn moment_passes(&self, ms: u64, cx: &mut TestAppContext) {
        let moment = Duration::from_millis(ms);
        cx.executor().advance_clock(moment);
        crate::widgets::advance_clock(moment);
        self.frames(cx, 3);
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

    /// How far the end of the last row is below the box of the list: none when it is in sight, and none either when it was not drawn.
    fn below(&self, cx: &mut TestAppContext) -> Option<f32> {
        let last = self.items(cx) - 1;
        cx.update(|cx| self.view.read(cx).spans.borrow().end_of(last).map(|(below, _)| below))
    }

    fn end_in_sight(&self, cx: &mut TestAppContext) -> bool {
        self.below(cx).is_some_and(|below| below < 0.5)
    }

    fn holds(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).rest.page.holds())
    }

    fn why(&self, cx: &mut TestAppContext) -> Option<super::super::page::Why> {
        cx.update(|cx| self.view.read(cx).rest.page.why())
    }

    fn pill_allowed(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).pill_allowed())
    }

    fn scrolled_up(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_scrolled_up())
    }
}

/// Where the box of the conversation is: its top.
fn list_top() -> f32 {
    let (_, y, ..) = crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn");
    y
}

/// The reader sends from the end of a Thread that is taller than the window, a short answer comes and the turn ends inside the room: the
/// end of the answer is in sight, with the room kept under it. The message that has the page is the item that is returned.
fn short_answer_on_a_page(seen: &Seen, cx: &mut TestAppContext) -> usize {
    let message = seen.sends("Please do the next thing", cx);
    assert!(seen.holds(cx), "a message sent from the end of a tall Thread has a page");
    seen.says(24, true, cx);
    seen.ends(cx);
    assert!(seen.holds(cx), "the turn ended inside the room: the room is kept: {:?}", seen.why(cx));
    assert!(seen.end_in_sight(cx), "the short answer ends in the box, with room under it");
    message
}

#[gpui_kit::test]
fn a_small_scroll_up_after_a_short_answer_offers_no_way_back_while_the_end_is_in_plain_view(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    short_answer_on_a_page(&seen, cx);
    seen.wheel(80.0, cx);
    assert!(!seen.holds(cx), "the reader moved the list: the page is his ({:?})", seen.why(cx));
    assert!(seen.scrolled_up(cx), "and the list is not at its end for the kit: the room is still under the answer");
    assert!(seen.end_in_sight(cx), "the end of the answer is still in plain view: {:?} below the box", seen.below(cx));
    assert!(!seen.pill_allowed(cx), "so there is nothing to go back to the latest for");
    // The pill comes up over a moment of the clock: it is waited for, and it does not come.
    seen.moment_passes(400, cx);
    assert!(!crate::probe::all().contains("chat-latest"), "the end is in plain view: no pill is offered");
}

#[gpui_kit::test]
fn the_next_message_after_a_small_scroll_rises_to_the_top_again(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let first = short_answer_on_a_page(&seen, cx);
    seen.wheel(80.0, cx);
    assert!(!seen.holds(cx), "the page was let go of by the wheel");
    let second = seen.sends("And one more thing", cx);
    assert!(seen.holds(cx), "the reader was at the end, in plain view of it: the second message has its page: {:?}", seen.why(cx));
    let at = seen.top_of(second, cx);
    assert!((at - (list_top() + S4)).abs() <= 3.0, "and it is at the top of the list: {at} for a list from {}", list_top());
    assert!(cx.update(|cx| seen.view.read(cx).spans.borrow().span_of(first).is_none()), "the first message is above it, out of sight");
}

#[gpui_kit::test]
fn a_scroll_up_that_takes_the_end_out_of_sight_still_offers_the_way_back(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    short_answer_on_a_page(&seen, cx);
    seen.wheel(1000.0, cx);
    assert!(!seen.holds(cx), "the page was let go of by the wheel");
    assert!(!seen.end_in_sight(cx), "the end of the answer is below the box: {:?}", seen.below(cx));
    assert!(seen.pill_allowed(cx), "the reader is up in the Thread and may be offered the way back");
    seen.moment_passes(400, cx);
    assert!(crate::probe::all().contains("chat-latest"), "and the pill is up");
}

// The wheel turned up from the end under a page (fix424, after fix413): the way back is there a few frames after it and does not wait for `SETTLE`. The frame that shows
// the move reads the end of the place the list left, which is in plain view, and a script (or a lone notch of a wheel) gets no frame `SETTLE` later: the wait of fix413 made
// the pill come in 250 ms late in a window and never in a scripted one. 60 ms of the clocks is nowhere near it.
#[gpui_kit::test]
fn a_wheel_turned_up_from_the_end_under_a_page_has_the_way_back_long_before_settle(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    short_answer_on_a_page(&seen, cx);
    seen.wheel(1000.0, cx);
    assert!(!seen.end_in_sight(cx), "the end of the answer is below the box: {:?}", seen.below(cx));
    seen.moment_passes(60, cx);
    assert!(crate::probe::all().contains("chat-latest"), "the reader took the list from its end with his own hand, and the pill is up 60 ms after: it does not wait for SETTLE");
}

/// What the window has written so far to the record of the pill (`pill_flips`), the oldest first.
fn flips_so_far() -> Vec<crate::chat_ui::pill_flips::Flip> {
    std::fs::read_to_string(crate::chat_ui::pill_flips::path()).unwrap_or_default().lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}

// THE RECORD OF THE PILL (fix392, `pill_flips`). A window of the tests orders its frames so that a pill that is offered for ONE frame is not seen drawn, so the wait of
// `Page::pill` is a test of the machine here and no proof that the blink over the field is gone: what a real window does is told by the file that this one reads. A reader
// who goes far back under a page flips the raw word of `pill_allowed` to true, and the line says that a page owns the end in that frame and that the kit was NOT told to
// draw the pill in it: the first frame waits, and the way back comes in the frame after, which `a_scroll_up_that_takes_the_end_out_of_sight_still_offers_the_way_back`
// has drawn.
#[gpui_kit::test]
fn the_flip_of_a_reader_who_went_far_back_under_a_page_is_a_line_that_says_the_kit_was_told_to_wait(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    short_answer_on_a_page(&seen, cx);
    let _ = std::fs::remove_file(crate::chat_ui::pill_flips::path());
    seen.wheel(1000.0, cx);
    assert!(seen.pill_allowed(cx), "the reader is up in the Thread: the raw word says that the way back may be offered");
    let flips = flips_so_far();
    let up = flips.iter().find(|flip| flip.raw).unwrap_or_else(|| panic!("the raw word flipped to true in the frames after the wheel, and it is a line: {flips:?}"));
    assert!(up.owns_end, "the room that the page left is the page's end: {flips:?}");
    assert!(!up.offered, "the first frame in which the end is out of sight waits for a second one: {flips:?}");
}
