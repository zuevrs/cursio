//! Which programs of a Thread are the agent's own machinery by the names that omp gave its servers (b2652): the lists as the engine told them, the servers as omp said
//! them, and what the log hands to the window, as data. Nothing runs and no agent is asked: the lists and the facts are made up.

use super::*;
use crate::running::{Left, StopState};

fn left(pid: i32, since: u64, name: &str) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

fn pids(rows: &[Left]) -> Vec<i32> {
    rows.iter().map(|row| row.pid).collect()
}

/// What omp says when its servers mount their tools, as the window hears it: the tools of one server or more.
fn mounted(log: &mut ChatLog, tools: &[&str]) {
    log.hear_servers(&tools.iter().map(|tool| tool.to_string()).collect::<Vec<_>>());
}

/// The tools of omp's `node_repl`, as its device lists them: the server's name is all that the first tool shares with the second.
const NODE_REPL: [&str; 2] = ["mcp__node_repl_js", "mcp__node_repl_js_reset"];

#[test]
fn a_program_that_a_command_left_and_that_is_a_server_omp_mounted_is_the_agents_own() {
    let mut log = ChatLog::default();
    log.apply(Event::Running { items: vec![left(1, 10, "npm run dev"), left(2, 5, "node_repl")] });
    assert_eq!((pids(&log.running), pids(&log.own_running)), (vec![1, 2], vec![]), "no server was said yet: both are what the command left");
    mounted(&mut log, &NODE_REPL);
    assert_eq!(pids(&log.running), [1], "the runner is no program that a command left");
    assert_eq!(pids(&log.own_running), [2], "it is the agent's machinery, as its own name says");
}

#[test]
fn the_servers_said_before_the_programs_come_to_the_same_and_so_does_the_other_way_round() {
    let mut said_first = ChatLog::default();
    mounted(&mut said_first, &NODE_REPL);
    said_first.apply(Event::Running { items: vec![left(2, 5, "node_repl"), left(1, 10, "npm run dev")] });
    let mut said_after = ChatLog::default();
    said_after.apply(Event::Running { items: vec![left(2, 5, "node_repl"), left(1, 10, "npm run dev")] });
    mounted(&mut said_after, &NODE_REPL);
    for log in [&said_first, &said_after] {
        assert_eq!((pids(&log.running), pids(&log.own_running)), (vec![1], vec![2]));
    }
}

#[test]
fn what_the_engine_told_as_the_agents_own_and_what_the_names_moved_are_one_list_of_each_program_once() {
    let mut log = ChatLog::default();
    mounted(&mut log, &["mcp__hindsight_capture_initiative", "mcp__hindsight_diagnose"]);
    log.apply(Event::OwnRunning { items: vec![left(3, 1, "context7-mcp")] });
    log.apply(Event::Running { items: vec![left(2, 5, "hindsight"), left(1, 10, "npm run dev")] });
    assert_eq!(pids(&log.own_running), [3, 2], "what was told as the agent's own, and the program that its name gave to it");
    // The engine puts a program in one list; one that comes in both is still one row of the window (`running::listed`), and the log does not make two of it.
    log.apply(Event::OwnRunning { items: vec![left(2, 5, "hindsight")] });
    assert_eq!(pids(&log.own_running), [2]);
    assert_eq!(pids(&log.running), [1]);
}

#[test]
fn a_program_is_a_server_by_the_whole_of_its_first_word_and_by_no_part_of_it() {
    let mut log = ChatLog::default();
    mounted(&mut log, &NODE_REPL);
    mounted(&mut log, &["mcp__context7_query_docs", "mcp__context7_resolve_library_id"]);
    let programs = [
        (1, "node_repl"),
        (2, "node_repl --stdio"),
        (3, "Node_REPL"),
        (4, "node-repl"),
        (5, "node_repl_helper"),
        (6, "my node_repl"),
        (7, "node"),
        (8, "context7-mcp"),
        (9, "context7"),
        (10, ""),
    ];
    log.apply(Event::Running { items: programs.iter().map(|(pid, name)| left(*pid, 100 + *pid as u64, name)).collect() });
    assert_eq!(pids(&log.own_running), [1, 2, 3, 4, 9], "the name as the server's own, in any case and with either dash");
    assert_eq!(pids(&log.running), [5, 6, 7, 8, 10], "a name that only holds a server's, or begins with it, is some other program's");
}

#[test]
fn an_agent_that_tells_no_names_moves_nothing_and_a_new_thread_has_forgotten_them() {
    let mut log = ChatLog::default();
    log.apply(Event::Running { items: vec![left(1, 10, "npm run dev"), left(2, 5, "node_repl")] });
    assert_eq!(pids(&log.running), [1, 2], "the other agents tell no server, so a program of that name is what a command left");
    mounted(&mut log, &NODE_REPL);
    assert_eq!(pids(&log.running), [1]);
    log.apply(Event::Reset);
    assert!(log.running.is_empty() && log.own_running.is_empty(), "a Thread that is begun again has no lists");
    log.apply(Event::Running { items: vec![left(2, 5, "node_repl")] });
    assert_eq!(pids(&log.running), [2], "and does not remember the servers of the one before: omp says them again at the start of a session");
}

#[test]
fn a_fact_that_comes_again_and_a_list_that_comes_again_change_nothing() {
    let mut log = ChatLog::default();
    log.apply(Event::Running { items: vec![left(1, 10, "npm run dev"), left(2, 5, "node_repl")] });
    mounted(&mut log, &NODE_REPL);
    let (running, own) = (log.running.clone(), log.own_running.clone());
    mounted(&mut log, &NODE_REPL);
    log.apply(Event::Running { items: vec![left(1, 10, "npm run dev"), left(2, 5, "node_repl")] });
    assert_eq!((log.running.clone(), log.own_running.clone()), (running, own));
}

#[test]
fn words_that_are_no_tools_of_a_server_name_no_server() {
    let mut log = ChatLog::default();
    log.apply(Event::Running { items: vec![left(1, 10, "npm"), left(2, 5, "mcp")] });
    mounted(&mut log, &[]);
    mounted(&mut log, &["mcp__"]);
    assert!(log.own_running.is_empty(), "{:?}", log.own_running);
}
