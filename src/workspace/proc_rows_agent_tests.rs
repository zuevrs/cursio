//! What the rows of a Thread's pane are when its agent is known by its card (`fix176_thread_across_agents`, t5): the agent is the Thread itself, so
//! whatever its processes are called an idle Thread runs nothing besides it, and what the agent started for its work is a row with a Stop. A table of
//! trees, no window.
//!
//! The trees are the shapes that an adapter has: a script that a launcher began (`node index.js`), the agent's own program below it (`node cli.js`) and
//! Cursio's tools beside them (`cursio mcp`). None of those is a name that a card knows, which is why the agent itself was counted as a program that it
//! had started: `1 running` stood in the head of a Thread that did nothing.

use super::proc_rows::{PaneFacts, rows_of};
#[cfg(unix)]
use super::proc_rows::RowKind;
use super::proc_rows_tests::{facts, proc, thread_facts};
use crate::project::ProcStat;
use crate::vendors::VendorId;

fn thread_of(agent: VendorId) -> PaneFacts {
    PaneFacts { agent: Some(agent), ..thread_facts() }
}

fn names(procs: &[ProcStat], facts: &PaneFacts) -> Vec<String> {
    rows_of(procs, facts).into_iter().map(|row| row.name).collect()
}

/// `cursio acp` that speaks for Claude Code, the adapter that it runs, the agent's own program below the adapter, and `cursio mcp`.
fn claude_through_its_adapter() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Claude Code", "--", "claude-agent-acp"]),
        proc(300, 200, 120, &["node", "/Users/me/.cursio/adapters/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.cursio/adapters/node_modules/@anthropic-ai/claude-agent-sdk/cli.js"]),
        proc(500, 400, 15, &["cursio", "mcp"]),
    ]
}

