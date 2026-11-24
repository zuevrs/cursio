//! The question before a cold resume (b2780) as a window draws it, and what its two buttons do (`cold_ask.rs` is the rule). No agent runs: the Thread is told what a program would tell it, the
//! window's Sessions list is a closure that says how old the session is, and the window's switch is another.

use super::*;
use crate::chat::Event;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Seen = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// A conversation that went back to its session and has said what it said before.
fn resumed() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Fixed.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// Three hours of quiet, as the Sessions list says it for `s1`; the switch on.
fn asks_after(cx: &mut TestAppContext, view: &Entity<ChatView>, quiet: Option<Duration>, on: bool) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.set_age_source(Rc::new(move |_: &gpui_kit::App, _: &str| quiet), cx);
            view.set_cold_source(Rc::new(move |_: &gpui_kit::App| on));
        })
    });
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

fn card_is_up(boxes: &Seen) -> bool {
    boxes.contains_key("chat-cold-ask") && boxes.contains_key("chat-cold-ask-resume") && boxes.contains_key("chat-cold-ask-not-now")
}

/// What the Thread told the window of each press of `Not now`: whether it was a repeated one.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<bool>>>, gpui_kit::Subscription) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let kept = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::NotNow { repeated } = event {
                kept.borrow_mut().push(*repeated);
            }
        })
    });
    (told, listening)
}

/// What a person typed and pressed Return on.
fn types_and_sends(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.send(window, cx);
        })
    })
    .unwrap();
}

/// A Claude conversation that was quiet for three hours asks once, in ONE card over the field with `Not now` and `Resume`, in the words of the window and inside the pane at both widths.
#[gpui_kit::test]
fn a_conversation_that_was_quiet_for_hours_asks_once_with_one_card_over_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
    asks_after(cx, &view, Some(Duration::from_secs(3 * 3600)), true);
    let boxes = redrawn(cx, handle, &view);
    assert!(card_is_up(&boxes), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-cold")).collect::<Vec<_>>());
    cx.update_window(handle, |_, window, cx| {
        for width in [860.0_f32, 360.0] {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let (card, title, leave, keep, field) = (boxes["chat-cold-ask"], boxes["chat-cold-ask-title"], boxes["chat-cold-ask-not-now"], boxes["chat-cold-ask-resume"], boxes["chat-field"]);
            assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5, "{width}: the card is inside the pane: {card:?}");
            for button in [leave, keep] {
                assert!(button.0 >= card.0 - 0.5 && button.0 + button.2 <= card.0 + card.2 + 0.5, "{width}: the buttons are inside the card: {card:?} {button:?}");
                assert!(button.1 >= card.1 - 0.5 && button.1 + button.3 <= card.1 + card.3 + 0.5, "{width}: and not over or under it: {card:?} {button:?}");
            }
            assert!(leave.0 + leave.2 <= keep.0 + 0.5, "{width}: `Not now` is before `Resume`: {leave:?} {keep:?}");
            assert!(title.1 >= card.1 - 0.5, "{width}: the title is at the top of the card: {card:?} {title:?}");
            assert!(card.1 + card.3 <= field.1 + 0.5, "{width}: the card is over the field and not on it: {card:?} {field:?}");
        }
    })
    .unwrap();
}

/// A session that is not cold, one whose age the list does not know, an agent that is not Claude Code and a switch that is off ask nothing.
#[gpui_kit::test]
fn a_warm_session_an_unknown_age_and_a_switch_that_is_off_ask_nothing(cx: &mut TestAppContext) {
    for (quiet, on, why) in [
        (Some(Duration::from_secs(59 * 60)), true, "59 minutes: the cache is held"),
        (None, true, "the list does not know the session"),
        (Some(Duration::from_secs(3 * 3600)), false, "the switch is off"),
    ] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
        asks_after(cx, &view, quiet, on);
        let boxes = redrawn(cx, handle, &view);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-cold-ask")), "{why}: {:?}", boxes.keys().filter(|name| name.starts_with("chat-cold")).collect::<Vec<_>>());
    }
}

