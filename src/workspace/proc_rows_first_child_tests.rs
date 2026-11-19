//! Which child of a Thread's engine is the start of its agent (`thread_agents`). The programs that the person runs in the Thread are children of the engine too, and a
//! number says which began first only until the system has gone round its numbers: a program of the person's that stands below the agent's number is not the agent, and
//! what it started is a row. A table of trees, no window.

use super::proc_rows::{PaneFacts, rows_of};
use super::proc_rows_tests::{facts, proc};
use crate::project::ProcStat;
use crate::vendors::VendorId;

fn thread_of(agent: VendorId) -> PaneFacts {
    PaneFacts { thread: true, agent: Some(agent), ..facts() }
}

fn names(procs: &[ProcStat], facts: &PaneFacts) -> Vec<String> {
    rows_of(procs, facts).into_iter().map(|row| row.name).collect()
}

#[test]
fn a_program_of_the_person_numbered_below_the_agents_own_program_is_a_row_and_the_agent_is_none() {
    // `codex-acp` is a program that Codex's card names, so it is what `cursio acp -- codex-acp` ran whatever its number is (`command` stops at the first flag, so
    // the words after the `--` are not in a sample and the card is where the program is known).
    let tree = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-acp"]),
        proc(210, 200, 4, &["sleep", "600"]),
        proc(300, 200, 60, &["codex-acp"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ];
    assert_eq!(names(&tree, &thread_of(VendorId::Codex)), ["sleep 600"], "the program that the person ran is the row, and the agent has none in its own Thread");
}

#[test]
fn a_shell_numbered_below_the_adapter_is_not_the_start_of_the_agent_and_what_runs_in_it_is_a_row() {
    // The adapter is a wrapper script that no card names, with the program below it that it runs; a shell of the person's, with a server in it, has the lower number.
    let tree = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-agent"]),
        proc(210, 200, 3, &["zsh"]),
        proc(211, 210, 70, &["node", "server.js"]),
        proc(300, 200, 3, &["/bin/sh", "/Users/me/bin/codex-agent"]),
        proc(310, 300, 40, &["python3", "/Users/me/adapters/adapter.py"]),
    ];
    let rows = rows_of(&tree, &thread_of(VendorId::Codex));
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["zsh"], "the shell of the person is the row, the wrapper and its program are the agent");
    assert_eq!(rows[0].members, [210, 211], "and a Stop on it ends the shell and the server in it, never the agent");
}

#[test]
fn the_order_of_the_numbers_does_not_matter_where_the_agent_was_the_oldest() {
    // The same two trees with the numbers the other way round: what stood right before stands right now.
    let codex = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-acp"]),
        proc(300, 200, 60, &["codex-acp"]),
        proc(310, 200, 4, &["sleep", "600"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ];
    assert_eq!(names(&codex, &thread_of(VendorId::Codex)), ["sleep 600"]);
    let wrapper = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-agent"]),
        proc(300, 200, 3, &["/bin/sh", "/Users/me/bin/codex-agent"]),
        proc(310, 300, 40, &["python3", "/Users/me/adapters/adapter.py"]),
        proc(320, 200, 3, &["zsh"]),
        proc(321, 320, 70, &["node", "server.js"]),
    ];
    assert_eq!(names(&wrapper, &thread_of(VendorId::Codex)), ["zsh"]);
}
