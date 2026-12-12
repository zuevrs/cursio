//! Words that are selected in the Thread, held against what goes on round them: a double press in the longest line of a person's own words, Copy while an answer comes into view by steps,
//! and Escape while a selection is held. `selection_over_rows` holds a selection between two answers that are in sight; these are the other ways that a selection meets the rest of the
//! window. What each test finds out is in its message: the clipboard, the selection, the bar and the hold of the list.

use super::words_of_shapes::{letters, without_extras};
use super::*;
use crate::testkit::mutate::thread_cpu_time;
use gpui_kit::base::TextSelection;
use std::time::Duration;

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, count: usize) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..count {
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// Whether the window holds a selection, and its words as the kit reads them.
fn taken(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (bool, String) {
    cx.update_window(handle, |_, window, cx| (TextSelection::has_selection(window, cx), TextSelection::selected_text(window, cx).to_string())).expect("the window is open")
}

/// What the bar over the selection holds, and whether it is up.
fn the_bar(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    view.read_with(cx, |view, _| view.picked.as_ref().map(|picked| picked.text.to_string()))
}

/// What the clipboard holds.
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

/// A paragraph of words, `n` bytes or a little more, with no line end in it.
fn one_line(n: usize) -> String {
    let mut out = String::with_capacity(n + 16);
    let mut at = 0;
    while out.len() < n {
        out.push_str(&format!("word{} ", at % 997));
        at += 1;
    }
    out.pop();
    out
}

/// A press of the left button at a place, as many times as `count` says (the second of two is a double press), and the let-go after it.
fn press_times(window: &mut Window, cx: &mut App, at: (f32, f32), count: usize) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    for click_count in 1..=count {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count, first_mouse: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count }), cx);
    }
    window.render_frame(cx);
}

/// The same press in the longest line of his own words that the window lays out (`user_box::TOO_LONG` is a hundred thousand characters, and longer words are not laid out at all): it takes one
/// word of his words (`his_pick`) and not all of them.
#[gpui_kit::test]
fn a_double_press_in_the_longest_line_of_his_words_selects_one_word(cx: &mut TestAppContext) {
    let line = one_line(99_000);
    let said = vec![
        Event::User { text: line.clone(), queued: false, files: Vec::new() },
        Event::Said { text: "Read it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    frames(cx, handle, &view, 3);
    let row = cx.update_window(handle, |_, window, cx| frames_of(window, cx).get("msg-box-0").copied()).expect("the window is open").expect("his message is drawn");
    let (mut picks, mut spent) = (Vec::new(), Duration::ZERO);
    for across in [24.0, 40.0, 56.0, 72.0, 88.0, 104.0] {
        let began = thread_cpu_time();
        cx.update_window(handle, |_, window, cx| press_times(window, cx, (row.0 + across, row.1 + 8.0), 2)).expect("the window is open");
        frames(cx, handle, &view, 2);
        spent += thread_cpu_time().saturating_sub(began);
        picks.extend(view.read_with(cx, |view, _| view.his_pick.as_ref().map(|pick| pick.words().to_string())));
    }
    let seen = || picks.iter().map(|words| words.chars().take(40).collect::<String>()).collect::<Vec<_>>();
    assert!(!picks.is_empty(), "a double press in his words made a selection of them");
    assert!(picks.iter().all(|words| words.trim().len() <= 12), "no press took more than a word of his words, and none took the line: {:?}", seen());
    assert!(picks.iter().any(|words| words.trim().starts_with("word")), "a press that fell on a word took that word: {:?}", seen());
    // Only a press that costs the whole line again and again is caught by this (a frame of the line costs a good part of a second when the tests are built without optimising).
    assert!(spent < crate::testkit::slack_for(Duration::from_secs(40)), "{} presses and their frames took {spent:?} of the thread's own time", picks.len());
}

/// An answer of the shapes that Copy reads in its own way (a heading, a list, a table, a link), long enough to come into view in a few steps. A block of code is not in it: its lines are drawn so that
/// a drag does not take them (the block has a button of its own), so there are no words of them on the screen to hold Copy against.
const STRUCTURED: &str = "## Plan for the work\n\nFirst some **bold** words, `code` and [the guide](https://dest.test/g) to read, and then the rest of the sentence.\n\n- one item with words\n- two items with *emphasis* in them\n- three items\n\n| name | value |\n|---|---|\n| alpha | beta |\n| gamma | delta |\n\nThe last paragraph of the answer, with a few more words in it to be read.";

/// What the clipboard has after Copy under the answer (item 1), put there by `copy_message` as the button does.
fn copied_by_the_button(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.copy_message(1, cx))).expect("the window is open");
    clipboard(cx).expect("something was copied")
}

/// What the window shows of the answer (item 1) at this moment, as a drag over the whole of its row holds it; the clocks do not move while it is read.
fn on_the_screen(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Option<String> {
    let row = cx
        .update_window(handle, |_, window, cx| {
            let row = frames_of(window, cx).get("chat-said-1").copied();
            if let Some(row) = row {
                window.drag(gpui_kit::point(px(row.0 + 1.0), px(row.1 + 2.0)), gpui_kit::point(px(row.0 + row.2 - 2.0), px(row.1 + row.3 - 2.0)), cx);
            }
            row
        })
        .expect("the window is open");
    row?;
    let held = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            view.read(cx).picked.as_ref().map(|picked| picked.text.to_string())
        })
        .expect("the window is open");
    cx.update_window(handle, |_, window, cx| TextSelection::clear(window, cx)).expect("the window is open");
    frames(cx, handle, view, 1);
    held
}

