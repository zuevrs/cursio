//! Reading an answer aloud from the paragraph that was chosen (`read_aloud`), through the bar over a selection, with a voice that is the test's own: it says nothing, remembers what it was
//! given and ends a speech only when the test says so (`voice::reader::fake`). What is checked is what is said and in which order, what a pause keeps, what ends a reading, and that nothing else
//! of the window is touched: the agent is sent nothing, and the list does not move.

use super::edit_and_revert::click_named;
use super::*;
use crate::chat::Item;
use crate::voice::reader::fake::Script;
use crate::voice::reader::floor;
use crate::voice::turns::Spoke;
use std::time::Duration;

mod windows_voice;

const ANSWER: &str = "The build was checked first.\n\nThe tests were run again after that.\n\nThe notes are written down at the end.";
const FIRST: &str = "The build was checked first.";
const SECOND: &str = "The tests were run again after that.";
const THIRD: &str = "The notes are written down at the end.";
const OTHER: &str = "Another answer follows the first one here.";

fn asked(words: &str) -> Event {
    Event::User { text: words.into(), queued: false, files: Vec::new() }
}

fn said(words: &str) -> Event {
    Event::Said { text: words.into(), fresh: true }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

fn two_answers() -> Vec<Event> {
    vec![asked("how did it go"), said(ANSWER), done(), asked("and then"), said(OTHER), done()]
}

/// The voice of this test, in the place of the system's: nothing is said aloud.
fn a_voice() -> Script {
    let script = Script::default();
    floor::with(|floor| floor.use_voice(Box::new(script.voice())));
    script
}

/// The window is as wide as a pane is, and has drawn the list.
fn ready(window: &mut Window, cx: &mut App) {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
}

/// The items of the log that are an answer of the agent.
fn answers(view: &Entity<ChatView>, cx: &App) -> Vec<usize> {
    let terminal = view.read(cx).terminal.read(cx);
    terminal.chat().map(|log| log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(_))).map(|(ix, _)| ix).collect()).unwrap_or_default()
}

/// The bar is up over `words`, which were selected in the answer that is the item `item`: the pointer was let go in the middle of its row.
fn bar_over(view: &Entity<ChatView>, item: usize, words: &str, window: &mut Window, cx: &mut App) {
    let (top, bottom) = view.read(cx).spans.borrow().span_of(item).expect("the row of the answer was drawn");
    let at = gpui_kit::point(px(300.0), px((top + bottom) / 2.0));
    let actions = selection::bar_actions(&Item::Said(String::new()));
    view.update(cx, |view, cx| {
        view.picked = Some(cursor::Picked { actions, ..cursor::Picked::new(words, at) });
        cx.notify();
    });
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
}

/// What `Read from here` was pressed on: the bar, over `words` of the answer `item`.
fn read_from(view: &Entity<ChatView>, item: usize, words: &str, window: &mut Window, cx: &mut App) {
    bar_over(view, item, words, window, cx);
    click_named(window, cx, "chat-selection-read");
    window.render_frame(cx);
}

/// A beat of the reading passes, and whatever it asks for is done.
fn beat(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.run_until_parked();
}

fn drawn(window: &mut Window, cx: &mut App) -> Vec<String> {
    frames_of(window, cx).keys().cloned().collect()
}

#[gpui_kit::test]
fn read_from_here_is_the_third_action_of_the_bar_over_what_the_agent_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        bar_over(&view, first, "tests were run", window, cx);
        let names = drawn(window, cx);
        for name in ["chat-selection-quote", "chat-selection-copy", "chat-selection-read"] {
            assert!(names.iter().any(|drawn| drawn == name), "{name} is on the bar: {names:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chosen_paragraph_is_read_to_the_end_of_that_answer_and_no_further(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    let sent_before = said_so().len();
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "tests were run again", window, cx);
        assert!(view.read(cx).is_reading_aloud());
        assert!(view.read(cx).picked.is_none(), "the bar is let go of, as it is after every action");
        assert_eq!(script.said(), [SECOND], "it begins at the paragraph that the words are in, whole, and not at the words");
        let names = drawn(window, cx);
        for name in ["chat-reading", "chat-reading-pause", "chat-reading-stop"] {
            assert!(names.iter().any(|drawn| drawn == name), "{name} is drawn while it reads: {names:?}");
        }
    })
    .unwrap();
    script.finish();
    beat(cx);
    assert_eq!(script.said(), [SECOND, THIRD], "the next paragraph follows the one that ended");
    script.finish();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(script.said().len(), 2, "the end of that answer is the end: the next answer is not read");
        assert!(!view.read(cx).is_reading_aloud());
        assert!(!drawn(window, cx).iter().any(|name| name.starts_with("chat-reading")), "nothing of it stays on the screen");
        assert!(!floor::with(|floor| floor.is_held()), "the voice is let go of");
        assert_eq!(said_so().len(), sent_before, "the agent was told nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_pause_keeps_the_place_and_a_continue_goes_on_from_the_sentence_that_was_cut(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert_eq!(script.said(), [FIRST]);
        click_named(window, cx, "chat-reading-pause");
        assert!(script.live().is_none(), "the voice is stopped at once");
        assert!(view.read(cx).is_reading_aloud(), "and the reading is kept");
        let names = drawn(window, cx);
        assert!(names.iter().any(|name| name == "chat-reading-continue"), "a pause offers the continue: {names:?}");
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(script.said(), [FIRST, FIRST], "the sentence that was cut is said again from its first word, and nothing before it");
    })
    .unwrap();
    script.finish();
    beat(cx);
    assert_eq!(script.said().last().map(String::as_str), Some(SECOND), "and then the rest follows, not the answer from the top");
}

