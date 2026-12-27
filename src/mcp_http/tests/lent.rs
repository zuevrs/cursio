//! What a door asks of the window that the person lent to its Thread: for as long as the door is open, and never after. The window's process knows the Thread by its pane and not by its session, so
//! what a client of a session that is over is told, if the door asked for it, is what was lent to the next session. The door here is the real one and the window is a stand-in that the test lends and
//! takes back (`mcp::window::stand`): no agent runs, nothing is asked of the window's process and no picture is made.

use std::io::Write;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::kit::{Recorder, connect, open_stream, post, raw, read_answer, request, rpc, usual, wait_for};
use crate::mcp::window::NAME;
use crate::mcp::window::stand::{Stand, code_of, has_picture};
use crate::mcp_http::door::open_with_window;
use crate::mcp_http::{Door, Limits, Wish};

fn wish() -> Wish {
    Wish { args: vec!["--panes".to_string()], pane: None, asker: None }
}

/// A door for a Thread that was lent the window of `stand`, with a runner that is shown what it is asked to run; none where this place does not let a program listen (said as `SKIPPED`).
fn lent_door(stand: &Arc<Stand>) -> Option<(Door, Arc<Recorder>)> {
    lent_door_within(stand, Limits::default())
}

/// The same, with bounds of the test's own: a stream that asks the window every few milliseconds, and not every two seconds.
fn lent_door_within(stand: &Arc<Stand>, limits: Limits) -> Option<(Door, Arc<Recorder>)> {
    let runner = Recorder::new();
    match open_with_window(wish(), Box::new(Arc::clone(&runner)), limits, Some(stand.window())) {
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

/// What a client is told on the stream when the list of tools changed: the notification that the protocol names, and nothing in it.
fn list_changed() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"})
}

/// How long a stream is waited on for what it must say: it asks the window every few tens of milliseconds here, and a loaded machine is slower.
fn told_within() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

// MENDED TO THE NEW FACT: the test that stood here pinned a door that said that its list does not announce its changes, and that answered the client's GET for a stream with 405, so that a client learned
// of a grant only by asking again. A grant that a client has to look for is no way to be told, so the door now keeps the stream that the protocol names for it (`stream_notices`) and says that its list
// announces what it does. This is the whole of one session of it, in one place: the session begins while nothing is lent and opens the stream; the window is lent while it is open, and the client is told, with
// no word of its own, asks for the list that it was told changed, sees the tool and is served; the person stops, and the client is told again, loses the tool, and the call that was served is refused.
#[test]
fn a_session_of_the_door_that_began_before_the_grant_is_told_of_it_and_of_its_end_by_the_stream_and_is_served_and_refused_by_what_it_asks_then() {
    let stand = Stand::lent();
    stand.lend(false);
    let limits = Limits { watch_every: Duration::from_millis(20), ..Limits::default() };
    let Some((door, _)) = lent_door_within(&stand, limits) else { return };
    let begun = rpc(&door, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "stand-in", "version": "0"}}));
    assert_eq!(begun["result"]["capabilities"]["tools"]["listChanged"], true, "the list announces its changes, and the door has the stream to say them on");
    let mut stream = open_stream(&door);
    assert_eq!((stream.status, stream.header("content-type")), (200, Some("text/event-stream")), "{:?}", stream.headers);
    assert!(!is_listed(&door), "nothing is lent yet, and the window is not listed");
    assert_eq!(code_of(&post(&door, &looking()).json()["result"]), "no_lease", "and a call before the grant is refused");
    assert_eq!(stream.next_event(Duration::from_millis(400)), None, "nothing changed, so nothing is said");
    // The person says Go. The client is told with no word of its own, and asks for the list: the tool is in it, and a call is served.
    stand.lend(true);
    assert_eq!(stream.next_event(told_within()), Some(list_changed()), "the grant is told to the session that was open before it");
    assert!(is_listed(&door), "the list that the client asks for after it was told has the tool");
    let served = post(&door, &looking());
    assert_eq!(served.status, 200, "{served:?}");
    assert!(has_picture(&served.json()["result"]), "the tool that was listed is served: {served:?}");
    assert_eq!(stream.next_event(Duration::from_millis(300)), None, "one change is told once");
    // The person stops. The client is told again, the list has not the tool, and what was served a moment ago is refused.
    stand.lend(false);
    assert_eq!(stream.next_event(told_within()), Some(list_changed()), "the end of the grant is told too");
    assert!(!is_listed(&door), "stopped: the tool is gone from the list at once");
    let old = post(&door, &looking());
    assert_eq!(code_of(&old.json()["result"]), "no_lease", "the call that was served a moment ago is refused now");
    assert!(!has_picture(&old.json()["result"]), "{old:?}");
    // The client hangs up, and the door lets go of the stream and of its place.
    drop(stream);
    wait_for("the stream to be let go of", || door.serving().0 == 0);
    // A client that listed the tools last when nothing was lent (the list above) opens its stream after the person said Go: it is told as the stream opens, for what it has is not what is lent.
    stand.lend(true);
    let mut late = open_stream(&door);
    assert_eq!(late.next_event(told_within()), Some(list_changed()), "a grant that came between the last list and the stream is told as it opens");
}

