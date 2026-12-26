//! The first message said before the agent is up, in a window (`pack_thread_first_words`, his A834: «я заметил у них прям быстро вообще клод открылся
//! и ответил»): it stands in the Thread in the frame it was said, as a row with a quiet mark that says it waits for the agent, the strip over the
//! field is not for it, the field is free, the line of the start comes a third of a second after the words, and the agent's own telling of the
//! message is that row. What the data does is in `tests/first_words.rs`. No agent runs: the Thread is told by hand, and time is the window's
//! motion clock, moved by the test.

use super::held_messages::{failed, on_its_way, say, told_words, up};
use super::live_waits::{Boxes, drawn, hear, pass};
use super::*;
use crate::chat::{Early, Event};
use crate::widgets;

const WORDS: &str = "first words";

/// The messages of the person's side that the conversation holds, in order.
fn rows(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    terminal
        .read(cx)
        .chat()
        .map(|log| {
            log.items
                .iter()
                .filter_map(|item| match item {
                    Item::User { text, queued: false, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn said(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| say(view, words, window, cx)).unwrap();
}

/// What the window is told, and a clean look at the frame that follows: `hear` forgets nothing, so a name that an earlier frame drew would still be in what it
/// reports, and a test that says that something is gone looks at a frame that forgot them all.
fn heard(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) -> Boxes {
    hear(cx, handle, terminal, view, told);
    drawn(cx, handle, view, 860.0, 900.0)
}

fn mark_of(terminal: &Entity<Terminal>, cx: &App, ix: usize) -> Option<Early> {
    terminal.read(cx).chat().and_then(|log| log.early_mark(ix))
}

fn says_mark(boxes: &Boxes, words: &str) -> bool {
    boxes.keys().any(|name| name == &format!("chat-early-says-{words}"))
}

fn line_says_starting(boxes: &Boxes) -> bool {
    boxes.keys().any(|name| name.starts_with("chat-live-says-starting"))
}

#[gpui_kit::test]
fn a_message_said_before_the_agent_is_up_is_in_the_thread_at_once_with_the_mark_and_the_field_is_free(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), [WORDS], "the words are a row of the Thread in the frame they were said");
        assert_eq!(mark_of(&terminal, cx, 0), Some(Early::Waits));
        assert!(view.read(cx).draft(cx).is_empty(), "the field is free");
        assert!(view.read(cx).takes_words(cx), "and takes more words");
        assert_eq!(view.read(cx).held_words(), [WORDS], "the window holds them for the agent, whose program does not read yet");
    });
    assert!(told_words().is_empty(), "nothing was told to an agent that is not up");
    assert!(boxes.contains_key("msg-box-0"), "the row is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("chat-early-mark-0") && says_mark(&boxes, "waiting-for-the-agent"), "with its mark: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-queued-strip") && !boxes.contains_key("chat-foot-chip-queue"), "no strip and no chip of the queue for it");
    let (row, mark) = (boxes["msg-box-0"], boxes["chat-early-mark-0"]);
    assert!(mark.1 >= row.1 + row.3 - 0.5, "the mark stands under the words: {mark:?} under {row:?}");
    assert!(!boxes.contains_key("chat-live-line"), "the line of the start has not come at 0 ms");
}

#[gpui_kit::test]
fn the_line_of_the_start_says_what_is_waited_for_after_a_third_of_a_second_and_not_before(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    drawn(cx, handle, &view, 860.0, 900.0);
    // The start has gone on for a second with nothing said: no line, as it has always been.
    pass(1000);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "nothing said, nothing waited for: no line in the first six seconds");
    said(cx, handle, &view, WORDS);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "0 ms after the words");
    pass(299);
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key("chat-live-line"), "299 ms after the words");
    pass(1);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line") && line_says_starting(&boxes), "300 ms after the words the line says that the agent starts: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("chat-early-mark-0"), "and the row keeps its mark");
    // The line hangs under the row, which is the last of the Thread: the mark is between them.
    let (mark, line) = (boxes["chat-early-mark-0"], boxes["chat-live-line"]);
    assert!(line.1 >= mark.1 + mark.3 - 0.5, "the line is under the mark: {line:?} under {mark:?}");
    cx.update(|cx| assert_eq!(rows(&terminal, cx), [WORDS]));
}

#[gpui_kit::test]
fn the_agent_telling_the_message_is_the_row_and_the_mark_goes_and_it_is_told_once(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    let up_boxes = heard(cx, handle, &terminal, &view, vec![up()]);
    assert_eq!(told_words(), [WORDS], "told in the frame the agent is up, once");
    cx.update(|cx| assert_eq!(mark_of(&terminal, cx, 0), Some(Early::Waits), "up is not taken: the mark stays until the agent says it has the message"));
    assert!(up_boxes.contains_key("chat-early-mark-0"));
    assert!(!line_says_starting(&up_boxes), "the line of the start is gone with the start");
    let taken = heard(cx, handle, &terminal, &view, vec![Event::User { text: WORDS.into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]);
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), [WORDS], "one row: the agent's telling of it is the row");
        assert_eq!(mark_of(&terminal, cx, 0), None);
        assert!(view.read(cx).held_words().is_empty());
    });
    assert!(taken.contains_key("msg-box-0") && !taken.contains_key("msg-box-1"), "one row is drawn: {:?}", taken.keys().collect::<Vec<_>>());
    assert!(!taken.contains_key("chat-early-mark-0"), "and the mark is gone: {:?}", taken.keys().collect::<Vec<_>>());
    assert_eq!(told_words(), [WORDS], "and nothing was told twice");
}