/// Words typed while the question stands go nowhere: Return sends nothing, and what is typed stays in the field. After `Resume` the same Return sends it.
#[gpui_kit::test]
fn nothing_is_sent_while_the_question_stands_and_resume_lets_the_field_work(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
    asks_after(cx, &view, Some(Duration::from_secs(5 * 3600)), true);
    assert!(card_is_up(&redrawn(cx, handle, &view)));
    forget_told();
    types_and_sends(cx, handle, &view, "go on with the tests");
    assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "the question stands: nothing was said to the agent");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "go on with the tests", "and what was typed is still in the field");

    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-cold-ask-resume")).unwrap();
    let after = redrawn(cx, handle, &view);
    assert!(!after.keys().any(|name| name.starts_with("chat-cold-ask")), "the card is gone: {:?}", after.keys().collect::<Vec<_>>());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    assert!(
        said_so().iter().any(|said| matches!(said, crate::chat::Input::Say { text, .. } if text.contains("go on with the tests"))),
        "after `Resume` the words go: {:?}",
        said_so()
    );
    // It was asked once: the Thread is looked at again and again, and the card does not come back.
    let again = redrawn(cx, handle, &view);
    assert!(!again.keys().any(|name| name.starts_with("chat-cold-ask")), "asked once for this Thread: {:?}", again.keys().collect::<Vec<_>>());
}

/// `Not now` asks the window to close the Thread's pane and sends nothing; the second press says that it is the second (the window asks twice about a tab that is pinned), and the card stands
/// until the window has done it.
#[gpui_kit::test]
fn not_now_asks_the_window_to_close_the_pane_says_when_it_is_a_second_press_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, resumed());
    asks_after(cx, &view, Some(Duration::from_secs(26 * 3600)), true);
    let (told, _listening) = watch(&view, cx);
    assert!(card_is_up(&redrawn(cx, handle, &view)));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-cold-ask-not-now")).unwrap();
    assert_eq!(*told.borrow(), [false], "the window was asked");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-cold-ask-not-now")).unwrap();
    assert_eq!(*told.borrow(), [false, true], "a second press is said to be one");
    assert!(card_is_up(&redrawn(cx, handle, &view)), "the card stands until the pane is closed: nothing can slip through the gap");
    assert_eq!(said_so(), Vec::<crate::chat::Input>::new());
}

/// What was said while the agent started (it waits for the agent in the window) does not go either, while the question stands: it goes when `Resume` is pressed.
#[gpui_kit::test]
fn what_waited_for_the_agent_waits_for_the_answer_too(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, resumed());
    asks_after(cx, &view, Some(Duration::from_secs(2 * 3600)), true);
    assert!(card_is_up(&redrawn(cx, handle, &view)));
    forget_told();
    cx.update(|cx| view.update(cx, |view, cx| {
        view.held.push(crate::chat_ui::held::Held { words: "typed while it started".into(), files: Vec::new() });
        view.flush_held(cx);
    }));
    assert_eq!(said_so(), Vec::<crate::chat::Input>::new(), "held words wait for the answer");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-cold-ask-resume")).unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.flush_held(cx)));
    assert!(said_so().iter().any(|said| matches!(said, crate::chat::Input::Say { text, .. } if text == "typed while it started")), "{:?}", said_so());
    let _ = terminal;
}

// What goes by `tell` while the question stands (b2956).
#[path = "cold_ask_tell.rs"]
mod cold_ask_tell;

/// A Thread that is not Claude Code's is never asked, whatever the age of its session.
#[gpui_kit::test]
fn another_agents_thread_is_never_asked(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, resumed());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx)));
    asks_after(cx, &view, Some(Duration::from_secs(9 * 3600)), true);
    let boxes = redrawn(cx, handle, &view);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-cold-ask")), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-cold")).collect::<Vec<_>>());
}
