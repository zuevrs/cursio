//! A start that names a parent the server never gave (b177, `fix74_remote_parent_and_rig_word`). `Launch.parent_pane` is a pane of the
//! server that gets it: `Server::launch` takes the number as its own pane and asks nothing of whoever sent it (`valid_parent_pane`
//! refuses only a pane under itself). `cursio agent start|spawn|tab new --machine NAME` used to send the number of the pane that the
//! command ran in on THIS computer, so the helper stood under whatever pane had that number over there. The server is right to take
//! the number as its own, so these tests stay true after the sender is mended: they are why the sender must not send a foreign one.
//!
//! The panes are the server's test panes (no program, no terminal). `Server::launch` opens a pseudo-terminal for the pane that it
//! starts, which the unit tests of this Mac do not, so a call of `launch` here is one that ends BEFORE that (a refusal of the caps,
//! the replay of an idempotence key) and each of those is checked by its own function first, so that a call that would start a shell
//! fails its test instead. What `launch` hands to `start` is tried through `valid_parent_pane` and the pane's `parent_pane`, and the
//! report is what the status of the helper does after it.

use super::*;
use crate::wire::LAUNCHED_FROM;

/// The pane of this server that a Manager of ANOTHER computer takes for its own, because its number there was 7 too.
const STRANGER: u32 = 7;

/// A helper as `Server::launch` seats it: the pane gets the parent that `valid_parent_pane` leaves of the number it was handed.
fn seat_helper(server: &Server, helper: u32, named_as_parent: u32) -> Option<u32> {
    let parent = server.valid_parent_pane(helper, Some(named_as_parent));
    let _input = server.add_test_pane(helper, parent, "claude", None);
    parent
}

#[test]
fn a_helper_is_put_under_the_pane_its_start_names_though_that_pane_never_started_it() {
    let server = Server::new_test_server();
    let _stranger = server.add_test_pane(STRANGER, None, "claude", None);
    // The number is taken as this server's own: nothing asks the pane, or whoever sent the number, whether it began the helper.
    assert_eq!(seat_helper(&server, LAUNCHED_FROM, STRANGER), Some(STRANGER));
    assert_eq!(server.pane(LAUNCHED_FROM).and_then(|pane| pane.parent()), Some(STRANGER));
    // A number of no pane here is taken as well: the helper stands under a pane that is not there.
    assert_eq!(seat_helper(&server, LAUNCHED_FROM + 1, 99), Some(99));
    // The only numbers it refuses are the helper's own and one of a pane under it.
    assert_eq!(server.valid_parent_pane(LAUNCHED_FROM, Some(LAUNCHED_FROM)), None);
    assert_eq!(server.valid_parent_pane(STRANGER, Some(LAUNCHED_FROM)), None, "the helper stands under 7, so 7 cannot go under it");
}

#[test]
fn the_wake_report_of_a_helper_is_typed_into_the_agent_whose_number_the_start_named() {
    let server = Server::new_test_server();
    // An agent in its own screen, between two turns, that some other window's Manager has: it never started the helper.
    let stranger = server.add_test_pane(STRANGER, None, "claude", None);
    server.say_test_pane(STRANGER, AgentState::Done, Some("claude"), None);
    assert_eq!(seat_helper(&server, LAUNCHED_FROM, STRANGER), Some(STRANGER));

    server.say_test_pane(LAUNCHED_FROM, AgentState::Working, Some("claude"), None);
    server.say_test_pane(LAUNCHED_FROM, AgentState::Done, Some("claude"), Some("the build is green"));
    server.flush_parent_inbox(STRANGER, Instant::now() + Duration::from_secs(3));

    let typed = stranger.try_recv().expect("the report is typed into the pane that was named, which is not the helper's Manager");
    let typed = String::from_utf8_lossy(&typed).into_owned();
    assert!(
        typed.starts_with(&format!("[cursio] pane {LAUNCHED_FROM} (")) && typed.contains("the build is green"),
        "unexpected report: {typed:?}"
    );
    let pane = server.pane(STRANGER).expect("the pane");
    let helpers = lock(&pane.inner).status.as_ref().map(|status| status.subagents.len());
    assert_eq!(helpers, Some(1), "and the helper is counted among the helpers of that pane");
}

