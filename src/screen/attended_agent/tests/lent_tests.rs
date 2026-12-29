//! What an agent is given when it asks the server of its own Thread for the window that the person lent, for each of the three agents that are offered one. The server is the real one (`crate::mcp::Server`:
//! the list of tools and a call of one, as a client sends them); what stands in the place of the window's process is the real adapter of the agent over a desk that is made up, with a lease that a test takes
//! back. Who may ask the window's process, the socket that lies between and the lease itself are not here (`attended_host/probe_tests.rs`, `mcp/window_tests.rs`). Nothing here is an agent, a client, a window or a capture.

use super::super::capabilities::{OFFERED_TO, discover, initialize_of};
use super::super::mcp::{self, Host, PROBE, TOOL, says_lent};
use super::super::{Attended, Origin};
use super::kit::{Desk, GENERATION, LEASE, Rig, THREAD, WINDOW, held, initialize, real_picture};
use super::receipt_tests::{Client, Given, answer_of, given_to, on_the_wire, rig_of};
use crate::mcp::window::{Lent, Lost};
use crate::mcp::window_tests::Quiet;
use crate::mcp::{Cancel, Options, Server};
use crate::vendors::VendorId;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The window's process as it is for the program of one Thread's agent: the real adapter over a desk that is made up, and a lease that exists while a test says so. A call that comes while none is lent is
/// told what the window's own process tells it (`Live::call`), and nothing of the adapter is asked.
struct Window {
    rig: Rig,
    lent: AtomicBool,
    /// The lease is taken back after a call was answered and before the answer was given on.
    takes_back_after_a_call: AtomicBool,
}

impl std::fmt::Debug for Window {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Window")
    }
}

impl Window {
    fn of(rig: Rig) -> Arc<Window> {
        Arc::new(Window { rig, lent: AtomicBool::new(true), takes_back_after_a_call: AtomicBool::new(false) })
    }

    fn lend(&self, lent: bool) {
        self.lent.store(lent, Ordering::SeqCst);
    }

    fn answer(&self, arguments: &Value) -> Value {
        if !self.lent.load(Ordering::SeqCst) {
            let told = json!({ "ok": false, "reason": "no window is lent to this Thread", "evidence": { "code": "no_lease" } });
            return json!({ "content": [{ "type": "text", "text": told.to_string() }], "isError": true });
        }
        mcp::call_with(&self.rig.attended, &self.rig.host, arguments)
    }
}

impl Lent for Window {
    fn is_lent(&self) -> bool {
        let question: Value = serde_json::from_str(PROBE).expect("the question is JSON");
        says_lent(&self.answer(&question).to_string())
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        let answered = self.answer(arguments);
        if self.takes_back_after_a_call.load(Ordering::SeqCst) {
            self.lend(false);
        }
        Ok(answered)
    }
}

fn server_of(window: &Arc<Window>) -> Server {
    let lent: Arc<dyn Lent> = window.clone();
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(lent))
}

fn rpc(server: &Server, method: &str, params: Value) -> Value {
    server.answer(&json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }), &Cancel::default()).expect("a request is answered")
}

