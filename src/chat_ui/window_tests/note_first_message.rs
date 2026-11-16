//! The note that a Codex Thread opens with (`Codex cannot use Cursio's question card, ...`, said by the engine right after `Hello { ready: true }`) is never lost to
//! the first message (fix234_codex_note_race: the pictures `golden_effort_show_codex_*` drew it in one run and not in another). The log holds it above the message
//! where the agent was up when the message was said, and under it where the message was said before (`pack_thread_first_words`: that message is the first row of the
//! Thread from the frame it was said, `ChatLog::put_early`, and the note comes after it). What differs is whether it is IN SIGHT, and that is the rule of the page
//! (`page.rs`, `send_top.rs`): a message sent to an agent that is up goes to the top of the list and the rows before it go up out of sight, one scroll away (the
//! owner's A579); a message that waited for the agent has nothing before it to be paged away. A scene that types its first message after a fixed wait draws the one
//! or the other by how fast the agent started.

use super::*;
use crate::chat::How;

/// The note as the engine says it for Codex (`acp/engine/door.rs`, `say_no_address`): the plain sentence and, under `Details`, the reason.
const NOTE: &str = "Codex cannot use Cursio's question card, so where it needs an answer it asks in words.\n\
                    Codex does not take tools at an address, so Cursio cannot give it its tool that asks you with a card.";

fn the_note() -> Event {
    Event::Note { text: NOTE.into(), bad: false }
}

/// The agent says that it is up.
fn up() -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

/// What the program tells first in a new Thread: it has begun, and the agent is not up.
fn on_its_way() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The echo of a message and the beginning of its turn, as the program of the pane tells them.
fn echo(words: &str) -> [Event; 2] {
    [Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started]
}

/// What a test holds of its window.
struct Seen {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
    _clock: crate::widgets::TestStepClockGuard,
    _guard: WindowGuard,
}

/// `n` frames of the window.
fn frames(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, n: usize) {
    for _ in 0..n {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
}

/// A window of a pane that is 860 by 900 points over a Thread that began as `opening` tells.
fn window_over(cx: &mut TestAppContext, opening: Vec<Event>) -> Seen {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, terminal, view) = chat_window(cx, true, opening);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        frames(&view, window, cx, 4);
    })
    .unwrap();
    Seen { handle, terminal, view, _clock: clock, _guard: guard }
}

/// Where the box of the conversation begins.
fn list_top() -> f32 {
    crate::probe::drawn_of("chat-transcript").expect("the transcript is drawn").1
}

impl Seen {
    fn frames(&self, cx: &mut TestAppContext, n: usize) {
        cx.update_window(self.handle, |_, window, cx| frames(&self.view, window, cx, n)).unwrap();
    }

    /// The conversation is told by hand, and the view is told with it (`sync`, where what waited for the agent is told to it).
    fn hears(&self, events: &[Event], cx: &mut TestAppContext) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
            self.view.update(cx, |view, cx| view.sync(cx));
        });
        self.frames(cx, 2);
    }

    /// The reader writes `words` in the field and presses Return.
    fn says(&self, words: &str, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
        })
        .unwrap();
        self.frames(cx, 2);
    }

    /// The moments of the clock that the move of a page reads, drawn as a window draws them: a frame at the start of each step.
    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        let mut left = 400u64;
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

    /// The place of the note in the log: none where the log does not hold it.
    fn note_at(&self, cx: &mut TestAppContext) -> Option<usize> {
        cx.update(|cx| {
            let terminal = self.terminal.read(cx);
            terminal.chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text == NOTE)))
        })
    }

    /// How far under the top of the list the row of `item` stands, as the last frame drew it: none where it was not drawn.
    fn line_of(&self, item: usize, cx: &mut TestAppContext) -> Option<f32> {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).map(|(top, _)| top - list_top()))
    }

    /// Whether any of the row of `item` is within the box of the list.
    fn in_sight(&self, item: usize, cx: &mut TestAppContext) -> bool {
        cx.update(|cx| self.view.read(cx).spans.borrow().span_of(item).is_some_and(|(_, bottom)| bottom > list_top()))
    }
}

/// The motion of a page (`page::glide_in_test`) is on while this lives, and back where a process starts it when it ends, also when an assertion fails.
struct Gliding;

impl Gliding {
    fn on() -> Gliding {
        crate::chat_ui::page::glide_in_test(true);
        Gliding
    }
}

impl Drop for Gliding {
    fn drop(&mut self) {
        crate::chat_ui::page::glide_in_test(false);
    }
}

/// The agent is up when Return is pressed (the other way round from the last test): the page of A579 is armed. What it does to the VIEW is read with the move
/// of a page on (`moves`; the tests below call it so, see why under them) or off, and with the turn at its start or at its end (`ends`: the answer and `Done`); the log
/// must hold the note in all of them. It says where the note and the message stand under the top of the list, as the last frame drew them, and whether the note is in sight.
fn the_up_path(cx: &mut TestAppContext, moves: bool, ends: bool) -> (Option<f32>, Option<f32>, bool) {
    let _glide = moves.then(Gliding::on);
    let seen = window_over(cx, vec![the_note()]);
    assert_eq!(seen.note_at(cx), Some(0), "the Thread opens with the note");
    assert!(seen.in_sight(0, cx), "before any message the note is the first thing in the list");
    seen.says("hello", cx);
    seen.hears(&echo("hello"), cx);
    seen.settle(cx);
    if ends {
        seen.hears(&[Event::Said { text: "Hello from the fake agent. You said: hello".into(), fresh: true }], cx);
        seen.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx);
        seen.settle(cx);
    }
    assert_eq!(seen.note_at(cx), Some(0), "the log still holds the note, above the message");
    let (note, message) = (seen.line_of(0, cx), seen.line_of(1, cx));
    assert!(message.is_some(), "the message was drawn: {note:?} {message:?}");
    (note, message, seen.in_sight(0, cx))
}

