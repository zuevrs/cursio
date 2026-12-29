//! What stands on the screen while a window is shown to an agent (`screen_strip.rs`) and what the Thread asks and says beside it (`screen_ask.rs`, `screen_card.rs`): the strip comes with a share that
//! goes on and goes with it, has the microphone, Pause and Stop, and every press on it is the person's own; what the agent points at is marked over the screen and the marks go when it stops; a
//! question of the agent stands under the strip and in the Thread and either answers it; a share that something else ended says so in the Thread until it is dismissed; and a Thread that is closed
//! takes its share with it. The controller is the test's own, the windows are those of a screen that is not there and no agent runs.

use super::composer_axis::drawn_in;
use super::menus_and_slash::{drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw, step};
use super::*;
use crate::chat_ui::screen_share::let_go;
use crate::chat_ui::screen_strip::open_panels;
use crate::screen::attended_ui as share;
use std::collections::BTreeMap;

type Drawn = BTreeMap<String, (f32, f32, f32, f32)>;

/// A standalone Thread has no pane header. Open its Share picker at the header anchor.
pub(super) fn choose_the_window_behind_cursio(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |root, window, cx| {
        drawn_in(window, cx, 860.0);
        let root = root.downcast::<gpui_kit::base::Root>().expect("the window has a Kit root");
        let view = root.read(cx).view().clone().downcast::<ChatView>().expect("the root holds the Thread");
        view.update(cx, |chat, cx| chat.header_share(gpui_kit::point(gpui_kit::px(800.0), gpui_kit::px(36.0)), window, cx));
        drawn_again(window, cx);
        click_on(window, cx, "chat-screen-window");
        assert!(drawn_again(window, cx).contains_key("chat-screen-go"));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The picker submits the selected window on Share, with no second consent card.
pub(super) fn press_go(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-go")).unwrap();
    cx.run_until_parked();
}

pub(super) fn begin(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    choose_the_window_behind_cursio(cx, handle);
    press_go(cx, handle);
    assert!(matches!(step(), share::Step::Starting(_)), "waiting for the controller: {:?}", step());
    share::with(|ui| ui.apply(share::Event::Granted { frame: None }));
    redraw(cx);
    cx.run_until_parked();
}

/// The controller says something of the share, as it does from wherever it works, and the windows draw it.
pub(super) fn say(cx: &mut TestAppContext, event: share::Event) {
    share::with(|ui| ui.apply(event));
    redraw(cx);
    cx.run_until_parked();
}

pub(super) fn strip_of(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| open_panels(cx).0)
}

pub(super) fn marks_of(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| open_panels(cx).1)
}

pub(super) fn draw_in(cx: &mut TestAppContext, panel: AnyWindowHandle, width: f32) -> Drawn {
    cx.update_window(panel, |_, window, cx| drawn_in(window, cx, width)).unwrap()
}

pub(super) fn draw_thread(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 860.0)).unwrap()
}

fn ask_for(id: u64, kind: share::AskKind) -> share::Ask {
    share::Ask { id, kind, target: share::Target { selector: "save".into(), label: "Save".into(), action: "click".into(), rect: share::Rect::new(40.0, 40.0, 80.0, 24.0) } }
}

fn mark(doing: bool) -> share::Highlight {
    share::Highlight { rect: share::Rect::new(100.0, 100.0, 80.0, 24.0), label: "Save".into(), says: if doing { "click".into() } else { "this saves the list".into() }, doing }
}