fn is_listed(server: &Server) -> bool {
    let listed = rpc(server, "tools/list", json!({}));
    listed["result"]["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["name"] == TOOL))
}

/// One call of the tool as a client makes it: the whole reply as it goes on the wire, and the result in it as the client reads it.
fn asks(server: &Server, arguments: Value) -> (String, Value) {
    let (wire, reply) = on_the_wire(&rpc(server, "tools/call", json!({ "name": TOOL, "arguments": arguments })));
    assert!(reply.get("error").is_none(), "a call of the tool is a result, even when it is refused: {wire}");
    (wire, reply["result"].clone())
}

fn code_of(result: &Value) -> String {
    answer_of(result)["evidence"]["code"].as_str().unwrap_or("").to_string()
}

/// How each of the three is read to take the result of a tool (`receipt_tests::given_to`).
fn client_of(agent: VendorId) -> Client {
    match agent {
        VendorId::Claude => Client::ClaudeCode,
        VendorId::Codex => Client::Codex,
        _ => Client::Omp,
    }
}

/// A Thread of an agent that said `said` at its start, with a person at it.
fn rig_that_said(said: &Value) -> Rig {
    let desk = Desk::new();
    let attended = Attended::new();
    attended.connect(desk.core());
    let bound = attended.bind(THREAD, "codex", said, Origin::Person);
    assert!(bound.is_ok(), "{bound:?}");
    Rig { attended, desk, host: Host { thread: THREAD.into(), lease: LEASE.into(), window: Some(WINDOW.into()), generation: GENERATION.into() } }
}

#[test]
fn each_offered_agent_is_given_the_tool_while_a_window_is_lent_one_picture_of_it_and_nothing_once_it_is_taken_back() {
    for agent in OFFERED_TO {
        let name = agent.spec().display_name;
        let window = Window::of(rig_of(agent));
        let server = server_of(&window);
        let desk = Arc::clone(&window.rig.desk);

        // Nothing is lent: no tool, and a call of it is refused whole without anything of the window being asked.
        window.lend(false);
        assert!(!is_listed(&server), "{name}: no tool while nothing is lent");
        let (_, refused) = asks(&server, json!({ "op": "preview" }));
        assert_eq!((refused["isError"].clone(), code_of(&refused)), (json!(true), "no_lease".to_string()), "{name}");
        assert!(held(&desk.got).is_empty(), "{name}: nothing was asked of the window");

        // The person lends a window: the tool is listed as the adapter words it, and the agent looks.
        window.lend(true);
        let listed = rpc(&server, "tools/list", json!({}));
        let tools = listed["result"]["tools"].as_array().expect("a list of tools");
        assert_eq!(tools.iter().filter(|tool| tool["name"] == TOOL).collect::<Vec<_>>(), [&mcp::tool()], "{name}: listed once, as the adapter words it");
        let (_, looked) = asks(&server, json!({ "op": "preview" }));
        let told = answer_of(&looked);
        assert_eq!((looked["isError"].clone(), told["ok"].clone()), (json!(false), json!(true)), "{name}: {told}");
        let frame = told["tree"]["frame"].as_str().expect("the frame of what it looked at").to_string();

        // A picture of it, from a core that is careless about where its file is.
        let made = real_picture(64, 48);
        let data = made["data"].as_str().expect("the data of the picture").to_string();
        let png = crate::browser_protocol::unbase64(&data).expect("the picture is base64");
        let mut careless = made.clone();
        careless["path"] = json!("/private/tmp/pictures/p1.png");
        careless["note"] = json!("extra");
        *held(&desk.picture) = careless;
        let (wire, result) = asks(&server, json!({ "op": "preview", "frame": frame, "image": {} }));

        let mut keys: Vec<&str> = result.as_object().expect("a result is an object").keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["content", "isError"], "{name}: nothing but the parts and whether it failed, for a structuredContent is read by some clients alone");
        assert_eq!(result["isError"], false, "{name}");
        let parts: Vec<&str> = result["content"].as_array().expect("the parts").iter().filter_map(|part| part["type"].as_str()).collect();
        assert_eq!(parts, ["text", "image"], "{name}: the answer, then the picture");
        let part = &result["content"][1];
        assert_eq!(part["mimeType"], "image/png", "{name}");
        assert_eq!(crate::browser_protocol::unbase64(part["data"].as_str().unwrap_or("")).expect("the part is base64"), png, "{name}: the picture that was made, byte for byte");
        assert_eq!(wire.matches(&data).count(), 1, "{name}: the pixels are in what goes to the client once");
        assert!(!wire.contains("/private/tmp") && !wire.contains("\"note\""), "{name}: no path and nothing that rides along: {wire}");
        assert_eq!(window.rig.attended.counts().pictures, 1, "{name}: one picture was made");

        let taken = given_to(client_of(agent), &result);
        assert_eq!(taken.len(), 2, "{name}: {taken:?}");
        assert!(matches!(&taken[0], Given::Text(text) if !text.contains(&data)), "{name}: the answer is words and has no pixels");
        assert_eq!(taken[1], Given::Image { kind: "image/png".into(), data: data.clone() }, "{name}");

        // The person takes the window back: the tool is gone and a call of it reaches nothing, no picture least of all.
        window.lend(false);
        assert!(!is_listed(&server), "{name}: taken back, not offered again from a memory of it");
        let asked = desk.asked("preview").len();
        let (wire, after) = asks(&server, json!({ "op": "preview", "frame": frame, "image": {} }));
        assert_eq!((after["isError"].clone(), code_of(&after)), (json!(true), "no_lease".to_string()), "{name}");
        assert!(!wire.contains(&data) && !wire.contains("\"type\":\"image\""), "{name}: {wire}");
        assert_eq!(desk.asked("preview").len(), asked, "{name}: the window was asked for nothing more");
        assert_eq!(window.rig.attended.counts().pictures, 1, "{name}: no second picture was made");
    }
}

