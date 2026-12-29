//! The wait for the tool (`tool_wait_of`) over a station that a test makes in the place of the app's (`isolated`): what the person's Go lends, what the client of the agent being offered the tool under that
//! very yes changes, and what a Stop, another Go, the right to work taken back by the person or by the system, a Thread that became another agent, a list that was written late or not at all, and a program
//! that is the agent of no pane leave of it. The server of the agent's tools, the command's own boundary, the relay and the station are the real ones over stand-ins for the platform and the agent's
//! program: nothing real runs.

use super::isolated::Isolated;
use super::*;
use crate::screen::attended_host::tests::THREAD;

/// The pane that the Thread of these tests runs in, and the agent in it: Claude Code reports a list that was written to its client.
const PANE: u32 = 11;
const WHO: &str = "Claude Code";

fn waits() -> (bool, Option<String>) {
    tool_wait_of(WHO, THREAD)
}

/// A station with the Thread up and the window lent to it by the person's Go.
fn lent() -> Isolated {
    let app = Isolated::new(PANE);
    app.up(THREAD);
    app.go(THREAD);
    app
}

#[test]
fn a_window_that_is_lent_is_waited_for_until_the_client_is_offered_the_tool_under_that_very_yes() {
    let app = Isolated::new(PANE);
    app.up(THREAD);
    assert_eq!(waits(), (false, None), "nothing is lent: no yes, and nothing to wait for");

    app.go(THREAD);
    assert!(app.is_open(), "the Go opened window control for the Thread");
    let mark = app.mark(THREAD).expect("a window that is lent is lent under a yes, which has a name");
    assert_eq!(waits(), (true, Some(mark.clone())), "lent, and the client was not offered the tool under that yes");
    assert!(!app.offered(THREAD));

    assert!(app.lists_the_tool(), "the tool is in the list that the client is given while a window is lent");
    assert!(app.offered(THREAD));
    assert_eq!(waits(), (false, Some(mark)), "offered under that yes: nothing is waited for, and the yes is the one it was");
}

#[test]
fn a_list_that_was_not_written_to_the_client_is_no_offer_and_is_not_told_late() {
    let app = lent();
    let list = app.asks_for_the_list();
    assert!(list.has_the_tool, "the server composed a list with the tool in it");
    assert!(waits().0 && !app.offered(THREAD), "composed, and not given to the client yet");

    app.fails_to_write(&list);
    assert!(waits().0 && !app.offered(THREAD), "the write failed: the client was not given the list");
    app.writes(&list);
    assert!(waits().0 && !app.offered(THREAD), "what a failed write let go of is not told again by a write of the same list");
}

#[test]
fn a_stop_takes_the_offer_with_the_lease_and_another_go_is_a_yes_that_the_client_must_be_offered_the_tool_under_again() {
    let app = lent();
    let first = app.mark(THREAD).expect("a yes");
    assert!(app.lists_the_tool());
    assert_eq!(waits(), (false, Some(first.clone())));

    app.stop();
    assert_eq!(waits(), (false, None), "stopped: no lease, no yes, and nothing to wait for");
    assert!(!app.lists_the_tool(), "no window is lent: the tool is in no list");

    app.go(THREAD);
    let second = app.mark(THREAD).expect("a yes");
    assert_ne!(first, second, "another Go is another yes, even for the same window");
    assert_eq!(waits(), (true, Some(second.clone())), "the offer under the yes that went is not an offer under the new one");
    assert!(app.lists_the_tool());
    assert_eq!(waits(), (false, Some(second)));
}

#[test]
fn a_list_that_was_composed_under_one_yes_and_written_after_another_is_no_offer_under_the_new_one() {
    let app = lent();
    let late = app.asks_for_the_list();
    assert!(late.has_the_tool);

    app.stop();
    app.go(THREAD);
    let second = app.mark(THREAD).expect("a yes");
    app.writes(&late);
    assert_eq!(waits(), (true, Some(second)), "a list of the yes that went does not offer the tool under the one that took its place");
    assert!(!app.offered(THREAD));
}

#[test]
fn the_right_to_work_taken_back_is_another_yes_that_the_client_must_be_offered_the_tool_under_again() {
    let app = lent();
    app.press(ui::Intent::Access(ui::Reach::Work));
    let working = app.mark(THREAD).expect("a yes");
    assert!(app.lists_the_tool());
    assert_eq!(waits(), (false, Some(working.clone())), "offered under the lease that could work the window");

    app.press(ui::Intent::Access(ui::Reach::Look));
    let looking = app.mark(THREAD).expect("a yes");
    assert_ne!(working, looking, "the lease that could work the window is replaced by one that cannot");
    assert_eq!(waits(), (true, Some(looking.clone())), "the offer under the lease that was replaced is none under the one that took its place");
    assert!(app.lists_the_tool());
    assert_eq!(waits(), (false, Some(looking)));
}

#[test]
fn the_system_taking_the_access_back_ends_the_lease_with_the_offer_under_it_and_the_next_yes_is_a_new_one() {
    let app = lent();
    let first = app.mark(THREAD).expect("a yes");
    assert!(app.lists_the_tool());

    app.the_system_takes_the_access_back();
    assert_eq!((waits(), app.is_open()), ((false, None), false), "the share and its task are over, and nothing is waited for");
    assert!(!app.lists_the_tool(), "no window is lent: the tool is in no list");

    app.the_system_gives_the_access_back();
    app.go(THREAD);
    let second = app.mark(THREAD).expect("a yes");
    assert_ne!(first, second, "what the person says after the access came back is a new yes");
    assert_eq!(waits(), (true, Some(second)), "what the client was offered under the yes that went is nothing under this one");
}

#[test]
fn a_thread_that_became_another_agent_is_not_served_and_a_list_that_comes_late_is_no_offer_for_it() {
    let app = lent();
    let late = app.asks_for_the_list();
    assert!(late.has_the_tool);

    app.agent_is(THREAD, "codex");
    assert!(!app.is_open(), "what was lent to the Thread ended with its task");
    app.writes(&late);
    assert_eq!(waits(), (false, None), "no lease is left to offer the tool under, whatever a list that came late says");
    assert!(!app.lists_the_tool(), "the window is lent to nobody now");
}

#[test]
fn a_program_that_is_the_agent_of_no_pane_cannot_say_that_the_client_was_offered_the_tool() {
    let app = lent();
    app.a_stranger_says_it_listed(THREAD);
    assert!(waits().0 && !app.offered(THREAD), "a word of a program that no pane's shell started is nobody's");

    assert!(app.lists_the_tool(), "the list of the Thread's own agent is");
    assert!(app.offered(THREAD));
}

#[test]
fn a_station_that_a_test_makes_is_the_one_of_its_own_thread_alone() {
    let app = lent();
    let mark = app.mark(THREAD).expect("a yes");
    assert_eq!(waits(), (true, Some(mark.clone())), "the thread that made the station reads it");
    let elsewhere = std::thread::spawn(waits).join().expect("the other thread ends");
    assert_eq!(elsewhere, (false, Some(mark)), "a thread that made none reads none: the app's station is not made in a test, so nothing is waited for there");
}

#[test]
fn the_grant_primes_only_its_owner_and_stop_forgets_the_preview() {
    let app = lent();
    let context = active_share_prompt_context(THREAD).expect("the owner has an active window");
    assert!(context.contains("Notes") && context.contains("Save"));
    assert!(active_share_prompt_context("other-thread").is_none());
    assert!(app.acts_made().is_empty());
    app.stop();
    assert!(active_share_prompt_context(THREAD).is_none());
}