#[gpui_kit::test]
fn a_thread_that_goes_behind_a_tab_pauses_its_reading_where_it_is_and_finds_it_paused_when_it_is_back(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(script.live().is_some());
        view.update(cx, |view, cx| view.set_in_front(false, cx));
        assert!(script.live().is_none(), "nothing is said over a Thread that nobody sees");
        assert!(view.read(cx).is_reading_aloud(), "and the place is kept");
        // Told again, it stays as it is.
        view.update(cx, |view, cx| view.set_in_front(false, cx));
        assert_eq!(script.said(), [FIRST]);
        view.update(cx, |view, cx| view.set_in_front(true, cx));
        window.render_frame(cx);
        assert!(drawn(window, cx).iter().any(|name| name == "chat-reading-continue"), "it is paused, with its Continue, where the person left it");
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(script.said(), [FIRST, FIRST], "the sentence that was cut is said again, and nothing before it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stop_silences_the_voice_and_takes_the_bar_away_and_what_the_system_tells_late_is_nothing(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        let live = script.live().expect("it speaks");
        click_named(window, cx, "chat-reading-stop");
        assert!(script.live().is_none() && script.stopped().contains(&live));
        assert!(!view.read(cx).is_reading_aloud());
        assert!(!drawn(window, cx).iter().any(|name| name.starts_with("chat-reading")));
        // The system tells, late, that what was stopped has ended: there is no reading to go on with it.
        script.tell_late(live, Spoke::Finished);
    })
    .unwrap();
    beat(cx);
    assert_eq!(script.said(), [FIRST], "nothing more was said");
    assert!(!floor::with(|floor| floor.is_held()));
}

#[gpui_kit::test]
fn a_second_reading_takes_the_voice_from_the_first_and_there_is_one_voice_at_a_time(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let both = answers(&view, cx);
        read_from(&view, both[0], "tests were run again", window, cx);
        let first_live = script.live().expect("the first is speaking");
        read_from(&view, both[1], "answer follows", window, cx);
        assert_eq!(script.said(), [SECOND, OTHER], "the second reading is the second answer, from its start");
        assert!(script.stopped().contains(&first_live), "the voice of the first was silenced");
        assert_ne!(script.live(), Some(first_live));
        assert!(view.read(cx).is_reading_aloud());
    })
    .unwrap();
    // The first reading's last word would have been the third paragraph: it is never said.
    script.finish();
    beat(cx);
    assert!(!script.said().iter().any(|said| said == THIRD), "{:?}", script.said());
}

#[gpui_kit::test]
fn an_answer_with_nothing_but_code_says_so_and_says_nothing_aloud(cx: &mut TestAppContext) {
    let script = a_voice();
    let events = vec![asked("show me"), said("```rust\nlet answer = 42;\nprintln!(\"{answer}\");\n```"), done()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "answer", window, cx);
        assert!(script.said().is_empty(), "a listing is not read");
        assert!(!view.read(cx).is_reading_aloud());
        let names = drawn(window, cx);
        assert!(names.iter().any(|name| name == "chat-reading-note"), "the person is told why: {names:?}");
        assert!(!floor::with(|floor| floor.is_held()), "and the voice was never taken");
    })
    .unwrap();
    // The word goes by itself.
    crate::widgets::advance_clock(Duration::from_secs(10));
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(!drawn(window, cx).iter().any(|name| name.starts_with("chat-reading")), "it stood for a few seconds and is gone");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_language_that_no_installed_voice_speaks_is_told_by_name_and_nothing_is_said(cx: &mut TestAppContext) {
    let script = a_voice();
    script.lacks("ru");
    let events = vec![asked("как дела"), said("Сборка прошла успешно. Все тесты зелёные."), done()];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "Сборка прошла", window, cx);
        assert!(script.said().is_empty());
        assert!(!view.read(cx).is_reading_aloud());
        assert!(drawn(window, cx).iter().any(|name| name == "chat-reading-note"), "the reason is on the screen");
        let words = view.read(cx).read_aloud_words().expect("the word is there");
        assert!(words.contains("ru"), "it names the language that has no voice: {words}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_computer_with_no_voice_says_so(cx: &mut TestAppContext) {
    let script = a_voice();
    script.has_no_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(!view.read(cx).is_reading_aloud());
        assert!(view.read(cx).read_aloud_words().is_some(), "a reading that cannot be said is told, not silent");
        assert!(!floor::with(|floor| floor.is_held()));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_conversation_that_begins_silences_a_reading_and_none_begins_over_it(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(script.live().is_some());
        floor::call_begins();
        assert!(script.live().is_none(), "the voice is the conversation's: what was being read is silenced at once");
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
        read_from(&view, first, "build was checked", window, cx);
        assert_eq!(script.said(), [FIRST], "nothing was said over the conversation");
        assert!(view.read(cx).read_aloud_words().is_some(), "the person is told why");
        assert!(view.read(cx).is_reading_aloud());
        floor::call_ends();
    })
    .unwrap();
    beat(cx);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-reading-continue");
        assert_eq!(script.said(), [FIRST, FIRST]);
        assert!(view.read(cx).is_reading_aloud());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_reading_ends_when_the_answer_it_reads_is_gone(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(script.live().is_some());
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset], cx));
    })
    .unwrap();
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).is_reading_aloud(), "the Thread was emptied: what was read is not there");
        assert!(script.live().is_none(), "and the voice stopped with it");
    })
    .unwrap();
    assert_eq!(script.said(), [FIRST]);
}

