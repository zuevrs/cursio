//! The screen control of a Thread hears a dictation as the window has it (`dictation_target.rs`): words that it takes are no message to the agent and are not typed, no Return follows them, and
//! every other word is written as it always was. A controller is one for the whole process, so the tests that stand one in are one at a time (`testkit::screen::attended::ALONE`).

use super::*;
use crate::screen::attended::{Authority, install, thread_name};
use crate::testkit::screen::attended::{ALONE, Rig as Screen, uninstall};
use crate::unpoisoned::Locked as _;

/// The controller is the host's until this is dropped, whatever the test came to.
pub(super) struct Installed;

impl Installed {
    pub(super) fn by(screen: &Screen) -> Installed {
        assert!(install(screen.controller.clone()).is_ok(), "no other controller was installed");
        Installed
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        uninstall();
    }
}

/// The name that the screen control knows the Thread by: the one the window gives it.
pub(super) fn named(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| thread_name(shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread").entity_id().as_u64()))
}

#[gpui_kit::test]
fn a_stop_that_the_screen_control_takes_is_not_typed_into_the_thread_and_no_return_follows(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-screen-stop");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "stop");
    // `Send voice input` ends the talk and asks for Return after what was said: for words that the screen took there is none.
    ask(cx, &o, |shell, window, cx| shell.command(Command::DictateSend, window, cx));
    hears(cx, &o, Heard::Said("stop".to_string()));
    assert_eq!(screen.controller.lease_of(&thread), None, "the word reached the controller, which took the lease back");
    assert_eq!(screen.look(&thread, &grant)["code"], "revoked");
    assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None), "the word is not in the field of the Thread, or kept there");
    assert_eq!(sent(cx, &o), before, "no terminal was asked to send a byte: no message went to the agent, and no Return");
    assert!(o.shell.read_with(cx, |shell, _| shell.dictating.is_none()), "the talk is over, and its place with it");
}

/// MENDED TO THE NEW FACT: the agent is at work (`at_work`), as a person who speaks over it finds it. The first words said to an agent at rest hold nothing back from it, and the test after this one pins
/// that. What is pinned here is a real interruption: the window is held back before the sentence is over, and the words are written as always.
#[gpui_kit::test]
fn other_words_are_written_as_ever_and_hold_the_agent_back_from_the_window_while_the_person_talks(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-screen-talk");
    let o = scene(cx);
    at_work(cx, &o);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    begin_a_talk(cx, &o, "wait why did you click that");
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "held back before the sentence was over: nobody is worked over");
    assert_eq!(screen.fake.pauses(), 1, "the window's backend was told to drop what it had queued");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("wait why did you click that".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "wait why did you click that ", "the words are the person's to the agent, written as always");
    assert!(screen.controller.lease_of(&thread).is_some(), "held back, not ended");
}

#[gpui_kit::test]
fn the_first_order_dictated_to_an_agent_at_rest_holds_nothing_back_from_the_window_and_is_written_as_ever(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-screen-order");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    // The person has just lent the window and the agent is at rest: what they say is the order that sets it to work, not a word said over its work, and nothing is held back, not even before the
    // sentence is over.
    begin_a_talk(cx, &o, "run the tests");
    assert_eq!(screen.look(&thread, &grant)["ok"], true, "the window is not held back from the agent that is being given its order");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("run the tests".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "run the tests ", "the order is written as always");
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "the window is the agent's to work with: {seen}");
    let saved = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent can work the window at once: {saved}");
    assert_eq!(screen.fake.pauses(), 0, "nothing told the window to hold back");
    assert!(screen.controller.lease_of(&thread).is_some(), "and the window is still lent");
}

#[gpui_kit::test]
fn a_talk_that_began_in_a_program_screen_is_not_heard_by_the_screen_control_of_the_thread(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-screen-shell");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    go_to(cx, &o, SHELL);
    let before = sent(cx, &o);
    begin_a_talk(cx, &o, "stop");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("stop".to_string()));
    assert!(text_after(&before[1], &sent(cx, &o)[1]).contains("stop"), "typed in the shell that the talk began in, as ever");
    assert!(screen.controller.lease_of(&thread).is_some(), "the lease of the Thread is not the shell's to stop");
}
