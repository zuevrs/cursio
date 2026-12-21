//! Typed words are heard by the screen control of the Thread before they are said to the agent, as spoken ones are (`screen_share.rs`: `hear_typed`): words that it takes are no message to the
//! agent and leave the field, every other word goes on as it always did (words typed over an agent at work hold its window back, and the first words of an order to an agent at rest hold nothing), and
//! what the words wait for from the person is asked on the screen. The controller is the rig's own, one for the whole
//! process (`testkit::screen::attended::ALONE`), and the windows are those of a screen that is not there.

use super::composer_axis::drawn_in;
use super::mentions_and_drafts::click_on;
use super::screen_share::{Connected, hello, redraw};
use super::*;
use crate::screen::attended::{Authority, Scope, Signal, install, thread_name};
use crate::screen::attended_ui as share;
use crate::testkit::screen::attended::{ALONE, Rig as Screen, uninstall};
use crate::unpoisoned::Locked as _;

/// The controller is the host's until this is dropped, whatever the test came to.
struct Installed;

impl Installed {
    fn by(screen: &Screen) -> Installed {
        assert!(install(screen.controller.clone()).is_ok(), "no other controller was installed");
        Installed
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        uninstall();
    }
}

/// Words written in the field of the Thread and sent as Return sends them.
fn type_and_send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    let words = words.to_string();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)));
        view.update(cx, |view, cx| view.send(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the program of a Thread tells when its agent was given an order and is at work on it: a person who writes to it now writes over its work.
fn at_work() -> Vec<Event> {
    vec![
        hello("Codex"),
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

#[gpui_kit::test]
fn a_stop_that_the_screen_control_takes_is_no_message_to_the_agent_and_leaves_the_field(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let thread = thread_name(view.entity_id().as_u64());
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    forget_told();
    type_and_send(cx, handle, &view, "stop");
    assert_eq!(screen.controller.lease_of(&thread), None, "the word reached the controller, which took the lease back");
    assert_eq!(screen.look(&thread, &grant)["code"], "revoked");
    assert!(said_so().is_empty(), "no message went to the agent: {:?}", said_so());
    assert!(cx.update(|cx| view.read(cx).draft(cx).is_empty()), "and the word is not left in the field");
    assert!(cx.update(|cx| notes(&terminal, cx)).is_empty(), "what the screen did is no failure of the Thread");
}

/// MENDED TO THE NEW FACT: the agent is at work (`at_work`), as a person who writes over it finds it. The first words typed to an agent at rest hold nothing back from it, and the test after this one
/// pins that. What is pinned here is a real interruption: the words go to the agent as ever, and the window is held back from it until the person goes on.
#[gpui_kit::test]
fn other_words_go_to_the_agent_as_ever_and_hold_it_back_from_the_window_while_the_person_talks(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    let thread = thread_name(view.entity_id().as_u64());
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    forget_told();
    type_and_send(cx, handle, &view, "wait why did you click that");
    assert!(
        said_so().iter().any(|input| matches!(input, chat::Input::Say { text, .. } if text == "wait why did you click that")),
        "the words are the person's to the agent: {:?}",
        said_so()
    );
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "held back while the person talks: nobody is worked over");
    assert_eq!(screen.fake.pauses(), 1, "the window's backend was told to drop what it had queued");
    assert!(screen.controller.lease_of(&thread).is_some(), "held back, not ended");
}

#[gpui_kit::test]
fn the_first_words_typed_to_an_agent_at_rest_hold_nothing_back_from_the_window(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let thread = thread_name(view.entity_id().as_u64());
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    forget_told();
    // The person has just lent the window and the agent is at rest: what they type is the order that sets it to work, and it goes to the agent as ever.
    type_and_send(cx, handle, &view, "run the tests");
    assert!(
        matches!(said_so().as_slice(), [chat::Input::Say { text, .. }] if text == "run the tests"),
        "the order is the person's to the agent: {:?}",
        said_so()
    );
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "the window is not held back from the agent that is given its order: {seen}");
    let saved = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent can work the window at once: {saved}");
    assert_eq!(screen.fake.pauses(), 0, "nothing told the window to hold back");
    assert!(screen.controller.lease_of(&thread).is_some(), "and the window is still lent");
}

#[gpui_kit::test]
fn a_thread_the_screen_control_does_not_know_says_what_it_always_said(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    forget_told();
    type_and_send(cx, handle, &view, "stop");
    assert!(matches!(said_so().as_slice(), [chat::Input::Say { text, .. }] if text == "stop"), "no controller is installed, so the word is the agent's: {:?}", said_so());
}

#[gpui_kit::test]
fn words_that_wait_for_the_persons_hand_are_asked_on_the_screen_and_are_no_message_to_the_agent(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let held = Connected::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![hello("Codex")]);
    let thread = thread_name(view.entity_id().as_u64());
    // The agent worked the window and kept what it did; the right to work was then taken back and only a look was given.
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let frame = screen.look(&thread, &grant)["frame"].clone();
    assert_eq!(screen.click(&thread, &grant, &frame, "Save")["ok"], true);
    screen.controller.signal(Signal::Stop);
    screen.controller.grant(&thread, "w1", Scope::Window, Authority::View, 600_000).expect("a lease only to look");
    // The screen's side shows the window to this Thread's agent, as a press of its button does.
    share::with(|ui| {
        let agent = share::Recipient { agent: "Codex".into(), computer: None };
        ui.choose(&thread, agent, share::Scope::Window { id: 102, app: "Notes".into(), title: "Shopping list".into() }, share::Asked::Person).expect("it is asked about");
        ui.intend(share::Intent::Share);
        ui.apply(share::Event::Granted { frame: Some(share::Rect::new(40.0, 40.0, 800.0, 600.0)) });
    });
    redraw(cx);
    forget_told();
    type_and_send(cx, handle, &view, "replay on the new build");
    assert!(said_so().is_empty(), "words that wait for the person are no message: {:?}", said_so());
    assert_eq!(share::with(|ui| ui.live().and_then(|live| live.asking.as_ref().map(|ask| ask.kind))), Some(share::AskKind::Work), "the right to work is asked on the screen");
    // The person's yes in the Thread gives the controller the right to work, and no yes to any step.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 860.0);
        click_on(window, cx, "chat-screen-allow");
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(held.asked().last(), Some(share::Request::Work { scope: share::Scope::Window { id: 102, .. } })), "{:?}", held.asked());
    assert!(!share::with(|ui| ui.take_approval("save", "click")), "no step was said yes to");
}

/// MENDED TO THE NEW FACT: the agent is at work (`at_work`), as a person who writes over it finds it: only then does a message with files hold the window back
/// (to an agent at rest it is the order that sets it to work).
#[gpui_kit::test]
fn a_message_with_files_is_no_command_for_the_screen_but_holds_the_window_back_while_the_person_talks(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    let thread = thread_name(view.entity_id().as_u64());
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    let shot = crate::testkit::scratch::fresh("screen-typed-files").join("shot.txt");
    std::fs::write(&shot, "the button that is meant").unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&[shot.clone()], cx))).unwrap();
    forget_told();
    type_and_send(cx, handle, &view, "stop");
    assert!(
        said_so().iter().any(|input| matches!(input, chat::Input::Say { text, files } if text == "stop" && files.len() == 1)),
        "the word is the person's to the agent, with its file, and the file makes it no word for the screen: {:?}",
        said_so()
    );
    assert!(screen.controller.lease_of(&thread).is_some(), "the window was not taken back by a message that has a file in it");
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "but the person is talking to the agent, so the window waits for them");
}