pub(super) fn clicked(cx: &mut TestAppContext, panel: AnyWindowHandle, name: &str) {
    cx.update_window(panel, |_, window, cx| click_on(window, cx, name)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_share_that_goes_on_has_a_strip_over_the_screen_that_goes_with_it(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    assert_eq!(strip_of(cx), None, "nothing is over the screen before a share goes on");
    begin(cx, handle);
    let strip = strip_of(cx).expect("a share that goes on has its strip");
    let drawn = draw_in(cx, strip, 440.0);
    for name in ["screen-strip", "screen-strip-drag", "screen-strip-mic", "screen-strip-pause", "screen-strip-stop"] {
        assert!(drawn.contains_key(name), "{name} is on the strip: {:?}", names_with(&drawn, "screen-strip"));
    }
    assert!(!drawn.contains_key("screen-strip-ask"), "and nothing is asked: {:?}", names_with(&drawn, "screen-strip"));
    assert_eq!(marks_of(cx), None, "nothing is pointed at, so nothing is marked");
    // Stop on the strip is the person's own press: the controller is told, the share is over, and the strip goes with it.
    clicked(cx, strip, "screen-strip-stop");
    assert_eq!(held.asked().last(), Some(&share::Request::Stop(share::EndWhy::Person)), "the controller is told to stop: {:?}", held.asked());
    assert!(matches!(step(), share::Step::Ended(share::Ended { why: share::EndWhy::Person, .. })), "{:?}", step());
    assert_eq!(strip_of(cx), None, "the strip goes with the share");
}

#[gpui_kit::test]
fn the_strip_pauses_and_goes_on_and_opens_the_microphone_as_the_persons_own_presses(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    draw_in(cx, strip, 440.0);
    clicked(cx, strip, "screen-strip-mic");
    assert_eq!(held.asked().last(), Some(&share::Request::Listen(true)), "{:?}", held.asked());
    // Mended to the new fact: a press asks for the microphone, and the strip is lit only when the window that opened it says so (`Event::Listening`); this controller has not answered, so it is still dark.
    assert!(share::with(|ui| ui.live().is_some_and(|live| !live.listening)), "the microphone is asked for, not open");
    say(cx, share::Event::Listening(true));
    assert!(share::with(|ui| ui.live().is_some_and(|live| live.listening)), "the microphone is open once the controller says so");
    cx.update_window(strip, |_, window, cx| drawn_again(window, cx)).unwrap();
    clicked(cx, strip, "screen-strip-mic");
    assert_eq!(held.asked().last(), Some(&share::Request::Listen(false)), "the same control closes it: {:?}", held.asked());
    assert!(share::with(|ui| ui.live().is_some_and(|live| !live.listening)), "and it is dark at once, as the person shut it");
    cx.update_window(strip, |_, window, cx| drawn_again(window, cx)).unwrap();
    clicked(cx, strip, "screen-strip-pause");
    assert_eq!(held.asked().last(), Some(&share::Request::Pause), "{:?}", held.asked());
    assert_eq!(share::with(|ui| ui.live().and_then(|live| live.paused)), Some(share::PauseWhy::Person), "it stands still, and says that the person paused it");
    cx.update_window(strip, |_, window, cx| drawn_again(window, cx)).unwrap();
    clicked(cx, strip, "screen-strip-pause");
    assert_eq!(held.asked().last(), Some(&share::Request::Resume), "the same control goes on: {:?}", held.asked());
    say(cx, share::Event::Resumed);
    assert_eq!(share::with(|ui| ui.live().and_then(|live| live.paused)), None, "it goes on when the controller says so");
    assert!(strip_of(cx).is_some(), "and the share is still on");
}

#[gpui_kit::test]
fn what_the_agent_points_at_is_marked_over_the_screen_and_the_marks_go_when_it_stops(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    assert_eq!(marks_of(cx), None, "nothing is marked until the agent points");
    say(cx, share::Event::Marked(mark(false)));
    let marks = marks_of(cx).expect("what the agent points at is marked");
    let drawn = draw_in(cx, marks, 1440.0);
    assert!(drawn.contains_key("screen-mark-ring") && drawn.contains_key("screen-mark-card"), "a ring and what it says: {:?}", names_with(&drawn, "screen-mark"));
    assert!(strip_of(cx).is_some(), "the strip stays");
    // A step that is about to be taken is marked too, and told as the step.
    say(cx, share::Event::Marked(mark(true)));
    let again = marks_of(cx).expect("the step is marked");
    let step_drawn = draw_in(cx, again, 1440.0);
    assert!(step_drawn.contains_key("screen-mark-ring") && step_drawn.contains_key("screen-mark-card"), "{:?}", names_with(&step_drawn, "screen-mark"));
    say(cx, share::Event::Unmarked);
    assert_eq!(marks_of(cx), None, "the marks go when the agent stops pointing");
    assert!(strip_of(cx).is_some(), "and the strip stays");
}

#[gpui_kit::test]
fn a_question_of_the_agent_stands_under_the_strip_and_in_the_thread_and_either_answers_it(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    say(cx, share::Event::Asks(ask_for(7, share::AskKind::Target)));
    let under = draw_in(cx, strip, 440.0);
    for name in ["screen-strip-ask", "screen-strip-allow", "screen-strip-refuse"] {
        assert!(under.contains_key(name), "{name} is under the strip: {:?}", names_with(&under, "screen-strip"));
    }
    let thread = draw_thread(cx, handle);
    for name in ["chat-screen-card-strip", "chat-screen-allow", "chat-screen-refuse"] {
        assert!(thread.contains_key(name), "{name} is in the Thread: {:?}", names_with(&thread, "chat-screen"));
    }
    // The yes of the Thread reaches the controller once, and both questions are gone.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-allow")).unwrap();
    cx.run_until_parked();
    assert_eq!(held.asked().last(), Some(&share::Request::Answer { ask: 7, allow: true }), "{:?}", held.asked());
    assert!(share::with(|ui| ui.live().is_some_and(|live| live.asking.is_none())), "the question is answered");
    redraw(cx);
    assert!(!draw_in(cx, strip, 440.0).contains_key("screen-strip-ask"), "the strip has none left");
    assert!(!draw_thread(cx, handle).contains_key("chat-screen-card-strip"), "and nor has the Thread");
    // The no of the strip reaches it the same way.
    say(cx, share::Event::Asks(ask_for(8, share::AskKind::Target)));
    draw_in(cx, strip, 440.0);
    clicked(cx, strip, "screen-strip-refuse");
    assert_eq!(held.asked().last(), Some(&share::Request::Answer { ask: 8, allow: false }), "{:?}", held.asked());
    assert!(share::with(|ui| ui.live().is_some_and(|live| live.asking.is_none())));
}

#[gpui_kit::test]
fn a_step_with_its_own_risk_and_a_step_by_hand_are_asked_in_the_same_places_with_words_of_their_own(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    for (id, kind) in [(11, share::AskKind::Risky(share::Risk::Send)), (12, share::AskKind::Manual(share::Manual::Password))] {
        say(cx, share::Event::Asks(ask_for(id, kind)));
        let under = draw_in(cx, strip, 440.0);
        assert!(under.contains_key("screen-strip-allow") && under.contains_key("screen-strip-refuse"), "{kind:?} is answered under the strip: {:?}", names_with(&under, "screen-strip"));
        let thread = draw_thread(cx, handle);
        assert!(thread.contains_key("chat-screen-allow") && thread.contains_key("chat-screen-refuse"), "and in the Thread: {:?}", names_with(&thread, "chat-screen"));
        cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-allow")).unwrap();
        cx.run_until_parked();
        assert_eq!(held.asked().last(), Some(&share::Request::Answer { ask: id, allow: true }), "{kind:?}: {:?}", held.asked());
        // A yes to a step is the agent's to use once; a thing done by hand gives it no yes at all.
        let approved = share::with(|ui| ui.take_approval("save", "click"));
        assert_eq!(approved, !matches!(kind, share::AskKind::Manual(_)), "{kind:?}");
        assert!(!share::with(|ui| ui.take_approval("save", "click")), "{kind:?}: and it is used up");
    }
}

#[gpui_kit::test]
fn a_share_that_something_else_ended_says_so_in_the_thread_until_it_is_dismissed(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    say(cx, share::Event::Ended(share::EndWhy::WindowGone));
    assert_eq!(strip_of(cx), None, "the strip goes when the share is over");
    let over = draw_thread(cx, handle);
    for name in ["chat-screen-card-strip", "chat-screen-card-title", "chat-screen-dismiss"] {
        assert!(over.contains_key(name), "{name} says that it is over: {:?}", names_with(&over, "chat-screen"));
    }
    assert!(!over.contains_key("chat-screen-allow"), "and asks nothing: {:?}", names_with(&over, "chat-screen"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-dismiss")).unwrap();
    cx.run_until_parked();
    assert_eq!(step(), share::Step::Idle, "the person has read it, and the share is not held any more");
    assert!(!draw_thread(cx, handle).keys().any(|name| name.starts_with("chat-screen-card")), "no card is left");
}

#[gpui_kit::test]
fn a_thread_that_is_closed_takes_its_share_with_it_and_one_that_holds_none_takes_nothing(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let owner = cx.update_window(handle, |_, _, cx| view.update(cx, |this, cx| this.share_owner(cx))).unwrap();
    // Another Thread's share is not this one's to take.
    share::with(|ui| ui.choose("thread-elsewhere", share::Recipient { agent: "Claude Code".into(), computer: None }, share::Scope::Window { id: 103, app: "Safari".into(), title: "Docs".into() }, share::Asked::Person))
        .expect("the other Thread asks");
    cx.update(|cx| let_go(&owner, cx));
    assert!(matches!(step(), share::Step::Preview(_)), "it is still asked about: {:?}", step());
    assert!(held.asked().is_empty(), "and the controller heard nothing: {:?}", held.asked());
    share::with(|ui| ui.intend(share::Intent::Cancel));
    // This Thread's own goes on, and is over with the Thread.
    begin(cx, handle);
    assert!(strip_of(cx).is_some(), "the share goes on");
    cx.update(|cx| let_go(&owner, cx));
    cx.run_until_parked();
    assert_eq!(held.asked().last(), Some(&share::Request::Stop(share::EndWhy::ThreadClosed)), "the controller is told to let go: {:?}", held.asked());
    assert_eq!(step(), share::Step::Idle, "nobody is left to be told how it ended");
    assert_eq!(strip_of(cx), None, "and the strip is gone");
}

#[gpui_kit::test]
fn words_that_wait_for_the_persons_hand_are_asked_under_the_strip_and_a_yes_gives_the_right_to_work_and_no_step(cx: &mut TestAppContext) {
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    begin(cx, handle);
    let strip = strip_of(cx).expect("the strip");
    view.update(cx, |this, cx| this.screen_needs(share::Needs { authority: true, approval: false }, cx));
    cx.run_until_parked();
    let under = draw_in(cx, strip, 440.0);
    for name in ["screen-strip-ask", "screen-strip-allow", "screen-strip-refuse"] {
        assert!(under.contains_key(name), "{name} is under the strip: {:?}", names_with(&under, "screen-strip"));
    }
    let thread = draw_thread(cx, handle);
    for name in ["chat-screen-allow", "chat-screen-refuse"] {
        assert!(thread.contains_key(name), "{name} is in the Thread: {:?}", names_with(&thread, "chat-screen"));
    }
    let before = held.asked().len();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-screen-allow")).unwrap();
    cx.run_until_parked();
    let asked = held.asked();
    assert_eq!(asked.len(), before + 1, "one request reached the controller: {asked:?}");
    assert!(matches!(asked.last(), Some(share::Request::Work { scope: share::Scope::Window { id: 102, .. } })), "and it is the right to work this window: {asked:?}");
    assert!(!share::with(|ui| ui.take_approval("save", "click")), "no step was said yes to");
    assert_eq!(share::with(|ui| ui.live().map(|live| live.reach)), Some(share::Reach::Look), "it works when the controller says so");
}

#[gpui_kit::test]
fn a_thread_that_shows_no_window_says_that_one_is_to_be_shown_first_and_asks_nothing(cx: &mut TestAppContext) {
    let _held = Connected::held();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let before = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    view.update(cx, |this, cx| this.screen_needs(share::Needs { authority: true, approval: false }, cx));
    cx.run_until_parked();
    let after = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    assert!(after > before, "a line says it");
    assert!(!draw_thread(cx, handle).keys().any(|name| name.starts_with("chat-screen-card")), "and nothing is asked");
    assert_eq!(step(), share::Step::Idle);
}