#[test]
fn a_stream_that_the_door_had_open_when_it_was_shut_ends_and_says_nothing_of_the_grant_of_the_next_session() {
    let stand = Stand::lent();
    stand.lend(false);
    let limits = Limits { watch_every: Duration::from_millis(20), ..Limits::default() };
    let Some((door, _)) = lent_door_within(&stand, limits) else { return };
    let mut stream = open_stream(&door);
    assert_eq!(stream.status, 200, "{:?}", stream.headers);
    // The session ends and its door is shut. The person lends the window to the next session of the Thread.
    door.close();
    stand.lend(true);
    // The old session's stream ends, and does not say that the list changed: that change is the next session's.
    assert_eq!(stream.next_event(told_within()), None, "nothing is said to a client of a session that is over");
    assert!(stream.ended, "the door ended the stream when it was shut");
}

pub(crate) fn listing_probe(stand: &Arc<Stand>) -> impl Fn() -> bool + use<> {
    let (door, _runner) = lent_door(stand).expect("loopback in the stand");
    let stand = Arc::clone(stand);
    move || {
        let before = stand.listed().len();
        let listed = is_listed(&door);
        if listed {
            wait_for("the list response to finish", || stand.listed().len() > before);
        }
        listed
    }
}

#[test]
fn a_new_window_grant_wakes_the_catalog_reader_but_only_its_list_counts() {
    use crate::mcp::window::Under;
    let stand = Stand::lent();
    stand.is_lent_under(Under::Named("view".into()));
    let limits = Limits { watch_every: Duration::from_millis(20), ..Limits::default() };
    let Some((door, _)) = lent_door_within(&stand, limits) else { return };
    let (wake, wait) = std::sync::mpsc::channel();
    door.wake_after_notice(move || { let _ = wake.send(()); });
    assert!(is_listed(&door));
    wait_for("the first written list", || stand.listed().len() == 1);
    let mut stream = open_stream(&door);
    stand.is_lent_under(Under::Named("work".into()));
    assert_eq!(stream.next_event(told_within()), Some(list_changed()));
    wait.recv_timeout(told_within()).unwrap();
    assert!(door.take_notice());
    assert!(!door.take_notice());
    assert_eq!(stand.listed(), ["view"]);
    assert!(is_listed(&door));
    wait_for("the new written list", || stand.listed().len() == 2);
    assert_eq!(stand.listed(), ["view", "work"]);
}

