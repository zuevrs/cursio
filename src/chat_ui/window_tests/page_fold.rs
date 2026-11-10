//! The page, in a window, when the work of the turn folds (`chat_ui/page.rs`, `fix4_page_fold`). A message sent from the end of the Thread is at
//! the top of the list while the agent reads a couple of dozen files (a row each) and answers; when the turn ends the work shuts into one line
//! (`Worked for ...`) and the answer comes up under the message. The list must stay where it is while that happens: the table of each test is the
//! message's top (and the answer's) in every frame from the end of the turn on, and a frame that moves the message by more than a point fails it.
//! The agent is told by hand, as in `new_page`; the fold is a move of the window's clock (`Tempo::OPEN`, 150 ms), so each frame is drawn 16 ms of the
//! wall clock after the one before, as a window draws them.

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

/// How many reads the agent makes before it answers: the rows of them are taller than the box together.
const READS: usize = 24;

/// How many reads the agent makes when its work is to stay inside the room that the box has under the message (fix208_thread_send_to_top: a page that
/// holds is a turn whose rows from the message on do not come to the foot; the page lets go for the follow where they do, `Held::outgrown`).
const SHORT_READS: usize = 6;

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

    /// The reader writes `words` in the field and sends them; the agent takes them in and begins to work. The message is the item after
    /// those that there were: its number.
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
        // The row of a message has the time of its arrival (`Tempo::ARRIVE`, 120 ms on `widgets::now()`).
        self.frames(cx, 2);
        cx.run_until_parked();
        crate::widgets::advance_clock(Duration::from_millis(150));
        self.frames(cx, 3);
        message
    }

    /// The agent reads file number `n`: a row that begins and ends, and after every fifth a line of what it has found.
    fn reads(&self, n: usize, cx: &mut TestAppContext) {
        let title = format!("Read src/part{n}.rs");
        let mut events = vec![
            Event::ToolBegan { id: format!("w{n}"), title: title.clone(), kind: "read".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: format!("w{n}"), title, ok: true, details: Vec::new(), stopped: false },
        ];
        if n % 5 == 4 {
            let said = format!("Part {} is read: the loader keeps what the card needs, and the next five files are the callers.", (n + 1) / 5);
            events.push(Event::Said { text: said, fresh: true });
        }
        self.hears(&events, cx);
        self.frames(cx, 2);
        cx.run_until_parked();
    }

    /// The agent says a few words more (the first of them begin the answer, the rest go on with it), and the window draws them.
    fn says(&self, words: usize, first: bool, cx: &mut TestAppContext) {
        self.hears(&[Event::Said { text: "word ".repeat(words), fresh: first }], cx);
        self.frames(cx, 2);
        cx.run_until_parked();
        self.frames(cx, 2);
    }

    /// The turn is over: the agent says so, and nothing is drawn yet.
    fn ends_at_once(&self, cx: &mut TestAppContext) {
        self.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 8 }], cx);
    }

    /// One frame as a window draws them: 16 ms of the motion clock after the one before.
    fn frame(&self, cx: &mut TestAppContext) {
        self.frames(cx, 1);
        cx.run_until_parked();
        crate::widgets::advance_clock(Duration::from_millis(16));
    }

    /// A moment of the clocks that the motion of the window reads.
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

    /// The top of the row of an item, when it was drawn in the last frame.
    fn top_of(&self, item: usize, cx: &mut TestAppContext) -> Option<f32> {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).map(|(top, _)| top))
    }

    fn bottom_of(&self, item: usize, cx: &mut TestAppContext) -> Option<f32> {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).map(|(_, bottom)| bottom))
    }

    /// How far the end of the last row is below the box of the list: none when it is in sight, and none either when it was not drawn.
    fn below(&self, cx: &mut TestAppContext) -> Option<f32> {
        let last = self.items(cx) - 1;
        cx.update(|cx| self.view.read(cx).spans.borrow().end_of(last).map(|(below, _)| below))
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

    fn follows(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_following_tail())
    }

    fn pill_allowed(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).pill_allowed())
    }

    fn scrolled_up(&self, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).list.read(cx).is_scrolled_up())
    }
}

/// Where the box of the conversation is: its top and its bottom.
fn list_box() -> (f32, f32) {
    let (_, y, _, height, ..) = crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn");
    (y, y + height)
}

