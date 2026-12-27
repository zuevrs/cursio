//! The strip of a spoken conversation (`call_strip.rs`) in a window of GPUI's test context: it stands over the Thread's field while the conversation is tied to the Thread, in a Thread with rows
//! and in an empty one, it holds every way the stage has, each of them is reached by the pointer and by the keyboard and asks the window for what it says, the button that talks is held (by the
//! pointer, and by Space and Return) and is let go of once, and what was typed in the field is the strip's to leave alone. No microphone is opened and no agent runs: the conversation is the
//! window's (`shell/call.rs`, with its own tests) and here the Thread is given its model by hand.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::{names_with, slash_window};
use super::mentions_and_drafts::click_on;
use super::message_time::{Boxes, at, said, user};
use super::*;
use crate::call_panel::{CallPanelEvent, Model, What};
use crate::chat::{Event, How};
use crate::voice::turns::{Agent, Binding, Call, CutIn, Kept, KeptWays, KeptWhy, Mode, Notice, Pause, Phase, Refusal, Snapshot};
use gpui_kit::test::TestEventExt;
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None::<Notice>,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

pub(super) fn model(agent: &str, snapshot: Snapshot) -> Model {
    Model { agent: agent.into(), thread: "fix-parser".into(), computer: String::new(), key: "\u{2303}\u{2325}V".into(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

pub(super) fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, shown: Option<Model>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_call(shown, cx))).unwrap();
}

/// What the Thread asks of the window by its strip, in the order of the presses.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<CallPanelEvent>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Call(event) = event {
                heard.borrow_mut().push(event.clone());
            }
        })
        .detach()
    });
    asked
}

fn strip_names(found: &Boxes) -> Vec<&String> {
    found.keys().filter(|name| name.starts_with("chat-call") || name.starts_with("call-")).collect()
}

/// A Thread with rows: the list stands over the field and the strip docks between them.
fn thread_with_rows(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let events = vec![
        Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("strip-{who}")) },
        user("fix the build"),
        Event::Started,
        said("It is fixed."),
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    chat_window(cx, true, events)
}

#[gpui_kit::test]
fn the_strip_stands_between_the_rows_and_the_field_as_wide_as_the_card_and_goes_with_the_conversation(cx: &mut TestAppContext) {
    for who in ["Claude Code", "Codex", "omp"] {
        let (_guard, handle, _terminal, view) = thread_with_rows(cx, who);
        let rest = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
        assert!(!rest.contains_key("chat-call"), "{who}: no strip while nobody talks: {:?}", strip_names(&rest));
        show(cx, handle, &view, Some(model(who, snapshot(Phase::Idle))));
        let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
        for name in ["chat-call", "call-main", "call-end", "call-text"] {
            assert!(open.contains_key(name), "{who}: {name} is drawn: {:?}", strip_names(&open));
        }
        // MENDED TO THE NEW FACT: the strip has no switch of hands-free of its own, the gear's list of modes is the one place for it.
        assert!(!open.contains_key("call-hands-free"), "{who}: the way of talking is chosen in the gear: {:?}", strip_names(&open));
        assert!(!open.contains_key("chat-field") && !open.contains_key("chat-screen"), "{who}: the composer is hidden during the call");
        assert!(view.read_with(cx, |view, _| view.call_is_on()), "{who}: the Thread knows it is in a conversation");
        show(cx, handle, &view, None);
        let gone = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
        assert!(!gone.contains_key("chat-call") && !gone.contains_key("call-end"), "{who}: nothing of it is left: {:?}", strip_names(&gone));
        assert!(gone.contains_key("chat-field"), "{who}: the composer returns after the call");
    }
}

