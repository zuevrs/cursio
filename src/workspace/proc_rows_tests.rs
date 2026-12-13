//! What a pane says it runs: the rows of `rows_of` for the trees of processes that panes really have. A table of trees, no window.

use super::proc_rows::{DONE_FOR, PaneFacts, ProcRow, Roster, RowKind, RowState, STOP_WAIT, rows_of};
use crate::project::{ProcStat, command_words, is_agent_machinery, is_cursio_helper};
use crate::vendors::VendorId;
use std::time::{Duration, Instant};

const MB: u64 = 1024 * 1024;

/// A process as `project::proc_stat_of` makes it from its arguments: the name the system gives, the words that started it, and whether
/// it is one of Cursio's own.
pub(super) fn proc(pid: u32, ppid: u32, mb: u64, line: &[&str]) -> ProcStat {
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
        machinery: is_agent_machinery(&args),
    }
}

pub(super) fn facts() -> PaneFacts {
    PaneFacts { cwd: Some("/Users/me/app".to_string()), home: Some("/Users/me".to_string()), thread: false, agent: None }
}

/// The facts of a pane that shows a Thread.
pub(super) fn thread_facts() -> PaneFacts {
    PaneFacts { thread: true, ..facts() }
}

fn names(rows: &[ProcRow]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

/// The shell of a Thread's pane runs `cursio acp`, which runs the agent, which runs `cursio mcp` for its tools; the shell itself is the pane's
/// own program and is not in a sample. Beside them a server that the person started.
pub(super) fn thread_with_a_server() -> Vec<ProcStat> {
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

/// What a Thread shows of its pane's programs is decided in one place, `rows_of`, so the card, the word in the head and the card of the tab
/// agree: the agent that `cursio acp` speaks for is the pane itself and has no row, and what it started has one each. The same trees on a
/// Terminal screen keep the agent's row.
#[test]
fn a_threads_own_agent_is_no_row_and_what_it_started_is() {
    let engine = || {
        vec![
            proc(200, 100, 18, &["cursio", "acp", "--name", "omp", "--", "omp"]),
            proc(300, 200, 342, &["omp"]),
            proc(400, 300, 15, &["cursio", "mcp"]),
        ]
    };
    let with = |more: Vec<ProcStat>| -> Vec<ProcStat> {
        let mut tree = engine();
        tree.extend(more);
        tree
    };
    let build = proc(500, 300, 120, &["cargo", "build"]);
    let server = proc(201, 100, 40, &["node", "server.js"]);
    let other_agent = proc(600, 300, 200, &["claude"]);
    // An agent that is started through `npx` is one row with the launcher, and the Thread's own just the same.
    let through_npx = vec![
        proc(200, 100, 18, &["cursio", "acp", "--", "npx", "-y", "pi-acp"]),
        proc(10, 200, 60, &["node", "/opt/homebrew/bin/npx", "-y", "pi-acp"]),
        proc(11, 10, 90, &["node", "/Users/me/.npm/pi-acp/index.js"]),
        proc(12, 11, 200, &["pi"]),
    ];
    // An adapter of one's own is no known agent: it cannot be told from a program, so it keeps its row.
    let own_adapter = vec![proc(200, 100, 18, &["cursio", "acp", "--", "myagent"]), proc(300, 200, 50, &["myagent"])];
    // An agent in a pane that shows a Thread with no `cursio acp` above it is not the Thread's engine: it is a program like another.
    let no_acp = vec![proc(300, 100, 342, &["omp"]), proc(400, 300, 15, &["cursio", "hooks"])];
    // (what is said of the tree, the tree, a Thread's pane or a Terminal's, the rows that are listed)
    let table: Vec<(&str, Vec<ProcStat>, bool, Vec<&str>)> = vec![
        ("a quiet Thread", engine(), true, vec![]),
        ("the same pane on its Terminal screen", engine(), false, vec!["omp"]),
        ("a Thread whose agent runs a build", with(vec![build.clone()]), true, vec!["cargo build"]),
        ("the same on the Terminal screen", with(vec![build.clone()]), false, vec!["omp", "cargo build"]),
        ("a Thread with a server beside its agent", with(vec![server.clone()]), true, vec!["node server.js"]),
        ("a Thread whose agent started another agent and a build", with(vec![build.clone(), other_agent.clone()]), true, vec!["Claude", "cargo build"]),
        ("an agent that was started through npx", through_npx, true, vec![]),
        ("an adapter that is no known agent", own_adapter, true, vec!["myagent"]),
        ("an agent in a Thread's pane with no `cursio acp` above it", no_acp, true, vec!["omp"]),
        ("nothing at all", vec![], true, vec![]),
    ];
    for (what, tree, thread, listed) in table {
        let facts = PaneFacts { thread, ..facts() };
        let rows = rows_of(&tree, &facts);
        assert_eq!(names(&rows), listed, "{what} (a {})", if thread { "Thread" } else { "Terminal" });
        if thread {
            assert!(rows.iter().all(|row| !row.members.contains(&200)), "{what}: Stop in this card never reaches the Thread's own helper");
        }
    }
    // What stays is stopped as it was: the build's row is the build.
    let rows = rows_of(&with(vec![build.clone()]), &thread_facts());
    assert_eq!((rows[0].pid, &rows[0].members[..]), (500, &[500][..]));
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

#[cfg(unix)]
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

#[cfg(unix)]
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
fn the_agents_come_first_and_the_programs_in_the_order_they_were_started() {
    let tree = [proc(10, 1, 5, &["tail", "-f", "log"]), proc(11, 1, 5, &["omp"]), proc(12, 1, 5, &["cargo", "test"])];
    assert_eq!(names(&rows_of(&tree, &facts())), ["omp", "tail", "cargo test"]);
    // The system lists the children of a program in no order that stays: the rows do not change places when it says them the other way
    // round, or a person who aimed at one row would press another.
    let reversed: Vec<ProcStat> = tree.iter().rev().cloned().collect();
    assert_eq!(names(&rows_of(&reversed, &facts())), ["omp", "tail", "cargo test"]);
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

// ---- what a person sees happen: `Roster` ----

/// A server and a build under the shell of a pane.
fn server_and_build() -> Vec<ProcRow> {
    rows_of(&[proc(201, 100, 40, &["node", "server.js"]), proc(202, 100, 120, &["cargo", "build", "--release"])], &facts())
}

fn server_only() -> Vec<ProcRow> {
    rows_of(&[proc(201, 100, 40, &["node", "server.js"])], &facts())
}

fn states(rows: &[ProcRow]) -> Vec<(u32, RowState)> {
    rows.iter().map(|row| (row.pid, row.state)).collect()
}

#[test]
fn a_program_that_ends_by_itself_says_done_for_a_few_seconds_and_then_goes() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    assert_eq!(states(&roster.settle(server_and_build(), t0)), [(201, RowState::Running), (202, RowState::Running)]);
    // The build ends. It is still in the list, saying so.
    let shown = roster.settle(server_only(), t0 + Duration::from_secs(1));
    assert_eq!(states(&shown), [(201, RowState::Running), (202, RowState::Done)]);
    assert_eq!(names(&shown), ["node server.js", "cargo build"]);
    assert!(shown[0].runs() && !shown[1].runs(), "a row that says Done is not running");
    // A moment before the time is up it is there, and at it, it is gone.
    let just_before = t0 + Duration::from_secs(1) + DONE_FOR - Duration::from_millis(1);
    assert_eq!(roster.settle(server_only(), just_before).len(), 2);
    assert_eq!(states(&roster.settle(server_only(), t0 + Duration::from_secs(1) + DONE_FOR)), [(201, RowState::Running)]);
}

#[test]
fn a_row_that_says_done_asks_the_window_to_draw_again_when_it_is_to_go() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    roster.settle(server_and_build(), t0);
    assert_eq!(roster.wake_in(t0), None, "nothing is about to change while all of it runs");
    roster.settle(server_only(), t0);
    let after = roster.wake_in(t0).expect("the Done row is to go");
    assert!(after >= DONE_FOR && after < DONE_FOR + Duration::from_secs(1), "{after:?}");
    assert_eq!(roster.wake_in(t0 + Duration::from_secs(1)), None, "it was asked already");
}

#[test]
fn a_program_that_was_told_to_stop_says_stopping_and_is_not_said_done_when_it_goes() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    roster.settle(server_and_build(), t0);
    roster.told_to_stop(202, t0);
    let shown = roster.settle(server_and_build(), t0 + Duration::from_secs(1));
    assert_eq!(states(&shown), [(201, RowState::Running), (202, RowState::Stopping)]);
    // It goes as it was asked: nothing is said of it, and nothing of it is kept.
    assert_eq!(states(&roster.settle(server_only(), t0 + Duration::from_secs(2))), [(201, RowState::Running)]);
    assert_eq!(roster.told_at(202), None);
    assert_eq!(states(&roster.settle(server_and_build(), t0 + Duration::from_secs(3))), [(201, RowState::Running), (202, RowState::Running)]);
}

#[test]
fn a_program_that_is_still_there_three_seconds_after_it_was_told_to_stop_says_so() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    roster.settle(server_and_build(), t0);
    roster.told_to_stop(202, t0);
    let almost = roster.settle(server_and_build(), t0 + STOP_WAIT - Duration::from_millis(1));
    assert_eq!(almost[1].state, RowState::Stopping);
    let late = roster.settle(server_and_build(), t0 + STOP_WAIT);
    assert_eq!(states(&late), [(201, RowState::Running), (202, RowState::DidNotStop)]);
    // Stop anyway tells it again, and the wait begins anew.
    roster.told_to_stop(202, t0 + STOP_WAIT);
    assert_eq!(roster.settle(server_and_build(), t0 + STOP_WAIT + Duration::from_secs(1))[1].state, RowState::Stopping);
    assert_eq!(roster.settle(server_and_build(), t0 + STOP_WAIT + STOP_WAIT)[1].state, RowState::DidNotStop);
}

