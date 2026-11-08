//! What a Thread says it runs when nothing of the person's runs (`fix181_agents_by_hand`, t4, b716). A table of trees, no window.
//!
//! The owner found `1 running`, `2 running` and `3 running` in the head of an idle omp, Codex and Cursor Agent Thread. Each agent keeps programs of its own
//! beside the one that answers: Codex the relay of its app server (`cursio app-server`, which Cursio itself starts for it, and the popover listed it with a
//! Stop), omp a kernel for its code tool, and every one of them the servers of its tools and its own workers. The agent that its card names was no row already
//! (`thread_agents`); these were, one each, since a program that something started below the agent is a row. A row is what a TOOL ran or the person: a
//! build, a server, a job. What the agent keeps for itself is the agent. It is told by what Cursio knows and no more: its own helpers, the agent's own
//! binaries (a card names them), and the names of the servers of tools, kernels and language servers (`KEPT_BY_AN_AGENT`); a program of any other name is a
//! row, as it was, because a program that a person cannot stop is worse than a row too many. A Terminal counts what it always counted.

use super::proc_rows::{PaneFacts, RowKind, rows_of};
use super::proc_rows_tests::{facts, proc};
use crate::project::ProcStat;
use crate::vendors::VendorId;

fn thread_of(agent: VendorId) -> PaneFacts {
    PaneFacts { thread: true, agent: Some(agent), ..facts() }
}

fn names(procs: &[ProcStat], facts: &PaneFacts) -> Vec<String> {
    rows_of(procs, facts).into_iter().map(|row| row.name).collect()
}