#[gpui_kit::test]
fn over_an_empty_threads_field_the_strip_hangs_from_its_edge_and_nothing_of_the_row_shows_through(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    let rest = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(rest.contains_key("chat-field"));
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(open.contains_key("chat-call"), "the strip stands: {:?}", strip_names(&open));
    assert!(!open.contains_key("chat-field") && !open.contains_key("chat-screen"), "the composer is hidden during the call");
    // The folder and the model are not drawn over the strip: the row that holds them is not shown while the strip is up, and they come back with the field as it was.
    show(cx, handle, &view, None);
    let back = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!back.contains_key("chat-call"));
    assert!(back.contains_key("chat-field"), "{:?}", names_with(&back, "chat-"));
}

#[gpui_kit::test]
fn a_press_of_each_way_asks_the_window_for_what_it_says_and_the_button_that_talks_goes_down_and_up_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Codex");
    let asked = asked_of(cx, &view);
    show(cx, handle, &view, Some(model("Codex", snapshot(Phase::Idle))));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-main")).unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::TalkDown, CallPanelEvent::TalkUp], "a press of the button that talks is a key that goes down and comes up, once each");
    asked.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-end")).unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::End]);
}

/// The separate call and the ordinary Thread need distinct presses, including after a failed connection.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_press_for_codex_voice_does_not_send_the_draft_or_start_the_thread_call(cx: &mut TestAppContext) {
    use crate::codex_bridge::subscription::Stage;
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Codex");
    let asked = asked_of(cx, &view);
    let draft = "keep this in my Thread";
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(draft, window, cx))).unwrap();
    for (stage, button, expected) in [
        (Stage::Offer, "call-codex", CallPanelEvent::Direct),
        (Stage::Offer, "call-codex-window", CallPanelEvent::DirectWindow),
        (Stage::Offer, "call-codex-task", CallPanelEvent::DirectTask),
        (Stage::Offer, "call-codex-history", CallPanelEvent::DirectWithHistory),
        (Stage::Connecting, "call-direct-end", CallPanelEvent::End),
        (Stage::Listening, "call-direct-end", CallPanelEvent::End),
        (Stage::Failed, "call-local", CallPanelEvent::Begin),
        (Stage::Ended, "call-not-now", CallPanelEvent::Close),
        (Stage::Offer, "call-local", CallPanelEvent::Begin),
    ] {
        let mut shown = model("Codex", snapshot(Phase::Idle));
        shown.what = What::Direct { scoped: false, mic: Default::default(), call: 9, stage, history: button == "call-codex-history", window: button == "call-codex-window" };
        show(cx, handle, &view, Some(shown));
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 860.0);
            click_on(window, cx, button);
        }).unwrap();
        cx.run_until_parked();
        let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap();
        if stage == Stage::Listening {
            assert!(!open.contains_key("chat-field") && !open.contains_key("chat-screen"), "{stage:?}: the composer is hidden");
        } else if stage == Stage::Ended {
            assert!(open.contains_key("chat-field"), "the composer returns after the call");
        }
        assert_eq!(*asked.borrow(), [expected], "{stage:?}");
        asked.borrow_mut().clear();
        assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), draft, "{stage:?}");
    }
}

/// The row that the text button of the strip would take the Thread to now, if any.
fn text_row(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    view.read_with(cx, |view, cx| view.call_text_row(cx))
}

/// The program of the pane tells `events`, and the window looks at its rows as it does when the Thread changes.
fn the_thread_is_told(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
}

/// The row of the message of the person's that says `words`, as the Thread shows it now.
fn row_saying(cx: &mut TestAppContext, terminal: &Entity<Terminal>, words: &str) -> Option<usize> {
    terminal.read_with(cx, |terminal, _| {
        terminal.chat().and_then(|log| log.items.iter().position(|item| matches!(item, crate::chat::Item::User { text, .. } if text == words)))
    })
}

/// What the agent tells of a message that it takes up and answers.
fn a_turn_for(words: &str) -> [Event; 4] {
    [user(words), Event::Started, said("Heard."), Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]
}