#[test]
fn a_stop_that_the_system_refused_is_said_on_the_row_with_its_reason_until_it_is_told_again_or_the_program_is_gone() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    roster.settle(server_and_build(), t0);
    roster.refused_to_stop(202, "Operation not permitted".to_string());
    // The row did not stop at once and not after three seconds: the system said no, and the row says so while the program is there.
    let shown = roster.settle(server_and_build(), t0 + Duration::from_millis(10));
    assert_eq!(states(&shown), [(201, RowState::Running), (202, RowState::DidNotStop)]);
    assert_eq!(roster.refusal_of(202), Some("Operation not permitted"));
    assert_eq!(roster.refusal_of(201), None, "the other row has nothing to say");
    // Told again, it is stopping as any row is, and the old reason is not kept.
    roster.told_to_stop(202, t0 + Duration::from_secs(1));
    assert_eq!(roster.refusal_of(202), None);
    assert_eq!(roster.settle(server_and_build(), t0 + Duration::from_secs(1))[1].state, RowState::Stopping);
    // A refusal is forgotten with the program: a number that comes round again is not under the old reason.
    roster.refused_to_stop(202, "Operation not permitted".to_string());
    roster.settle(server_only(), t0 + Duration::from_secs(2));
    assert_eq!(roster.refusal_of(202), None);
    assert_eq!(states(&roster.settle(server_and_build(), t0 + Duration::from_secs(3))), [(201, RowState::Running), (202, RowState::Running)]);
}

