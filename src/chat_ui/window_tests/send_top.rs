//! The message that the reader sends goes up to the top of the list, whatever the pane and whatever the Thread (`fix208_thread_send_to_top`, the
//! owner's A579: "when you write a message everything shifts up, as in Cursor"). It was so only in a pane of 700 points or more and in a Thread that
//! was taller than its box (`chat_ui/page.rs`); now it is every send from the end of the Thread, the first message of an empty Thread too. The room
//! under the end is a space that is no row (its probe is `chat-send-room`), the answer grows into it with nothing in the view moving, and when the
//! answer is longer than the room the space is gone and the view follows the end as it does for any other turn. The agent is told by hand, as in
//! `new_page.rs`: a turn is the echo of the message, `Started`, and words that are said a few at a time.

use super::*;
use crate::chat::How;

mod hand_over;
mod markdown;
mod second_message;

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

/// A window of a pane that is `width` by `height` points, with a Thread of `turns` turns at rest (the list follows its end).
fn window_at(cx: &mut TestAppContext, width: f32, height: f32, turns: usize) -> Seen {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, terminal, view) = chat_window(cx, true, self::turns(turns));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        frames(&view, window, cx, 4);
    })
    .unwrap();
    Seen { handle, terminal, view, _clock: clock, _guard: guard }
}

fn window_of(cx: &mut TestAppContext, height: f32, turns: usize) -> Seen {
    window_at(cx, 860.0, height, turns)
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

    /// The moments of the clock that the motion of the window reads, drawn as a window draws them: a frame at the start of each step.
    fn moment_passes(&self, ms: u64, cx: &mut TestAppContext) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(16);
            let moment = Duration::from_millis(step);
            cx.executor().advance_clock(moment);
            crate::widgets::advance_clock(moment);
            self.frames(cx, 1);
            left -= step;
        }
        self.frames(cx, 2);
    }

    /// One tick of a script that steps motion by hand (`tick N`): the clock goes `ms` on and ONE frame is drawn, as the stepped scripts of the looks draw them.
    fn ticks(&self, ms: u64, cx: &mut TestAppContext) {
        crate::widgets::advance_clock(Duration::from_millis(ms));
        self.frames(cx, 1);
    }

    /// The reader writes `words` in the field and sends them, and the agent's side takes them in and begins to work, as it does for a real
    /// turn. The row of a message has the time of its arrival and the move to the top is of 200 ms: both are waited out. The message is the item
    /// after those that there were: its number.
    fn sends(&self, words: &str, cx: &mut TestAppContext) -> usize {
        let message = self.sends_now(words, cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.moment_passes(400, cx);
        message
    }

    /// `sends`, with no time let go by after it: what is on the screen at the very moment of the send.
    fn sends_now(&self, words: &str, cx: &mut TestAppContext) -> usize {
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
        self.frames(cx, 2);
        message
    }

    /// The agent says a few words more (the first of them begin the answer, the rest go on with it), and the window draws them.
    fn says(&self, words: usize, first: bool, cx: &mut TestAppContext) {
        self.says_text(&"word ".repeat(words), first, cx);
    }

    /// `says`, with the words as they are given.
    fn says_text(&self, text: &str, first: bool, cx: &mut TestAppContext) {
        self.hears(&[Event::Said { text: text.into(), fresh: first }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// The reader sends words and the first chunk of the answer comes in the same breath as the message is told: one hearing, as an agent that has its
    /// whole answer ready says it (the stand-in of the b980 looks). The message is the item after those that there were.
    fn sends_with_chunk(&self, words: &str, chunk: &str, cx: &mut TestAppContext) -> usize {
        let message = self.items(cx);
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
        })
        .unwrap();
        let said = Event::Said { text: chunk.into(), fresh: true };
        self.hears(&[Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started, said], cx);
        self.frames(cx, 3);
        cx.run_until_parked();
        message
    }

    /// The turn is over.
    fn ends(&self, cx: &mut TestAppContext) {
        self.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.moment_passes(400, cx);
    }

    /// The time it takes to read what was said: a piece of words is let into view over 300 ms at most and a step more (`reveal::governor`), and what is in view is
    /// never further behind than that. An answer is paced under a page too, since the reader is at the end there (b977), so a test that says a long answer in a hurry lets
    /// the time of its reading go by, as the agent's own time does.
    fn reads(&self, cx: &mut TestAppContext) {
        self.moment_passes(340, cx);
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

    fn resize(&self, width: f32, height: f32, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
            frames(&self.view, window, cx, 4);
        })
        .unwrap();
        cx.run_until_parked();
        self.moment_passes(400, cx);
    }

    fn top_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).0)
    }

    fn bottom_of(&self, item: usize, cx: &mut TestAppContext) -> f32 {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).unwrap_or_else(|| panic!("the row of item {item} was drawn")).1)
    }

    /// How far the end of the last row is below the box of the list: none when it is in sight, and none either when it was not drawn.
    fn below(&self, cx: &mut TestAppContext) -> Option<f32> {
        let last = self.items(cx) - 1;
        cx.update(|cx| self.view.read(cx).spans.borrow().end_of(last).map(|(below, _)| below))
    }

    /// How far the end of the last row is below the foot of the list, negative while it is above it (the room is in view): none when it was not drawn.
    fn gap(&self, cx: &mut TestAppContext) -> Option<f32> {
        let last = self.items(cx) - 1;
        cx.update(|cx| self.view.read(cx).spans.borrow().end_gap(last))
    }

    fn follows(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_following_tail())
    }

    fn holds(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).rest.page.holds())
    }

    /// Why the page was let go of last, when it was.
    fn why(&self, cx: &mut TestAppContext) -> Option<super::super::page::Why> {
        cx.update(|cx| self.view.read(cx).rest.page.why())
    }

    /// The space under the end of the Thread that a message that was sent has: its box, when it is drawn.
    fn room(&self) -> Option<(f32, f32)> {
        crate::probe::drawn_of("chat-send-room").map(|(_, y, _, height, ..)| (y, height))
    }
}

/// Where the box of the conversation is: its top and its bottom.
fn list_box() -> (f32, f32) {
    let (_, y, _, height, ..) = crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn");
    (y, y + height)
}