/// MENDED TO THE NEW FACT: the text of a conversation begins at the first message that was SAID into it, not at the first row that came after it began. A message that is written in the Thread, and
/// what the agent does for it, stand among the rows and are no text of a conversation in which nothing has been said; the press on the strip moves nothing until a message is said. The message is
/// said BY the conversation (`say_by_voice_in`, as the window's hand-over names its call): what no call is known to have said is no text of any.
#[gpui_kit::test]
fn the_text_of_a_conversation_begins_at_the_first_message_said_into_it_and_nothing_written_or_run_before_it_is_taken_for_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("call-text-first");
    let (_guard, handle, terminal, view) = thread_with_rows(cx, "Claude Code");
    assert_eq!(text_row(cx, &view), None, "a Thread in no conversation has no text of one");
    // The message that stands in the Thread when the conversation begins was said into an earlier one: it is no text of this.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.keep_spoken_rows(&[1])));
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    assert_eq!(text_row(cx, &view), None, "nothing has been said since the conversation began, and what an earlier one said stands before it");
    // The person writes in the Thread, and the agent runs a tool and answers, before anything is said.
    let written = [
        user("and the second thing"),
        Event::Started,
        Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false },
        said("Done."),
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    the_thread_is_told(cx, handle, &terminal, &view, &written);
    assert_eq!(text_row(cx, &view), None, "what was written and what the agent did are no text of a conversation in which nothing was said");
    // Then the person says something, by the road that a conversation uses, and the Thread shows the words.
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("now by voice", false, Call(1), cx))).expect("the words went");
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("now by voice"));
    let first = row_saying(cx, &terminal, "now by voice");
    assert!(first.is_some(), "the Thread shows the words that were said");
    assert_eq!(text_row(cx, &view), first, "the text begins at the first message that was said into the conversation");
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Speaking))));
    assert_eq!(text_row(cx, &view), first, "and the conversation going on does not move it");
    show(cx, handle, &view, None);
    assert_eq!(text_row(cx, &view), None, "it is no one's when the conversation is over");
}

/// The words of a conversation that is over can come to the Thread after the next conversation began and before it has said a word (the agent tells a message late): they stand after the row that the
/// new conversation began at, and are not its text. The press on the strip moves nothing until the new conversation has said something, and then goes to that: never to the late words of the one before.
#[gpui_kit::test]
fn the_late_words_of_an_earlier_conversation_are_never_taken_for_the_text_of_the_one_that_began_after_them(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("call-text-late");
    let (_guard, handle, terminal, view) = thread_with_rows(cx, "Claude Code");
    // The first conversation says a message: the line has read it, and the agent has not told it yet when that conversation is over.
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("said in the first conversation", false, Call(1), cx))).expect("the words went");
    show(cx, handle, &view, None);
    // The second conversation begins and has said nothing.
    show(cx, handle, &view, Some(model("Claude Code", Snapshot { call: Call(2), ..snapshot(Phase::Idle) })));
    assert_eq!(text_row(cx, &view), None, "the second conversation has said nothing, and the first one's message is not a row yet");
    // The agent tells the first one's message now: it is a row after the one that the second began at.
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said in the first conversation"));
    let late = row_saying(cx, &terminal, "said in the first conversation").expect("the Thread shows the late words");
    assert_eq!(text_row(cx, &view), None, "they are the first conversation's: the second has no text yet, and the press moves nothing");
    // The second conversation speaks: its text begins at its own first message, and not at the late one that stands before it.
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("said in the second conversation", false, Call(2), cx))).expect("the words went");
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said in the second conversation"));
    let own = row_saying(cx, &terminal, "said in the second conversation").expect("the Thread shows the words that were said");
    assert!(late < own, "the late words stand before the conversation's own");
    assert_eq!(text_row(cx, &view), Some(own), "the text begins at the first message that the second conversation said");
    show(cx, handle, &view, Some(model("Claude Code", Snapshot { call: Call(2), ..snapshot(Phase::Speaking) })));
    assert_eq!(text_row(cx, &view), Some(own), "and the conversation going on does not move it");
}

