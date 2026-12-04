//! The hold of the door (build90 q1). A client gives up a call that waits too long (dsh at 60 s: `toolCallTimeoutMs`, which `session/new` cannot
//! change, and what the model is told is an error), so a call that is still going when the door's hold ends ends there with a RESULT: the
//! question tool's own (`ask::PENDING`, with its question kept: `acp/tests/tool_hold.rs`) and, for a command that is run for a tool, the words
//! of `mcp::hold`. Here: the hold itself (one number, read in one place), what a command that is stopped by it says by the kind of the tool, which
//! tools can outlive it, that a call under it is as it was, and that the door tells the question tool how long it may wait.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::kit::{door_within, rpc, text_of};
use crate::mcp::ask::{self, Asker, Question, Said};
use crate::mcp::Cancel;
use crate::mcp_http::door::{HOLD, hold_from};
use crate::mcp_http::{Limits, Wish};

/// A hold that a test can wait for.
const SHORT: Duration = Duration::from_millis(300);

fn short() -> Limits {
    Limits { hold: SHORT, ..Limits::default() }
}

fn wish(args: &[&str], asker: Option<Arc<dyn Asker>>) -> Wish {
    Wish { args: args.iter().map(|word| word.to_string()).collect(), pane: None, asker }
}

/// A call of a tool, answered: what the result says, and whether it says an error.
fn called(door: &crate::mcp_http::Door, tool: &str, arguments: Value) -> (bool, String) {
    let answer = rpc(door, "tools/call", json!({"name": tool, "arguments": arguments}));
    (answer["result"]["isError"].as_bool().unwrap_or(true), text_of(&answer))
}

#[test]
fn the_hold_is_fifty_seconds_ten_under_the_sixty_that_dsh_gives_a_call() {
    assert_eq!(HOLD, Duration::from_secs(50));
    assert_eq!(Limits::default().hold, HOLD, "no variable is set in a test");
}

#[test]
fn what_the_variable_asks_for_is_kept_between_fifty_milliseconds_and_the_hold_and_words_that_are_no_number_are_the_hold() {
    assert_eq!(hold_from(None), HOLD);
    assert_eq!(hold_from(Some("2000")), Duration::from_secs(2));
    assert_eq!(hold_from(Some(" 750 ")), Duration::from_millis(750));
    assert_eq!(hold_from(Some("1")), Duration::from_millis(50), "a hold under 50 ms would end a call before it began");
    assert_eq!(hold_from(Some("0")), Duration::from_millis(50));
    assert_eq!(hold_from(Some("999999")), HOLD, "a hold over the hold would bring back the call that the client cuts");
    for words in ["", "soon", "-5", "2.5", "50 s"] {
        assert_eq!(hold_from(Some(words)), HOLD, "{words:?}");
    }
}

/// Every `.rs` file under `src/`, as `(path, text)`.
fn sources() -> Vec<(std::path::PathBuf, String)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<(std::path::PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).expect("a folder of the code").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push((path.clone(), std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    let mut found = Vec::new();
    walk(&crate::testkit::tree::root().join("src"), &mut found);
    found
}

#[test]
fn one_function_reads_the_variable_that_lowers_the_hold_and_nothing_else_does() {
    // The name is put together here so that this file is not a place that reads it.
    let read = concat!("env::var(\"CURSIO_DOOR", "_HOLD_MS\")");
    let readers: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains(read))
        .map(|(path, _)| path.strip_prefix(crate::testkit::tree::root()).unwrap().display().to_string().replace('\\', "/"))
        .collect();
    assert_eq!(readers, ["src/mcp_http/door.rs"], "the one reader of the variable, as `server_light::light_after` is of its own");
}