/// What is in view of the answer that is written, and how many bytes of its text came.
fn in_view(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, usize) {
    cx.read(|cx| {
        let this = view.read(cx);
        let log = this.terminal.read(cx).chat().expect("a conversation");
        let ix = log.items.iter().rposition(|item| matches!(item, Item::Said(_))).expect("an answer");
        let Item::Said(text) = &log.items[ix] else { unreachable!() };
        (this.said_blocks.shown(ix, text).to_string(), text.len())
    })
}

/// Whether the words in view end inside a link that is not written to its end: the window holds back what a link says until it is whole, and Copy gives the words that came, so for that moment they differ
/// by the words of the link.
fn inside_a_link(shown: &str) -> bool {
    shown.rfind('[').is_some_and(|open| !shown[open..].contains(')'))
}

/// Copy under an answer that comes into view by steps gives the words that are in view, as they are on the screen at that moment, at each step: a heading, a list, a table and a link
/// cut anywhere between their first word and their last except inside a link (`reveal` says that what has not come into view is not copied; `copy_gives_what_is_in_view...` pins it for plain words).
/// When all of it is in view the Copy is the whole answer.
#[gpui_kit::test]
fn copy_while_an_answer_of_blocks_comes_into_view_gives_the_words_that_are_on_the_screen(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let tell = |cx: &mut TestAppContext, event: Event| {
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[event], cx));
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
        })
        .expect("the window is open");
    };
    tell(cx, Event::Said { text: "Intro words.\n\n".into(), fresh: true });
    tell(cx, Event::Said { text: STRUCTURED.into(), fresh: false });
    let (mut compared, mut apart) = (0, Vec::new());
    for step in 0..120 {
        let (shown, came) = in_view(cx, &view);
        if shown.len() == came {
            break;
        }
        if inside_a_link(&shown) {
            super::follow_idle::moment(cx, 40);
            frames(cx, handle, &view, 1);
            continue;
        }
        let (copied, held) = (copied_by_the_button(cx, handle, &view), on_the_screen(cx, handle, &view));
        compared += 1;
        match held {
            Some(held) if letters(&held) != letters(&without_extras(&copied)) => apart.push(format!("step {step} ({} of {came} bytes in view)\n  screen: {held:?}\n  copy:   {copied:?}", shown.len())),
            Some(_) => {}
            None => apart.push(format!("step {step} ({} of {came} bytes in view): nothing could be selected on the screen; copy: {copied:?}", shown.len())),
        }
        super::follow_idle::moment(cx, 40);
        frames(cx, handle, &view, 1);
    }
    assert!(compared >= 3, "the answer came into view in at least three steps that were compared: {compared}");
    assert!(apart.is_empty(), "{} of {compared} steps gave a Copy that is not the words on the screen:\n{}", apart.len(), apart.join("\n"));
    for _ in 0..60 {
        super::follow_idle::moment(cx, 40);
        frames(cx, handle, &view, 1);
    }
    let (shown, came) = in_view(cx, &view);
    assert_eq!(shown.len(), came, "all of it comes into view in the end");
    let whole = copied_by_the_button(cx, handle, &view);
    assert_eq!(whole, crate::chat_msgs::plain_of(&format!("Intro words.\n\n{STRUCTURED}")), "and then the Copy is the whole answer");
}

/// A turn that runs with an answer of an earlier turn on the screen: his message, the start, the work of the agent.
fn a_turn_that_runs_after_an_answer() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly, and then some more words follow it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "and the next".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 3 },
    ]
}

/// The state of the selection round a turn that runs, in one line for a message: whether the window holds words, whether the bar is up, whether the list is held, what was told to the agent.
fn state(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    let (held, words) = taken(cx, handle);
    format!(
        "selection={held} ({} bytes) bar={} list held={} told={:?}",
        words.len(),
        the_bar(cx, view).is_some(),
        view.read_with(cx, |view, _| view.selection_holds),
        said_so()
    )
}

/// Escape while words are selected and the agent is at work. The first Escape takes the bar and the selection away and is nothing else; it is not the stop of the agent (`render.rs`),
/// and the Escape after it, in the empty field, is.
#[gpui_kit::test]
fn the_first_escape_takes_the_selection_and_the_second_stops_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_that_runs_after_an_answer());
    cx.update(crate::app::bind_keys);
    let select = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(700.0)));
            window.bounds_changed(cx);
            let row = frames_of(window, cx).get("chat-said-1").copied().expect("the answer is drawn");
            window.drag(gpui_kit::point(px(row.0 + 1.0), px(row.1 + 2.0)), gpui_kit::point(px(row.0 + row.2 - 2.0), px(row.1 + row.3 - 2.0)), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        frames(cx, handle, &view, 2);
    };
    // Escape: the first takes the words and the bar away and tells the agent nothing; the second is the stop.
    select(cx);
    let before = state(cx, handle, &view);
    assert!(before.contains("selection=true") && before.contains("bar=true") && before.contains("list held=true"), "words are selected: {before}");
    forget_told();
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).expect("the window is open");
    frames(cx, handle, &view, 2);
    let after_first = state(cx, handle, &view);
    assert!(after_first.contains("selection=false") && after_first.contains("bar=false") && after_first.contains("list held=false") && after_first.ends_with("told=[]"), "the first Escape took the selection and nothing else: {after_first}");
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).expect("the window is open");
    frames(cx, handle, &view, 2);
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "the second Escape is the stop of the agent, asked once");
}