#[test]
fn the_window_door_advertises_the_session_needed_for_list_changes() {
    let stand = Stand::lent();
    stand.lend(false);
    let Some((door, _)) = lent_door(&stand) else { return };
    let reply = post(&door, &json!({"jsonrpc":"2.0","id":9,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"stand-in","version":"0"}
    }}));
    let session = reply.header("mcp-session-id").expect("the client needs a session to subscribe");
    let list = |id: &str| {
        let mut headers = usual(&door);
        headers.push(("Mcp-Session-Id".to_string(), id.to_string()));
        raw(&door, &request("POST", "/mcp", &headers, &listing().to_string()))
    };
    assert_eq!(list(session).status, 200);
    assert_eq!(list("different-session").status, 404);
    assert!(!is_listed(&door));
}

#[test]
fn assistant_catalog_tracks_the_original_thread_across_stream_reconnect_and_policy_changes() {
    use crate::assistant_hand::Scope;
    use crate::assistants::id::{AssistantId, BindingId, ProjectId};
    use crate::mcp::{Options, Server, assistant::NAMES};
    use std::sync::Mutex;

    let pane = 74;
    let live = Arc::new(Mutex::new(None::<Scope>));
    let source = live.clone();
    let runner = Recorder::new();
    let server = Server::new(&Options::parse(&wish().args).unwrap(), Box::new(runner.clone()))
        .in_pane(Some(pane))
        .with_assistant_lookup(move |id| {
            assert_eq!(id, pane);
            source.lock().unwrap().clone()
        });
    let limits = Limits { watch_every: Duration::from_millis(20), ..Limits::default() };
    let door = match crate::mcp_http::door::open_server(server, limits, None) {
        Ok(door) => door,
        Err(error) if error.contains("permission") => {
            println!("SKIPPED: loopback unavailable ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let (wake, wait) = std::sync::mpsc::channel();
    door.wake_after_notice(move || { let _ = wake.send(()); });
    let reply = post(&door, &json!({"jsonrpc":"2.0","id":9,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"stand-in","version":"0"}
    }}));
    let mut headers = usual(&door);
    headers.push(("Mcp-Session-Id".into(), reply.header("mcp-session-id").unwrap().to_owned()));
    headers.push(("Accept".into(), "text/event-stream".into()));
    let names = || {
        let response = post(&door, &listing()).json();
        response["result"]["tools"].as_array().unwrap().iter()
            .filter_map(|tool| tool["name"].as_str()).filter(|name| NAMES.contains(name))
            .map(str::to_owned).collect::<Vec<_>>()
    };
    let set = |scope| *live.lock().unwrap() = scope;
    assert!(names().is_empty());
    let mut original = Scope {
        assistant: AssistantId::fresh(|_| false).unwrap(),
        project: ProjectId::of("", std::path::Path::new("source")),
        binding: None,
        offered: NAMES.map(str::to_owned).to_vec(),
    };
    set(Some(original.clone()));
    let mut events = super::kit::stream_with(&door, &headers);
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    wait.recv_timeout(told_within()).unwrap();
    assert!(door.take_notice());
    assert!(!door.take_notice());
    assert_eq!(names(), original.offered);
    original.binding = Some(BindingId::fresh(|_| false).unwrap());
    set(Some(original.clone()));
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    assert_eq!(names(), original.offered);
    let mut reduced = original.clone();
    reduced.offered.remove(0);
    set(Some(reduced.clone()));
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    drop(events);
    let mut events = super::kit::stream_with(&door, &headers);
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    assert_eq!(names(), reduced.offered);
    assert_eq!(events.next_event(Duration::from_millis(400)), None);
    set(None);
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    assert!(names().is_empty());
    let mut other = original.clone();
    other.assistant = AssistantId::fresh(|id| id == &original.assistant).unwrap();
    set(Some(other));
    assert!(names().is_empty());
    assert_eq!(events.next_event(Duration::from_millis(400)), None);
    set(Some(original.clone()));
    assert_eq!(events.next_event(told_within()), Some(list_changed()));
    assert_eq!(names(), original.offered);
    assert!(runner.calls().is_empty());
}