/// Words that no call is known to have said are a message of the person's and a spoken one, and they are no call's text: they could as well be the late words of a call before, and no place is guessed.
#[gpui_kit::test]
fn words_that_no_conversation_is_known_to_have_said_are_no_text_of_the_one_that_is_on(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("call-text-unknown");
    let (_guard, handle, terminal, view) = thread_with_rows(cx, "Claude Code");
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice("said by no known call", false, cx))).expect("the words went");
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said by no known call"));
    assert!(row_saying(cx, &terminal, "said by no known call").is_some(), "the Thread shows the words");
    assert_eq!(text_row(cx, &view), None, "the press moves nothing: the words are no conversation's");
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("said by the conversation", false, Call(1), cx))).expect("the words went");
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said by the conversation"));
    assert_eq!(text_row(cx, &view), row_saying(cx, &terminal, "said by the conversation"), "and the conversation's own first message is where the text begins");
}

/// The transcript under the head reads the rows by the rule of the text's place: what THIS conversation said and the last words that the agent answered to each, and none of the late words of the
/// conversation before it. It is behind the picture of lines, and `Show in Thread` stands beside it only while it is open.
#[gpui_kit::test]
fn the_transcript_holds_what_this_conversation_said_and_was_answered_and_not_the_late_words_of_the_one_before(cx: &mut TestAppContext) {
    use crate::chat::spoken_rows::Exchange;
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("call-transcript");
    let (_guard, handle, terminal, view) = thread_with_rows(cx, "Claude Code");
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("said in the first conversation", false, Call(1), cx))).expect("the words went");
    show(cx, handle, &view, None);
    show(cx, handle, &view, Some(model("Claude Code", Snapshot { call: Call(2), ..snapshot(Phase::Idle) })));
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said in the first conversation"));
    assert!(view.read_with(cx, |view, cx| view.call_exchanges(cx)).is_empty(), "the late words of the first conversation are not the second's, and it has said nothing");
    cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice_in("said in the second conversation", false, Call(2), cx))).expect("the words went");
    the_thread_is_told(cx, handle, &terminal, &view, &a_turn_for("said in the second conversation"));
    let said = view.read_with(cx, |view, cx| view.call_exchanges(cx));
    assert_eq!(said, [Exchange { said: "said in the second conversation".into(), reply: Some("Heard.".into()) }]);
    // One row at rest; a press on the picture of lines opens the transcript, and the way into the Thread stands beside it.
    let shut = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!shut.contains_key("chat-call-lines") && !shut.contains_key("call-text-show"), "{:?}", names_with(&shut, "chat-call"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-text")).unwrap();
    let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    for name in ["chat-call-lines", "chat-call-you", "chat-call-reply", "call-text-show"] {
        assert!(open.contains_key(name), "{name} is drawn with the transcript: {:?}", names_with(&open, "chat-call"));
    }
    // The next conversation begins as one row again.
    show(cx, handle, &view, None);
    show(cx, handle, &view, Some(model("Claude Code", Snapshot { call: Call(3), ..snapshot(Phase::Idle) })));
    let next = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!next.contains_key("chat-call-lines") && !next.contains_key("chat-call-empty"), "{:?}", names_with(&next, "chat-call"));
}

