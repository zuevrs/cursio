//! `Resume at 18:40` on the limit line (b2064) as the Thread draws it and tells it: the button beside the way on, the line that reads `Resuming at 18:40 · Cancel` once it is asked for,
//! and what each press asks of the window. What the window answers (`ResumeState`) is given by a stand-in here; the window's own answer, and the going on at the reset, are
//! `workspace/limit_resume_hand_window_tests.rs`. No agent runs: the Thread is told what an agent would tell.

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::ResumeState;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What an agent says when its turn ends at a limit that resets in two hours.
const LIMIT: &str = "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h";

/// An empty store of accounts that is the test's own: what the person has on this Mac is never read, so no account of the agent is ready and the line has the retry.
fn no_accounts(name: &str) -> impl Drop {
    let store: &'static std::path::Path = Box::leak(crate::testkit::scratch::fresh(name).into_boxed_path());
    crate::testkit::accounts::accounts_dir_for_test(store)
}

fn at_a_limit() -> Vec<Event> {
    vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }]
}

/// What a test of the limit line holds: the window's guard, the window, the Thread, what the window answers to the line, and what it was asked (the Thread and the row).
type Held = (crate::probe::WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<Cell<ResumeState>>, Rc<RefCell<Vec<(String, usize)>>>);

/// A window of a Thread that stands at its limit, whose window answers `state` to what the line may offer, and what it was asked.
fn at_its_limit(cx: &mut TestAppContext, state: ResumeState) -> Held {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let (shown, asked) = (Rc::new(Cell::new(state)), Rc::new(RefCell::new(Vec::new())));
    let (answer, log) = (shown.clone(), asked.clone());
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.set_resume_source(Rc::new(move |_, thread: &str, row, _said| {
                log.borrow_mut().push((thread.to_string(), row));
                answer.get()
            }))
        })
    });
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&at_a_limit(), cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    (guard, handle, view, shown, asked)
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// What the Thread asked of the window, in words, in the order it asked.
fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::ResumeAtReset { thread, row, resets_at } => log.borrow_mut().push(format!("resume {thread} {row} {}", *resets_at > 0)),
            ChatEvent::CancelResume { thread } => log.borrow_mut().push(format!("cancel {thread}")),
            _ => {}
        })
    });
    (heard, listening)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| super::edit_and_revert::click_named(window, cx, name)).expect("the window is open");
}

/// What the line says of it, in its own words (the dump of the error lines for a script does not carry this action).
fn words(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).resume_words(cx))
}

/// Where the window says one press would do it, the line has `Resume at HH:MM` beside the way that it had, and asks the window for the stop it stands at and nothing else.
#[gpui_kit::test]
fn the_limit_line_offers_resume_at_the_time_of_the_reset_beside_its_other_buttons_and_asks_the_window_about_its_own_stop(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-offer");
    let (_guard, handle, view, _shown, asked) = at_its_limit(cx, ResumeState::Free);
    let boxes = redrawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-limit-resume"), "the button is there: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("chat-retry"), "and the retry that the line always had is still there");
    assert!(!boxes.contains_key("chat-limit-resuming") && !boxes.contains_key("chat-limit-resume-cancel"), "nothing is asked for yet");
    let button = words(cx, &view).unwrap_or_default();
    assert!(button.starts_with("Resume at "), "a button says `Resume at`: {button:?}");
    let time = button.trim_start_matches("Resume at ");
    assert!(time.len() == 5 && time.as_bytes()[2] == b':' && time.bytes().enumerate().all(|(at, byte)| at == 2 || byte.is_ascii_digit()), "a clock time, `HH:MM`: {button:?}");
    let rows = asked.borrow().clone();
    assert!(!rows.is_empty() && rows.iter().all(|(thread, row)| thread == "s1" && *row == 1), "the stop it stands at, which is the footer of the failed turn: {rows:?}");
}

/// A press asks the window to make the Thread go on at the reset, once, with the Thread's own conversation, the row of its stop and the time the button said.
#[gpui_kit::test]
fn a_press_on_resume_at_asks_the_window_for_this_stop(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-press");
    let (_guard, handle, view, _shown, _asked) = at_its_limit(cx, ResumeState::Free);
    redrawn(cx, handle, &view);
    let (heard, _listening) = listen(cx, &view);
    press(cx, handle, "chat-limit-resume");
    assert_eq!(*heard.borrow(), ["resume s1 1 true"], "one ask, for the conversation and the row of the stop, with a time to wait for");
}

