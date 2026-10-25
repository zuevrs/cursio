//! The power of a helper against its Manager's, as the COMMAND LINE looks at it (build30_helper_power_down, the owner's `orch_power` A of
//! 2026-10-24: a helper never starts with more power than its Manager). The server takes the same look at every start it is given
//! (`server_power_tests.rs`); the command line takes it where the server cannot: a start on another computer (`--machine`, whose server is sent
//! no parent) and `worktree new --agent` (which makes the folder before the agent starts, `worktree/power_tests.rs`).
//!
//! The panes are made up (`pane_info_for_test`) and what each Manager was started with is given by a function, so no process is read and no
//! server is asked. What the command line cannot ask is whether a pane was started as an agent (`started_as_agent` is the server's): a pane
//! is an agent here when an agent said something in it, its foreground program is a known agent, or its words are found. The `cursio` that
//! runs the command is none of those: it is a person's own command in a plain shell. It is the server's own question, `server::is_agent_pane`,
//! asked with fewer facts (b192); where the two answer differently for one pane, `agent_pane_*` in `server_power_tests.rs` says so.

use super::*;
use crate::wire::pane_info_for_test;

fn pane(id: u32, process: &str) -> PaneInfo {
    PaneInfo { process: process.into(), ..pane_info_for_test(id) }
}

const MANAGER: u32 = 7;
const SHELL: u32 = 8;

/// The panes of a local server: an agent's (started with `words`, when they can be read) and a person's plain shell.
fn verdict(asked_line: &str, manager: &PaneInfo, words: Option<&[&str]>, parent: u32) -> Result<(), String> {
    let panes = vec![manager.clone(), pane(SHELL, "zsh")];
    let config = Config::default();
    let asked = power::asked_by_all([asked_line]);
    power_verdict_among(&panes, &config, parent, asked, |info| {
        (info.id == MANAGER).then(|| words.map(|words| words.iter().map(|word| word.to_string()).collect())).flatten()
    })
}

fn refusal(asked: &str, name: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and {name} has less; ask the user to start it")
}

const FULL_LINE: &str = "claude --dangerously-skip-permissions";
const EDITS_LINE: &str = "codex --full-auto";

#[test]
fn a_manager_is_read_against_what_its_helper_asks_for() {
    let claude = pane(MANAGER, "claude");
    let safe: Option<&[&str]> = Some(&["claude"]);
    let edits: Option<&[&str]> = Some(&["codex", "--full-auto"]);
    let full: Option<&[&str]> = Some(&["claude", "--dangerously-skip-permissions"]);
    // A Safe Manager is refused a Full helper and an Edits one.
    assert_eq!(verdict(FULL_LINE, &claude, safe, MANAGER), Err(refusal("for full access", "pane 7")));
    assert_eq!(verdict(EDITS_LINE, &claude, safe, MANAGER), Err(refusal("to change files without asking", "pane 7")));
    // An Edits Manager may start an Edits helper, and is refused a Full one.
    assert_eq!(verdict(EDITS_LINE, &claude, edits, MANAGER), Ok(()));
    assert_eq!(verdict(FULL_LINE, &claude, edits, MANAGER), Err(refusal("for full access", "pane 7")));
    // A Full Manager may start a Full helper.
    assert_eq!(verdict(FULL_LINE, &claude, full, MANAGER), Ok(()));
    assert_eq!(verdict(EDITS_LINE, &claude, full, MANAGER), Ok(()));
    // Starts that ask for nothing are never refused.
    for line in ["claude", "codex exec 'fix it'", "omp --mode rpc", "ls"] {
        assert_eq!(verdict(line, &claude, safe, MANAGER), Ok(()), "{line}");
    }
}

#[test]
fn the_words_name_the_manager_by_the_name_it_was_given() {
    let named = PaneInfo { name: Some("lead".into()), ..pane(MANAGER, "claude") };
    assert_eq!(verdict(FULL_LINE, &named, Some(&["claude"]), MANAGER), Err(refusal("for full access", "lead")));
}