#[test]
fn the_roster_remembers_what_a_row_stood_for_so_that_stop_reaches_all_of_it() {
    let mut roster = Roster::default();
    roster.settle(rows_of(&thread_with_a_server(), &facts()), Instant::now());
    assert_eq!(roster.members_of(300), Some(vec![300, 200, 400]));
    assert_eq!(roster.members_of(201), Some(vec![201]));
    assert_eq!(roster.members_of(999), None);
}

#[test]
fn not_more_than_a_few_ended_programs_are_kept_in_the_list() {
    let t0 = Instant::now();
    let mut roster = Roster::default();
    let many: Vec<ProcStat> = (0..8).map(|n| proc(500 + n, 100, 10, &["sleep", "600"])).collect();
    roster.settle(rows_of(&many, &facts()), t0);
    let shown = roster.settle(Vec::new(), t0 + Duration::from_secs(1));
    assert_eq!(shown.len(), 4, "{shown:?}");
    assert!(shown.iter().all(|row| row.state == RowState::Done));
}

#[test]
fn a_row_says_how_it_stands_in_the_same_words_everywhere() {
    // MENDED to the new fact (build157, item 9): ONE set of stop words for the card of a pane and the list of a Thread (`running_card` pins the same two). MENDED again: a
    // Stop that takes time says `Stopping\u{2026}`, the word of the turn's own Stop, and no longer `Asked to stop`.
    assert_eq!(
        [RowState::Running, RowState::Done, RowState::Stopping, RowState::DidNotStop].map(RowState::words),
        ["Running", "Done", "Stopping\u{2026}", "Still running"]
    );
}

/// A folder of Windows that is longer than a row keeps (`FOLDER_LONGEST`), with a name that fits.
const DEEP_FOLDER: &str = r"C:\work\projects\some\very\deeply\nested\place\worktree-name";

/// A folder that a row says is cut between its folders where it is a path of Windows, with the name that it ends in whole; a Unix cuts it as a word is cut.
fn is_cut_with_its_name_whole(folder: Option<&str>) -> bool {
    let folder = folder.expect("a folder");
    folder.chars().count() < DEEP_FOLDER.chars().count() && (!cfg!(windows) || folder.ends_with("\\\u{2026}\\worktree-name"))
}

#[test]
fn the_folder_of_a_row_of_the_window_sample_is_cut_with_the_name_it_ends_in_whole() {
    let mut served = proc(201, 100, 40, &["node", "server.js"]);
    served.cwd = Some(DEEP_FOLDER.to_string());
    let rows = rows_of(&[served], &facts());
    assert_eq!(names(&rows), ["node server.js"]);
    assert!(is_cut_with_its_name_whole(rows[0].folder.as_deref()), "{:?}", rows[0].folder);
}

#[test]
fn the_folder_of_a_program_that_a_thread_left_running_is_cut_with_the_name_it_ends_in_whole() {
    let left = crate::running::Left {
        pid: 201,
        name: "node server.js".to_string(),
        folder: Some(DEEP_FOLDER.to_string()),
        since: 0,
        tail: Vec::new(),
        stop: crate::running::StopState::Running,
    };
    let row = ProcRow::of_left(&left, Some("/Users/me"));
    assert!(is_cut_with_its_name_whole(row.folder.as_deref()), "{:?}", row.folder);
}