/// How far under the top of the list the row of `item` stands.
fn line_of(seen: &Seen, item: usize, cx: &mut TestAppContext) -> f32 {
    seen.top_of(item, cx) - list_box().0
}

#[gpui_kit::test]
fn a_message_sent_in_a_pane_under_700_points_goes_to_the_top_of_the_list(cx: &mut TestAppContext) {
    let seen = window_of(cx, 600.0, 16);
    let message = seen.sends("A word in a low pane", cx);
    let line = line_of(&seen, message, cx);
    assert!((line - BLOCK_GAP).abs() <= 1.0, "the message stands a gap under the top of the list: {line}");
    assert!(!seen.follows(cx), "the list does not follow the end under it: the room is under the message");
}

#[gpui_kit::test]
fn a_message_sent_into_a_thread_that_fits_the_box_goes_to_the_top_of_the_list(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 2);
    let message = seen.sends("A word in a short Thread", cx);
    let line = line_of(&seen, message, cx);
    assert!((line - BLOCK_GAP).abs() <= 1.0, "the message stands a gap under the top of the list, the rows before it gone up out of sight: {line}");
    assert!(cx.update(|cx| seen.view.read(cx).spans.borrow().span_of(0).is_none()), "the question before it is above the box, one scroll away");
}

#[gpui_kit::test]
fn the_first_message_of_an_empty_thread_goes_to_the_top_of_the_list(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 0);
    let message = seen.sends("The first words of this Thread", cx);
    assert_eq!(message, 0, "the first item of the Thread");
    let line = line_of(&seen, message, cx);
    assert!((line - BLOCK_GAP).abs() <= 1.0, "the first message stands a gap under the top of the list: {line}");
}

// THE QUESTION THAT IS ANSWERED (b981): the card of a question stands over the field and takes its height from the box of the list; when it is answered it goes, and the
// box is that much taller in one frame. The room that a page keeps under the end was worked out for the box of the frame before, and a box that grew by more than the
// reserve of the page left the content shorter than the box: the list followed the end from the next frame on, the message stood above its line for a moment and the
// page was let go.

/// The card of a question that is tall: a few lines of what it is about and four ways to answer.
fn a_tall_question() -> Event {
    Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![
            Detail::File("src/lib.rs".into()),
            Detail::Same("pub fn parse(input: &str) -> Vec<&str> {".into()),
            Detail::Removed("    let parts = input.split(',');".into()),
            Detail::Same("    parts.collect()".into()),
        ],
        offers: vec!["Hand-written".into(), "nom".into(), "pest".into(), "winnow".into()],
        shape: chat::Shape::default(),
    }
}

impl Seen {
    /// The agent asks, the window shows the card, and the Thread rests under it.
    fn is_asked(&self, ask: Event, cx: &mut TestAppContext) {
        self.hears(&[ask], cx);
        cx.update_window(self.handle, |_, window, cx| self.view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
        self.frames(cx, 3);
        self.moment_passes(400, cx);
    }

    /// What the window is told of the answer (the card goes, and what the agent says after it, when it says it in one breath), in ONE frame as a window draws it, and the
    /// two frames that the marks of the window ask for after it.
    fn is_told(&self, told: Vec<Event>, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            self.view.update(cx, |view, cx| {
                view.sync(cx);
                view.ask_sync(window, cx);
            });
            window.render_frame(cx);
        })
        .unwrap();
        self.frames(cx, 2);
    }
}

fn skipped() -> Event {
    Event::Answered { id: 7, label: Some("Skipped".into()), ok: true }
}

#[gpui_kit::test]
fn a_box_that_grows_by_more_than_the_reserve_when_a_question_is_answered_leaves_the_message_at_its_line(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 780.0, 0);
    let message = seen.sends("pick one", cx);
    assert!(seen.holds(cx) && !seen.follows(cx), "the message was sent from the end: the page holds");
    seen.is_asked(a_tall_question(), cx);
    assert!(seen.holds(cx), "the page holds under the card of the question");
    let (line, box_was) = (line_of(&seen, message, cx), list_box());
    seen.is_told(vec![skipped(), Event::Said { text: "You did not answer.".into(), fresh: true }], cx);
    let box_is = list_box();
    assert!(
        (box_is.1 - box_is.0) - (box_was.1 - box_was.0) > page::RESERVE + 100.0,
        "the card was tall: the box grew by more than the page keeps in reserve, {box_was:?} to {box_is:?}"
    );
    let line_is = line_of(&seen, message, cx);
    assert!((line_is - line).abs() <= 1.0, "the message stands where it stood: {line} before, {line_is} in the frames after the answer");
    assert!(seen.holds(cx) && !seen.follows(cx), "the page holds and the list does not follow the end");
    assert!(seen.room().is_some(), "the room under the end is the page's still");
}

