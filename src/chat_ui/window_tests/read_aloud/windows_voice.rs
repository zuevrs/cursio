//! Reading an answer aloud with the voice of Windows: the window, the bar, the floor and the beat are the real ones (`read_aloud`), and the voice is the Windows voice over a stand-in for SAPI that says
//! nothing aloud and touches nothing of the PC (`WindowsStandIn`). What is checked besides what is checked of any voice is what the engine was asked: which text, by which voice, how many times,
//! and nothing at all where nothing is read. Nothing of it reaches the agent, and the half-written line in the field stays as it is.

use super::*;
use crate::voice::turns::WindowsStandIn;

/// A line that the person has written and not sent.
const DRAFT: &str = "a line that is not sent yet";
const RUSSIAN: &str = "Сборка прошла успешно.";
const RUSSIAN_END: &str = "Все тесты зелёные.";

/// The Windows voice is in the place of the system's: nothing is said aloud.
fn the_voice_of_windows() -> WindowsStandIn {
    let (voice, engine) = WindowsStandIn::new();
    floor::with(|floor| floor.use_voice(voice));
    engine
}

/// A half-written line is in the field.
fn a_line_in_the_field(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(DRAFT, window, cx));
    });
}

/// The agent was told nothing since `sent_before`, and the field holds the line that was in it.
fn nothing_else_was_touched(view: &Entity<ChatView>, sent_before: usize, cx: &App) {
    assert_eq!(said_so().len(), sent_before, "the agent was told nothing");
    assert_eq!(view.read(cx).draft(cx), DRAFT, "the field holds what it held");
}

#[gpui_kit::test]
fn the_voice_of_windows_reads_from_the_chosen_paragraph_to_the_end_of_that_answer_and_nothing_else_is_touched(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "tests were run again", window, cx);
        assert!(view.read(cx).is_reading_aloud());
        assert_eq!(engine.said(), [SECOND], "it begins at the paragraph that the words are in, whole, and not at the words");
        assert_eq!(engine.voices_said_with(), [Some("en-us-david".to_string())], "by the voice that the PC prefers for English");
    })
    .unwrap();
    engine.finish();
    beat(cx);
    assert_eq!(engine.said(), [SECOND, THIRD], "the next paragraph follows the one that ended");
    engine.finish();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(engine.said(), [SECOND, THIRD], "the end of that answer is the end: the next answer is not read, and no text was said twice");
        assert!(!view.read(cx).is_reading_aloud());
        assert!(!drawn(window, cx).iter().any(|name| name.starts_with("chat-reading")), "nothing of it stays on the screen");
        assert!(!floor::with(|floor| floor.is_held()), "the voice is let go of");
        assert_eq!(engine.opens(), 1, "one output served the whole reading");
        assert_eq!(engine.silences(), 0, "nothing was cut");
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_in_two_languages_is_read_by_a_voice_of_each_in_the_order_it_was_written(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let events = vec![asked("как дела"), said(&format!("{RUSSIAN}\n\n{SECOND}\n\n{RUSSIAN_END}")), done()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "Сборка прошла", window, cx);
        assert_eq!(engine.said(), [RUSSIAN]);
    })
    .unwrap();
    engine.finish();
    beat(cx);
    engine.finish();
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(engine.said(), [RUSSIAN, SECOND, RUSSIAN_END], "each paragraph once, in order");
        assert_eq!(
            engine.voices_said_with(),
            [Some("ru-ru-irina".to_string()), Some("en-us-david".to_string()), Some("ru-ru-irina".to_string())],
            "Cyrillic by the Russian voice and English by the English one"
        );
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pause_a_tab_and_a_stop_silence_the_engine_and_a_continue_says_the_cut_sentence_once_more(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert_eq!(engine.said(), [FIRST]);
        click_named(window, cx, "chat-reading-pause");
        assert!(!engine.is_saying(), "the engine is silenced at once");
        assert_eq!(engine.silences(), 1);
        assert!(view.read(cx).is_reading_aloud(), "and the reading is kept");
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(engine.said(), [FIRST, FIRST], "the sentence that was cut is said again from its first word, and nothing before it");
        assert!(engine.is_saying());
        // The Thread goes behind another tab: the reading is paused where it is, and is found paused.
        view.update(cx, |view, cx| view.set_in_front(false, cx));
        assert!(!engine.is_saying(), "nothing is said over a Thread that nobody sees");
        assert_eq!(engine.silences(), 2);
        view.update(cx, |view, cx| view.set_in_front(true, cx));
        window.render_frame(cx);
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(engine.said(), [FIRST, FIRST, FIRST]);
        click_named(window, cx, "chat-reading-stop");
        assert!(!engine.is_saying());
        assert_eq!(engine.silences(), 3);
        assert!(!view.read(cx).is_reading_aloud());
        assert!(!floor::with(|floor| floor.is_held()), "the voice is nobody's after a stop");
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
    beat(cx);
    assert_eq!(engine.said(), [FIRST, FIRST, FIRST], "nothing more was said");
}