/// omp at rest: its engine, the script that bun runs, the kernel that omp keeps for its code tool, and `cursio mcp` beside them.
fn omp_at_rest() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "omp", "--omp-rpc", "--", "omp"]),
        proc(300, 200, 300, &["bun", "/Users/me/.bun/install/global/node_modules/@oh-my-pi/pi-coding-agent/src/cli.ts", "--mode", "rpc"]),
        proc(310, 300, 90, &["python3", "-m", "ipykernel_launcher", "-f", "/tmp/kernel-1.json"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

/// Codex at rest: its engine, the adapter (which its card knows), the relay of its app server that Cursio starts for it, the program that the relay
/// speaks to (Codex's own binary), a server of its tools, and `cursio mcp`.
fn codex_at_rest() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-acp"]),
        proc(300, 200, 60, &["codex-acp"]),
        proc(310, 300, 25, &["cursio", "app-server"]),
        proc(320, 310, 70, &["codex", "app-server", "proxy", "--sock", "/tmp/codex.sock"]),
        proc(330, 300, 90, &["node", "/Users/me/.nvm/versions/node/v22/lib/node_modules/@modelcontextprotocol/server-memory/dist/index.js"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

/// Cursor Agent at rest: its engine, the script of its CLI, a worker of its own, the server of a tool that its configuration names and `cursio mcp`.
fn cursor_at_rest() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Cursor Agent", "--", "cursor-agent", "acp"]),
        proc(300, 200, 150, &["node", "/Users/me/.local/share/cursor-agent/versions/2026.11/index.js", "acp"]),
        proc(310, 300, 60, &["cursor-agent", "--worker"]),
        proc(320, 300, 120, &["node", "/Users/me/.npm/_npx/abc/node_modules/@playwright/mcp/cli.js"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

/// The agents, each with the tree that it has at rest.
fn at_rest() -> [(&'static str, VendorId, Vec<ProcStat>); 3] {
    [("omp", VendorId::Omp, omp_at_rest()), ("Codex", VendorId::Codex, codex_at_rest()), ("Cursor Agent", VendorId::Cursor, cursor_at_rest())]
}

#[test]
fn a_thread_at_rest_runs_nothing_whatever_its_agent_keeps_for_itself() {
    for (who, agent, tree) in at_rest() {
        assert_eq!(names(&tree, &thread_of(agent)), Vec::<String>::new(), "{who}: the agent's own programs are the agent");
    }
}

#[cfg(unix)]
#[test]
fn what_a_tool_or_the_person_ran_is_a_row_beside_the_agents_own_programs() {
    for (who, agent, mut tree) in at_rest() {
        // A tool of the agent runs a command through a shell: a child of the agent's program. The person runs one in the Thread: a child of the engine.
        // A build that the shell ran as its last command is the child itself (a shell that has only that to do becomes it).
        tree.push(proc(500, 300, 4, &["bash", "-c", "npm run dev"]));
        tree.push(proc(501, 500, 70, &["node", "/Users/me/app/node_modules/.bin/vite"]));
        tree.push(proc(510, 300, 120, &["cargo", "build"]));
        tree.push(proc(600, 200, 4, &["bash", "-c", "sleep 600"]));
        let rows = rows_of(&tree, &thread_of(agent));
        assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["npm run dev", "cargo build", "sleep 600"], "{who}");
        assert_eq!(rows[0].members, [500, 501], "{who}: Stop ends the shell and the server that it started, never the agent");
    }
}

#[cfg(unix)]
#[test]
fn another_agent_that_a_tool_started_is_a_row_and_the_agents_own_binary_is_not() {
    let mut tree = omp_at_rest();
    tree.push(proc(500, 300, 4, &["bash", "-c", "claude -p hello"]));
    tree.push(proc(501, 500, 200, &["claude", "-p", "hello"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Omp)), ["Claude"], "a command of omp's that is another agent");
    // The same agent's own binary under the engine is the agent, wherever the adapter put it: Codex's app server below the relay.
    let mut codex = codex_at_rest();
    codex.push(proc(340, 300, 200, &["codex", "exec", "hello"]));
    assert_eq!(names(&codex, &thread_of(VendorId::Codex)), Vec::<String>::new(), "a binary that the card names, below the Thread's engine");
}

#[test]
fn a_program_beside_the_thread_is_a_row_as_it_was() {
    // A server that the person started in the pane before the Thread was there is no part of the agent: nothing started it through the Thread.
    let mut tree = omp_at_rest();
    tree.push(proc(201, 100, 40, &["node", "server.js"]));
    tree.push(proc(202, 100, 40, &["node", "/Users/me/tools/mcp-inspector/cli.js"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Omp)), ["node server.js", "node cli.js"], "also one that has an mcp in the folder it runs from");
}

#[test]
fn a_program_of_a_name_that_is_on_no_list_is_a_row_as_it_was() {
    // The limit that is said: what Cursio does not know by name is shown, since one that a person cannot stop is worse than a row too many.
    let mut tree = omp_at_rest();
    tree.push(proc(320, 300, 50, &["node", "/Users/me/.omp/helper/worker.js"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Omp)), ["node worker.js"]);
}

#[test]
fn a_terminal_keeps_what_it_always_counted() {
    for (who, agent, tree) in at_rest() {
        let terminal = PaneFacts { agent: Some(agent), ..facts() };
        let rows = rows_of(&tree, &terminal);
        assert!(!rows.is_empty(), "{who}: a Terminal shows the agent");
        assert_eq!(names(&tree, &terminal), names(&tree, &facts()), "{who}: what a pane knows of its agent is read by a Thread only");
    }
    // And a Thread whose agent no card knows keeps every row: it cannot be told from a program.
    assert_eq!(names(&omp_at_rest(), &PaneFacts { thread: true, ..facts() }).len(), 1, "the kernel is a row where the agent is not known");
}

#[test]
fn the_relay_of_codex_is_cursios_own_and_no_row_anywhere() {
    for facts in [thread_of(VendorId::Codex), PaneFacts { thread: true, ..facts() }, facts()] {
        let rows = rows_of(&codex_at_rest(), &facts);
        assert!(rows.iter().all(|row| !row.name.contains("app-server") || row.name.starts_with("codex")), "{rows:?}");
        assert!(rows.iter().all(|row| !row.members.contains(&310) || matches!(row.kind, RowKind::Agent(_))), "Stop never reaches the relay by a row of its own: {rows:?}");
    }
}
