//! What a person says in a conversation to a Thread that is lent a window, from the conversation to the controller of the window and back to the Thread: the conversation hears the share that
//! stands when a word is said, whenever that share began; a word that is the person's own to the window is carried out and is no message to the agent; talk to the agent holds the window back and
//! only a newer go on lets it go; and what is said in one Thread never reaches the window that is lent to another. The controllers are the rig's, one for the whole process at a time
//! (`attended::rig::ALONE`); nothing is heard, said aloud or sent to an agent, and no window of the system is looked at.

use super::*;
use crate::screen::attended::{Authority, install, thread_name};
use crate::testkit::screen::attended::{ALONE, Rig as Screen, uninstall};
use crate::unpoisoned::Locked as _;

/// The controller of a share is the host's until this is dropped, whatever the test came to.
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

/// What the screen control calls the Thread of `pane`.
fn named(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> String {
    s.o.shell.read_with(cx, |shell, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(pane).expect("the pane has a Thread");
        thread_name(chat.entity_id().as_u64())
    })
}

#[gpui_kit::test]
fn a_window_given_to_the_thread_after_the_conversation_began_is_stopped_by_what_is_said_in_it(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    // The conversation begins while no window is shared: nothing is there to hear it.
    s.begin(cx, false);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    s.talk(cx, 1000, 2500, "stop");
    assert!(spoken().is_empty(), "the stop was for the window and is no message to the agent: {:?}", spoken());
    assert_eq!(screen.controller.lease_of(&thread), None, "it took the window back");
    assert_eq!(screen.look(&thread, &grant)["code"], "revoked", "what the agent held is nothing now");
}

#[gpui_kit::test]
fn a_share_that_was_taken_back_and_another_that_comes_after_it_are_heard_by_the_same_conversation(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let first = Screen::new();
    let installed = Installed::by(&first);
    let thread = named(&s, cx, PANE);
    first.grant_for(&thread, Authority::Do, 600_000);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, "stop");
    assert!(spoken().is_empty(), "{:?}", spoken());
    assert_eq!(first.controller.lease_of(&thread), None);

    // That share is over and its controller leaves the process. The person gives the Thread a window again: this is another controller, and it is the one that hears the same conversation.
    drop(installed);
    let second = Screen::new();
    let _installed = Installed::by(&second);
    second.grant_for(&thread, Authority::Do, 600_000);
    s.talk(cx, 3000, 4500, "stop");
    assert!(spoken().is_empty(), "the second stop went to the second share, and was no message either: {:?}", spoken());
    assert_eq!(second.controller.lease_of(&thread), None);
}

#[gpui_kit::test]
fn what_is_said_in_one_thread_never_reaches_the_window_that_is_lent_to_another(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let (mine, theirs) = (named(&s, cx, PANE), named(&s, cx, OTHER));
    assert_ne!(mine, theirs, "each Thread has a name of its own");
    screen.open(&mine);
    let grant = screen.grant_for(&theirs, Authority::Do, 600_000);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, "stop");
    assert_eq!(spoken(), vec!["stop".to_string()], "nothing is lent to this Thread, so the word is its agent's, as it always was");
    assert_eq!(screen.controller.lease_of(&theirs), Some(grant.lease.clone()), "the window that is lent to the other Thread is still lent");
    assert_eq!(screen.look(&theirs, &grant)["ok"], true, "and is not held back either");
}

#[gpui_kit::test]
fn talk_to_the_agent_holds_the_window_and_only_a_newer_go_on_lets_it_go_with_no_message_for_the_agent(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    s.begin(cx, false);

    // The person changes their mind while the agent has the window: the words are the agent's, said to it as ever, and the window waits for the person.
    let words = "wait, not that one";
    s.talk(cx, 1000, 2500, words);
    assert_eq!(spoken(), vec![words.to_string()]);
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "the window is held back from the agent while the person talks");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, AGENTS[1].1, words, REPLY);
    s.at(cx, 3000);
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Idle);
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "nothing lets it go by itself: not the end of the turn, not the time");

    // Later the person says go on, in a talk of its own: that is the window's, it is no message, and the agent has to look again.
    screen.wait(10);
    s.talk(cx, 20_000, 21_500, "continue");
    assert_eq!(spoken(), vec![words.to_string()], "the go on was no message for the agent");
    assert!(screen.told().iter().any(|event| matches!(event, crate::screen::attended::Event::Resumed { .. })), "{:?}", screen.told());
    assert_eq!(screen.look(&thread, &grant)["ok"], true, "the window is let go of, and the agent may look at it");
}
