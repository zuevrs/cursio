//! What a pane says it runs: the rows of `rows_of` for the trees of processes that panes really have. A table of trees, no window.

use super::proc_rows::{PaneFacts, ProcRow, RowKind, RowState, rows_of};
use crate::project::{ProcStat, command_words, is_cursio_helper};
use crate::vendors::VendorId;

const MB: u64 = 1024 * 1024;

/// A process as `project::proc_stat_of` makes it from its arguments: the name the system gives, the words that started it, and whether
/// it is one of Cursio's own.
fn proc(pid: u32, ppid: u32, mb: u64, line: &[&str]) -> ProcStat {
    let args: Vec<String> = line.iter().map(|word| (*word).to_string()).collect();
    let fallback = line[0].rsplit('/').next().unwrap_or(line[0]).to_string();
    ProcStat {
        pid,
        ppid,
        name: crate::procinfo::friendly_name(&args, &fallback),
        rss_bytes: mb * MB,
        cpu_ms: 0,
        command: command_words(&args, &fallback),
        cwd: Some("/Users/me/app".to_string()),
        own: is_cursio_helper(&args),
    }
}

fn facts() -> PaneFacts {
    PaneFacts { cwd: Some("/Users/me/app".to_string()), home: Some("/Users/me".to_string()) }
}