#[test]
fn a_helper_that_asks_a_question_turns_the_pane_it_was_put_under_to_waiting() {
    let server = Server::new_test_server();
    let _stranger = server.add_test_pane(STRANGER, None, "claude", None);
    server.say_test_pane(STRANGER, AgentState::Done, Some("claude"), None);
    seat_helper(&server, LAUNCHED_FROM, STRANGER);

    server.say_test_pane(LAUNCHED_FROM, AgentState::Waiting, Some("claude"), Some("Run the tests?"));

    let pane = server.pane(STRANGER).expect("the pane");
    let inner = lock(&pane.inner);
    let status = inner.status.as_ref().expect("the status of the pane the helper was put under");
    assert_eq!(status.state, AgentState::Waiting, "an agent that asked nothing is shown as waiting for its person");
    assert!(status.message.as_deref().is_some_and(|said| said.contains("Run the tests?")), "{:?}", status.message);
}

#[test]
fn the_caps_of_a_start_count_the_children_and_the_depth_of_the_pane_it_names() {
    let server = Server::new_test_server();
    let config = config::Config::load().0;
    if config.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let max = config.orchestration.max_children;
    let start = |parent_pane: u32| Launch { cwd: None, name: None, input: Some("claude\r".into()), parent_pane: Some(parent_pane), idem: None, tab: false };
    // A start that these caps do not refuse would open a terminal and start a shell: the test is stopped here instead.
    let refused_by_caps = |server: &Server, parent: u32| {
        check_orchestration_caps(&config.orchestration, &server.relations(&config), Some(parent))
            .expect_err("this start must be refused by the caps, or the test would start a shell")
    };

    // Pane 7 has started as many helpers as it may: its own Manager's, and not the start's.
    let _stranger = server.add_test_pane(STRANGER, None, "claude", None);
    for helper in 0..max {
        server.add_test_pane(100 + helper, Some(STRANGER), "claude", None);
    }
    refused_by_caps(&server, STRANGER);
    let refused = server.launch(start(STRANGER)).unwrap_err();
    assert!(refused.starts_with("refused:") && refused.contains(&format!("pane {STRANGER} already started {max} agents")), "{refused}");

    // A pane that is a helper itself is as deep as it is: a start that names it is refused for how deep THAT pane is.
    let _boss = server.add_test_pane(8, None, "claude", None);
    server.add_test_pane(9, Some(8), "claude", None);
    refused_by_caps(&server, 9);
    let refused = server.launch(start(9)).unwrap_err();
    assert!(refused.starts_with("refused:") && refused.contains("pane 9 is at subagent depth"), "{refused}");

    // Without a parent there is nothing to count: that start is the one that goes on to open a terminal.
    assert_eq!(server.check_caps(None), Ok(()));
}

#[test]
fn two_starts_that_name_the_same_number_share_an_idempotence_key() {
    let server = Server::new_test_server();
    let _first_helper = server.add_test_pane(LAUNCHED_FROM, Some(STRANGER), "claude", None);
    let now = Instant::now();
    lock(&server.idem).insert(
        (Some(STRANGER), "review".to_string()),
        IdemEntry { pane: LAUNCHED_FROM, input: Some("claude --print\r".into()), at: now },
    );
    let start = |input: &str| Launch { cwd: None, name: None, input: Some(input.into()), parent_pane: Some(STRANGER), idem: Some("review".into()), tab: false };
    // A start that is neither replayed nor refused by the key would go on to open a terminal: the test is stopped here instead.
    let outcome = |input: &str| check_idem_table(&mut lock(&server.idem), Some(STRANGER), "review", Some(input), now);
    assert_eq!(outcome("claude --print\r"), IdemOutcome::Replay(LAUNCHED_FROM));
    assert!(matches!(outcome("codex\r"), IdemOutcome::Mismatch(_)));

    // Another Manager whose pane is 7 over there, with the same key and command, is given the first one's helper.
    assert_eq!(server.launch(start("claude --print\r")), Ok(LAUNCHED_FROM));
    // And with another command it is refused, in words that name a pane that is the other Manager's.
    let refused = server.launch(start("codex\r")).unwrap_err();
    assert!(refused.starts_with("refused: idempotence key `review`") && refused.contains(&LAUNCHED_FROM.to_string()), "{refused}");
}