#[test]
fn a_command_that_is_still_going_at_the_hold_is_stopped_there_and_ends_with_a_result_that_says_call_again() {
    let Some((door, runner)) = door_within(wish(&["--panes"], None), short()) else { return };
    runner.runs_to_its_limit();
    let began = Instant::now();
    let (failed, said) = called(&door, "pane_wait", json!({"pane": "3", "timeout": 100}));
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(115)), "the call ran to the 115 seconds of its own limit: {:?}", began.elapsed());
    // A result and not an error: nothing went wrong, and the client's own time did not run out.
    assert!(!failed, "{said}");
    assert!(said.starts_with("pane_wait is still running after a moment"), "{said}");
    assert!(said.contains("call pane_wait again with the same arguments to go on"), "{said}");
    assert!(said.contains("What it had printed so far:\nstarted pane 3"), "{said}");
    // The runner was told to stop at the hold, and not at the end of the wait.
    assert_eq!(runner.calls()[0].limit, SHORT);
    assert_eq!(runner.calls()[0].argv.first().map(String::as_str), Some("wait"));
}

#[test]
fn a_tool_that_starts_work_says_that_the_work_goes_on_and_not_to_call_it_again() {
    let Some((door, runner)) = door_within(wish(&["--panes"], None), short()) else { return };
    runner.runs_to_its_limit();
    let (failed, said) = called(&door, "agent_start", json!({"command": "codex", "prompt": "go", "wait": true, "timeout": 100}));
    assert!(!failed, "{said}");
    assert!(said.starts_with("agent_start started its work and it is still going after a moment"), "{said}");
    assert!(said.contains("Do not call agent_start again: that would start the work a second time"), "{said}");
    assert!(said.contains("pane_list") && said.contains("pane_wait"), "where to look and what to wait with: {said}");
    assert!(!said.contains("call agent_start again with the same arguments"), "{said}");
}

#[test]
fn a_tool_that_does_something_else_says_that_what_it_did_is_not_known_and_that_the_state_is_to_be_looked_at() {
    let Some((door, runner)) = door_within(wish(&["--panes"], None), short()) else { return };
    runner.runs_to_its_limit();
    let (failed, said) = called(&door, "agent_stop", json!({"pane": "3", "timeout": 100}));
    assert!(!failed, "{said}");
    assert!(said.starts_with("agent_stop was still running after a moment"), "{said}");
    assert!(said.contains("What it did before it was stopped is not known"), "{said}");
    assert!(said.contains("look at the state first"), "{said}");
}

#[test]
fn a_command_that_ends_by_itself_before_the_hold_is_as_it_was_with_its_limit_untouched() {
    let Some((door, runner)) = door_within(wish(&["--panes"], None), Limits { hold: Duration::from_secs(40), ..Limits::default() }) else { return };
    let (failed, said) = called(&door, "pane_list", json!({}));
    assert_eq!((failed, said.as_str()), (false, "ran"));
    assert_eq!(runner.calls()[0].limit, Duration::from_secs(30), "a command under the hold is stopped when it always was");
    // And one over it is stopped at the hold, not before, whatever it said it may take.
    let (_, _) = called(&door, "pane_wait", json!({"pane": "3", "timeout": 100}));
    assert_eq!(runner.calls()[1].limit, Duration::from_secs(40));
}

#[test]
fn a_call_that_the_client_takes_back_before_the_hold_is_taken_back_and_not_given_a_result() {
    let Some((door, runner)) = door_within(wish(&["--panes"], None), Limits { hold: Duration::from_secs(40), ..Limits::default() }) else { return };
    runner.runs_to_its_limit();
    let url = door.address();
    let call = std::thread::spawn({
        let message = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "pane_wait", "arguments": {"pane": "3", "timeout": 100}}});
        let (door_address, headers) = (url, super::kit::usual(&door));
        move || {
            let mut stream = std::net::TcpStream::connect(door_address).unwrap();
            std::io::Write::write_all(&mut stream, &super::kit::request("POST", "/mcp", &headers, &message.to_string())).unwrap();
            super::kit::read_answer(&mut stream)
        }
    });
    super::kit::wait_for("the runner to have the call", || !runner.calls().is_empty());
    let said = super::kit::post(&door, &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 9}}));
    assert_eq!(said.status, 202);
    super::kit::wait_for("the call to be taken back", || runner.taken_back.load(Ordering::SeqCst));
    assert_eq!(call.join().unwrap().status, 202, "a call that the client cancelled has no answer to give");
}

