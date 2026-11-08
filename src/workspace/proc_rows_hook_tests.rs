//! What a pane says it runs while an agent's hook is running (`fix179_switch_followups`, t4, b697): the program that an agent runs when a turn is over
//! (`cursio hook codex`, through a shell) is Cursio's own and no row of the person's. A look that fell on it made `1 running` stand in the head
//! of a Thread that did nothing, for as long as the window kept that look (up to 10 seconds). A table of trees with the process lines as the
//! system gives them, no window.

use super::proc_rows::{PaneFacts, RowKind, rows_of};
use super::proc_rows_tests::{facts, proc, thread_facts};
use crate::project::ProcStat;
use crate::vendors::VendorId;

const CURSIO: &str = "/Applications/Cursio.app/Contents/MacOS/Cursio";

/// What the turn that is over said, as Codex hands it to a program that is set to run after a turn.
const TURN_OVER: &str = r#"{"type":"agent-turn-complete","thread-id":"0199-aa","turn-id":"1","cwd":"/Users/me/app","input-messages":["Work out 17 times 23"],"last-assistant-message":"391"}"#;

fn thread_of(agent: VendorId) -> PaneFacts {
    PaneFacts { agent: Some(agent), ..thread_facts() }
}

fn names(procs: &[ProcStat], facts: &PaneFacts) -> Vec<String> {
    rows_of(procs, facts).into_iter().map(|row| row.name).collect()
}

/// What an agent runs for a hook of its settings: the line that Cursio wrote there (`hooks::run_for`), through a login shell, and the program
/// that the line runs, which is Cursio itself (`CURSIO_BIN` is the program of the window that made the pane).
fn hook_of_the_settings(agent: &str, shell: u32, parent: u32) -> Vec<ProcStat> {
    let line = crate::hooks::run_for(agent);
    vec![proc(shell, parent, 3, &["/bin/zsh", "-lc", &line]), proc(shell + 1, shell, 12, &[CURSIO, "hook", agent])]
}

/// What Codex runs once a turn is over where an earlier Cursio put a `notify` line in its settings: `sh -c LINE cursio JSON` and, below it, the
/// program that the line runs with the same JSON as its last argument.
fn notify_of_codex(shell: u32, parent: u32) -> Vec<ProcStat> {
    vec![
        proc(shell, parent, 3, &["sh", "-c", r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook codex "$1""#, "cursio", TURN_OVER]),
        proc(shell + 1, shell, 12, &[CURSIO, "hook", "codex", TURN_OVER]),
    ]
}

/// The Thread of Claude Code: `cursio acp`, the adapter, the agent's own program and `cursio mcp`.
fn claude_thread() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Claude Code", "--", "claude-agent-acp"]),
        proc(300, 200, 120, &["node", "/Users/me/.cursio/adapters/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.cursio/adapters/node_modules/@anthropic-ai/claude-agent-sdk/cli.js"]),
        proc(500, 400, 15, &["cursio", "mcp"]),
    ]
}

#[test]
fn a_hook_that_an_agent_runs_is_no_row_in_its_thread_at_any_moment_of_it() {
    let tree = |more: Vec<ProcStat>| {
        let mut tree = claude_thread();
        tree.extend(more);
        tree
    };
    // The shell and the program, the shell alone before it has started the program, and the program alone after the shell has become it.
    let whole = hook_of_the_settings("claude", 600, 400);
    for (what, procs) in [("both", whole.clone()), ("the shell", whole[..1].to_vec()), ("the program", vec![proc(601, 400, 12, &[CURSIO, "hook", "claude"])])] {
        assert_eq!(names(&tree(procs), &thread_of(VendorId::Claude)), Vec::<String>::new(), "a Thread that did nothing, with the hook's {what}");
    }
    // What the agent started for its work is still a row beside the hook.
    let mut with_a_build = tree(whole);
    with_a_build.push(proc(700, 400, 60, &["cargo", "build"]));
    assert_eq!(names(&with_a_build, &thread_of(VendorId::Claude)), ["cargo build"]);
}

#[test]
fn the_notify_that_codex_runs_after_a_turn_is_no_row_in_its_thread_or_on_its_own_screen() {
    // A Thread of Codex: its agent is known by its card, and what its program runs through a shell is a row unless it is Cursio's own.
    let mut thread = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-acp"]),
        proc(300, 200, 120, &["node", "/Users/me/.cursio/adapters/node_modules/@agentclientprotocol/codex-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.cursio/adapters/node_modules/codex-cli/cli.js"]),
    ];
    thread.extend(notify_of_codex(600, 400));
    assert_eq!(names(&thread, &thread_of(VendorId::Codex)), Vec::<String>::new());
    // Codex's own screen: the row is the agent, and what Cursio's program holds is added to it (the row says that a helper's memory is in it).
    let mut screen = vec![proc(300, 100, 340, &["codex"])];
    screen.extend(notify_of_codex(600, 300));
    let rows = rows_of(&screen, &facts());
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Codex"]);
    assert_eq!(rows[0].kind, RowKind::Agent(VendorId::Codex));
    assert!(rows[0].helper);
    assert_eq!(rows[0].members, [300, 600, 601], "Stop ends the agent and what belongs to it");
}

#[cfg(unix)]
#[test]
fn the_line_of_every_hook_that_cursio_writes_is_cursios_whichever_shell_runs_it() {
    for agent in ["claude", "codex", "gemini", "cursor", "opencode", "omp"] {
        let lines = [crate::hooks::run_for(agent), crate::hooks::run_without_server(agent)];
        for line in lines {
            for shell in [["sh", "-c"], ["/bin/zsh", "-lc"], ["bash", "-c"], ["/usr/bin/dash", "-c"]] {
                let tree = vec![proc(300, 100, 340, &["claude"]), proc(600, 300, 3, &[shell[0], shell[1], &line])];
                assert_eq!(names(&tree, &facts()), ["Claude"], "{agent}: {shell:?} {line}");
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn what_an_agent_runs_of_cursios_command_line_is_a_row_but_its_own_helpers_are_not() {
    // `cursio acp` speaks for the Thread, `cursio mcp` hands the agent its tools, and neither is a row; a person's or an agent's `cursio screen`, which
    // is a command that is run to see the windows of a Mac, is a program like another.
    let mut thread = claude_thread();
    assert_eq!(names(&thread, &thread_of(VendorId::Claude)), Vec::<String>::new());
    thread.push(proc(700, 400, 9, &["/bin/zsh", "-c", "cursio screen windows"]));
    assert_eq!(names(&thread, &thread_of(VendorId::Claude)), ["cursio screen windows"]);
    thread.push(proc(800, 400, 9, &[CURSIO, "screen", "shot", "--app", "Safari"]));
    assert_eq!(names(&thread, &thread_of(VendorId::Claude)), ["cursio screen windows", "Cursio screen shot"]);
    // The status line that Claude Code runs on its own is Cursio's and quick: no row either.
    thread.push(proc(900, 400, 9, &[CURSIO, "statusline"]));
    assert_eq!(names(&thread, &thread_of(VendorId::Claude)), ["cursio screen windows", "Cursio screen shot"]);
}