/// The page is pinned WITH its move (`Gliding`) only. Without the move (a test, a script) the list of a Thread that holds just the note and one message is not
/// scrolled: the note stays at 16 points and the message at 40, the note in sight. That was measured in r203's gate, where the two variants without the move that were
/// first written here failed alone and no other commit of the round touches the page; they are taken out, the page of a long list put there at once is pinned by
/// the older pins of the page, and `b1013` asks whether a window with reduced motion should page a short Thread too (the test after these two holds its answer).
#[gpui_kit::test]
fn the_first_message_to_an_agent_that_is_up_leaves_the_note_in_the_log_and_out_of_sight_with_the_move_at_the_start_of_its_turn(cx: &mut TestAppContext) {
    let (note, message, in_sight) = the_up_path(cx, true, false);
    assert!(!in_sight, "with the move, at the start of the turn: the line of the note and of the message, under the top of the list: {note:?} {message:?}");
}

#[gpui_kit::test]
fn the_first_message_to_an_agent_that_is_up_leaves_the_note_in_the_log_and_out_of_sight_with_the_move_at_the_end_of_its_turn(cx: &mut TestAppContext) {
    let (note, message, in_sight) = the_up_path(cx, true, true);
    assert!(!in_sight, "with the move, at the end of the turn: the line of the note and of the message, under the top of the list: {note:?} {message:?}");
}

/// b1013 (r203's gate): THE TWO END STATES in one test, so that the rule is pinned and not only remembered. A message sent to an agent that is up pages the Thread (the note goes out
/// of sight, one scroll above the message at the top) only WITH the move of A579; without it (a script, reduced motion: `page::glides` is false in a test unless it is turned on) the
/// list of a Thread that holds just the note and one message is not scrolled, the note stays under the top padding of the list and the message under it, the note in sight. It is the
/// rule and not a fault: the room that lets the list put a message at the top comes with the move, and giving a short list that room at once would move every picture that sends a
/// message into a short Thread (`page::glides` says so over the rule). A change of either state is a deliberate change of A579's rule and is written here as one.
#[gpui_kit::test]
fn a_message_to_an_agent_that_is_up_pages_a_short_thread_only_with_the_move_and_without_it_the_list_is_not_scrolled(cx: &mut TestAppContext) {
    let (note, message, in_sight) = the_up_path(cx, true, false);
    assert!(!in_sight, "with the move the Thread is paged and the note is out of sight: {note:?} {message:?}");
    let (note, message, in_sight) = the_up_path(cx, false, false);
    assert!(in_sight, "without the move the list is not scrolled and the note stays in sight: {note:?} {message:?}");
    let (note, message) = (note.expect("the note was drawn"), message.expect("the message was drawn"));
    assert!((note - S4).abs() <= 1.0, "the note stays at the top padding of the list: {note}");
    assert!(message > note, "and the message stands under it: {note} {message}");
}

/// MENDED to the new fact (`pack_thread_first_words`, his A834): the first message that waited for the agent is the first row of the Thread from the frame it was said,
/// so the note that the agent says when it is up stands UNDER it (it stood above it when the message was only in the strip until the agent had it), both are in sight,
/// and the program's telling of the message is that row and not a second one.
#[gpui_kit::test]
fn the_first_message_that_waited_for_the_agent_is_the_first_row_and_the_note_stands_under_it_in_sight(cx: &mut TestAppContext) {
    let seen = window_over(cx, on_its_way());
    seen.says("hello", cx);
    assert_eq!(cx.update(|cx| seen.view.read(cx).held_words()), ["hello"], "the agent is not up, so the words wait in the window");
    // The agent comes up, says its note, and the window tells it the words that waited; the program echoes them.
    seen.hears(&[up(), the_note()], cx);
    assert!(cx.update(|cx| seen.view.read(cx).held_words().is_empty()), "what waited was told to the agent in the frame that it was up");
    seen.hears(&echo("hello"), cx);
    seen.settle(cx);
    assert_eq!(seen.note_at(cx), Some(1), "the log holds the message first, as it was put when it was said, and the note under it");
    assert!(seen.in_sight(0, cx) && seen.in_sight(1, cx), "the message and the note are both in sight: nothing is above the message to be paged away");
    let (message, note) = (seen.line_of(0, cx).expect("the message was drawn"), seen.line_of(1, cx).expect("the note was drawn"));
    assert!(message >= 0.0 && note > message, "the message first and the note under it, as they stand when nothing moves: {message} {note}");
    let said = cx.update(|cx| seen.terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::User { .. })).count()));
    assert_eq!(said, 1, "the message that the program told is the row that was put, and no second one");
}