#[gpui_kit::test]
fn the_keyboard_reaches_every_way_and_holds_the_button_that_talks_with_space_and_lets_go_when_the_key_comes_up(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Claude Code");
    let asked = asked_of(cx, &view);
    let mut shown = snapshot(Phase::Idle);
    shown.mode = Mode::HandsFree;
    show(cx, handle, &view, Some(model("Claude Code", shown)));
    let wanted: Vec<&'static str> = view.read_with(cx, |view, _| view.call_plan().expect("a strip").ways.iter().map(|way| way.probe).collect());
    let mut reached: Vec<String> = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.render_frame(cx);
        for _ in 0..60 {
            window.press("tab", cx);
            window.render_frame(cx);
            if let Some(stop) = crate::controls::stop_here(window) {
                if stop.starts_with("call-") && !reached.contains(&stop) {
                    reached.push(stop);
                }
            }
        }
    })
    .unwrap();
    for probe in &wanted {
        assert!(reached.iter().any(|stop| stop == probe), "Tab reaches {probe}: reached {reached:?}");
    }
    // A hands-free conversation's main button is a press ("Start listening"): Enter presses it as a click does.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..60 {
            if crate::controls::stop_here(window).as_deref() == Some("call-main") {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::Listen], "Enter on the main button asks what a click on it asks");
    // Push to talk: the key that is held is the button that is held.
    asked.borrow_mut().clear();
    show(cx, handle, &view, Some(model("Claude Code", snapshot(Phase::Idle))));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        for _ in 0..60 {
            if crate::controls::stop_here(window).as_deref() == Some("call-main") {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some("call-main"), "the button that talks has the keyboard");
        window.key_down("space", false, cx);
        window.key_down("space", true, cx);
        window.key_down("space", true, cx);
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::TalkDown], "a key that is held sends its press again and again, and the talk begins once");
    cx.update_window(handle, |_, window, cx| window.key_up("space", cx)).unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::TalkDown, CallPanelEvent::TalkUp], "and ends when the key is let go of");
}

#[gpui_kit::test]
fn what_was_typed_in_the_field_is_left_alone_by_the_strip_and_by_its_end(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Codex");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("tell me why the", window, cx))).unwrap();
    let draft = view.read_with(cx, |view, cx| view.draft(cx));
    assert_eq!(draft, "tell me why the");
    let asked = asked_of(cx, &view);
    for phase in [Phase::Idle, Phase::Listening, Phase::Pending, Phase::Sending, Phase::Waiting, Phase::Speaking, Phase::Paused(Pause::Person)] {
        let mut shown = snapshot(phase);
        shown.words = "run the tests".into();
        shown.listening = phase == Phase::Listening;
        show(cx, handle, &view, Some(model("Codex", shown)));
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 900.0);
        })
        .unwrap();
        let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
        if matches!(phase, Phase::Paused(_)) {
            assert!(open.contains_key("chat-field"), "{phase:?}: the composer remains available for recovery");
        } else {
            assert!(!open.contains_key("chat-field"), "{phase:?}: the composer is hidden");
        }
        assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), draft, "{phase:?}: the strip does not take the typed words");
    }
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-end")).unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::End]);
    show(cx, handle, &view, None);
    assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), draft, "the end leaves them in the field: nothing was sent and nothing was discarded");
    assert!(cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap().contains_key("chat-field"));
}

#[gpui_kit::test]
fn a_permission_waiting_during_a_call_keeps_the_composer_available(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Codex");
    let mut waiting = snapshot(Phase::Waiting);
    waiting.ask_waits = true;
    show(cx, handle, &view, Some(model("Codex", waiting)));
    let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(open.contains_key("chat-field"), "the Thread remains available while permission waits");
}