/// The same Thread when omp is its agent: a script that bun runs, and nothing between it and `cursio acp`.
fn omp_through_bun() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "omp", "--omp-rpc", "--", "omp"]),
        proc(300, 200, 300, &["bun", "/Users/me/.bun/install/global/node_modules/@oh-my-pi/pi-coding-agent/src/cli.ts", "--mode", "rpc"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

#[test]
fn an_idle_thread_runs_nothing_besides_its_agent_however_its_adapter_is_called() {
    let claude = claude_through_its_adapter();
    assert_eq!(names(&claude, &thread_of(VendorId::Claude)), Vec::<String>::new(), "the adapter and the program below it are the agent");
    let omp = omp_through_bun();
    assert_eq!(names(&omp, &thread_of(VendorId::Omp)), Vec::<String>::new(), "a script that bun runs is the agent, not a program that it started");
}

#[test]
fn where_no_card_knows_the_agent_its_adapter_keeps_its_row() {
    // An adapter of one's own cannot be told from a program, and a row too many is better than a program that a person cannot stop.
    assert_eq!(names(&claude_through_its_adapter(), &thread_facts()), ["node index.js"]);
    assert_eq!(names(&omp_through_bun(), &thread_facts()), ["bun cli.ts"]);
}

#[cfg(unix)]
#[test]
fn what_the_agent_started_through_a_shell_is_a_row_and_the_agent_is_not() {
    let mut tree = claude_through_its_adapter();
    tree.push(proc(600, 400, 4, &["bash", "-c", "npm run dev"]));
    tree.push(proc(601, 600, 70, &["node", "/opt/homebrew/bin/npm", "run", "dev"]));
    let rows = rows_of(&tree, &thread_of(VendorId::Claude));
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["npm run dev"]);
    assert_eq!(rows[0].kind, RowKind::Program);
    assert_eq!(rows[0].members, [600, 601], "Stop ends the shell and the server that it started, and never the agent");
}

#[cfg(unix)]
#[test]
fn two_things_that_the_agent_started_are_two_rows_and_a_build_below_a_script_that_bun_runs_is_one() {
    let mut tree = claude_through_its_adapter();
    tree.push(proc(600, 400, 4, &["bash", "-c", "cargo build --release"]));
    tree.push(proc(700, 400, 4, &["bash", "-c", "sleep 600"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Claude)), ["cargo build", "sleep 600"]);
    let mut omp = omp_through_bun();
    omp.push(proc(500, 300, 120, &["cargo", "build"]));
    assert_eq!(names(&omp, &thread_of(VendorId::Omp)), ["cargo build"], "a program of another name below the agent is not part of it");
}

/// What `ps` of a Mac says of a Python script that was started as `python3 adapter.py`: the program is the framework's own, called `Python`.
#[cfg(unix)]
const MAC_PYTHON: &str = "/Library/Developer/CommandLineTools/Library/Frameworks/Python3.framework/Versions/3.9/Resources/Python.app/Contents/MacOS/Python";

#[cfg(unix)]
#[test]
fn an_adapter_that_python_runs_is_the_agent_under_any_name_of_python() {
    // The script of an adapter, as the e2e script found it: the stand-in of a Thread's agent is a Python script, and on a Mac its program is `Python`.
    let on_a_mac = vec![proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-agent"]), proc(300, 200, 40, &[MAC_PYTHON, "/Users/me/adapters/adapter.py"])];
    assert_eq!(names(&on_a_mac, &thread_of(VendorId::Codex)), Vec::<String>::new(), "the Python of a Mac");
    for program in ["python3", "python", "python3.12", "Python3"] {
        let tree = vec![proc(200, 100, 18, &["cursio", "acp", "--", "codex-agent"]), proc(300, 200, 40, &[program, "/Users/me/adapters/adapter.py"])];
        assert_eq!(names(&tree, &thread_of(VendorId::Codex)), Vec::<String>::new(), "{program}");
    }
    // MENDED to the new fact (the commit that made what the engine launched the agent from the first moment): the engine's own child is the adapter
    // under any name it has, so a `pythonista` straight below `cursio acp` is the agent. What only begins with the letters of Python is no Python where
    // the agent is already running: below the adapter it is a program that the agent started, and a row.
    let renamed = vec![proc(200, 100, 18, &["cursio", "acp", "--", "codex-agent"]), proc(300, 200, 40, &["pythonista", "/Users/me/x.py"])];
    assert_eq!(names(&renamed, &thread_of(VendorId::Codex)), Vec::<String>::new(), "what the engine launched is the agent, whatever it is called");
    let other = vec![
        proc(200, 100, 18, &["cursio", "acp", "--", "codex-agent"]),
        proc(300, 200, 40, &["python3", "/Users/me/adapters/adapter.py"]),
        proc(400, 300, 40, &["pythonista", "/Users/me/x.py"]),
    ];
    assert_eq!(names(&other, &thread_of(VendorId::Codex)).len(), 1, "a program that is called something else is a program");
    let mut started = on_a_mac;
    started.push(proc(400, 300, 4, &["bash", "-c", "sleep 40"]));
    assert_eq!(names(&started, &thread_of(VendorId::Codex)), ["sleep 40"]);
}

#[test]
fn a_launcher_and_the_adapter_it_began_are_the_agent_too() {
    let tree = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Claude Code", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"]),
        proc(250, 200, 60, &["node", "/opt/homebrew/bin/npx", "-y", "@agentclientprotocol/claude-agent-acp"]),
        proc(300, 250, 120, &["node", "/Users/me/.npm/_npx/abc/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.npm/_npx/abc/node_modules/@anthropic-ai/claude-agent-sdk/cli.js"]),
    ];
    assert_eq!(names(&tree, &thread_of(VendorId::Claude)), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn the_shell_that_a_launcher_runs_its_package_through_is_the_agent_going_on_and_what_the_agent_ran_after_it_is_a_row() {
    // `npx` runs the package that it fetched through `sh -c`, which a name tells by the package (`claude-agent-acp`) and not as a shell: the engine,
    // `npx`, that shell, the adapter and the agent's own program. The e2e of `fix176` found a launch that was seen half way as `1 running`.
    let mut tree = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Claude Code", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"]),
        proc(250, 200, 60, &["node", "/opt/homebrew/bin/npx", "-y", "@agentclientprotocol/claude-agent-acp"]),
        proc(260, 250, 4, &["sh", "-c", "claude-agent-acp"]),
        proc(300, 260, 120, &["node", "/Users/me/.npm/_npx/abc/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.npm/_npx/abc/node_modules/@anthropic-ai/claude-agent-sdk/cli.js"]),
    ];
    assert_eq!(names(&tree, &thread_of(VendorId::Claude)), Vec::<String>::new(), "the whole launch is the agent");
    // A look that falls half way, at each stage of it: still nothing besides the agent.
    for stages in [3, 4] {
        assert_eq!(names(&tree[..stages], &thread_of(VendorId::Claude)), Vec::<String>::new(), "{stages} processes");
    }
    // After the adapter's interpreter a shell is what the agent ran, and a row.
    tree.push(proc(600, 400, 4, &["bash", "-c", "cargo build"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Claude)), ["cargo build"]);
}

