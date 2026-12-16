//! The jump from a quote to the passage that it was taken from (`ChatView::show_passage`): the Thread that has the passage lights it where it stands, and of two paragraphs that say the same
//! words the one that was quoted; a Thread that has not got it (it says other words now, or the words are there but not where the quote stood) shows nothing in its place and says so.
//! The Threads are told by hand, in a stand-in of this run's own: no agent is started and no file of an agent is read.

use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::PreviewRow;
use crate::chat_ui::thread_refs::passages::{self, Anchor, Source};
use crate::handoff::{Spoken, Told};
use crate::widgets;

/// Who said it (the person, or the agent) and the words.
type Said<'a> = (bool, &'a str);

const CODE: &str = "```rust\nlet answer = renew();\n\nuse_it(answer);\n```";

const TOLD: [Said; 5] = [
    (true, "Fix the login bug.\n\nIt fails when the token is old."),
    (false, "Done."),
    (true, "Thanks"),
    (false, "Done."),
    (false, "A long answer \u{1f642}\n\n```rust\nlet answer = renew();\n\nuse_it(answer);\n```\n\nThat is all."),
];

/// The passages of a conversation as the agent's own file tells it, for the anchors that a quote keeps.
fn source(told: &[Said]) -> Source {
    passages::source_of(&Told { spoken: told.iter().map(|(by_person, text)| Spoken { by_person: *by_person, text: text.to_string() }).collect(), cut: false })
}

/// The anchor of the `nth` passage (from the first) that says `text`.
fn anchor(told: &[Said], text: &str, nth: usize) -> Box<Anchor> {
    Box::new(source(told).passages.iter().filter(|passage| passage.text == text).nth(nth).expect("the passage is listed").anchor.clone())
}

/// A Thread of this window that has said `told`.
fn thread(cx: &mut TestAppContext, told: &[Said]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = told
        .iter()
        .map(|(by_person, text)| {
            if *by_person { Event::User { text: text.to_string(), queued: false, files: Vec::new() } } else { Event::Said { text: text.to_string(), fresh: true } }
        })
        .collect();
    chat_window(cx, true, events)
}

fn show(cx: &mut TestAppContext, view: &Entity<ChatView>, anchor: Box<Anchor>, name: &str) {
    cx.update(|cx| view.update(cx, |view, cx| view.show_passage(anchor, name.to_string(), cx)));
    cx.run_until_parked();
}

/// The items of the Thread that are lit.
fn lit(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Vec<usize> {
    cx.update(|cx| {
        let count = terminal.read(cx).chat().expect("a conversation").items.len();
        (0..count).filter(|ix| view.read(cx).hit_light(*ix).is_some()).collect()
    })
}

/// The items that say exactly `text`, a message of the person or of the agent.
fn items_saying(cx: &mut TestAppContext, terminal: &Entity<Terminal>, text: &str) -> Vec<usize> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { text: said, .. } | Item::Said(said) if said == text)).map(|(ix, _)| ix).collect()
    })
}

fn said_here(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| notes(terminal, cx))
}

#[gpui_kit::test]
fn of_two_paragraphs_that_say_the_same_words_the_one_that_was_quoted_is_lit(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = thread(cx, &TOLD);
    let done = items_saying(cx, &terminal, "Done.");
    assert_eq!(done.len(), 2, "the Thread says it twice");
    show(cx, &view, anchor(&TOLD, "Done.", 1), "Fix the login bug");
    assert_eq!(lit(cx, &terminal, &view), vec![done[1]], "the second of the two, and not the first");
    show(cx, &view, anchor(&TOLD, "Done.", 0), "Fix the login bug");
    assert_eq!(lit(cx, &terminal, &view), vec![done[0]], "and the first when that was the one quoted");
    assert!(said_here(cx, &terminal).is_empty(), "a passage that is found says nothing about it");
}

#[gpui_kit::test]
fn a_paragraph_inside_a_long_answer_is_found_in_it_with_its_marks_and_its_emoji(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = thread(cx, &TOLD);
    let long = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Said(text) if text.contains("use_it")))).expect("the long answer");
    for words in [CODE, "A long answer \u{1f642}", "That is all."] {
        show(cx, &view, anchor(&TOLD, words, 0), "Fix the login bug");
        assert_eq!(lit(cx, &terminal, &view), vec![long], "{words:?} is in the long answer");
    }
}

#[gpui_kit::test]
fn the_first_paragraph_of_a_message_of_the_person_is_found_in_the_message_that_has_two(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = thread(cx, &TOLD);
    show(cx, &view, anchor(&TOLD, "It fails when the token is old.", 0), "Fix the login bug");
    assert_eq!(lit(cx, &terminal, &view), items_saying(cx, &terminal, "Fix the login bug.\n\nIt fails when the token is old."));
}