#[gpui_kit::test]
fn a_narrow_window_still_has_every_way_of_the_strip_inside_it_and_the_head_does_not_cover_the_field(cx: &mut TestAppContext) {
    for (who, stage) in [("Claude Code", Phase::Idle), ("Codex", Phase::Waiting), ("omp", Phase::Paused(Pause::Inactive))] {
        let (_guard, handle, _terminal, view) = thread_with_rows(cx, who);
        let mut shown = snapshot(stage);
        shown.mode = Mode::HandsFree;
        shown.words = "Make the parser keep going after a bad row and then add a test for the case where the file has no header row at all".into();
        let mut call = model(who, shown);
        call.thread = "a-long-name-of-a-thread-that-goes-on".into();
        call.computer = "macmini".into();
        show(cx, handle, &view, Some(call));
        let wanted: Vec<&'static str> = view.read_with(cx, |view, _| view.call_plan().expect("a strip").ways.iter().map(|way| way.probe).collect());
        for width in [900.0, 560.0, 420.0, 360.0, 300.0] {
            let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width)).unwrap();
            let strip = at(&open, "chat-call");
            if matches!(stage, Phase::Paused(_)) {
                assert!(open.contains_key("chat-field"));
            } else {
                assert!(!open.contains_key("chat-field") && !open.contains_key("chat-screen"));
            }
            for probe in &wanted {
                assert!(open.contains_key(*probe), "{who} at {width}: {probe} is drawn: {:?}", strip_names(&open));
                let way = at(&open, probe);
                assert!(way.0 >= strip.0 - 0.5 && way.0 + way.2 <= strip.0 + strip.2 + 0.5, "{who} at {width}: {probe} is inside the strip: {way:?} {strip:?}");
                assert!(way.1 >= strip.1 - 0.5 && way.1 + way.3 <= strip.1 + strip.3 + 0.5, "{who} at {width}: {probe} is inside the strip: {way:?} {strip:?}");
            }
        }
    }
}

#[gpui_kit::test]
fn the_places_that_kept_words_may_go_are_drawn_inside_the_strip_at_every_width_and_reached_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread_with_rows(cx, "Codex");
    let asked = asked_of(cx, &view);
    let mut shown = snapshot(Phase::Waiting);
    shown.kept = Some(Kept { text: "also check the logs".into(), why: KeptWhy::NotSent(Refusal::Busy) });
    shown.notice = Some(Notice::NotSent(Refusal::Busy));
    shown.kept_ways = KeptWays { resend: false, queue: true, steer: true };
    show(cx, handle, &view, Some(model("Codex", shown)));
    let wanted = ["call-discard", "call-queue", "call-steer", "call-main", "call-end"];
    for width in [900.0, 560.0, 420.0, 360.0, 300.0] {
        let open = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, width)).unwrap();
        let strip = at(&open, "chat-call");
        assert!(!open.contains_key("chat-field") && !open.contains_key("chat-screen"));
        for probe in wanted {
            assert!(open.contains_key(probe), "at {width}: {probe} is drawn: {:?}", strip_names(&open));
            let way = at(&open, probe);
            assert!(way.0 >= strip.0 - 0.5 && way.0 + way.2 <= strip.0 + strip.2 + 0.5, "at {width}: {probe} is inside the strip: {way:?} {strip:?}");
            assert!(way.1 >= strip.1 - 0.5 && way.1 + way.3 <= strip.1 + strip.3 + 0.5, "at {width}: {probe} is inside the strip: {way:?} {strip:?}");
        }
        assert!(!open.contains_key("call-resend"), "at {width}: sending again is not offered while the turn is at work: {:?}", strip_names(&open));
    }
    // The pointer asks for the one place or the other, once each.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "call-queue");
    })
    .unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::Queue]);
    asked.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "call-steer")).unwrap();
    assert_eq!(*asked.borrow(), [CallPanelEvent::Steer]);
    // The keyboard reaches each of them with Tab and presses it with Enter.
    for (probe, event) in [("call-queue", CallPanelEvent::Queue), ("call-steer", CallPanelEvent::Steer)] {
        asked.borrow_mut().clear();
        cx.update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 900.0);
            let field = view.read(cx).focus.clone();
            window.focus(&field, cx);
            window.render_frame(cx);
            for _ in 0..60 {
                if crate::controls::stop_here(window).as_deref() == Some(probe) {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
            }
            assert_eq!(crate::controls::stop_here(window).as_deref(), Some(probe), "Tab reaches {probe}");
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .unwrap();
        assert_eq!(*asked.borrow(), [event], "Enter on {probe} asks what a click on it asks");
    }
}