/// An asker that is shown the hold it is given, and ends the call as a call at its hold does.
#[derive(Debug, Default)]
struct Records {
    holds: Mutex<Vec<Option<Duration>>>,
}

impl Asker for Records {
    fn ask(&self, _: &[Question], _: &Cancel, hold: Option<Duration>) -> Result<Said, String> {
        self.holds.lock().unwrap().push(hold);
        Ok(Said::Pending)
    }
}

#[test]
fn the_door_tells_the_question_tool_how_long_it_may_wait_and_a_pending_call_is_a_result_with_the_words_of_the_task() {
    let records = Arc::new(Records::default());
    let asker: Arc<dyn Asker> = records.clone();
    let Some((door, _)) = door_within(wish(&["--panes"], Some(asker)), short()) else { return };
    let colour = json!({"questions": [{"id": "colour", "question": "Which?", "options": [{"label": "Green"}, {"label": "Red"}]}]});
    let (failed, said) = called(&door, "ask_user_question", colour);
    assert!(!failed, "{said}");
    assert_eq!(said, ask::PENDING);
    assert_eq!(*records.holds.lock().unwrap(), [Some(SHORT)], "the hold of the door is the hold of the call");
}

/// A value that a tool of the door accepts for an argument that it needs, by the name of the argument and what its schema says.
fn example_of(name: &str, spec: &Value) -> Value {
    if let Some(first) = spec["enum"].as_array().and_then(|options| options.first()) {
        return first.clone();
    }
    match (name, spec["type"].as_str()) {
        ("pane", _) => json!("3"),
        // MENDED to the new fact: `agent_start` takes `tab` as a switch (the person asked for the agent as a tab); every other tool names a tab by its number.
        ("tab", _) if spec["type"].as_str() != Some("boolean") => json!("1"),
        ("window" | "x" | "y", _) => json!(1),
        ("url", _) => json!("https://example.com/"),
        ("command", _) => json!("codex"),
        (_, Some("number" | "integer")) => json!(1),
        (_, Some("boolean")) => json!(true),
        (_, Some("array")) => json!(["x"]),
        _ => json!("x"),
    }
}

/// The arguments with which each tool plans the longest wait it has: its required ones, a long `timeout`, and `wait`.
fn long_arguments(tool: &Value) -> Value {
    let name = tool["name"].as_str().unwrap();
    let properties = tool["inputSchema"]["properties"].as_object().cloned().unwrap_or_default();
    let mut given = serde_json::Map::new();
    for required in tool["inputSchema"]["required"].as_array().cloned().unwrap_or_default() {
        let key = required.as_str().unwrap().to_string();
        given.insert(key.clone(), example_of(&key, &properties[&key]));
    }
    // What a tool is asked about is given even where its schema does not say that it must be: the tool's own words do (`pane is needed`).
    for key in ["pane", "tab", "window", "x", "y"] {
        if let Some(spec) = properties.get(key) {
            given.insert(key.to_string(), example_of(key, spec));
        }
    }
    if properties.contains_key("timeout") {
        given.insert("timeout".to_string(), json!(100));
    }
    if properties.contains_key("wait") {
        given.insert("wait".to_string(), json!(true));
    }
    if name == "agent_start" || name == "worktree_new" {
        given.insert("prompt".to_string(), json!("go"));
    }
    // Mended to the new fact (r191, build150): `command` is no longer a must of `agent_start`'s schema (a `profile` of `agent_list` can stand in its place), so it is
    // not among the required ones above, and a call with neither is refused before it plans anything.
    if name == "agent_start" {
        given.insert("command".to_string(), example_of("command", &properties["command"]));
    }
    Value::Object(given)
}