#[cfg(unix)]
#[test]
fn a_wrapper_script_of_the_engine_is_the_agent_before_it_is_its_program_and_after() {
    let engine = || proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-agent"]);
    // The moment before a script that ends in `exec` has become its program, which is the moment of the first look at a new pane.
    let before = vec![engine(), proc(300, 200, 3, &["/bin/sh", "/Users/me/bin/codex-agent"])];
    assert_eq!(names(&before, &thread_of(VendorId::Codex)), Vec::<String>::new());
    // A script that stays and runs the adapter below it.
    let mut stays = vec![engine(), proc(300, 200, 3, &["/bin/sh", "/Users/me/bin/codex-agent"]), proc(400, 300, 40, &[MAC_PYTHON, "/Users/me/adapters/adapter.py"])];
    assert_eq!(names(&stays, &thread_of(VendorId::Codex)), Vec::<String>::new());
    // What the adapter began is a row, as it is for any other agent.
    stays.push(proc(500, 400, 4, &["bash", "-c", "sleep 40"]));
    assert_eq!(names(&stays, &thread_of(VendorId::Codex)), ["sleep 40"]);
    // Where no card knows the agent a wrapper cannot be told from a program, and keeps its row.
    assert_eq!(names(&before, &thread_facts()), ["codex-agent"]);
}

#[test]
fn a_git_beside_a_wrapper_script_is_a_row_and_the_wrapper_is_the_agent() {
    // The oldest child of the engine is what it launched, except for the `git` that it runs for its checkpoints.
    let tree = vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-agent"]),
        proc(210, 200, 5, &["git", "status"]),
        proc(300, 200, 3, &["/bin/sh", "/Users/me/bin/codex-agent"]),
    ];
    assert_eq!(names(&tree, &thread_of(VendorId::Codex)), ["git status"]);
}

#[test]
fn a_git_that_the_engine_ran_is_no_part_of_the_agent_and_the_first_other_child_is() {
    let mut tree = claude_through_its_adapter();
    tree.push(proc(210, 200, 5, &["git", "status"]));
    assert_eq!(names(&tree, &thread_of(VendorId::Claude)), ["git status"]);
}

#[test]
fn an_agent_that_its_card_knows_by_its_process_is_no_row_before_and_after() {
    let codex = vec![proc(200, 100, 18, &["cursio", "acp", "--name", "Codex", "--", "codex-acp"]), proc(300, 200, 60, &["codex-acp"])];
    assert!(names(&codex, &thread_facts()).is_empty());
    assert!(names(&codex, &thread_of(VendorId::Codex)).is_empty());
    let pi = vec![
        proc(200, 100, 18, &["cursio", "acp", "--", "npx", "-y", "pi-acp"]),
        proc(10, 200, 60, &["node", "/opt/homebrew/bin/npx", "-y", "pi-acp"]),
        proc(11, 10, 90, &["node", "/Users/me/.npm/pi-acp/index.js"]),
        proc(12, 11, 200, &["pi"]),
    ];
    assert!(names(&pi, &thread_of(VendorId::Pi)).is_empty());
    // And what such an agent started stays a row: the agent is the end of the chain.
    let mut with_build = codex;
    with_build.push(proc(500, 300, 120, &["cargo", "build"]));
    assert_eq!(names(&with_build, &thread_of(VendorId::Codex)), ["cargo build"]);
}

#[test]
fn a_terminal_keeps_what_it_always_counted() {
    // The agent that a card names is a program of the person's in a Terminal, with its row and its question; what the pane knows of its agent
    // is used in a Thread only.
    let tree = vec![proc(10, 1, 300, &["bun", "/Users/me/x/src/cli.ts"]), proc(11, 10, 20, &["sleep", "9"])];
    let terminal = PaneFacts { agent: Some(VendorId::Omp), ..facts() };
    assert_eq!(names(&tree, &terminal), names(&tree, &facts()));
    assert_eq!(names(&tree, &terminal), ["bun cli.ts"]);
}