/// Once it is asked for and nothing holds it, the line says so in the place of its buttons, with `Cancel`, and `Cancel` takes the ask back.
#[gpui_kit::test]
fn once_asked_for_the_line_reads_resuming_at_with_cancel_in_the_place_of_the_buttons(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-armed");
    let reset = crate::limits::now() + 7200;
    let (_guard, handle, view, shown, _asked) = at_its_limit(cx, ResumeState::Armed(reset));
    let boxes = redrawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-limit-resuming") && boxes.contains_key("chat-limit-resume-cancel"), "the words and the way back: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-limit-resume") && !boxes.contains_key("chat-retry"), "the buttons are not offered while it waits");
    let at = crate::workspace::limit_resume::clock_of(reset);
    assert_eq!(words(cx, &view), Some(format!("Resuming at {at}")));
    let (words, cancel) = (boxes["chat-limit-resuming"], boxes["chat-limit-resume-cancel"]);
    assert!(words.0 + words.2 <= cancel.0 + 0.5 && (words.1 - cancel.1).abs() < 8.0, "the words, then Cancel, on one line: {words:?} {cancel:?}");

    let (heard, _listening) = listen(cx, &view);
    press(cx, handle, "chat-limit-resume-cancel");
    assert_eq!(*heard.borrow(), ["cancel s1"]);
    // The window answers by taking the ask back, and the line has its buttons again.
    shown.set(ResumeState::Free);
    let boxes = redrawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-limit-resume") && boxes.contains_key("chat-retry") && !boxes.contains_key("chat-limit-resuming"), "{:?}", boxes.keys().collect::<Vec<_>>());
}

/// Where the window says that the Thread was found at its stop when Cursio was started again and it kept the reset of this Thread, the button says that time (`ResumeState::FreeAt`) and a press asks for the stop
/// as it does for one that was seen: the time is the one that was kept, and not one counted from the moment the Thread was found.
#[gpui_kit::test]
fn a_thread_found_at_its_limit_offers_resume_at_the_reset_that_the_window_kept_for_it(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-kept");
    let reset = crate::limits::now() + 3_000;
    let (_guard, handle, view, _shown, asked) = at_its_limit(cx, ResumeState::FreeAt(reset));
    let boxes = redrawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-limit-resume") && boxes.contains_key("chat-retry"), "the button is beside the way that the line had: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-limit-resuming") && !boxes.contains_key("chat-limit-resume-cancel"), "nothing is asked for yet");
    assert_eq!(words(cx, &view), Some(format!("Resume at {}", crate::workspace::limit_resume::clock_of(reset))), "the time that was kept");
    let rows = asked.borrow().clone();
    assert!(!rows.is_empty() && rows.iter().all(|(thread, row)| thread == "s1" && *row == 1), "the stop it stands at: {rows:?}");
    let (heard, _listening) = listen(cx, &view);
    press(cx, handle, "chat-limit-resume");
    assert_eq!(*heard.borrow(), ["resume s1 1 true"], "one ask, for the conversation and the row of the stop");
}

/// Where the window says it is no offer (the switch of the page is on, or nothing would let the Thread go on alone) the line is as it was.
#[gpui_kit::test]
fn where_the_window_offers_nothing_the_line_is_as_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-none");
    let (_guard, handle, view, _shown, _asked) = at_its_limit(cx, ResumeState::Unavailable);
    let boxes = redrawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-retry"), "the line that it was");
    assert!(!boxes.contains_key("chat-limit-resume") && !boxes.contains_key("chat-limit-resuming"), "{:?}", boxes.keys().collect::<Vec<_>>());
    assert_eq!(words(cx, &view), None);
}

/// A Thread with no source at all (a picture, a window of another kind) offers nothing either.
#[gpui_kit::test]
fn a_thread_that_nothing_answers_for_has_no_button(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-line-nosource");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_a_limit());
    let boxes = redrawn(cx, handle, &view);
    assert!(!boxes.contains_key("chat-limit-resume"), "no source, no button: {:?}", boxes.keys().collect::<Vec<_>>());
}