#[test]
fn unknown_is_not_refused_and_a_manager_that_cannot_be_read_is_safe() {
    // A Manager whose card says nothing is not known to have less, and a helper whose card says nothing asks for nothing that is known.
    // Mended to the NEW fact (b191): omp, Cursor Agent and OpenCode were in this list, for cards that said nothing. Their cards have words now,
    // so a plain start of them is Safe like Claude's and a Full helper is refused them; one started with a word that raises is Full.
    for manager in [&["grok"][..], &["dsh"]] {
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Ok(()), "{manager:?}");
    }
    for manager in [&["omp"][..], &["cursor-agent"], &["opencode"]] {
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Err(refusal("for full access", "pane 7")), "{manager:?}");
    }
    for manager in [&["omp", "--auto-approve"][..], &["cursor-agent", "--force"], &["opencode", "--auto"]] {
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Ok(()), "{manager:?}");
    }
    let claude = pane(MANAGER, "claude");
    assert_eq!(verdict("omp --dangerously-skip-permissions", &claude, Some(&["claude"]), MANAGER), Ok(()));
    // An agent pane (its foreground program is a known agent) whose words cannot be read counts as Safe.
    assert_eq!(verdict(FULL_LINE, &claude, None, MANAGER), Err(refusal("for full access", "pane 7")));
    // So does one that an agent has reported from, whatever its foreground is.
    let said = crate::wire::PaneStatus {
        state: AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: None,
        subagents: Vec::new(),
        session: None,
        doing: None,
    };
    let reported = PaneInfo { status: Some(said), ..pane(MANAGER, "node") };
    assert_eq!(verdict(FULL_LINE, &reported, None, MANAGER), Err(refusal("for full access", "pane 7")));
    // A pane that the local server does not show is an agent whose words cannot be read, as the server takes it.
    assert_eq!(verdict(FULL_LINE, &claude, Some(&["claude"]), 99), Err(refusal("for full access", "pane 99")));
}

#[test]
fn a_persons_plain_shell_is_never_capped_not_even_by_the_cursio_that_runs_the_command() {
    let claude = pane(MANAGER, "claude");
    // The plain shell where a person typed the command.
    assert_eq!(verdict(FULL_LINE, &claude, Some(&["claude"]), SHELL), Ok(()));
    // The pane whose foreground is `cursio` itself, which is what a plain shell shows while the person's own `cursio agent start` runs: no agent
    // was said in it, `cursio` is no agent's program, and the reader that leaves this command out found nothing.
    let at_the_command = pane(SHELL, "cursio");
    let panes = vec![at_the_command];
    let asked = power::asked_by_all([FULL_LINE]);
    assert_eq!(power_verdict_among(&panes, &Config::default(), SHELL, asked, |_| None), Ok(()));
}

#[test]
fn a_start_with_no_parent_or_asking_for_nothing_is_never_looked_at() {
    // No parent: a person's start, nobody set `CURSIO_PANE`. Nothing is asked of a server for it.
    assert_eq!(check_helper_power(None, &[FULL_LINE]), Ok(()));
    // Nothing known is asked: the server is not asked either, so this holds with no server to ask.
    assert_eq!(check_helper_power(Some(4_000_000_000), &["claude", "codex", "omp", "ls"]), Ok(()));
    assert_eq!(check_helper_power(Some(4_000_000_000), &[]), Ok(()));
}

#[test]
fn a_start_on_this_computer_is_left_to_its_own_server() {
    // `check_machine_power` is for `--machine` alone: without it, the server that gets the start judges it (`Server::check_power`), and
    // judging it here as well would be the same verdict twice, from a reader that has less to go on.
    assert!(machine().is_none());
    assert_eq!(check_machine_power(Some(4_000_000_000), &[FULL_LINE]), Ok(()));
    assert_eq!(check_machine_power(None, &[FULL_LINE]), Ok(()));
}

#[test]
fn a_pane_that_is_not_there_is_refused_a_full_start_whatever_the_local_server_is() {
    // The number is one that no server has (a server counts up from 1), so the answer does not depend on which panes this computer has, or
    // on whether a server runs at all: the Manager cannot be seen, which is an agent that cannot be read, which is Safe.
    let said = check_helper_power(Some(4_000_000_000), &[FULL_LINE]).unwrap_err();
    assert_eq!(said, refusal("for full access", "pane 4000000000"));
    // The refusal is the one that ends the command with the code of a refusal.
    assert!(said.starts_with("refused:"));
}
