//! The words of a spoken call in the Thread (`call_fold.rs`), in a window of GPUI's test context: ONE line stands for the call, its strip while it is on and the line that it leaves once it ended, and
//! the phrases are behind it, in the transcript and behind `Replies`. What the agent did and what was written stay among the rows. No microphone is opened and no agent runs: the Thread is told by
//! hand, and the call is the window's own model (`voice_strip.rs`).

use super::composer_axis::drawn_in;
use super::mentions_and_drafts::click_on;
use super::message_time::{said, user};
use super::voice_strip::{model, show, snapshot};
use super::*;
use crate::chat::call_note::{self, Ended};
use crate::chat::{Event, How, Item};
use crate::voice::turns::{Call, Phase};

/// The program of the pane tells `events`, and the window looks at its rows as it does when the Thread changes.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
}

/// Whether the item at `at` has no row in the list now.
fn has_no_row(cx: &mut TestAppContext, view: &Entity<ChatView>, at: usize) -> bool {
    view.read_with(cx, |view, _| view.slots[at].shown == Shown::Hidden)
}

/// The place of the first item that `matches` in the Thread.
fn place_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>, matches: impl Fn(&Item) -> bool) -> usize {
    terminal.read_with(cx, |terminal, _| terminal.chat().and_then(|log| log.items.iter().position(&matches))).expect("the Thread has that row")
}

/// A call said one message, and the agent ran a command for it and answered in a few words; the call is on, then it ends and leaves its line. The phrases are behind the one line that stands for the
/// call at each step, the actions are among the rows throughout, `Replies` brings the phrases back and the same button puts them away, and a place that is asked for in them brings them back too.
#[gpui_kit::test]
fn a_call_is_one_line_in_the_thread_and_its_phrases_are_behind_it_until_they_are_asked_for(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("call-fold");
    let written = vec![
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("call-fold".into()) },
        user("fix the build"),
        Event::Started,
        said("It is fixed."),
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, written);
    // The call is on and says a message; the agent takes it, runs a command and answers in a few words.
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("run the tests", false, Call(1), cx))).expect("the words went");
    let by_the_agent = [
        user("run the tests"),
        Event::Started,
        Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false },
        said("All green."),
        Event::Done { how: How::Fine, words: "done".into(), secs: 4 },
    ];
    told(cx, handle, &terminal, &view, &by_the_agent);
    let spoken = place_of(cx, &terminal, |item| matches!(item, Item::User { text, .. } if text == "run the tests"));
    let answer = place_of(cx, &terminal, |item| matches!(item, Item::Said(text) if text == "All green."));
    let command = place_of(cx, &terminal, |item| matches!(item, Item::Tool(_)));
    let written_message = place_of(cx, &terminal, |item| matches!(item, Item::User { text, .. } if text == "fix the build"));
    // While the strip is up it is the line: the phrases have no row, and what was written and what the agent did have theirs.
    assert!(has_no_row(cx, &view, spoken) && has_no_row(cx, &view, answer), "the message that the call said and the answer to it are behind the strip");
    assert!(!has_no_row(cx, &view, command) && !has_no_row(cx, &view, written_message), "the command that ran and the message that was written stay among the rows");
    let heard = view.read_with(cx, |view, cx| view.call_exchanges(cx));
    assert_eq!(heard.len(), 1, "the transcript of the strip holds what was said and answered: {heard:?}");
    assert_ne!(view.read_with(cx, |view, cx| view.last_editable(cx)), Some(spoken), "the key that opens the last message for editing never opens one that has no row");
    // The call ends and leaves its line, as the window puts it: the line stands for the words from then on.
    let line = call_note::note(Ended { secs: 9, messages: 1 }, None);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.chat_put_call_end(line, Some(spoken), cx)));
    show(cx, handle, &view, None);
    assert!(has_no_row(cx, &view, spoken) && has_no_row(cx, &view, answer), "the phrases stay behind the line that the call left");
    assert!(!has_no_row(cx, &view, command), "and the command that ran stays among the rows");
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(drawn.contains_key("chat-call-replies"), "the line has the button that brings the words back");
    // `Replies` brings them back among the rows, and the same button puts them away again.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-call-replies")).unwrap();
    assert!(!has_no_row(cx, &view, spoken) && !has_no_row(cx, &view, answer), "the words are among the rows once they are asked for");
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-call-replies")).unwrap();
    assert!(has_no_row(cx, &view, spoken) && has_no_row(cx, &view, answer), "and behind the line again when the person puts them away");
    // A place that is asked for in them (a Find hit, a tick of the rail) brings them back before it goes there: no place is a row with no height.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.glide_to(answer, cx))).unwrap();
    assert!(!has_no_row(cx, &view, spoken) && !has_no_row(cx, &view, answer), "a place in the words has a row to go to");
    // The Thread never lost a word: the same rows are in the same places whether the words are shown or not.
    assert_eq!(place_of(cx, &terminal, |item| matches!(item, Item::User { text, .. } if text == "run the tests")), spoken);
    assert_eq!(place_of(cx, &terminal, |item| matches!(item, Item::Said(text) if text == "All green.")), answer);
}