impl Seen {
    /// `is_told`, with the window made `height` points tall in the same frame: the card goes and the window grows with no frame between the two, as a window that is dragged or
    /// zoomed while the answer comes in shows them.
    fn is_told_while_the_window_grows(&self, told: Vec<Event>, width: f32, height: f32, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            self.view.update(cx, |view, cx| {
                view.sync(cx);
                view.ask_sync(window, cx);
            });
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_window_that_grows_in_the_frame_that_a_question_is_answered_leaves_the_message_at_its_line(cx: &mut TestAppContext) {
    // b997 (a study): the foot of the list moves by what the card gives back AND by what the window grew, in one frame, and the room of a page that holds could take the window's
    // growth at two places (`list_bottom_now` before the rows are laid out, the move that `card_mark` sees after). The window grows by 150 points here, more than the 96 that the
    // page keeps in reserve, so that a growth left out of the room would show as a message that goes in the frame (the test above has the card alone). The Thread has twelve
    // turns before the message: the list is scrolled to it, and a room that is short moves the line, where a message that is the first item stands at the top of the list
    // whatever room there is under it.
    let _glide = Gliding::on();
    let seen = window_of(cx, 780.0, 12);
    let message = seen.sends("pick one", cx);
    seen.is_asked(a_tall_question(), cx);
    assert!(seen.holds(cx), "the page holds under the card of the question");
    let (line, box_was) = (line_of(&seen, message, cx), list_box());
    assert!(cx.update(|cx| seen.view.read(cx).spans.borrow().span_of(0).is_none()), "the turns before the message are above the box: the list is scrolled to it");
    seen.is_told_while_the_window_grows(vec![skipped(), Event::Said { text: "You did not answer.".into(), fresh: true }], 860.0, 930.0, cx);
    let box_is = list_box();
    assert!(
        (box_is.1 - box_is.0) - (box_was.1 - box_was.0) > page::RESERVE + 100.0 + 100.0,
        "the card was tall and the window is 150 taller: the box grew by both, {box_was:?} to {box_is:?}"
    );
    // The frame of the change itself, and the frames that the marks of the window ask for after it.
    let mut stands = vec![line_of(&seen, message, cx)];
    for _ in 0..3 {
        seen.frames(cx, 1);
        stands.push(line_of(&seen, message, cx));
    }
    for stood in &stands {
        assert!((stood - line).abs() <= 1.0, "the message stands where it stood, in the frame of the change and after it: {line} before, {stands:?} in the frames from it");
    }
    assert!(seen.holds(cx) && !seen.follows(cx), "the page holds and the list does not follow the end");
    assert!(seen.room().is_some(), "the room under the end is the page's still");
}

#[gpui_kit::test]
fn the_page_holds_when_the_answer_to_a_question_is_a_line_of_its_own(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    // A Thread with older turns, so that the message is at the top of the list because of the page, with the turns above it: a page that is let go puts it where it stands.
    let seen = window_of(cx, 700.0, 2);
    let message = seen.sends("pick one", cx);
    assert!(seen.holds(cx), "the message was sent from the end: the page holds");
    seen.is_asked(Event::Ask { id: 7, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: vec!["Hand-written".into(), "nom".into()], shape: chat::Shape::default() }, cx);
    let line = line_of(&seen, message, cx);
    // The answer is a row of its own where the question had none, and it is the last row: its end is not drawn in the frame that lays it out.
    seen.is_told(vec![skipped()], cx);
    assert!(seen.holds(cx), "the question that was answered is a row that came, not an answer that outgrew the room");
    let line_is = line_of(&seen, message, cx);
    assert!((line_is - line).abs() <= 1.0, "the message stands where it stood: {line} before, {line_is} after");
    // What the agent says after it comes into the room under it, as it does after any message.
    seen.says(20, true, cx);
    assert!((line_of(&seen, message, cx) - line).abs() <= 1.0, "and it does not move when the agent goes on: {}", line_of(&seen, message, cx));
    assert!(seen.holds(cx) && !seen.follows(cx));
}

// THE WHOLE ANSWER IN ONE BREATH WITH THE END OF THE TURN (fix225, `chat_newline_gui.sh` steps 1 and 2c): the first message of an empty Thread has the field leave the middle of the
// pane for the foot in the frame that its page begins in, and the box is that much taller. b981's room that takes the move of the foot in the same frame gave a page that had
// not landed yet (the row of its message was not drawn) the whole new box, so the content stood taller than the box, the list was off its end when the answer came and the
// turn was over in the same breath: the page was let go of (`Why::Over`: nothing is left to hand the end over for) with the list at the top of an answer taller than the box,
// and the Latest pill came up for a reader who watched the turn from the end.

#[gpui_kit::test]
fn a_whole_answer_that_ends_the_turn_in_one_breath_leaves_the_reader_of_a_first_thread_at_its_end(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 0);
    let words = "Tell me about the loader";
    cx.update_window(seen.handle, |_, window, cx| {
        seen.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    seen.hears(&[Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started], cx);
    // The ONE frame in which the page begins and the field leaves the middle; the whole answer and the end of the turn are heard before the next.
    seen.frames(cx, 1);
    seen.hears(&[Event::Said { text: burst(600), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx);
    seen.frames(cx, 3);
    cx.run_until_parked();
    seen.moment_passes(1500, cx);
    assert!(!seen.holds(cx), "the turn is over: no page holds");
    assert!(seen.follows(cx), "the list is at the end of the answer, which is taller than the box");
    assert!(!crate::probe::all().contains("chat-latest"), "the reader watched the turn from the end: no way back to the latest is offered");
}


// THE PACE UNDER A PAGE (b977, brought back in b1005): the answer that is being written comes into view at its pace (`reveal`) while the reader is at the end of the Thread. A
// reader who sent his message from the end is at the end under a page, though the kit says the list is scrolled up there (there is room under the end), so the pace did not hold
// for any answer to a message he sent (`ChatView::reader_is_away`).

#[gpui_kit::test]
fn the_answer_that_is_written_under_a_page_comes_into_view_at_its_pace(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    seen.sends("Please do the next thing", cx);
    assert!(seen.holds(cx), "the message was sent from the end: the page holds");
    seen.hears(&[Event::Said { text: "word ".repeat(4), fresh: true }], cx);
    seen.frames(cx, 2);
    // A burst of eighty words comes in one breath: it is spread over the time that it takes to read, as it is for any reader who is at the end.
    seen.hears(&[Event::Said { text: "word ".repeat(80), fresh: false }], cx);
    seen.frames(cx, 2);
    let waiting = cx.update(|cx| seen.view.read(cx).reveal.waiting());
    assert!(waiting > 100, "most of the burst is still to come into view: {waiting} characters wait");
    seen.moment_passes(1000, cx);
    assert_eq!(cx.update(|cx| seen.view.read(cx).reveal.waiting()), 0, "and all of it is in view a moment later");
}

/// The case that the task of `fix225` guessed at, and what r199's red on the Mac mini was about when b977 was taken out of it (`chat_newline_gui.sh`: a Latest pill 400 ms after
/// the turn was over, the end of a short answer not in plain view): the answer is paced under a page, so a turn can be over while the pace still has words of it to show, and the
/// page that landed is judged on the rows as they are in that frame (`Page::frame`: the room kept, or `Why::Over`). The reader is at the end of the answer all the while, so no way
/// back to the latest is offered for words that are only not in view yet, and when the pace is over the end of the answer is in plain view, whether the answer fits the box or is
/// taller than it. The check is made at every step of the clock; the facts of a failure are in its message.
#[gpui_kit::test]
fn a_turn_that_is_over_while_the_pace_still_plays_the_answer_offers_no_latest_pill_and_ends_with_the_end_in_plain_view(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let mut failures = Vec::new();
    for (words, wording) in [(60, "an answer that fits the box"), (600, "an answer taller than the box")] {
        let seen = window_of(cx, 700.0, 16);
        seen.sends("Please do the next thing", cx);
        assert!(seen.holds(cx), "{wording}: the message was sent from the end, and its move is over: the page holds");
        // The answer is heard in one breath and the pace lets its first words into view; the turn is over 100 ms later, with most of the answer still to come.
        seen.says_text(&burst(words), true, cx);
        seen.moment_passes(96, cx);
        let waiting = cx.update(|cx| seen.view.read(cx).reveal.waiting());
        assert!(waiting > 0, "{wording}: the pace has words left when the turn is over: {waiting}");
        seen.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }], cx);
        for step in 0..30 {
            seen.moment_passes(16, cx);
            let (waiting, pill) = (cx.update(|cx| seen.view.read(cx).reveal.waiting()), crate::probe::all().contains("chat-latest"));
            if waiting > 0 && pill {
                failures.push(format!("{wording}: step {step} ({} ms after the end of the turn): the Latest pill is up with {waiting} characters still to come into view", step * 16));
            }
        }
        seen.reads(cx);
        let facts = format!("holds {}, follows {}, room {:?}, below {:?}, why {:?}", seen.holds(cx), seen.follows(cx), seen.room(), seen.below(cx), seen.why(cx));
        let waiting = cx.update(|cx| seen.view.read(cx).reveal.waiting());
        if waiting != 0 {
            failures.push(format!("{wording}: {waiting} characters are still to come into view after the time of reading ({facts})"));
        }
        if crate::probe::all().contains("chat-latest") {
            failures.push(format!("{wording}: the Latest pill is up with nothing left to come into view ({facts})"));
        }
        if seen.below(cx).is_some_and(|below| below > 0.5) {
            failures.push(format!("{wording}: the end of the answer is below the foot when the pace is over ({facts})"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[gpui_kit::test]
fn a_message_sent_from_scrolled_up_is_still_sent_to_the_end_as_it_was(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    cx.update(|cx| seen.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(3, cx))));
    seen.frames(cx, 3);
    let message = seen.sends("A word from the middle of the Thread", cx);
    assert!(!seen.holds(cx), "a message sent from scrolled up has no page");
    assert!(seen.follows(cx), "the list goes to the end and follows it");
    assert!(line_of(&seen, message, cx) > 150.0, "the message is at the end, not at the top");
}

#[gpui_kit::test]
fn the_room_under_the_end_is_a_space_with_a_name_and_not_a_row(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    let (_, height) = seen.room().expect("the room under the message is drawn, and named");
    let (top, bottom) = list_box();
    assert!(height > 300.0, "the room is what is left of the box under a short message: {height}");
    seen.says(20, true, cx);
    let answer = message + 1;
    let (_, room_after) = seen.room().expect("the room is there under the answer");
    assert!(room_after < height, "the answer took a part of the room: {height} and then {room_after}");
    // It is a space: no row of the list is drawn for it, and the rows end where the answer ends.
    let rows = cx.update(|cx| seen.view.read(cx).spans.borrow().rows().to_vec());
    assert!(rows.iter().all(|(ix, ..)| *ix <= answer), "no row is drawn past the answer: {:?}", rows.last());
    let (room_top, _) = seen.room().unwrap();
    assert!(room_top >= seen.bottom_of(answer, cx) - 0.5, "the space begins where the answer ends: {room_top} and {}", seen.bottom_of(answer, cx));
    assert!(room_top + room_after <= bottom + 200.0 && room_top >= top, "and it is inside the list");
}

#[gpui_kit::test]
fn the_message_keeps_its_line_to_the_point_while_the_answer_grows_into_the_room(cx: &mut TestAppContext) {
    let seen = window_of(cx, 600.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    let line = line_of(&seen, message, cx);
    let mut said = 0;
    while seen.gap(cx).is_none_or(|gap| gap < -60.0) && said < 60 {
        seen.says(12, said == 0, cx);
        said += 1;
        assert!((line_of(&seen, message, cx) - line).abs() <= 1.0, "after {said} sayings the message moved to {}", line_of(&seen, message, cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows the end: the answer is still inside the room");
    }
    assert!(said > 4, "the room took a few sayings: {said}");
}

#[gpui_kit::test]
fn an_answer_that_is_longer_than_the_room_is_followed_to_its_end(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    let line = line_of(&seen, message, cx);
    let mut said = 0;
    while !seen.follows(cx) && said < 80 {
        seen.says(20, said == 0, cx);
        seen.reads(cx);
        said += 1;
    }
    assert!(seen.follows(cx), "the answer outgrew the room after {said} sayings, and the list followed its end");
    // From here the view is at the end all along: the end of what is said stays at the foot of the list, and the rows go up under it. (The row at
    // the end takes a moment to be as tall as it is, `glide`: the clock goes on before the end is looked at.)
    for said in 0..10 {
        seen.says(20, false, cx);
        seen.moment_passes(300, cx);
        assert!(seen.follows(cx), "after {said} more sayings the list does not follow the end");
        assert!(seen.below(cx).is_some_and(|below| below <= 0.5), "after {said} more sayings the end is out of sight: {:?}", seen.below(cx));
        assert!(seen.room().is_none(), "after {said} more sayings the room is still there: {:?}", seen.room());
    }
    let (list_top, _) = list_box();
    assert!(
        cx.update(|cx| seen.view.read(cx).spans.borrow().span_of(message).is_none_or(|(top, _)| top < list_top + line - 20.0)),
        "the message went up with the rows as the answer grew, out of the box or on its way there"
    );
    assert!(!seen.holds(cx), "no page holds any more");
    assert!(cx.update(|cx| !seen.view.read(cx).pill_allowed(cx) || !seen.view.read(cx).list.read(cx).is_scrolled_up()), "and no way back to the latest is offered: the reader is at the end");
}

#[gpui_kit::test]
fn a_wheel_up_after_the_follow_began_ends_it_and_the_next_words_do_not_move_the_view(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    for said in 0..80 {
        seen.says(20, said == 0, cx);
        seen.reads(cx);
        if seen.follows(cx) {
            break;
        }
    }
    assert!(seen.follows(cx), "the answer outgrew the room, and the end is followed");
    seen.says(20, false, cx);
    seen.moment_passes(300, cx);
    seen.wheel(120.0, cx);
    assert!(!seen.follows(cx), "the reader went up: the list does not follow the end any more");
    // The message is far above the box by now: it is the answer's row that the reader reads.
    let answer = message + 1;
    let before = line_of(&seen, answer, cx);
    for said in 0..8 {
        seen.says(20, false, cx);
        assert!((line_of(&seen, answer, cx) - before).abs() <= 0.5, "after {said} sayings the rows under the reader moved: {before} and {}", line_of(&seen, answer, cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows the end again");
    }
}

#[gpui_kit::test]
fn a_pane_that_is_made_taller_or_shorter_works_the_room_out_again_and_the_message_keeps_its_line(cx: &mut TestAppContext) {
    let seen = window_of(cx, 800.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    seen.says(24, true, cx);
    let line = line_of(&seen, message, cx);
    let (_, room) = seen.room().expect("the room is there");
    seen.resize(860.0, 1000.0, cx);
    assert!((line_of(&seen, message, cx) - line).abs() <= 1.0, "a taller pane: the message moved to {}", line_of(&seen, message, cx));
    let (_, taller) = seen.room().expect("the room is there in the taller pane");
    assert!(taller > room + 100.0, "the room grew with the pane: {room} and {taller}");
    seen.resize(860.0, 640.0, cx);
    assert!((line_of(&seen, message, cx) - line).abs() <= 1.0, "a shorter pane: the message moved to {}", line_of(&seen, message, cx));
    let (_, shorter) = seen.room().expect("the room is there in the shorter pane");
    assert!(shorter < room - 50.0, "the room went with the pane: {room} and {shorter}");
}

#[gpui_kit::test]
fn in_a_pane_300_points_wide_the_message_stands_a_small_gap_under_the_top(cx: &mut TestAppContext) {
    let seen = window_at(cx, 300.0, 700.0, 16);
    let message = seen.sends("A word in a narrow pane", cx);
    let line = line_of(&seen, message, cx);
    assert!((line - S1).abs() <= 1.0, "the message stands S1 under the top of the list at 300 points: {line}");
}

#[gpui_kit::test]
fn a_click_that_selects_words_ends_what_the_message_does_by_itself(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    seen.says(12, true, cx);
    let line = line_of(&seen, message, cx);
    cx.update(|cx| seen.view.update(cx, |view, cx| view.page_selected(cx)));
    assert!(!seen.holds(cx), "the page let go when words were selected");
    for said in 0..6 {
        seen.says(12, false, cx);
        assert!((line_of(&seen, message, cx) - line).abs() <= 0.5, "after {said} sayings the message moved to {}", line_of(&seen, message, cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows the end");
    }
    assert!(seen.room().is_some(), "the room stays as it was: nothing moves by itself until the next message is sent");
}

#[gpui_kit::test]
fn a_jump_to_an_earlier_message_ends_what_the_message_does_by_itself(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    seen.says(12, true, cx);
    // What the Find, a press on the strip at the side and Go to message do: the list is put on an earlier item.
    cx.update(|cx| seen.view.update(cx, |view, cx| view.reveal(message - 6, cx)));
    seen.frames(cx, 3);
    assert!(!seen.holds(cx), "a jump let go of the page");
    let at = line_of(&seen, message - 6, cx);
    for said in 0..4 {
        seen.says(12, false, cx);
        assert!((line_of(&seen, message - 6, cx) - at).abs() <= 0.5, "after {said} sayings the row that was jumped to moved: {at} and {}", line_of(&seen, message - 6, cx));
        assert!(!seen.follows(cx), "after {said} sayings the list follows the end");
    }
}

#[gpui_kit::test]
fn the_end_of_a_followed_turn_leaves_the_view_at_the_end_with_no_room(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    seen.sends("Please do the next thing", cx);
    for said in 0..80 {
        seen.says(20, said == 0, cx);
        seen.reads(cx);
        if seen.follows(cx) {
            break;
        }
    }
    assert!(seen.follows(cx), "the answer outgrew the room, and the end is followed");
    seen.ends(cx);
    assert!(seen.below(cx).is_some_and(|below| below <= 0.5), "the end of the answer is in sight when the turn is over: {:?}", seen.below(cx));
    assert!(seen.room().is_none(), "no room comes up under the end when the turn is over: {:?}", seen.room());
    assert!(seen.follows(cx), "the reader is at the end of the Thread, as he was");
}

// A LATE ANSWER (the agent thinks for 1.8 s before its first word, so the message has risen to its line and the page holds it there): the answer is whole in the room that the page
// keeps under the message, and the turn ends in the breath after its words (where motion is wanted, before the pace that brings them into view, `reveal`, is done with them). Its last row,
// with the line of its buttons in it, then ends in plain view but within the `END` of air that the list keeps under it, so the line is under the strip that is docked on the field's top
// edge: the page took the end for one that is in sight and kept the room under it, and the list stood where it stood until a wheel step took it to the end (the pins of `last_row_air.rs`
// say how much air the last row has when the list is at the end).

/// What a Thread stands at when the turn of a late answer is over and all of its words are in view, in a pane `height` points tall.
struct Late {
    /// How far under the last row of the answer (its copy line is in the row) the foot of the list is: the air, of which the list keeps `END` at the end.
    air: f32,
    /// Where the buttons under the answer end, and the foot of the list's box.
    buttons_end: Option<f32>,
    foot: f32,
    /// How far under the top of the list the message stands, and whether a page still holds it there.
    line: f32,
    holds: bool,
    /// The list is at the end of the Thread, and the way back to the latest is drawn.
    follows: bool,
    pill: bool,
    /// Why the page was let go of last, and the space that a page that holds has under the end: what a failure of the pins below says of the page.
    why: Option<super::super::page::Why>,
    room: Option<(f32, f32)>,
}

/// The words of the answer of a late turn: about ten lines of a pane 860 points wide, which is not taller than the box of any pane of the tests of it.
const LATE_WORDS: usize = 200;

fn after_a_late_answer(height: f32, cx: &mut TestAppContext) -> Late {
    crate::probe::forget();
    let seen = window_at(cx, 860.0, height, 2);
    let message = seen.sends("Please explain the loader", cx);
    let answer = message + 1;
    // The message has been 400 ms in the Thread: the answer begins 1.8 s after it was sent, and the turn is over in the breath after its words.
    seen.moment_passes(1400, cx);
    seen.says_text(&"word ".repeat(LATE_WORDS), true, cx);
    seen.ends(cx);
    seen.moment_passes(1000, cx);
    let foot = list_box().1;
    Late {
        air: foot - seen.bottom_of(answer, cx),
        buttons_end: crate::probe::drawn_of(&format!("msg-strip-{answer}")).map(|(_, y, _, height, ..)| y + height),
        foot,
        line: line_of(&seen, message, cx),
        holds: seen.holds(cx),
        follows: seen.follows(cx),
        pill: crate::probe::drawn_of("chat-latest").is_some(),
        why: seen.why(cx),
        room: seen.room(),
    }
}

/// An answer that comes late and is whole in the room under its message is followed to its end when its last row ends within the `END` that the list keeps under it once the turn is over,
/// and its buttons are in plain sight; an answer that ends with that air has the page keep the message at its line and the room it did not use.
/// Each pane is made as tall as the answer needs for its last row to end `air` points over the foot (a pane that is far taller says how tall the answer is), with the move of the message to its
/// line off, as a script draws it, and on.
#[gpui_kit::test]
fn a_late_answer_whose_last_row_comes_into_the_air_of_the_list_as_the_turn_ends_is_followed_to_its_end_with_its_buttons_in_plain_sight(cx: &mut TestAppContext) {
    let mut failures = Vec::new();
    for with_move in [false, true] {
        let _glide = with_move.then(Gliding::on);
        let tall = after_a_late_answer(900.0, cx);
        for air in [2.0f32, 10.0, 22.0, 30.0, 40.0] {
            let late = after_a_late_answer((900.0 - (tall.air - air)).round(), cx);
            let mut wrong = Vec::new();
            if air < END {
                if !late.follows {
                    wrong.push("the list does not follow the end".to_string());
                }
                if late.air < END - 0.5 {
                    wrong.push(format!("the last row has {} points under it at the foot, and the list keeps {}", late.air, END));
                }
            } else if !late.holds || (late.line - BLOCK_GAP).abs() > 1.0 || (late.air - air).abs() > 1.0 {
                wrong.push(format!("the last row ends with the air that the list keeps, and the page keeps the message at its line and the list where it stands: holds {}, line {}, air {}", late.holds, late.line, late.air));
            }
            if late.buttons_end.is_none_or(|end| end > late.foot - END + 0.5) {
                wrong.push(format!("the buttons end at {:?}, under the air that the list keeps ({} over its foot)", late.buttons_end, late.foot - END));
            }
            if late.pill {
                wrong.push("the way back to the latest is drawn for a reader who watched the turn from the end".to_string());
            }
            if !wrong.is_empty() {
                failures.push(format!(
                    "move {with_move}, the answer ends {air} points over the foot: {wrong:?}; the page holds {}, lets go for {:?}, the room is {:?}, the list follows {}, the message is {} under the top, the last row has {} under it",
                    late.holds, late.why, late.room, late.follows, late.line, late.air
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// THE MOVE (`page::glides`): where motion is wanted a message sent from the end of a Thread that follows it rises to its line in about 200 ms, and a window test
// leaves it off, as a script does (every pin above is of the list that is put there at once), unless it asks for it.

/// The move of the message to its line is on for the test that holds it, and is given back when the test ends, also when an assertion fails.
struct Gliding;

impl Gliding {
    fn on() -> Self {
        crate::chat_ui::page::glide_in_test(true);
        Self
    }
}

impl Drop for Gliding {
    fn drop(&mut self) {
        crate::chat_ui::page::glide_in_test(false);
    }
}

/// The message is sent and the window is looked at every 16 ms for the next 400: how far under the top of the list the message stands at each look
/// (the first look is the moment of the send), and whether the room under the end is drawn at it.
fn glide_of(seen: &Seen, words: &str, cx: &mut TestAppContext) -> (usize, Vec<f32>, Vec<bool>) {
    let message = seen.sends_now(words, cx);
    let mut lines = vec![line_of(seen, message, cx)];
    let mut rooms = vec![seen.room().is_some()];
    for _ in 0..25 {
        seen.moment_passes(16, cx);
        lines.push(line_of(seen, message, cx));
        rooms.push(seen.room().is_some());
    }
    (message, lines, rooms)
}

#[gpui_kit::test]
fn with_motion_the_message_rises_from_the_end_to_its_line_in_one_move_and_never_falls_back(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 900.0, 16);
    let (_, lines, rooms) = glide_of(&seen, "Please do the next thing", cx);
    assert!(lines[0] > 150.0, "the message is low in the box at the moment of the send, where the end of the Thread was: {}", lines[0]);
    assert!(lines.windows(2).all(|pair| pair[1] <= pair[0] + 0.5), "it only goes up: {lines:?}");
    assert!((lines[lines.len() - 1] - BLOCK_GAP).abs() <= 1.5, "and it rests at its line: {lines:?}");
    // 200 ms of the move at a look every 16 ms: it is at its line by the 15th look (240 ms), whatever the curve.
    assert!((lines[15] - BLOCK_GAP).abs() <= 1.5, "the move takes about 200 ms: at 240 ms it is at {}: {lines:?}", lines[15]);
    let travel = lines[0] - BLOCK_GAP;
    assert!(lines[0] - lines[3] > travel * 0.5, "it is quick to leave and slow to come to its line (outStrong): {lines:?}");
    // No jump where the move gives the list to the page: the last steps are small.
    assert!(lines[12..].windows(2).all(|pair| (pair[1] - pair[0]).abs() <= 2.0), "the end of the move is smooth: {lines:?}");
    assert!(rooms[2..].iter().all(|drawn| *drawn), "the room under the end is drawn in every frame of the move: {rooms:?}");
    assert!(seen.holds(cx) && !seen.follows(cx), "after the move the page holds the list at the message, and the list does not follow the end any more");
}

#[gpui_kit::test]
fn with_motion_a_message_in_a_low_pane_and_in_a_short_thread_comes_to_its_line_too(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    for (height, turns) in [(600.0, 16), (900.0, 2)] {
        let seen = window_of(cx, height, turns);
        let (_, lines, _) = glide_of(&seen, "Please do the next thing", cx);
        assert!(lines.windows(2).all(|pair| pair[1] <= pair[0] + 0.5), "a pane of {height}, {turns} turns: it only goes up: {lines:?}");
        assert!((lines[lines.len() - 1] - BLOCK_GAP).abs() <= 1.5, "a pane of {height}, {turns} turns: it rests at its line: {lines:?}");
        assert!((lines[15] - BLOCK_GAP).abs() <= 1.5, "a pane of {height}, {turns} turns: it is there by 240 ms: {lines:?}");
    }
}

#[gpui_kit::test]
fn with_motion_the_first_message_of_an_empty_thread_stays_at_its_line_all_the_while(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 900.0, 0);
    let (_, lines, _) = glide_of(&seen, "The first words of this Thread", cx);
    assert!(lines.iter().all(|line| (line - BLOCK_GAP).abs() <= 1.5), "the first message does not move: it is at its line from the first look to the last: {lines:?}");
}

#[gpui_kit::test]
fn with_motion_an_answer_that_begins_in_the_middle_of_the_move_puts_the_message_at_its_line_at_once(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 900.0, 16);
    let message = seen.sends_now("Please do the next thing", cx);
    seen.moment_passes(48, cx);
    let before = line_of(&seen, message, cx);
    assert!(before > 100.0, "the message is on its way: {before}");
    seen.says(24, true, cx);
    // The list lays the rows under the message out over a move of their own, which the room cannot follow: the message is at its line in the frames of the
    // first words, and stays there.
    let mut lines = vec![line_of(&seen, message, cx)];
    for _ in 0..20 {
        seen.moment_passes(16, cx);
        lines.push(line_of(&seen, message, cx));
    }
    assert!(lines.windows(2).all(|pair| pair[1] <= pair[0] + 0.5), "it only goes up: {lines:?}");
    assert!(lines.iter().all(|line| (line - BLOCK_GAP).abs() <= 1.5), "the message is at its line from the first words on: {lines:?}");
    assert!(seen.holds(cx) && !seen.follows(cx));
}

/// `b952`: the first chunk of the answer is longer than the box and comes in the same breath as the message, while the turn goes on: the follow puts the end of the
/// chunk at the foot and the message is above the top, never drawn. The page lets go (it held the room of its first frame until the turn was over, and a frame was asked
/// for every 16 ms all the while) and the room under the end is no more the page's.
#[gpui_kit::test]
fn with_motion_a_first_chunk_that_pushes_the_message_out_of_sight_takes_the_page_and_its_room_away(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 900.0, 16);
    cx.update_window(seen.handle, |_, window, cx| {
        seen.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("Please do the next thing", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    seen.hears(
        &[
            Event::User { text: "Please do the next thing".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Said { text: "word ".repeat(1500), fresh: true },
        ],
        cx,
    );
    seen.frames(cx, 3);
    cx.run_until_parked();
    seen.moment_passes(300, cx);
    let (held, gliding, room, gap) = (seen.holds(cx), cx.update(|cx| seen.view.read(cx).rest.page.gliding()), seen.room(), seen.gap(cx));
    assert!(!held && !gliding, "the page let go of the message that is out of sight (holds {held}, moves {gliding}, room {room:?}, the end is {gap:?} from the foot)");
    assert!(room.is_none(), "the room under the end is not the page's any more: {room:?}");
    assert!(seen.below(cx).is_none_or(|below| below <= 0.5), "the end of what is said is not below the foot: {:?}", seen.below(cx));
}

#[gpui_kit::test]
fn a_wheel_up_in_the_middle_of_the_move_ends_it_and_nothing_moves_by_itself_after_it(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let seen = window_of(cx, 900.0, 16);
    let message = seen.sends_now("Please do the next thing", cx);
    seen.moment_passes(32, cx);
    assert!(seen.holds(cx), "the move is on its way");
    seen.wheel(60.0, cx);
    assert!(!seen.holds(cx), "the reader took the list from the end: the page let go");
    assert!(!seen.follows(cx), "and the list does not follow the end");
    let line = line_of(&seen, message, cx);
    let (_, room) = seen.room().expect("the room stays as it was");
    seen.moment_passes(400, cx);
    assert!((line_of(&seen, message, cx) - line).abs() <= 0.5, "nothing moved by itself after the wheel: {line} and {}", line_of(&seen, message, cx));
    assert!((seen.room().expect("the room is still there").1 - room).abs() <= 0.5, "the room stayed as it was");
}

#[gpui_kit::test]
fn an_answer_that_comes_in_the_same_breath_as_the_message_is_no_news_the_reader_was_away_from(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 2);
    for round in 0..2 {
        seen.sends(&format!("Earlier message {round}"), cx);
        seen.says(12, true, cx);
        seen.ends(cx);
    }
    // The third message: the agent answers at once, in the same breath as the message is told (the pictures of the stand-in agent do).
    cx.update_window(seen.handle, |_, window, cx| {
        seen.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("And this one", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .unwrap();
    seen.hears(
        &[
            Event::User { text: "And this one".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Said { text: "Done. Nothing else changed.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ],
        cx,
    );
    seen.frames(cx, 3);
    cx.run_until_parked();
    seen.moment_passes(400, cx);
    assert!(crate::probe::drawn_of("chat-new-line").is_none(), "no New line is drawn: the reader sent the message from the end of the Thread");
}

/// The first chunk of the stand-in agent of the b980 looks (`fake_acp_burst.py`, `burstN`): `count` words in paragraphs of forty, so that the answer is cut into a
/// row for each block (an answer of more than 1,200 bytes is) and the list measures only the rows that it draws.
fn burst(count: usize) -> String {
    let words: Vec<&str> = "the loader reads each line once and keeps the place of the last blank one so that the next call can start from it without reading \
         the whole file again which is the cost that the first version paid for every single call of the parser"
        .split_whitespace()
        .collect();
    let paragraphs: Vec<String> = (0..count)
        .step_by(40)
        .map(|from| (from..(from + 40).min(count)).map(|n| words[n % words.len()]).collect::<Vec<_>>().join(" "))
        .collect();
    format!("START OF THE ANSWER. {} END OF THE ANSWER.", paragraphs.join("\n\n"))
}

/// Whether the list stands as it should after an answer that is taller than the box: the page let go, the list follows its end, there is no room under it, and the
/// last row is at the foot of the box less the `END` that the list keeps under it and the line of the live work (`live_line::ROOM`).
fn the_foot_is_followed(seen: &Seen, cx: &mut TestAppContext) -> Result<(), String> {
    let (held, follows, room, gap) = (seen.holds(cx), seen.follows(cx), seen.room(), seen.gap(cx));
    let no_room = room.is_none_or(|(_, height)| height <= 0.5);
    let at_the_foot = gap.is_some_and(|gap| (-(END + 28.0 + 24.0)..=0.5).contains(&gap));
    if held || !follows || !no_room || !at_the_foot {
        return Err(format!("holds {held}, follows {follows}, room {room:?}, the end of the answer {gap:?} from the foot"));
    }
    Ok(())
}

/// `fix221` (b980): the first chunk of the answer is 1,500 words and comes in the same breath as the message, in a window that is 700 or 1,100 wide and lower than the
/// pane a Thread rests in (`rest::TALL`), as the window of the b980 looks is. The move of the message to its line lands with a room worked out from what is drawn at
/// that frame, the answer is taller than the box, and the page must hand the end to the follow: the foot of the answer at the foot of the box and no room under it
/// (`chat-send-room`: the look had 324 points of blank under three lines and kept them while the turn was open). The same chunk 1.5 s after the message is the look
/// that was right, and it stays so in the same test; so does the chunk drawn as a script that steps motion by hand draws it (a tick, a frame, a tick of 400 ms).
/// Was RED on `c996369a8` in the variant that steps by hand (the page still held 398 points of room, the end of the answer 326 points above the foot, after the tick of
/// 400 ms and a frame: the move lands in that frame and the reader is first seen to be away in the next, so the reveal that the page waited for had no time to end); the
/// variant of continuous frames and the late chunk were green. Green since `fix222`: the move that lands ends the pace of the answer in that very frame
/// (`ChatView::reveal_ends_at_settle`), so that the next frame has the answer whole, sees that it is taller than the room, and the page lets go.
#[gpui_kit::test]
fn with_motion_an_answer_taller_than_the_box_in_the_same_breath_as_the_message_leaves_no_room_under_its_end(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    let mut failures = Vec::new();
    for (width, height) in [(700.0, 560.0), (1100.0, 560.0)] {
        for how in ["in the same breath", "in the same breath, stepped by hand", "1.5 s after the message"] {
            let seen = window_at(cx, width, height, 2);
            match how {
                "1.5 s after the message" => {
                    seen.sends("Please write a long answer", cx);
                    seen.moment_passes(1500, cx);
                    seen.says_text(&burst(1500), true, cx);
                    seen.moment_passes(400, cx);
                }
                "in the same breath" => {
                    seen.sends_with_chunk("Please write a long answer", &burst(1500), cx);
                    seen.moment_passes(400, cx);
                }
                _ => {
                    seen.sends_with_chunk("Please write a long answer", &burst(1500), cx);
                    for _ in 0..8 {
                        seen.ticks(16, cx);
                    }
                    seen.ticks(400, cx);
                    seen.frames(cx, 1);
                }
            }
            if let Err(wrong) = the_foot_is_followed(&seen, cx) {
                failures.push(format!("{width}x{height}, the chunk {how}: {wrong}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// `fix222`: the same breath, stepped by hand, with an answer that is SHORT (sixty words, a few lines in a pane of 700 or 1,100 points). The pace of the answer ends in the frame
/// in which the move lands, whatever the clock of the reveal says (a run that steps by hand does not move it), and what the page does for an answer that fits does not change:
/// it keeps the message at its line with the room under the answer, and the list does not follow the end. All that came is in view and nothing was cut.
#[gpui_kit::test]
fn with_motion_a_short_answer_in_the_same_breath_as_the_message_is_whole_at_the_landing_and_the_page_keeps_the_message_at_its_line(cx: &mut TestAppContext) {
    let _glide = Gliding::on();
    for (width, height) in [(700.0, 560.0), (1100.0, 560.0)] {
        let seen = window_at(cx, width, height, 2);
        let message = seen.sends_with_chunk("Please write a short answer", &"word ".repeat(60), cx);
        for _ in 0..8 {
            seen.ticks(16, cx);
        }
        seen.ticks(400, cx);
        seen.frames(cx, 1);
        let (held, follows, whole) = (seen.holds(cx), seen.follows(cx), cx.update(|cx| seen.view.read(cx).reveal.waiting() == 0));
        assert!(held && !follows, "{width}x{height}: the page keeps the message at its line under a short answer (holds {held}, follows {follows})");
        // Mended to the new fact by b1005: the reader is not away from the end under a page, so the pace that the landing ended begins again for the answer that the turn goes on with
        // (from all that came, `Reveal::ended`) and is not idle; nothing of what came waits to come into view.
        assert!(whole, "{width}x{height}: no word of what came waits to come into view");
        let line = line_of(&seen, message, cx);
        assert!((line - BLOCK_GAP).abs() <= 1.5, "{width}x{height}: the message stands at its line: {line}");
        let room = seen.room();
        assert!(room.is_some_and(|(_, tall)| tall > 100.0), "{width}x{height}: the room is under the answer: {room:?}");
    }
}
