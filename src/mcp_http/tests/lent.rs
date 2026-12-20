//! What a door asks of the window that the person lent to its Thread: for as long as the door is open, and never after. The window's process knows the Thread by its pane and not by its session, so
//! what a client of a session that is over is told, if the door asked for it, is what was lent to the next session. The door here is the real one and the window is a stand-in that the test lends and
//! takes back (`mcp::window::stand`): no agent runs, nothing is asked of the window's process and no picture is made.

use std::io::Write;
use std::net::TcpStream;
use std::sync::Arc;

use serde_json::{Value, json};

use super::kit::{Recorder, connect, post, raw, read_answer, request, rpc, usual, wait_for};
use crate::mcp::window::NAME;
use crate::mcp::window::stand::{Stand, code_of, has_picture};
use crate::mcp_http::door::open_with_window;
use crate::mcp_http::{Door, Limits, Wish};

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// A door for a Thread that was lent the window of `stand`, with a runner that is shown what it is asked to run; none where this place does not let a program listen (said as `SKIPPED`).
fn lent_door(stand: &Arc<Stand>) -> Option<(Door, Arc<Recorder>)> {
    let runner = Recorder::new();
    match open_with_window(wish(), Box::new(Arc::clone(&runner)), Limits::default(), Some(stand.window())) {
        Ok(door) => Some((door, runner)),
        Err(error) if error.contains("permission") => {
            println!("SKIPPED: this place does not let a program listen on a port ({error})");
            None
        }
        Err(error) => panic!("the door did not open: {error}"),
    }
}

fn listing() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
}

fn looking() -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": NAME, "arguments": {"op": "preview"}}})
}

/// Whether the door lists the tool of the window to its own client now.
fn is_listed(door: &Door) -> bool {
    rpc(door, "tools/list", json!({}))["result"]["tools"].as_array().expect("tools").iter().any(|tool| tool["name"] == NAME)
}

#[test]
fn the_door_of_a_session_lists_and_serves_the_window_as_it_is_lent_and_taken_back() {
    let stand = Stand::lent();
    let Some((door, _)) = lent_door(&stand) else { return };
    assert!(is_listed(&door));
    let said = post(&door, &looking());
    assert_eq!(said.status, 200, "{said:?}");
    assert!(has_picture(&said.json()["result"]), "{said:?}");
    // Stop and a new Go in the same session change nothing for its own door: what is lent is looked at each time.
    stand.lend(false);
    assert!(!is_listed(&door), "stopped");
    assert_eq!(code_of(&post(&door, &looking()).json()["result"]), "no_lease");
    stand.lend(true);
    assert!(is_listed(&door), "lent again, to the same session");
}

#[test]
fn a_connection_that_the_door_took_before_it_was_shut_is_told_nothing_when_it_speaks_after_a_new_grant() {
    let stand = Stand::lent();
    let Some((door, runner)) = lent_door(&stand) else { return };
    // The agent's client has three connections to the door, and none of them has said a word yet.
    let mut old: Vec<TcpStream> = (0..3).map(|_| connect(&door)).collect();
    wait_for("the door to have taken the connections", || door.serving().0 == 3);
    // The session ends and its door is shut. The person stops, and lends the window again, to the next session of the Thread.
    door.close();
    stand.lend(false);
    stand.lend(true);
    let messages = [listing(), looking(), json!({"jsonrpc": "2.0", "id": 3, "method": "ping"})];
    for (stream, message) in old.iter_mut().zip(&messages) {
        stream.write_all(&request("POST", "/mcp", &usual(&door), &message.to_string())).unwrap();
        let said = read_answer(stream);
        assert_eq!(said.status, 503, "{message}: {said:?}");
        assert!(!said.body.contains(NAME), "{message}: {said:?}");
    }
    assert_eq!(stand.probes(), 0, "the window was not asked whether it is lent, for a client of a session that is over");
    assert!(stand.asked().is_empty(), "and was not asked for anything");
    assert!(runner.calls().is_empty(), "no tool of the door ran for it either");
}

#[test]
fn a_call_that_is_on_its_way_when_the_door_is_shut_is_given_nothing_of_the_next_grant() {
    let stand = Stand::lent();
    let Some((door, _)) = lent_door(&stand) else { return };
    let door = Arc::new(door);
    // The call is said to the window. While it is on its way the session ends and its door is shut, the person stops and lends the window again, to the next session; and then the window answers
    // with a picture, which is the next session's.
    let (ending, person) = (Arc::clone(&door), Arc::clone(&stand));
    stand.meanwhile(move || {
        ending.close();
        person.lend(false);
        person.lend(true);
    });
    let said = post(&door, &looking());
    assert_eq!(said.status, 200, "{said:?}");
    let result = said.json()["result"].clone();
    assert!(!has_picture(&result), "the picture of the next grant was handed to the old client: {result}");
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(stand.asked().len(), 1, "it was said once, while the door was open");
    wait_for("nothing of the call to be left running", || {
        let (live, _, working) = door.serving();
        live == 0 && working == 0
    });
}

#[test]
fn the_key_of_a_door_that_was_shut_does_not_open_the_door_of_the_next_session() {
    let stand = Stand::lent();
    let Some((old, _)) = lent_door(&stand) else { return };
    let Some((new, _)) = lent_door(&stand) else { return };
    // What a client of the old door sends to the new one: the name that the new door answers to, and the key that the old one made.
    let mut with_the_old_key = usual(&old);
    with_the_old_key[0] = ("Host".to_string(), new.address().to_string());
    drop(old);
    let said = raw(&new, &request("POST", "/mcp", &with_the_old_key, &listing().to_string()));
    assert_eq!(said.status, 401, "{said:?}");
    assert_eq!(stand.probes(), 0, "a client that the door does not know is told nothing of the window");
    assert!(is_listed(&new), "the new door lists what is lent to its session to its own client");
}
