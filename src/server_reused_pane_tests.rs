//! A pane that is used for a second agent is at work until that agent speaks (`fix96`, p2, backlog b319). `PaneInner::agent_state` kept a pane that
//! had spoken once as `Done` for good (`last_status_at`), though its status was gone: right while the shell is in front, for the agent left, and
//! wrong once a program is there again, a second agent that has not said a word. The window is not told `last_status_at`, and reads such a pane as
//! at work (no status, an agent's program), so the cap said one thing at the server and another where a tab is dragged under a Manager.
//!
//! The panes are seated by hand and the tests run everywhere (no pseudo-terminal): the look that `watch_panes` would have left is stamped here.

use super::*;

/// The Managers that these helpers stand under: no pane stands for them, and unusual numbers, since a pane's number is the key of stores that every
/// test of the binary shares.
const REUSED_MANAGER: u32 = 4800;
const LEFT_MANAGER: u32 = 4801;
const TABLE_MANAGER: u32 = 4802;

/// A pane whose agent spoke once and said nothing since: its status is gone (`watch_panes` forgot it when the shell came back), and `last_status_at`
/// is what is left. `shell_in_front` is what the last look found; the keyboard is kept so that nothing the server types into the pane goes nowhere.
fn spoke_once(server: &Server, id: u32, manager: u32, process: &str, shell_in_front: bool) -> mpsc::Receiver<Vec<u8>> {
    let keyboard = server.add_test_pane(id, Some(manager), process, None);
    let pane = server.pane(id).expect("the pane that was just seated");
    let mut inner = lock(&pane.inner);
    inner.last_status_at = Some(Instant::now());
    inner.shell_in_front_at = shell_in_front.then(Instant::now);
    keyboard
}

/// What the server reads of the pane, for the cap.
fn server_reads(server: &Server, id: u32) -> Relation {
    server.relations(&config::Config::default()).into_iter().find(|rel| rel.id == id).expect("the pane is in the list")
}

/// What a window reads of the pane: the list of panes as the server sends it, over the wire and back, read as the family of the window and of the
/// command line is (`control::relations_of`: the status that came, and the program that is in front).
fn window_reads(server: &Server, id: u32) -> Relation {
    let sent: Vec<PaneInfo> = server
        .infos()
        .into_iter()
        .map(|info| serde_json::from_str(&serde_json::to_string(&info).expect("a pane's facts are sent")).expect("and read again"))
        .collect();
    crate::control::relations_of(&sent, &config::Config::default()).into_iter().find(|rel| rel.id == id).expect("the pane is in the list")
}

#[test]
fn a_pane_whose_second_agent_has_not_spoken_is_at_work_at_the_server_as_it_is_in_the_window() {
    let server = Server::new_test_server();
    let _keyboards = [
        // The first agent spoke and ended; a second one was started in the same pane and has not spoken. A program is in front, not the shell.
        spoke_once(&server, 4810, REUSED_MANAGER, "claude", false),
        // The first agent spoke and ended, and nothing has been started since: the shell is in front.
        spoke_once(&server, 4811, LEFT_MANAGER, "zsh", true),
    ];

    let (server_says, window_says) = (server_reads(&server, 4810), window_reads(&server, 4810));
    assert_eq!(server_says.state, None, "the second agent has said nothing: it is not Done because the first one once spoke");
    assert!(server_says.at_work(), "it is starting, and takes a place of `max_children`");
    assert!(window_says.at_work(), "and the window, which is not told when the pane last spoke, reads it so");
    assert_eq!(server_says.at_work(), window_says.at_work(), "one thing, not two");

    // The agent that left is Done at the server, and at the window it is no agent (the shell is in front, nothing was said): neither counts it.
    let (server_says, window_says) = (server_reads(&server, 4811), window_reads(&server, 4811));
    assert_eq!(server_says.state, Some(AgentState::Done));
    assert!(!server_says.at_work() && !window_says.at_work(), "an agent that spoke and left takes no place, on either side");

    // So the cap judges the two Managers as the window does: no room under the one whose second agent runs, room under the one whose agent left.
    let caps = config::OrchestrationConfig { enabled: true, max_depth: 1, max_children: 1, max_tab_panes: 8, ..Default::default() };
    let relations = server.relations(&config::Config::default());
    assert!(check_orchestration_caps(&caps, &relations, Some(REUSED_MANAGER)).is_err());
    assert_eq!(check_orchestration_caps(&caps, &relations, Some(LEFT_MANAGER)), Ok(()));
}

#[test]
fn a_second_agent_that_speaks_is_what_it_says_and_a_pane_that_left_again_is_done() {
    let server = Server::new_test_server();
    let _keyboard = spoke_once(&server, 4820, TABLE_MANAGER, "claude", false);
    assert!(server_reads(&server, 4820).at_work());
    // The second agent speaks: its word is what it is, as for any agent.
    server.say_test_pane(4820, AgentState::Working, Some("claude"), None);
    assert_eq!(server_reads(&server, 4820).state, Some(AgentState::Working));
    // And it ends: `watch_panes` finds the shell in front and forgets the status, as it did after the first.
    {
        let pane = server.pane(4820).expect("the pane");
        let mut inner = lock(&pane.inner);
        inner.status = None;
        inner.process = "zsh".into();
        inner.shell_in_front_at = Some(Instant::now());
    }
    let (server_says, window_says) = (server_reads(&server, 4820), window_reads(&server, 4820));
    assert_eq!(server_says.state, Some(AgentState::Done));
    assert!(!server_says.at_work() && !window_says.at_work());
}

#[test]
fn what_the_cap_reads_of_an_agent_that_said_nothing_is_what_it_left_in_the_pane() {
    use AgentState::{Done, Waiting, Working};
    // (said, spoke before, shell in front, line over, what the cap reads).
    type Row = (Option<AgentState>, bool, bool, bool, Option<AgentState>);
    let table: [Row; 9] = [
        // What an agent said is what it is, whatever the shell was found to do.
        (Some(Working), false, false, false, Some(Working)),
        (Some(Working), true, true, true, Some(Working)),
        (Some(Waiting), true, true, false, Some(Waiting)),
        // Nothing said, nothing left: starting. A plain shell in front, with no line that is over, is not a program that ended either.
        (None, false, false, false, None),
        (None, false, true, false, None),
        // Never spoke and its line is over (fix94): gone.
        (None, false, true, true, Some(Done)),
        // Spoke earlier and the shell is in front: gone.
        (None, true, true, false, Some(Done)),
        // Spoke earlier and a program is in front: the next agent of a pane that is used again. At work until it speaks (b319; this was Done).
        (None, true, false, false, None),
        // Spoke earlier, the shell is in front and its line is over too: still gone.
        (None, true, true, true, Some(Done)),
    ];
    for (said, spoke_before, shell_in_front, line_over, expected) in table {
        assert_eq!(
            state_for_cap(said, spoke_before, shell_in_front, line_over),
            expected,
            "said {said:?}, spoke before {spoke_before}, shell in front {shell_in_front}, line over {line_over}"
        );
    }
}
