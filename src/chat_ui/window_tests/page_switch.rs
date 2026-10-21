//! The switch `New message at the top` in a Thread's window (`ChatView::set_new_page`, asked by `page_sends`): with it off a message that is
//! sent from the end of the Thread gets no page and goes where the plain list of a low window puts it, with the older rest under the end of what
//! is written; a Thread that is open takes the switch at its next message, and a page that holds when it is turned off holds until its turn is
//! over, with nothing moved. The agent is told by hand, as in `new_page`. The page itself is in `new_page.rs`, the rule in `tests/page_switch.rs`.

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

    /// The conversation is told by hand: the view is told with it.
    fn hears(&self, events: &[Event], cx: &mut TestAppContext) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
            self.view.update(cx, |view, cx| view.sync(cx));
        });
    }

    /// The switch of the settings, as the window takes it up for a Thread that is open (`Workspace::apply_config`): the next message reads it.
    fn switch(&self, on: bool, cx: &mut TestAppContext) {
        cx.update(|cx| self.view.update(cx, |view, _| view.set_new_page(on)));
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

    fn ends(&self, cx: &mut TestAppContext) {
        self.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    fn top_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).0)
    }

    fn bottom_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).1)
    }

    fn follows(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_following_tail())
    }

    fn holds(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).rest.page.holds())
    }

    fn why(&self, cx: &mut TestAppContext) -> Option<super::super::page::Why> {
        cx.update(|cx| self.view.read(cx).rest.page.why())
    }
}

/// Where the box of the conversation is: its top and its bottom.
fn list_box() -> (f32, f32) {
    let (_, y, _, height, ..) = crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn");
    (y, y + height)
}

#[gpui_kit::test]
fn the_switch_is_on_in_a_thread_that_reads_no_file_and_a_message_sent_from_the_end_has_a_page(cx: &mut TestAppContext) {
    // A Thread made in a test reads no file (`config_of_the_thread` is the default config there): the switch is on, as it is unless the file says not.
    let seen = window_of(cx, 900.0, 16);
    assert!(cx.update(|cx| seen.view.read(cx).gives_pages()), "the switch is on unless the file says it is not");
    let message = seen.sends("Please do the next thing", cx);
    let (list_top, _) = list_box();
    assert!(seen.holds(cx), "the message has a page");
    assert!((seen.top_of(message, cx) - (list_top + S4)).abs() <= 3.0, "it is at the top of the list: {}", seen.top_of(message, cx));
}

#[gpui_kit::test]
fn with_the_switch_off_a_message_sent_from_the_end_is_where_the_plain_list_puts_it_and_the_end_rests_where_it_did(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    seen.switch(false, cx);
    assert!(!cx.update(|cx| seen.view.read(cx).gives_pages()));
    assert!(seen.follows(cx), "the reader is at the end: the list follows it");
    let message = seen.sends("Please do the next thing", cx);
    let (list_top, list_bottom) = list_box();
    assert!(!seen.holds(cx), "no page holds: the switch is off");
    assert!(seen.follows(cx), "the list follows the end, as a plain list does");
    let (top, bottom) = (seen.top_of(message, cx), seen.bottom_of(message, cx));
    assert!(top > list_top + 150.0, "the message is not at the top of the list: {top} for a list from {list_top}");
    // The end of what is written rests about half way down the window, as it did before there was a page: that rest is not the page's.
    let rest = (bottom - list_top) / (list_bottom - list_top);
    assert!((0.35..=0.7).contains(&rest), "the end of the message rests about half way down the list, as it did: {rest:.2} of it");
    // The answer grows into the room under it, and the end goes on resting there; the message does not rise.
    seen.says(28, true, cx);
    seen.says(28, false, cx);
    assert!(!seen.holds(cx) && seen.follows(cx), "still no page, and the list follows the end");
    assert!(seen.top_of(message, cx) > list_top + 150.0, "the message stays low: {}", seen.top_of(message, cx));
    seen.ends(cx);
    assert!(!seen.holds(cx), "no page at the end of the turn either");
}

#[gpui_kit::test]
fn a_page_that_holds_when_the_switch_is_turned_off_holds_until_its_turn_is_over_and_nothing_moves(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    assert!(seen.holds(cx), "the message has a page");
    let line = seen.top_of(message, cx);
    seen.says(28, true, cx);
    // The switch is turned off while the answer is being written: the Thread of the pane takes it up (`Workspace::apply_config`).
    seen.switch(false, cx);
    seen.frames(cx, 3);
    assert!(seen.holds(cx), "the turn that has its page goes on with it: {:?}", seen.why(cx));
    assert!((seen.top_of(message, cx) - line).abs() <= 1.0, "nothing moved when the switch was turned: {} for {line}", seen.top_of(message, cx));
    for said in 0..6 {
        seen.says(28, false, cx);
        assert!(seen.holds(cx), "after {said} sayings the page was let go of: {:?}", seen.why(cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows its end, which would take the page back");
        assert!((seen.top_of(message, cx) - line).abs() <= 1.0, "after {said} sayings the message moved to {}", seen.top_of(message, cx));
    }
    seen.ends(cx);
    assert!((seen.top_of(message, cx) - line).abs() <= 1.0, "the end of the turn moved the message to {}", seen.top_of(message, cx));
}

#[gpui_kit::test]
fn the_message_after_the_switch_is_turned_off_gets_no_page_and_the_one_after_it_is_turned_on_gets_one_again(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    seen.sends("The first, with the switch on", cx);
    assert!(seen.holds(cx), "the first message has a page");
    seen.says(28, true, cx);
    seen.ends(cx);
    let (list_top, _) = list_box();
    // Off, at the end of a turn: the next message is sent from where the reader is (at the end of what was said), and gets no page.
    seen.switch(false, cx);
    let second = seen.sends("The second, with the switch off", cx);
    assert!(!seen.holds(cx), "the second message has no page: {:?}", seen.why(cx));
    assert!(seen.follows(cx), "the list goes to the end and follows it");
    assert!(seen.top_of(second, cx) > list_top + 150.0, "the message is low, at the end: {}", seen.top_of(second, cx));
    seen.says(28, true, cx);
    seen.ends(cx);
    // On again: the third message is sent from the end of the Thread, which is taller than the box, and rises.
    seen.switch(true, cx);
    let third = seen.sends("The third, with the switch on again", cx);
    assert!(seen.holds(cx), "the third message has a page again");
    assert!((seen.top_of(third, cx) - (list_top + S4)).abs() <= 3.0, "it is at the top of the list: {}", seen.top_of(third, cx));
}
