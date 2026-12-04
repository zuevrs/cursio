//! An `--idem` key whose helper is gone starts a new helper (`fix92`, t4, backlog b234). `Server::launch` answered a key that it remembered with the
//! pane it remembered, without looking at the pane: a helper that was closed (or whose program ended) was handed back as if it were at work, and a
//! Manager that repeated its start within the ten minutes waited for a pane that was not there. The tab's own path (`tab_opened_for`) looked
//! and started again. Now both do: the pane that a key names must still be there, and not ended, to be handed back.
//!
//! The panes are the server's test panes (no program, no terminal). `Server::launch` opens a pseudo-terminal for a pane that it starts, which the
//! unit tests of this Mac do not, so each start here is given the name of a pane that is there: a start that goes on to make a helper ends on that
//! name (`a pane is already called ...`, said after the key and the caps are looked at) and opens nothing.

use super::*;

/// A Manager, the helper that a key names, and a pane whose name a start can be given so that it ends before a terminal is opened (a pane's number
/// is the key of stores that every test of the binary shares, so these are unusual).
const MANAGER: u32 = 4400;
const HELPER: u32 = 4401;
const NAMED: u32 = 4402;

const COMMAND: &str = "claude --print\r";

fn start() -> Launch {
    Launch { cwd: None, name: Some(format!("pane-{NAMED}")), input: Some(COMMAND.into()), parent_pane: Some(MANAGER), idem: Some("review".into()), tab: false }
}

/// The key `review` of the Manager remembers `pane` for the command.
fn remember(server: &Server, pane: u32) {
    lock(&server.idem).insert(
        (Some(MANAGER), "review".to_string()),
        IdemEntry { pane, input: Some(COMMAND.into()), at: Instant::now() },
    );
}

/// The keyboards of the test panes (what is typed into a pane arrives there), kept so that no pane's input is closed while a test runs.
type Keyboards = Vec<mpsc::Receiver<Vec<u8>>>;

/// The Manager and the pane to be named, with the caps of this computer as they usually are (a start is judged by them before it goes on).
fn world() -> Option<(Arc<Server>, Keyboards)> {
    if config::Config::load().0.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return None;
    }
    let server = Server::new_test_server();
    let keyboards = vec![server.add_test_pane(MANAGER, None, "claude", None), server.add_test_pane(NAMED, None, "claude", None)];
    Some((server, keyboards))
}

#[test]
fn a_key_whose_helper_was_closed_does_not_hand_back_the_dead_pane_and_starts_a_new_one() {
    let Some((server, _keyboards)) = world() else { return };
    // The helper is not a pane of this server: it was closed. The key still names it.
    remember(&server, HELPER);
    assert!(server.pane(HELPER).is_none());
    let said = server.launch(start());
    assert_ne!(said, Ok(HELPER), "a pane that is gone is not what the start is answered with");
    // The start went on to make a helper (it ended on the name, before a terminal was opened).
    let said = said.unwrap_err();
    assert!(said.contains(&format!("a pane is already called pane-{NAMED}")), "{said}");
}

#[test]
fn a_key_whose_helper_ended_is_the_same_as_one_that_was_closed() {
    let Some((server, _keyboards)) = world() else { return };
    // The helper's pane is still listed, and its program has ended.
    let _helper_keyboard = server.add_test_pane(HELPER, Some(MANAGER), "claude", None);
    lock(&server.pane(HELPER).expect("the helper").inner).exited = Some(0);
    remember(&server, HELPER);
    let said = server.launch(start());
    assert_ne!(said, Ok(HELPER), "a pane that has ended is not what the start is answered with");
    assert!(said.unwrap_err().contains("a pane is already called"), "the start went on");
}

#[test]
fn a_key_whose_helper_is_still_at_work_hands_back_the_same_pane_and_starts_nothing() {
    let Some((server, _keyboards)) = world() else { return };
    let _helper_keyboard = server.add_test_pane(HELPER, Some(MANAGER), "claude", None);
    server.say_test_pane(HELPER, AgentState::Working, Some("claude"), None);
    remember(&server, HELPER);
    // Said again, any number of times in the ten minutes, it is the one pane, and nothing else is started (a start would end on the name).
    for _ in 0..3 {
        assert_eq!(server.launch(start()), Ok(HELPER));
    }
    // A pane that is done and still there is still the answer: it can be asked again, which is what the key is for.
    server.say_test_pane(HELPER, AgentState::Done, Some("claude"), None);
    assert_eq!(server.launch(start()), Ok(HELPER));
}

#[test]
fn another_command_under_the_key_of_a_closed_helper_is_still_refused_as_it_was() {
    let Some((server, _keyboards)) = world() else { return };
    remember(&server, HELPER);
    let other = Launch { input: Some("codex\r".into()), ..start() };
    let refused = server.launch(other).unwrap_err();
    assert!(refused.starts_with("refused: idempotence key `review`") && refused.contains(&HELPER.to_string()), "{refused}");
}