/// A turn that works and then answers: the reader sends from the end of a Thread that is taller than the pane, the agent makes
/// `reads` reads (`READS`: the rows are taller than the box; `SHORT_READS`: they are not) and says `words` words of answer. The turn is not over. What is returned is the number of the
/// message, where it stands (its line) and the number of the item that is the answer.
fn works_and_answers(seen: &Seen, reads: usize, words: usize, cx: &mut TestAppContext) -> (usize, f32, usize) {
    let message = seen.sends("Please do the next thing", cx);
    assert!(seen.holds(cx), "a message sent from the end of a Thread that is taller than the window has a page");
    let line = seen.top_of(message, cx).expect("the message was drawn");
    for n in 0..reads {
        seen.reads(n, cx);
    }
    for said in 0..words.div_ceil(28) {
        seen.says(28.min(words - said * 28), said == 0, cx);
    }
    let answer = seen.items(cx) - 1;
    (message, line, answer)
}

/// The message's top (and the answer's, where it was drawn) in each of `n` frames from now: `(frame, message, answer)`.
fn table(seen: &Seen, message: usize, answer: usize, n: usize, cx: &mut TestAppContext) -> Vec<(usize, f32, Option<f32>)> {
    (0..n)
        .map(|frame| {
            seen.frame(cx);
            (frame, seen.top_of(message, cx).unwrap_or(f32::NAN), seen.top_of(answer, cx))
        })
        .collect()
}

fn said_table(rows: &[(usize, f32, Option<f32>)]) -> String {
    rows.iter().map(|(frame, top, answer)| format!("{frame}: {top:.1} / {}", answer.map_or("-".to_string(), |a| format!("{a:.1}")))).collect::<Vec<_>>().join(" | ")
}

#[gpui_kit::test]
fn the_message_is_at_its_line_in_every_frame_while_the_work_of_the_turn_folds(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    // Mended to the new fact (fix208_thread_send_to_top): the agent made 24 reads here, rows that are together taller than the box, and the page held
    // with nothing to keep while the end of them was below the foot. The page lets go for the follow where the rows from the message on come to the
    // foot (`Held::outgrown`), so the fold that the page waits for is the fold of a turn whose work stays in the room: SHORT_READS of them. What the
    // fold does where the work is longer is the next test.
    let (message, line, answer) = works_and_answers(&seen, SHORT_READS, 40, cx);
    let (list_top, list_bottom) = list_box();
    assert!((line - (list_top + S4)).abs() <= 3.0, "the message is at the top of the list: {line} for a list from {list_top}");
    assert!(seen.top_of(message, cx).is_some_and(|top| (top - line).abs() <= 1.0), "the message holds its line while the agent works");
    let below = seen.below(cx);
    assert!(below.is_some_and(|below| below <= 0.5), "the work is shorter than the room: the end is in sight ({below:?}), and the page holds");
    seen.ends_at_once(cx);
    let rows = table(&seen, message, answer, 40, cx);
    let worst = rows.iter().map(|(_, top, _)| (top - line).abs()).fold(0.0_f32, f32::max);
    assert!(worst <= 1.0, "a frame of the fold moved the message by {worst:.1} points (frame: message / answer): {}", said_table(&rows));
    // The work folded, and the answer comes up right under the message: the line of the work between them is one row.
    let (top, bottom) = (seen.top_of(answer, cx).expect("the answer is in sight"), seen.bottom_of(message, cx).expect("the message"));
    assert!(top - bottom < 120.0, "the answer stands right under the message: it begins {top} and the message ends {bottom} ({})", said_table(&rows));
    assert!(seen.bottom_of(answer, cx).is_some_and(|end| end < list_bottom - 100.0), "what is left is short: the box has room under it");
    assert!(seen.holds(cx) && seen.kept(cx), "and the room under it is kept, as it is when a turn ends inside the room: {:?}", seen.why(cx));
    assert!(!seen.follows(cx), "the list does not follow an end that was not left");
    assert!(!seen.pill_allowed(cx), "the reader is where the answer ends: no way back to the latest is offered");
    // Moments later nothing has moved, and the room is the page's still.
    seen.moment_passes(600, cx);
    assert!(seen.top_of(message, cx).is_some_and(|top| (top - line).abs() <= 1.0), "a moment later the message is still at its line");
    assert!(seen.holds(cx) && seen.kept(cx), "and the page still holds: {:?}", seen.why(cx));
}