#[gpui_kit::test]
fn closing_the_thread_silences_the_engine_and_lets_go_of_the_voice(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(engine.is_saying());
    })
    .unwrap();
    drop(view);
    cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    assert!(!engine.is_saying(), "nothing speaks once the Thread is gone");
    assert_eq!(engine.silences(), 1);
    assert!(!floor::with(|floor| floor.is_held()), "and the voice is nobody's");
    assert_eq!(engine.said(), [FIRST]);
}

#[gpui_kit::test]
fn a_pc_with_no_output_says_so_and_the_engine_is_given_nothing_to_say(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    engine.has_no_output();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
    })
    .unwrap();
    engine.settle();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(engine.said().is_empty(), "nothing reached the engine");
        assert!(!view.read(cx).is_reading_aloud());
        let words = view.read(cx).read_aloud_words().expect("a reading that cannot be said is told, not silent");
        assert!(words.contains("no voice to read with"), "{words}");
        assert!(drawn(window, cx).iter().any(|name| name == "chat-reading-note"), "the reason is on the screen");
        assert!(!floor::with(|floor| floor.is_held()));
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_engine_that_fails_while_it_reads_ends_the_reading_with_its_reason_and_is_not_asked_again(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert_eq!(engine.said(), [FIRST]);
    })
    .unwrap();
    engine.fails("the engine stopped");
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).is_reading_aloud());
        let words = view.read(cx).read_aloud_words().expect("the reason is told");
        assert!(words.contains("The voice failed") && words.contains("the engine stopped"), "{words}");
        assert!(!floor::with(|floor| floor.is_held()));
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
    beat(cx);
    assert_eq!(engine.said(), [FIRST], "what failed was not said again, and nothing after it was said");
}

#[gpui_kit::test]
fn a_language_that_the_pc_has_no_voice_for_is_told_by_name_and_is_never_given_to_a_voice(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    engine.has_only_english();
    let events = vec![asked("как дела"), said(RUSSIAN), done()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "Сборка прошла", window, cx);
    })
    .unwrap();
    engine.settle();
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(engine.said().is_empty(), "no voice speaks it, so none was given it");
        assert!(!view.read(cx).is_reading_aloud());
        let words = view.read(cx).read_aloud_words().expect("the word is there");
        assert!(words.contains("ru"), "it names the language that has no voice: {words}");
        assert!(!floor::with(|floor| floor.is_held()));
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_of_nothing_but_code_is_not_read_and_the_engine_is_not_asked_anything(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let events = vec![asked("show me"), said("```rust\nlet answer = 42;\nprintln!(\"{answer}\");\n```"), done()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "answer", window, cx);
        assert!(!view.read(cx).is_reading_aloud());
        assert!(drawn(window, cx).iter().any(|name| name == "chat-reading-note"), "the person is told why");
        assert!(engine.was_asked_nothing(), "a listing is not read, and the engine was not even asked for its voices");
        assert!(!floor::with(|floor| floor.is_held()), "the voice was never taken");
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_conversation_that_begins_silences_a_reading_by_the_voice_of_windows_and_none_begins_over_it(cx: &mut TestAppContext) {
    let engine = the_voice_of_windows();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        a_line_in_the_field(&view, window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "tests were run again", window, cx);
        assert!(view.read(cx).is_reading_aloud());
        assert_eq!(engine.said(), [SECOND]);
        floor::call_begins();
        assert!(!engine.is_saying(), "the voice is the conversation's: what was being read is silenced at once");
        assert!(engine.silences() >= 1, "the engine was told to be silent");
    })
    .unwrap();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        // A call now keeps the place, with Stop available throughout.
        assert!(view.read(cx).is_reading_aloud());
        let controls = drawn(window, cx);
        assert!(controls.iter().any(|id| id == "chat-reading-stop"));
        assert!(!controls.iter().any(|id| id == "chat-reading-continue"));
        window.render_frame(cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "tests were run again", window, cx);
        assert_eq!(engine.said(), [SECOND], "nothing was said over the conversation");
        assert!(view.read(cx).read_aloud_words().is_some(), "the person is told why");
        assert!(view.read(cx).is_reading_aloud());
        floor::call_ends();
    })
    .unwrap();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(engine.said(), [SECOND, SECOND]);
        assert!(view.read(cx).is_reading_aloud());
        nothing_else_was_touched(&view, sent_before, cx);
    })
    .unwrap();
}
