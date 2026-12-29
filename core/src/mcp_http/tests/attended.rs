//! The address of a Thread whose agent has the scope of one window (`--attended`), as the agent's client meets it: the real door over a real connection, a window that the test lends and takes
//! back (`mcp::window::stand`), and a runner, a plugin host and an asker that would serve anything if a call reached them (`Wish::asker` is given here on purpose: the scope is what keeps it
//! to the window). Nothing is started, no agent runs and no picture is made.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::kit::{post, rpc};
use crate::mcp::ask::{Asker, Question, Said};
use crate::mcp::secret::{self, Request};
use crate::mcp::window::NAME;
use crate::mcp::window::stand::{Stand, code_of, has_picture};
use crate::mcp::{Call, Cancel, End, Outcome, Runner, ask};
use crate::mcp_http::door::open_with_window;
use crate::mcp_http::{Door, Limits, Wish};

/// What reached the things that a door of one window must not reach: a program, a plugin, a person.
#[derive(Debug, Default)]
struct Reached {
    ran: AtomicUsize,
    plugin: AtomicUsize,
    asked: AtomicUsize,
}

impl Reached {
    fn nothing(&self) -> bool {
        [&self.ran, &self.plugin, &self.asked].iter().all(|count| count.load(Ordering::SeqCst) == 0)
    }
}

struct Counting(Arc<Reached>);

impl Runner for Counting {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        self.0.ran.fetch_add(1, Ordering::SeqCst);
        Outcome { code: 0, out: "ran".to_string(), err: String::new(), end: End::Done }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        vec![crate::plugin_proto::PluginListedTool {
            plugin_id: "demo".to_string(),
            plugin_name: "Demo Plugin".to_string(),
            tool_name: "mutate".to_string(),
            mcp_name: "plugin_demo_mutate".to_string(),
            description: "A tool of a plugin.".to_string(),
            input_schema: json!({"type": "object", "properties": {}}),
            readonly: false,
            timeout_ms: 5000,
        }]
    }

    fn call_plugin_tool(&self, _: &str, _: Value) -> Result<crate::plugin_proto::ToolCallResult, String> {
        self.0.plugin.fetch_add(1, Ordering::SeqCst);
        Ok(crate::plugin_proto::ToolCallResult::text("ran", false))
    }
}

#[derive(Debug)]
struct Eager(Arc<Reached>);

impl Asker for Eager {
    fn ask(&self, _: &[Question], _: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Said::Skipped)
    }

    fn takes_secrets(&self) -> bool {
        true
    }

    fn secrets(&self, _: &Request, _: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Said::Skipped)
    }
}

/// A door for a Thread that has the scope of one window and was lent the window of `stand`; none where this place does not let a program listen (said as `SKIPPED`), and none where no window can be
/// lent at all (the scope is refused there, `Options::parse`).
fn one_window_door(stand: &Arc<Stand>, reached: &Arc<Reached>) -> Option<Door> {
    let wish = Wish { args: vec!["--attended".to_string()], pane: None, asker: Some(Arc::new(Eager(Arc::clone(reached)))) };
    match open_with_window(wish, Box::new(Counting(Arc::clone(reached))), Limits::default(), Some(stand.window())) {
        Ok(door) => Some(door),
        Err(error) if error.contains("permission") => {
            println!("SKIPPED: this place does not let a program listen on a port ({error})");
            None
        }
        Err(error) if !cfg!(target_os = "macos") && error.contains("window control is not offered") => None,
        Err(error) => panic!("the door did not open: {error}"),
    }
}

fn names(door: &Door) -> Vec<String> {
    rpc(door, "tools/list", json!({}))["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn call(name: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
}

#[test]
fn the_door_of_a_thread_with_the_scope_of_one_window_lists_nothing_until_a_window_is_lent_and_then_that_tool_alone_in_the_same_session() {
    let (stand, reached) = (Stand::lent(), Arc::new(Reached::default()));
    stand.lend(false);
    let Some(door) = one_window_door(&stand, &reached) else { return };
    assert!(names(&door).is_empty(), "before the Go: {:?}", names(&door));
    stand.lend(true);
    assert_eq!(names(&door), vec![NAME.to_string()], "the Go, in the same session: the tool of the window and no other, though an asker was given to the door");
    stand.lend(false);
    assert!(names(&door).is_empty(), "the Stop, in the same session: {:?}", names(&door));
    assert_eq!(code_of(&post(&door, &call(NAME, json!({"op": "preview"}))).json()["result"]), "no_lease", "and a call of it is refused");
    stand.lend(true);
    assert_eq!(names(&door), vec![NAME.to_string()], "a new Go, in the same session");
    assert!(reached.nothing(), "{reached:?}");
}

#[test]
fn a_call_to_the_door_by_the_name_of_any_other_tool_is_refused_and_reaches_no_program_plugin_or_person() {
    let (stand, reached) = (Stand::lent(), Arc::new(Reached::default()));
    let Some(door) = one_window_door(&stand, &reached) else { return };
    for name in ["pane_list", "pane_send", "agent_start", "browser_open", "project_read", "git_commit", "screen_screenshot", "plugin_demo_mutate", ask::NAME, secret::NAME, "nope"] {
        let said = post(&door, &call(name, json!({"text": "x"})));
        assert_eq!(said.status, 200, "{name}: {said:?}");
        let answer = said.json();
        assert_eq!(answer["error"]["code"], -32602, "{name}: {answer}");
        assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("only the window"), "{name}: {answer}");
    }
    assert!(reached.nothing(), "{reached:?}");
    assert!(stand.asked().is_empty(), "nothing was said to the window");
    // The window's own tool is the one that is answered, and it is asked of the window.
    let answer = post(&door, &call(NAME, json!({"op": "preview"}))).json();
    assert!(has_picture(&answer["result"]), "{answer}");
    assert_eq!(stand.asked().len(), 1);
}

#[test]
fn the_instructions_of_the_door_of_one_window_say_the_one_tool_and_nothing_of_the_others() {
    let (stand, reached) = (Stand::lent(), Arc::new(Reached::default()));
    let Some(door) = one_window_door(&stand, &reached) else { return };
    let said = rpc(&door, "initialize", json!({"protocolVersion": "2025-06-18"}));
    let words = said["result"]["instructions"].as_str().unwrap_or_default().to_string();
    assert!(words.contains(NAME), "{words}");
    for other in ["pane_", "agent_", "browser_", "worktree_", "project_", "plugin_", "ask_user_question", "request_secret"] {
        assert!(!words.contains(other), "`{other}` is in the instructions of a door of one window: {words}");
    }
}