#[gpui_kit::test]
// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): the work here is 24 reads and the answer is longer than the box. This pin said that
// the message held its line through the fold, the list did not go to the end by itself and the way back to the latest was offered. The page lets go of
// the message for the follow where the rows from it come to the foot (`Held::outgrown`), so the message went up out of the box while the agent worked,
// the list follows the end, and what the fold of the work must not do is move that end: it stays at the foot in every frame, and no way back is offered.
fn the_end_of_an_answer_that_is_longer_than_the_box_stays_at_the_foot_while_the_work_folds(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    let (message, _, _) = works_and_answers(&seen, READS, 28 * 40, cx);
    assert!(seen.follows(cx) && !seen.holds(cx), "the rows from the message on were longer than the room: the list follows the end");
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Followed));
    assert!(seen.top_of(message, cx).is_none_or(|top| top < list_box().0), "the message is above the box");
    seen.ends_at_once(cx);
    for frame in 0..40 {
        seen.frame(cx);
        // The row of the footer that the end of the turn adds comes in with its own move, so a frame may not have drawn it yet (none): the rows that are
        // drawn end at the foot.
        assert!(seen.below(cx).is_none_or(|below| below <= 1.0), "frame {frame} of the fold: the end is {:?} below the foot", seen.below(cx));
    }
    seen.moment_passes(600, cx);
    assert!(seen.below(cx).is_some_and(|below| below <= 0.5), "a moment later the end is at the foot: {:?}", seen.below(cx));
    // The page is let go of, so `pill_allowed` (which is about a page that reads its end) has nothing to say: the reader is at the end of the answer
    // for the kit when the list follows it, and then no pill is up.
    assert!(!seen.scrolled_up(cx) && !crate::probe::all().contains("chat-latest"), "the reader is at the end of the answer: no way back to the latest is offered");
}

#[gpui_kit::test]
fn a_message_sent_while_the_work_folds_has_the_page_let_go_of_at_once_and_is_in_sight(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    // (Mended, fix208_thread_send_to_top: SHORT_READS reads, as in the first test of this file; 24 of them had the page let go for the follow.)
    let (message, _, answer) = works_and_answers(&seen, SHORT_READS, 40, cx);
    seen.ends_at_once(cx);
    // The fold has begun: two frames of it.
    table(&seen, message, answer, 2, cx);
    assert!(seen.holds(cx), "the page holds while the work folds");
    let second = seen.sends("And one more thing", cx);
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Sent), "the page of the first message was let go of by the second");
    // What the message does from here is what it did before the fold was waited for: it is in the box once the room of the first page has gone
    // (the clocks run past it), and the Thread goes on to its end from there.
    seen.moment_passes(600, cx);
    let (list_top, list_bottom) = list_box();
    let top = seen.top_of(second, cx).expect("the second message is drawn");
    assert!(top >= list_top - 1.0 && top < list_bottom, "the second message is in the box: {top} in a list from {list_top} to {list_bottom}");
}

#[gpui_kit::test]
fn a_reader_who_scrolls_while_the_work_folds_has_the_rows_where_the_wheel_left_them(cx: &mut TestAppContext) {
    let seen = window_of(cx, 900.0, 16);
    // (Mended, fix208_thread_send_to_top: SHORT_READS reads, as in the first test of this file; 24 of them had the page let go for the follow.)
    let (message, line, answer) = works_and_answers(&seen, SHORT_READS, 40, cx);
    seen.ends_at_once(cx);
    table(&seen, message, answer, 2, cx);
    seen.wheel(80.0, cx);
    assert!(!seen.holds(cx), "the reader moved the list: the page is his");
    assert_eq!(seen.why(cx), Some(super::super::page::Why::Scrolled));
    let at = seen.top_of(message, cx).expect("the message is in sight");
    assert!(at - line > 40.0 && at - line < 200.0, "the rows went by what the wheel said: {line} to {at}");
    // The fold goes on under him: what he reads does not move by the room that is there to be given up.
    let rows = table(&seen, message, answer, 40, cx);
    let worst = rows.iter().map(|(_, top, _)| (top - at).abs()).fold(0.0_f32, f32::max);
    assert!(worst <= 1.0, "a frame of the fold moved what the reader reads by {worst:.1} points (frame: message / answer): {}", said_table(&rows));
}