#[gpui_kit::test]
fn a_passage_that_the_thread_does_not_say_any_more_lights_nothing_and_the_thread_says_so(cx: &mut TestAppContext) {
    let now = [(true, "Hello"), (false, "Hi there")];
    let (_guard, _handle, terminal, view) = thread(cx, &now);
    show(cx, &view, anchor(&TOLD, "That is all.", 0), "Fix the login bug");
    assert!(lit(cx, &terminal, &view).is_empty(), "nothing is shown in the place of what is not there");
    let said = said_here(cx, &terminal);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("Fix the login bug"), "the line names the Thread that the quote was of: {said:?}");
}

#[gpui_kit::test]
fn words_that_are_there_once_when_the_quote_was_of_the_second_say_that_it_moved_and_light_nothing(cx: &mut TestAppContext) {
    // The quote was the second "Done." of its Thread, said after "Thanks". Here the Thread says it once.
    let once = [(true, "Thanks"), (false, "Done.")];
    let (_guard, _handle, terminal, view) = thread(cx, &once);
    show(cx, &view, anchor(&TOLD, "Done.", 1), "Fix the login bug");
    assert!(lit(cx, &terminal, &view).is_empty(), "the words are there once and the quote was of the second");
    let moved = said_here(cx, &terminal);
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!(moved[0].contains("Fix the login bug"), "{moved:?}");
    // A passage that is gone altogether is told another way.
    show(cx, &view, anchor(&TOLD, "That is all.", 0), "Fix the login bug");
    let said = said_here(cx, &terminal);
    assert_eq!(said.len(), 2, "{said:?}");
    assert_ne!(said[0], said[1], "a passage that moved is told from one that is gone");
}

#[gpui_kit::test]
fn the_second_of_two_that_stood_after_other_words_is_not_the_one_that_stands_after_these(cx: &mut TestAppContext) {
    let reordered = [(true, "Hello"), (false, "Done."), (true, "Something else"), (false, "Done.")];
    let (_guard, _handle, terminal, view) = thread(cx, &reordered);
    show(cx, &view, anchor(&TOLD, "Done.", 1), "Fix the login bug");
    assert!(lit(cx, &terminal, &view).is_empty(), "what stood before it is not what stands before this one");
    assert_eq!(said_here(cx, &terminal).len(), 1);
}

fn asked(n: usize) -> String {
    format!("message {n}")
}

fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words, so that the row is a line or two tall.")
}

/// What a Thread that is gone back to tells in the end, as the agent replays it, and what a preview of it holds before that: the last exchanges only.
fn exchanges(range: std::ops::Range<usize>) -> Vec<Event> {
    range.flat_map(|n| [Event::User { text: asked(n), queued: false, files: Vec::new() }, Event::Said { text: answered(n), fresh: true }]).collect()
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.note_preview(cx);
            view.come_back_now(cx);
        });
    });
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_passage_of_a_thread_that_is_gone_back_to_waits_for_the_whole_replay_and_is_lit_when_it_has_taken_the_place_of_the_preview(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let told: Vec<(bool, String)> = (0..12).flat_map(|n| [(true, asked(n)), (false, answered(n))]).collect();
    let told: Vec<Said> = told.iter().map(|(by_person, text)| (*by_person, text.as_str())).collect();
    let preview = Event::Preview {
        rows: (8..12).flat_map(|n| [PreviewRow { user: true, text: asked(n), at: None }, PreviewRow { user: false, text: answered(n), at: None }]).collect(),
    };
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), preview]);
    settle(cx, handle);
    // The passage is in an early exchange, which the rows of the preview do not have.
    show(cx, &view, anchor(&told, &answered(5), 0), "Fix the login bug");
    assert!(lit(cx, &terminal, &view).is_empty(), "while the rows of the preview stand nothing is lit");
    assert!(said_here(cx, &terminal).is_empty(), "and nothing is said of a passage that may yet come: the wish is not given up");
    hear(cx, &terminal, &view, vec![Event::Loading { total: 24 }]);
    hear(cx, &terminal, &view, exchanges(0..12));
    hear(cx, &terminal, &view, vec![hello(true, Some("s-1")), Event::Resumed { loaded: true, told: 0 }]);
    cx.update(|cx| view.update(cx, |view, cx| view.hit_seek(cx)));
    settle(cx, handle);
    let at = cx
        .update(|cx| terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Said(text) if *text == answered(5))))
        .expect("the replay has it");
    assert_eq!(lit(cx, &terminal, &view), vec![at], "the answer of the replay is lit");
    assert!(said_here(cx, &terminal).is_empty());
}