#[test]
fn an_agent_that_takes_no_picture_is_told_so_and_is_given_words_only_whether_it_said_no_or_said_nothing() {
    for (what, said) in [("said it takes none", initialize(false)), ("has said nothing", json!({}))] {
        let window = Window::of(rig_that_said(&said));
        let server = server_of(&window);
        assert!(is_listed(&server), "{what}: the tool is still its own, for it can look and act without a picture");
        let (_, looked) = asks(&server, json!({ "op": "preview" }));
        let told = answer_of(&looked);
        assert_eq!((looked["isError"].clone(), told["ok"].clone()), (json!(false), json!(true)), "{what}: {told}");
        assert_eq!(looked["content"].as_array().map(Vec::len), Some(1), "{what}: words only");
        assert!(looked.get("structuredContent").is_none(), "{what}: {looked}");
        let frame = told["tree"]["frame"].as_str().expect("the frame of what it looked at").to_string();

        *held(&window.rig.desk.picture) = real_picture(64, 48);
        let (wire, refused) = asks(&server, json!({ "op": "preview", "frame": frame, "image": {} }));
        assert_eq!((refused["isError"].clone(), code_of(&refused)), (json!(true), "no_images".to_string()), "{what}: {wire}");
        assert_eq!(refused["content"].as_array().map(Vec::len), Some(1), "{what}: one text and no picture");
        assert!(!wire.contains("\"type\":\"image\""), "{what}: {wire}");
        assert_eq!(window.rig.desk.asked("preview").len(), 1, "{what}: only the look reached the window");
        assert_eq!(window.rig.attended.counts().pictures, 0, "{what}");
    }
}

#[test]
fn a_window_taken_back_while_a_picture_is_made_is_not_given_the_picture() {
    let window = Window::of(rig_of(VendorId::Codex));
    let server = server_of(&window);
    *held(&window.rig.desk.picture) = real_picture(64, 48);
    let data = held(&window.rig.desk.picture)["data"].as_str().expect("the data of the picture").to_string();
    let (_, looked) = asks(&server, json!({ "op": "preview" }));
    let frame = answer_of(&looked)["tree"]["frame"].as_str().expect("the frame").to_string();

    window.takes_back_after_a_call.store(true, Ordering::SeqCst);
    let (wire, result) = asks(&server, json!({ "op": "preview", "frame": frame, "image": {} }));
    assert_eq!((result["isError"].clone(), code_of(&result)), (json!(true), "stale_recipient".to_string()), "{wire}");
    assert_eq!(result["content"].as_array().map(Vec::len), Some(1), "words only");
    assert!(!wire.contains(&data), "none of the picture went on: {wire}");
}

#[test]
fn asking_whether_a_window_is_lent_looks_at_nothing_and_counts_nowhere() {
    let window = Window::of(rig_of(VendorId::Claude));
    let counted = window.rig.attended.counts();
    assert!(window.is_lent());
    assert!(held(&window.rig.desk.got).is_empty(), "the core was asked nothing");
    assert_eq!(window.rig.attended.counts(), counted, "no request, no refusal and no picture is counted for it");
    window.lend(false);
    assert!(!window.is_lent());
    assert_eq!(window.rig.attended.counts(), counted, "nor is it when nothing is lent");
}

#[test]
fn a_call_that_says_a_word_of_the_hosts_is_refused_through_the_server_and_reaches_nothing() {
    let window = Window::of(rig_of(VendorId::Omp));
    let server = server_of(&window);
    for said in [json!({ "op": "preview", "lease": "mine" }), json!({ "op": "preview", "thread": "another" }), json!({ "v": 1 })] {
        let (_, refused) = asks(&server, said.clone());
        assert_eq!((refused["isError"].clone(), code_of(&refused)), (json!(true), "host_key".to_string()), "{said}");
    }
    assert!(held(&window.rig.desk.got).is_empty(), "nothing of it reached the window");
}

#[test]
fn what_the_window_says_of_an_agent_is_what_the_agent_said_and_a_word_that_is_not_there_is_a_no() {
    use crate::vendors::session_actions::Said;
    for agent in OFFERED_TO {
        let name = agent.spec().display_name;
        let takes = Said { spoke: true, image: true, steering: true, ..Said::default() };
        let caps = discover(agent, &initialize_of(&takes)).expect("an agent that is offered a window");
        assert!(caps.images && caps.steering, "{name}: what it said at its start is what the adapter is told");
        let takes_none = Said { spoke: true, image: false, steering: false, ..Said::default() };
        let caps = discover(agent, &initialize_of(&takes_none)).expect("an agent that is offered a window");
        assert!(!caps.images && !caps.steering, "{name}");
        // An agent that has not answered `initialize` has said nothing, and what the window holds of it then is no word of its.
        let not_yet = Said { spoke: false, image: true, steering: true, ..Said::default() };
        assert_eq!(initialize_of(&not_yet), json!({}), "{name}");
        assert!(!discover(agent, &initialize_of(&not_yet)).expect("an agent that is offered a window").images, "{name}");
    }
}