/// The tools that start work and then wait for it: what they say at the hold is that the work goes on, and never to call them again.
const STARTS: [&str; 4] = ["agent_prompt", "agent_start", "run", "worktree_new"];

#[test]
fn every_tool_that_can_outlive_the_hold_is_known_and_each_ends_in_the_words_of_its_kind() {
    let listed = {
        // A hold of a day cuts nothing, so that the limit that the runner is shown is the one that each tool plans for itself.
        let limits = Limits { hold: Duration::from_secs(86_400), ..Limits::default() };
        let Some((door, _)) = door_within(wish(&["--all"], None), limits) else { return };
        rpc(&door, "tools/list", json!({}))
    };
    let tools: Vec<Value> = listed["result"]["tools"].as_array().unwrap().iter().filter(|tool| tool["name"] != "ask_user_question").cloned().collect();
    // First: which tools plan a limit over the hold, and which never reach a program at all with the arguments that were given.
    let limits = Limits { hold: Duration::from_secs(86_400), ..Limits::default() };
    let Some((door, runner)) = door_within(wish(&["--all"], None), limits) else { return };
    let (mut over, mut unreached) = (Vec::new(), Vec::new());
    for tool in &tools {
        let name = tool["name"].as_str().unwrap().to_string();
        let before = runner.calls().len();
        let (_, said) = called(&door, &name, long_arguments(tool));
        match runner.calls().get(before..).and_then(|made| made.last()) {
            Some(call) if call.limit > HOLD => over.push(name),
            Some(_) => {}
            None => unreached.push((name, said)),
        }
    }
    over.sort();
    println!("OVER THE HOLD ({}): {over:?}", over.len());
    println!("NOT REACHED ({}): {unreached:?}", unreached.len());
    // A tool that is not reached with the arguments given plans no command at all (it answers from what it knows), or was given arguments that
    // it refuses: the second would hide a tool that can outlive the hold, so the list of them is pinned too.
    let expected_over = [
        "agent_prompt", "agent_start", "agent_stop", "browser_click", "browser_eval", "browser_history", "browser_open", "browser_press", "browser_screenshot",
        "browser_scroll", "browser_select", "browser_session", "browser_snapshot", "browser_tab", "browser_tabs", "browser_text", "browser_type", "browser_wait", "checks",
        "git_commit", "git_diff", "git_push", "pane_wait", "pr_create", "run", "screen_type", "worktree_archive", "worktree_new",
    ];
    assert_eq!(over, expected_over, "the tools whose own limit is over the hold of {HOLD:?}");
    let unreached: Vec<&str> = unreached.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(unreached, Vec::<&str>::new(), "tools that were not asked with arguments that they take, so that their limit is not known");

    // Second: each of them, left to run to the hold, ends in the words of its kind.
    let Some((door, runner)) = door_within(wish(&["--all"], None), Limits { hold: Duration::from_millis(60), ..Limits::default() }) else { return };
    runner.runs_to_its_limit();
    for tool in tools.iter().filter(|tool| over.iter().any(|name| tool["name"] == name.as_str())) {
        let name = tool["name"].as_str().unwrap();
        let (failed, said) = called(&door, name, long_arguments(tool));
        assert!(!failed, "{name}: a call that the hold ended is a result and not an error: {said}");
        if STARTS.contains(&name) {
            assert!(said.contains(&format!("Do not call {name} again")), "{name}: {said}");
        } else if tool["annotations"]["readOnlyHint"] == true {
            assert!(said.contains(&format!("call {name} again with the same arguments")), "{name}: {said}");
        } else {
            assert!(said.contains("What it did before it was stopped is not known"), "{name}: {said}");
        }
    }
}
