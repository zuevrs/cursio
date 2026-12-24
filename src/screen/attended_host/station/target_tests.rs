//! What the person agreed to is for one Thread and for the agent that the card named: a card that named one agent is not a yes for the agent that the Thread has become, and a Thread that is not
//! what it was at the Go is not served in the time before the end of its task runs. Over stand-ins for the platform and the agent: nothing real runs.

use super::tests::{Scene, scene, window};
use super::*;
use crate::screen::attended_host::tests::{THREAD, initialize, said};
use serde_json::json;

/// What the window says of the Thread of these tests when a person began it with this agent.
fn facts(agent: &str) -> ThreadFacts {
    ThreadFacts { agent: agent.to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(11) }
}

fn is_refused(scene: &Scene) -> bool {
    matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_)))
}

#[test]
fn the_agent_of_a_card_is_known_by_each_name_it_is_called_by_and_a_name_that_no_card_has_is_nobodys() {
    for shown in ["Claude", "Claude Code", "claude", "Claude Agent 0.99.0"] {
        assert!(is_the_agent(shown, "claude"), "{shown}");
        assert!(!is_the_agent(shown, "codex"), "{shown}");
    }
    assert!(is_the_agent("Codex", "codex") && is_the_agent("Codex 0.43.0", "codex"));
    assert!(!is_the_agent("nobody", "claude") && !is_the_agent("", "claude") && !is_the_agent("Claude", "nobody"));
}

#[test]
fn a_card_that_named_one_agent_is_no_yes_for_the_agent_that_the_thread_has_become_and_the_card_made_again_is() {
    let scene = scene();
    scene.station.thread_began(THREAD, facts("claude"));
    scene.station.select(Some(THREAD));
    // The person is asked about Claude Code, and before they say yes the agent of the Thread is switched to Codex.
    let card = scene.card(THREAD, "Claude Code");
    scene.station.thread_began(THREAD, facts("codex"));
    scene.station.request(card);
    scene.settle();

    assert!(!scene.is_open() && !scene.station.is_open(), "the yes was for the agent that the card named");
    assert!(is_refused(&scene), "the strip says in words that nothing began: {:?}", scene.step());
    assert_eq!(scene.asked_of_the_platform(), 0, "no agent was bound and no window was touched");

    // They choose the window again: the card names the agent that is there now, and that yes is given to that agent and no other.
    scene.station.request(scene.card(THREAD, "Codex"));
    scene.settle();
    assert!(scene.is_open() && matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    let bound: Vec<String> = scene.port.said().into_iter().filter(|line| line.starts_with("bind ")).collect();
    assert_eq!(bound, vec![format!("bind {THREAD} codex person")], "only the agent that the card named is bound");
}

/// A Thread that holds a task and is served, then the window tells `news` of it; the end that the news posts has not run yet. The call that comes in that time is refused and reaches no window, and
/// when the end runs the task is over.
fn is_not_served_after(news: fn(&Station), what: &str) {
    let scene = scene();
    scene.station.thread_began(THREAD, facts("claude"));
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let (looked, was_error) = said(&scene.station.relay(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{what}: it is served while the window says of it what it said at the Go: {looked}");
    let asked = scene.machine.asked.locked().len();

    news(&scene.station);
    let (told, was_error) = said(&scene.station.relay(THREAD, &json!({ "op": "preview" })));
    assert!(was_error && told["evidence"]["code"] == "not_connected", "{what}: {told}");
    assert_eq!(scene.machine.asked.locked().len(), asked, "{what}: nothing of the call reached the window");

    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open(), "{what}: the end that was posted runs");
}

#[test]
fn a_thread_that_is_not_what_it_was_at_the_go_is_not_served_in_the_time_before_the_end_of_its_task_runs() {
    is_not_served_after(|station| station.thread_began(THREAD, facts("codex")), "another agent");
    is_not_served_after(|station| station.thread_began(THREAD, ThreadFacts { pane: Some(99), ..facts("claude") }), "another pane");
    is_not_served_after(|station| station.thread_began(THREAD, ThreadFacts { a_person_is_at_it: false, ..facts("claude") }), "no person at it");
    is_not_served_after(|station| station.thread_ended(THREAD), "closed");
}

#[test]
fn a_queued_go_cannot_pass_from_a_bot_to_a_person_in_the_same_pane() {
    let scene = scene();
    scene.station.thread_began(THREAD, ThreadFacts { a_person_is_at_it: false, ..facts("claude") });
    scene.station.select(Some(THREAD));
    scene.station.request(scene.card(THREAD, "Claude"));
    scene.station.thread_began(THREAD, facts("claude"));
    scene.settle();
    assert!(is_refused(&scene));
    assert_eq!(scene.asked_of_the_platform(), 0);
    scene.go(THREAD);
    assert!(scene.is_open());
}

#[test]
fn a_return_to_the_same_person_before_cleanup_does_not_restore_the_old_share() {
    is_not_served_after(|station| {
        station.thread_began(THREAD, ThreadFacts { a_person_is_at_it: false, ..facts("claude") });
        station.thread_began(THREAD, facts("claude"));
    }, "a bot took the pane and left");
    is_not_served_after(|station| {
        station.thread_ended(THREAD);
        station.thread_began(THREAD, facts("claude"));
    }, "reopened");
}

#[test]
fn selecting_the_recipient_after_the_go_does_not_authorize_an_old_request() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(None);
    scene.station.request(scene.card(THREAD, "Claude"));
    scene.station.select(Some(THREAD));
    scene.settle();
    assert!(is_refused(&scene));
    assert_eq!(scene.asked_of_the_platform(), 0);
    scene.go(THREAD);
    assert!(scene.is_open());
}