fn names(rows: &[ProcRow]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

/// The shell of a Thread's pane runs `cursio acp`, which runs the agent, which runs `cursio mcp` for its tools; the shell itself is the pane's
/// own program and is not in a sample. Beside them a server that the person started.
fn thread_with_a_server() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "omp", "--", "omp"]),
        proc(201, 100, 40, &["node", "server.js"]),
        proc(300, 200, 342, &["omp"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

#[test]
fn our_own_helper_programs_are_not_rows() {
    let rows = rows_of(&thread_with_a_server(), &facts());
    assert_eq!(names(&rows), ["omp", "node server.js"]);
    assert!(rows.iter().all(|row| !row.name.contains("cursio")), "{rows:?}");
}

#[test]
fn the_helpers_memory_is_the_agents() {
    let rows = rows_of(&thread_with_a_server(), &facts());
    // 342 of the agent, 18 of `cursio acp` that speaks for it and 15 of `cursio mcp` that gives it its tools.
    assert_eq!(rows[0].memory, (342 + 18 + 15) * MB);
    assert!(rows[0].helper, "the row says that a helper's memory is in it (its tooltip does)");
    assert_eq!(rows[0].members, [300, 200, 400], "Stop ends the agent and what belongs to it, the agent first");
    // What the agent does not have a helper in is its own.
    assert_eq!(rows[1].memory, 40 * MB);
    assert!(!rows[1].helper);
}

#[test]
fn an_agent_is_one_row_under_its_own_name_and_a_program_under_the_words_that_started_it() {
    let rows = rows_of(&thread_with_a_server(), &facts());
    assert_eq!(rows[0].kind, RowKind::Agent(VendorId::Omp));
    assert_eq!(rows[0].pid, 300);
    assert_eq!((rows[1].kind, rows[1].pid), (RowKind::Program, 201));
    assert!(rows.iter().all(|row| row.state == RowState::Running && row.runs()));
    // A vendor is known by its short name, and not by the file that runs.
    let claude = rows_of(&[proc(5, 1, 100, &["node", "/Users/me/.local/bin/claude"])], &facts());
    assert_eq!(names(&claude), ["Claude"]);
}

#[test]
fn a_pane_that_runs_nothing_has_no_rows() {
    assert!(rows_of(&[], &facts()).is_empty());
}

#[test]
fn a_helper_with_no_agent_is_dropped() {
    let alone = [proc(10, 1, 15, &["cursio", "mcp"])];
    assert!(rows_of(&alone, &facts()).is_empty());
    // And a helper is no reason for a program that stands beside it to go: it is the pane's own program and has a row of its own.
    let beside = [proc(10, 1, 15, &["cursio", "mcp"]), proc(11, 1, 9, &["cargo", "build", "--release"])];
    assert_eq!(names(&rows_of(&beside, &facts())), ["cargo build"]);
}

#[test]
fn what_a_program_started_belongs_to_its_row() {
    // `npm run dev`: npm, the shell it ran, and the server under that, are one program.
    let tree = [
        proc(10, 1, 70, &["node", "/opt/homebrew/bin/npm", "run", "dev"]),
        proc(11, 10, 3, &["sh", "-c", "vite"]),
        proc(12, 11, 210, &["node", "./node_modules/.bin/vite"]),
        proc(20, 1, 55, &["cargo", "build"]),
    ];
    let rows = rows_of(&tree, &facts());
    assert_eq!(names(&rows), ["npm run dev", "cargo build"]);
    assert_eq!(rows[0].memory, (70 + 3 + 210) * MB, "what the program holds is all of it");
    assert_eq!(rows[0].members, [10, 11, 12]);
    assert_eq!(rows[0].pid, 10);
    assert!(!rows[0].helper, "no helper of Cursio's is in a program's row");
}

#[test]
fn what_an_agent_started_is_a_row_of_its_own() {
    // An agent that started a server: the person wants to see it and to stop it, and the agent's stop would not end it.
    let tree = [proc(10, 1, 300, &["omp"]), proc(11, 10, 120, &["node", "/Users/me/app/server.js"]), proc(12, 11, 20, &["sh", "-c", "tail -f log"])];
    let rows = rows_of(&tree, &facts());
    assert_eq!(names(&rows), ["omp", "node server.js"]);
    assert_eq!(rows[0].memory, 300 * MB);
    assert_eq!(rows[1].memory, (120 + 20) * MB);
    assert_eq!(rows[0].members, [10]);
}

#[test]
fn a_program_that_only_started_an_agent_is_part_of_the_agents_row() {
    // A Thread of an agent that is started through `npx`: the launcher and the agent are what the person calls one thing.
    let tree = [
        proc(10, 1, 60, &["node", "/opt/homebrew/bin/npx", "-y", "pi-acp"]),
        proc(11, 10, 90, &["node", "/Users/me/.npm/pi-acp/index.js"]),
        proc(12, 11, 200, &["pi"]),
    ];
    let rows = rows_of(&tree, &facts());
    assert_eq!(names(&rows), ["pi"]);
    assert_eq!(rows[0].pid, 12);
    assert_eq!(rows[0].members, [12, 10, 11]);
    assert_eq!(rows[0].memory, (60 + 90 + 200) * MB);
}

#[test]
fn the_same_agent_twice_in_a_chain_is_one_row() {
    // An adapter that runs the agent's own program: the one agent.
    let tree = [proc(10, 1, 80, &["claude-agent-acp"]), proc(11, 10, 400, &["claude"]), proc(12, 11, 15, &["cursio", "mcp"])];
    let rows = rows_of(&tree, &facts());
    assert_eq!(names(&rows), ["Claude"]);
    assert_eq!(rows[0].memory, (80 + 400 + 15) * MB);
    // Two agents of two vendors side by side are two rows, the one that was started first first.
    let two = [proc(20, 1, 300, &["codex"]), proc(21, 1, 340, &["omp"])];
    assert_eq!(names(&rows_of(&two, &facts())), ["Codex", "omp"]);
}

#[test]
fn the_agents_come_first_and_each_kind_stays_in_the_order_of_the_sample() {
    let tree = [proc(10, 1, 5, &["tail", "-f", "log"]), proc(11, 1, 5, &["omp"]), proc(12, 1, 5, &["cargo", "test"])];
    assert_eq!(names(&rows_of(&tree, &facts())), ["omp", "tail", "cargo test"]);
}

#[test]
fn a_row_says_where_it_works_from_home_and_a_program_that_did_not_say_is_where_the_pane_is() {
    let mut tree = [proc(10, 1, 5, &["omp"]), proc(11, 1, 5, &["sleep", "600"]), proc(12, 1, 5, &["make"])];
    tree[0].cwd = Some("/Users/me".to_string());
    tree[1].cwd = Some("/tmp/build".to_string());
    tree[2].cwd = None;
    let rows = rows_of(&tree, &facts());
    assert_eq!(rows.iter().map(|row| row.folder.as_deref()).collect::<Vec<_>>(), [Some("~"), Some("/tmp/build"), Some("~/app")]);
    // And with nothing known of either there is no folder line.
    let bare = rows_of(&tree[2..], &PaneFacts::default());
    assert_eq!(bare[0].folder, None);
}

#[test]
fn a_ring_of_parents_does_not_hang_the_list() {
    // Not a tree that a system gives, but a sample is read from a machine that moves: it must still end, and still say the agent.
    let ring = [proc(10, 11, 5, &["omp"]), proc(11, 10, 5, &["sleep", "9"])];
    let rows = rows_of(&ring, &facts());
    assert_eq!(names(&rows).first(), Some(&"omp"));
}