#[gpui_kit::test]
fn a_start_that_failed_keeps_the_row_and_says_that_it_was_not_sent(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    let boxes = heard(cx, handle, &terminal, &view, failed());
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), [WORDS], "the words stay where they were said");
        assert_eq!(mark_of(&terminal, cx, 0), Some(Early::NotSent));
        assert_eq!(view.read(cx).held_words(), [WORDS], "and the window still holds them: `Try again` tells them to the next agent");
    });
    assert!(told_words().is_empty());
    assert!(boxes.contains_key("msg-box-0"), "{:?}", boxes.keys().collect::<Vec<_>>());
    assert!(says_mark(&boxes, "not-sent"), "the mark says that it was not sent: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-queued-strip") && !boxes.contains_key("chat-foot-chip-queue"), "and no strip lists it a second time");
}

#[gpui_kit::test]
fn what_is_said_after_the_first_message_waits_in_the_strip_and_the_first_is_not_listed_there(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "one", window, cx);
        say(&view, "two", window, cx);
    })
    .unwrap();
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), ["one"], "the first is the row, and the second is not");
        assert_eq!(view.read(cx).held_words(), ["one", "two"]);
        let (lines, first) = view.read(cx).queued_lines(cx);
        assert_eq!((lines.iter().map(|(_, words, _)| words.as_str()).collect::<Vec<_>>(), first), (vec!["two"], 0), "the strip has the second alone, at its place");
    });
    hear(cx, handle, &terminal, &view, vec![up()]);
    assert_eq!(told_words(), ["one", "two"], "both go, in the order they were said");
    // The agent tells the first as a message and the second as one that waits for the turn: the second is the strip's, as it was.
    let boxes = heard(
        cx,
        handle,
        &terminal,
        &view,
        vec![
            Event::User { text: "one".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::User { text: "two".into(), queued: true, files: Vec::new() },
        ],
    );
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), ["one"], "one row of the person's, and the queued one is the engine's");
        let (lines, first) = view.read(cx).queued_lines(cx);
        assert_eq!((lines.iter().map(|(_, words, _)| words.as_str()).collect::<Vec<_>>(), first), (vec!["two"], 1), "the second is the engine's line now");
    });
    assert!(!boxes.contains_key("chat-early-mark-0"));
}

#[gpui_kit::test]
fn a_thread_that_is_not_a_plain_beginning_keeps_the_strip_for_what_is_said_in_it(cx: &mut TestAppContext) {
    // A Thread let go while quiet that is brought back has a session already: what the agent tells of it stands in the rows, and a row that the window put
    // would stand above or below them.
    let woken = vec![
        Event::Asleep { on: true },
        Event::Asleep { on: false },
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) },
    ];
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, woken);
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    cx.update(|cx| {
        assert!(rows(&terminal, cx).is_empty(), "no row for it: {:?}", rows(&terminal, cx));
        assert_eq!(view.read(cx).held_words(), [WORDS]);
        assert_eq!(view.read(cx).queued_lines(cx).0.len(), 1, "the strip lists it as it always did");
    });
}

#[gpui_kit::test]
fn the_row_is_a_row_of_the_list_for_the_find_and_the_draft_that_is_saved_still_holds_the_words(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    drawn(cx, handle, &view, 860.0, 900.0);
    cx.update(|cx| {
        let items = terminal.read(cx).chat().unwrap().items.clone();
        view.update(cx, |view, _| {
            view.find.open(&items);
            view.find.ask(&items, "first");
        });
        assert_eq!(view.read(cx).find.item(), Some(0), "the Find looks in the row");
        assert_eq!(view.read(cx).with_held("and more".into(), Vec::new()).0, format!("{WORDS}\n\nand more"), "the draft that is saved keeps the words that wait");
    });
}

#[gpui_kit::test]
fn the_words_given_to_a_pane_that_begins_are_a_row_in_its_thread_too(cx: &mut TestAppContext) {
    // The Quick Entry bar, the palette and `Try again` give a pane words to hold for its agent (`Terminal::pending_words`): the first of them stands in the
    // Thread as the first of what is typed there does.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    drawn(cx, handle, &view, 860.0, 900.0);
    cx.update(|cx| {
        let owner = view.read(cx).who_now(cx);
        terminal.update(cx, |terminal, _| {
            terminal.pending_words = ["kept words", "and these"].into_iter()
                .map(|words| held::Held { owner: owner.clone(), words: words.into(), files: Vec::new() }).collect();
        });
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(rows(&terminal, cx), ["kept words"], "the first is the row");
        assert_eq!(view.read(cx).held_words(), ["kept words", "and these"]);
        assert_eq!(view.read(cx).queued_lines(cx).0.len(), 1, "the second is the strip's");
    });
}

#[gpui_kit::test]
fn the_program_that_tells_its_first_words_after_the_message_was_said_does_not_take_the_row_away(cx: &mut TestAppContext) {
    // A window that is quicker than the program: the message is said, and then the start is told from its beginning.
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    drawn(cx, handle, &view, 860.0, 900.0);
    said(cx, handle, &view, WORDS);
    let boxes = heard(cx, handle, &terminal, &view, on_its_way());
    cx.update(|cx| {
        assert_eq!(rows(&terminal, cx), [WORDS], "the reset of the session is none of the person's words");
        assert_eq!(mark_of(&terminal, cx, 0), Some(Early::Waits));
    });
    assert!(boxes.contains_key("chat-early-mark-0") && !boxes.contains_key("chat-queued-strip"), "{:?}", boxes.keys().collect::<Vec<_>>());
}
