//! What a person says in a conversation to a Thread that is lent a window, from the conversation to the controller of the window and back to the Thread: the conversation hears the share that
//! stands when a word is said, whenever that share began; a word that is the person's own to the window is carried out and is no message to the agent; the first order said to an agent at rest holds
//! nothing back and is the agent's to work with; talk over an agent at work holds the window back, stops what it had next, and only a newer go on lets it go; and what is said in one Thread never
//! reaches the window that is lent to another. The controllers are the rig's, one for the whole process at a time
//! (`attended::rig::ALONE`); nothing is heard, said aloud or sent to an agent, and no window of the system is looked at.

use super::*;
use crate::screen::attended::{Authority, install, thread_name};
use crate::testkit::screen::attended::{ALONE, Rig as Screen, uninstall};
use crate::unpoisoned::Locked as _;

/// The controller of a share is the host's until this is dropped, whatever the test came to.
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

/// What the screen control calls the Thread of `pane`.
pub(super) fn named(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> String {
    s.o.shell.read_with(cx, |shell, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(pane).expect("the pane has a Thread");
        thread_name(chat.entity_id().as_u64())
    })
}

#[gpui_kit::test]
fn the_first_sound_knows_the_agent_is_idle_and_a_lost_binding_forgets_it_immediately(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    s.begin(cx, true);
    // Deliver an onset before the first beat and before any recognized words.
    screen.controller.talk_began(&thread, "first", 0);
    screen.controller.talk_spoke(&thread, "first");
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    assert_eq!(screen.fake.pauses(), 0);

    s.o.shell.read_with(cx, |shell, cx| {
        let workspace = shell.local();
        let mut look = workspace.read(cx).voice_look(PANE, cx);
        look.binding = None;
        shell.call_works(&workspace, PANE, &look, cx);
    });
    screen.controller.talk_began(&thread, "next", 0);
    screen.controller.talk_spoke(&thread, "next");
    assert_eq!(screen.look(&thread, &grant)["code"], "paused");
    assert_eq!(screen.fake.pauses(), 1);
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

/// MENDED TO THE NEW FACT: this test said that the first words a person speaks to an agent at rest hold the window back from it. They do not: an agent at rest is given its order, and the window is its
/// to work with from that moment (an order that held the window back would wait for a go on that nobody has a reason to say). What holds a window back is a person who speaks over an agent at work,
/// and the test after this one pins that, on its own, with what it stops and what lets it go.
#[gpui_kit::test]
fn the_first_order_said_after_the_window_was_lent_holds_nothing_back_and_the_agent_works_the_window_with_it(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    assert_eq!(screen.look(&thread, &grant)["ok"], true);
    s.begin(cx, false);

    // The person has just lent the window and the agent is at rest: what they say is the order that sets it to work, and it goes to the agent as ever.
    s.talk(cx, 1000, 2500, WORDS);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the order went to the agent, once");
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "the window is not held back from the agent that is given its order: {seen}");
    let saved = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent can work the window at once: {saved}");
    assert_eq!(screen.fake.pauses(), 0, "nothing told the window to hold back");
    assert_eq!(screen.controller.lease_of(&thread), Some(grant.lease.clone()), "and the window is still the one that was lent");

    // The agent takes the order up and works through its turn: nothing the person said holds the window back from it then either.
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, AGENTS[1].1, WORDS, REPLY);
    s.at(cx, 3000);
    let later = screen.look(&thread, &grant);
    assert_eq!(later["ok"], true, "{later}");
    assert_eq!(screen.fake.pauses(), 0, "the turn and its end told nothing to hold back either");
}

/// A real interruption, with the agent at work on the window: the person speaks over it. What it was about to do is stopped (the question that waited for a yes is taken back and no yes can be given
/// to it, the click that comes next is refused, and the window's backend is told to drop what it had queued), nothing lets the window go by itself, and only the person's go on in a talk of its own
/// does, with no message for the agent. The agent then has to look again, and what it meant to do is asked afresh, for it is the person's new intent that it waits for.
#[gpui_kit::test]
fn a_person_who_speaks_over_the_agent_at_work_stops_what_it_had_next_and_only_a_newer_go_on_lets_it_go(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let s = scene(cx, "Codex", true);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    screen.needs_approval_for(&["Delete"]);
    let thread = named(&s, cx, PANE);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);
    s.begin(cx, false);

    // The person gives the agent its order, and it sets to work: its turn is not over, and it works the window while it goes on.
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    let mut told = fixtures::turn_of(AGENTS[1].1, WORDS, REPLY);
    let end = told.pop().expect("a turn ends");
    s.agent_says(cx, PANE, told);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let saved = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(saved["ok"], true, "the agent works the window while its turn goes on: {saved}");
    let frame = saved["frame"].clone();
    // What it means to do next waits for the person's yes: they are asked, and have not said it.
    let asked = screen.click(&thread, &grant, &frame, "Delete");
    assert_eq!(asked["code"], "needs_approval", "{asked}");
    let question = screen.question().expect("the person is asked");

    // The person changes their mind while the agent works: what they say is over its work, and it goes to the person's own place for it (kept, as everything said over a turn is), not to the agent.
    s.talk(cx, 4000, 5500, "wait, not that one");
    assert_eq!(spoken(), vec![WORDS.to_string()], "what was said over the turn goes nowhere by itself");
    let held = screen.look(&thread, &grant);
    assert_eq!(held["code"], "paused", "the window is held back from the agent while the person talks: {held}");
    assert_eq!(screen.fake.pauses(), 1, "the window's backend was told once to drop what it had queued");
    assert!(
        screen.told().iter().any(|event| matches!(event, crate::screen::attended::Event::Withdrawn { id, .. } if *id == question)),
        "the question is not asked any more: {:?}",
        screen.told()
    );
    assert!(screen.controller.approve(&thread, &question).is_err(), "and no yes can be given to it");
    assert_eq!(screen.click(&thread, &grant, &frame, "Delete")["code"], "paused", "the click that came next is refused");
    assert_eq!(screen.fake.clicks(), ["Save"], "and nothing but the first click was made");

    // Nothing lets it go by itself: not the end of the turn, not the time.
    s.agent_says(cx, PANE, vec![end]);
    s.at(cx, 6000);
    s.voice_ends(cx, 9000);
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "nothing lets it go by itself: not the end of the turn, not the time");

    // Later the person says go on, in a talk of its own: that is the window's, it is no message, and the agent has to look again.
    screen.wait(10);
    s.talk(cx, 20_000, 21_500, "continue");
    assert_eq!(spoken(), vec![WORDS.to_string()], "the go on was no message for the agent");
    assert!(screen.told().iter().any(|event| matches!(event, crate::screen::attended::Event::Resumed { .. })), "{:?}", screen.told());
    assert_eq!(screen.fake.resumes(), 1, "the window's backend was told to go on");
    let stale = screen.click(&thread, &grant, &frame, "Delete");
    assert_eq!(stale["code"], "stale", "what the agent saw before the person spoke is not what it works on now: {stale}");
    let fresh = screen.look(&thread, &grant);
    assert_eq!(fresh["ok"], true, "the window is let go of, and the agent may look at it: {fresh}");
    let again = screen.click(&thread, &grant, &fresh["frame"], "Delete");
    assert_eq!(again["code"], "needs_approval", "what it meant to do is asked afresh: {again}");
    assert_ne!(screen.question(), Some(question), "with a question of its own, for the person's new intent");
    assert_eq!(screen.fake.clicks(), ["Save"], "and still nothing but the first click was made");
}