#[gpui_kit::test]
fn a_reading_ends_when_the_agent_session_is_another(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }], cx));
    })
    .unwrap();
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(!view.read(cx).is_reading_aloud(), "the agent began another session, so this is not the Thread it was begun in");
        assert!(script.live().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_answer_that_is_still_written_is_read_as_far_as_it_had_come_and_the_reading_goes_on_as_it_grows(cx: &mut TestAppContext) {
    let script = a_voice();
    let events = vec![asked("go on"), said("The build was checked first.\n\nThe tests were run again after that.")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let only = answers(&view, cx)[0];
        read_from(&view, only, "build was checked", window, cx);
        assert_eq!(script.said(), [FIRST]);
        // More of the same answer arrives while it is read.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: "\n\nThe notes are written down at the end.".into(), fresh: false }], cx));
    })
    .unwrap();
    script.finish();
    beat(cx);
    cx.update_window(handle, |_, _, cx| {
        assert!(view.read(cx).is_reading_aloud(), "a longer answer is the same answer");
        assert_eq!(script.said(), [FIRST, SECOND]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn closing_the_window_silences_the_reading_and_lets_go_of_the_voice(cx: &mut TestAppContext) {
    let script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let first = answers(&view, cx)[0];
        read_from(&view, first, "build was checked", window, cx);
        assert!(script.live().is_some());
    })
    .unwrap();
    drop(view);
    cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    assert!(script.live().is_none(), "nothing speaks once the Thread is gone");
    assert!(!floor::with(|floor| floor.is_held()), "and the voice is nobody's");
}

#[gpui_kit::test]
fn a_reading_does_not_move_the_list_or_take_the_keyboard_from_the_field(cx: &mut TestAppContext) {
    let _script = a_voice();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update_window(handle, |_, window, cx| {
        ready(window, cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let first = answers(&view, cx)[0];
        let before = view.read(cx).spans.borrow().span_of(first);
        read_from(&view, first, "build was checked", window, cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert_eq!(view.read(cx).spans.borrow().span_of(first), before, "the rows stand where they stood: the list does not follow what is read");
        assert!(field.is_focused(window), "the keyboard is where it was");
    })
    .unwrap();
}

/// What the reading side of the program may touch is read in its source, as the laws of a file are elsewhere: the voice that speaks, and nothing that listens, asks a model or goes out on a network.
/// A line of a comment may name what it does not do.
#[test]
fn the_files_of_a_reading_name_no_microphone_no_model_and_no_network() {
    let files = [
        ("voice/reader.rs", include_str!("../../voice/reader.rs")),
        ("voice/reader/passage.rs", crate::testkit::tree::read("src/voice/reader/passage.rs")),
        ("voice/reader/reading.rs", crate::testkit::tree::read("src/voice/reader/reading.rs")),
        ("voice/reader/floor.rs", crate::testkit::tree::read("src/voice/reader/floor.rs")),
        ("voice/reader/output.rs", include_str!("../../voice/reader/output.rs")),
        ("chat_ui/read_aloud.rs", crate::testkit::tree::read("src/chat_ui/read_aloud.rs")),
    ];
    let forbidden = [
        "Microphone",
        "SenseMic",
        "MicEvent",
        "dictation",
        "AVAudioEngine",
        "SFSpeech",
        "reqwest",
        "TcpStream",
        "UdpSocket",
        "Command::new",
        "std::process",
        "download",
        ".send_line(",
        "Input::",
        "say_by_voice",
        "submit(",
    ];
    for (name, source) in files {
        for (number, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for word in forbidden {
                assert!(!line.contains(word), "{name}:{} names `{word}`: {line}", number + 1);
            }
        }
    }
}
