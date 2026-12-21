//! The tool of a lent window as a server of tools serves it (`window.rs`): listed while a window is lent to the Thread and at no other time, asked of the window each time, a call that is made once,
//! and an answer that is handed over only while a window is still lent and only as the tool's own form (one picture, no path, nothing that Codex would read in its place). The window here is a
//! stand-in that the test lends and takes back. What the real adapter answers, and what each of the three agents is given, is `attended_agent/tests/lent_tests.rs`.

use super::window::{self, Lent, Lost, Under};
use super::*;
use std::sync::atomic::AtomicUsize;

/// A picture that is made up for these tests: the signature of a PNG, as base64.
const PICTURE: &str = "iVBORw0KGgo=";

/// A server's runner that runs no command and asks no session server for the tools of plugins, for the tests of one tool.
pub(crate) struct Quiet;

impl Runner for Quiet {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        Outcome { code: -1, out: String::new(), err: String::new(), end: End::Unstarted("not here".to_string()) }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        Vec::new()
    }
}

/// A window that a test lends and takes back, and what was asked of it.
#[derive(Debug)]
struct Stand {
    lent: AtomicBool,
    /// What the call answers.
    answer: Mutex<Result<Value, Lost>>,
    /// The arguments of each call that was made.
    asked: Mutex<Vec<Value>>,
    /// How many times a server asked whether a window is lent.
    probes: AtomicUsize,
    /// The window is taken back while the call is being answered.
    takes_back: AtomicBool,
    /// The call waits for this to be sent (or dropped) before it answers.
    gate: Mutex<Option<mpsc::Receiver<()>>>,
    /// The call, while it waited, was told by the server to stop waiting and let go of the window.
    gave_up: AtomicBool,
    /// The client takes the call back (this is its flag) while the window is being asked whether it is lent.
    cancels_when_asked: Mutex<Option<Cancel>>,
    /// The yes that the window's process names as the one that the window is lent under: `Unnamed` for a window that a test lends and says nothing of, as a process that names none.
    named: Mutex<Under>,
    /// What `named` becomes once the next call has its answer, as the person stops and says yes again while the answer is held.
    named_after_the_answer: Mutex<Option<Under>>,
}

/// The yes that the window's process names `name`.
fn yes(name: &str) -> Under {
    Under::Named(name.to_string())
}

impl Stand {
    fn new(lent: bool, answer: Result<Value, Lost>) -> Arc<Stand> {
        Arc::new(Stand {
            lent: AtomicBool::new(lent),
            answer: Mutex::new(answer),
            asked: Mutex::new(Vec::new()),
            probes: AtomicUsize::new(0),
            takes_back: AtomicBool::new(false),
            gate: Mutex::new(None),
            gave_up: AtomicBool::new(false),
            cancels_when_asked: Mutex::new(None),
            named: Mutex::new(Under::Unnamed),
            named_after_the_answer: Mutex::new(None),
        })
    }

    fn lend(&self, lent: bool) {
        self.lent.store(lent, Ordering::SeqCst);
    }

    /// The window is lent under `under`.
    fn is_lent_under(&self, under: Under) {
        *self.named.lock().unwrap() = under;
    }

    /// Once the next call has its answer, and before the server hands it over, the window is lent under `under`: the person stopped and said yes again, or the process cannot be asked any more.
    fn is_lent_under_after_the_answer(&self, under: Under) {
        *self.named_after_the_answer.lock().unwrap() = Some(under);
    }

    fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }

    fn probes(&self) -> usize {
        self.probes.load(Ordering::SeqCst)
    }

    /// Whether the call let go of the window when the server stopped waiting, within a time that a loaded machine is given.
    fn gave_up_soon(&self) -> bool {
        let began = std::time::Instant::now();
        while !self.gave_up.load(Ordering::SeqCst) && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)) {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.gave_up.load(Ordering::SeqCst)
    }
}

impl Lent for Stand {
    fn is_lent(&self) -> bool {
        self.probes.fetch_add(1, Ordering::SeqCst);
        if let Some(cancel) = self.cancels_when_asked.lock().unwrap().take() {
            cancel.store(true, Ordering::SeqCst);
        }
        self.lent.load(Ordering::SeqCst)
    }

    fn lent_under(&self) -> Under {
        self.named.lock().unwrap().clone()
    }

    fn call(&self, arguments: &Value, give_up: &AtomicBool) -> Result<Value, Lost> {
        self.asked.lock().unwrap().push(arguments.clone());
        if self.takes_back.load(Ordering::SeqCst) {
            self.lent.store(false, Ordering::SeqCst);
        }
        let gate = self.gate.lock().unwrap().take();
        if let Some(gate) = gate {
            // The window's process waits for the person: until it is let go, or the server stops waiting for it.
            loop {
                match gate.recv_timeout(crate::testkit::slack_for(Duration::from_millis(10))) {
                    Err(mpsc::RecvTimeoutError::Timeout) if give_up.load(Ordering::SeqCst) => {
                        self.gave_up.store(true, Ordering::SeqCst);
                        return Err(Lost::Unanswered("the wait was ended".to_string()));
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        }
        let answer = self.answer.lock().unwrap().clone();
        let regranted = self.named_after_the_answer.lock().unwrap().take();
        if let Some(under) = regranted {
            *self.named.lock().unwrap() = under;
        }
        answer
    }
}

fn server_of(stand: &Arc<Stand>) -> Server {
    let window: Arc<dyn Lent> = stand.clone();
    Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window))
}

fn say(server: &Server, message: Value) -> Value {
    server.answer(&message, &Cancel::default()).expect("an answer")
}

fn listed_names(server: &Server) -> Vec<String> {
    let listed = say(server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    listed["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn call_message(arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": window::NAME, "arguments": arguments}})
}

fn call(server: &Server, arguments: Value) -> Value {
    say(server, call_message(arguments))
}

/// What a call of the window's tool was answered, as the result that the client reads.
fn result_of(answer: &Value) -> &Value {
    assert!(answer.get("error").is_none(), "a call that was refused as a tool is a result, not an error of the protocol: {answer}");
    &answer["result"]
}

/// The code of the refusal that a result holds.
fn code_of(result: &Value) -> String {
    let told: Value = serde_json::from_str(result["content"][0]["text"].as_str().expect("words")).expect("the words are JSON");
    told["evidence"]["code"].as_str().unwrap_or_default().to_string()
}

/// What the window's own process answers to a look: the words of the answer of boundary v1 and no picture.
fn looked() -> Value {
    let told = json!({ "ok": true, "reason": "the window", "tree": { "frame": "frame-1" } });
    json!({ "content": [{ "type": "text", "text": told.to_string() }], "isError": false })
}

/// What it answers to a picture: the words, and the picture as a part of its own, with what a careless answer would leave beside it.
fn with_picture() -> Value {
    json!({
        "content": [
            { "type": "text", "text": "{\"ok\":true,\"reason\":\"a picture of the frame\"}" },
            { "type": "image", "data": PICTURE, "mimeType": "image/png", "path": "/tmp/shot.png", "uri": "file:///tmp/shot.png" },
            { "type": "image", "data": PICTURE, "mimeType": "image/png" },
            { "type": "resource_link", "uri": "file:///tmp/shot.png" },
        ],
        "structuredContent": { "path": "/tmp/shot.png" },
        "isError": false,
    })
}

#[test]
fn a_server_that_was_given_no_window_has_no_tool_for_one() {
    let server = Server::new(&Options::default(), Box::new(Quiet));
    assert!(!server.has_window());
    assert!(!listed_names(&server).iter().any(|name| name == window::NAME));
    let answer = call(&server, json!({"op": "preview"}));
    assert_eq!(answer["error"]["code"], -32602, "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("no tool"), "{answer}");
    assert!(!server.check_window_changed());
}

#[test]
fn the_tool_is_listed_while_a_window_is_lent_and_is_not_when_it_is_taken_back() {
    let stand = Stand::new(false, Ok(looked()));
    let server = server_of(&stand);
    assert!(!listed_names(&server).iter().any(|name| name == window::NAME), "nothing is lent yet");

    stand.lend(true);
    let tools = say(&server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    let tool = tools["result"]["tools"].as_array().expect("tools").iter().find(|tool| tool["name"] == window::NAME).expect("a window is lent: the tool is listed").clone();
    assert_eq!(tool, window::listed(), "the tool is listed as the adapter words it, and in no other words of the server's own");

    stand.lend(false);
    assert!(!listed_names(&server).iter().any(|name| name == window::NAME), "taken back: not listed again from a memory of it");
    assert!(stand.asked().is_empty(), "a list asks the window whether it is lent and nothing else");
}

#[test]
fn a_server_started_to_look_and_not_to_touch_has_no_such_tool_though_a_window_is_lent() {
    let stand = Stand::new(true, Ok(looked()));
    let window: Arc<dyn Lent> = stand.clone();
    let server = Server::new(&Options { read_only: true, ..Options::default() }, Box::new(Quiet)).with_window(Some(window));
    assert!(!listed_names(&server).iter().any(|name| name == window::NAME));
    let answer = call(&server, json!({"op": "preview"}));
    assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("read-only"), "{answer}");
    assert!(stand.asked().is_empty());
    assert!(!server.check_window_changed(), "a tool that is never listed does not change");
}

#[test]
fn a_call_while_nothing_is_lent_is_refused_and_asks_nothing_of_the_window() {
    let stand = Stand::new(false, Ok(looked()));
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "preview"}));
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert_eq!(code_of(result), "no_lease");
    assert!(stand.asked().is_empty(), "nothing was asked of a window that is not lent");
}

#[test]
fn a_call_is_made_once_with_what_the_agent_said_and_its_words_are_given_whole() {
    let stand = Stand::new(true, Ok(looked()));
    let server = server_of(&stand);
    let said = json!({"op": "preview", "scope": "window"});
    let answer = call(&server, said.clone());
    let result = result_of(&answer);
    assert_eq!(stand.asked(), vec![said], "what the agent said, and nothing the server added");
    assert_eq!(result["isError"], false, "{answer}");
    assert_eq!(result["content"], looked()["content"]);
    assert!(result.get("structuredContent").is_none(), "{answer}");
    // A call with no arguments is a call with an empty object: the tool says what it needs.
    let bare = say(&server, json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": window::NAME}}));
    assert_eq!(result_of(&bare)["isError"], false);
    assert_eq!(stand.asked()[1], json!({}));
}

#[test]
fn a_window_is_asked_about_before_a_call_and_again_before_its_answer_is_handed_over() {
    let stand = Stand::new(true, Ok(looked()));
    let server = server_of(&stand);
    call(&server, json!({"op": "preview"}));
    assert_eq!(stand.probes(), 2, "before the call, and before its answer is given");
    assert_eq!(stand.asked().len(), 1);
}

#[test]
fn a_window_taken_back_while_the_call_is_answered_is_not_handed_over() {
    let stand = Stand::new(true, Ok(with_picture()));
    stand.takes_back.store(true, Ordering::SeqCst);
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "preview", "frame": "frame-1", "image": {}}));
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert_eq!(code_of(result), "stale_recipient");
    assert_eq!(result["content"].as_array().map(Vec::len), Some(1), "words only: {answer}");
    assert!(!answer.to_string().contains(PICTURE), "none of the picture went on: {answer}");
    assert_eq!(stand.asked().len(), 1, "a call is made once, and is not made again to get what was lost");
}

/// What the window's own process answers to a picture of the window `window`: the words, with the frame and the window that the picture was of, and the picture as a part of its own. The bytes of the
/// picture are of that window alone: the second value is what an agent would be given of it if it were handed over, and nothing of another window's picture is like it.
fn pictured_in(window: &str) -> (Value, String) {
    let data = crate::mcp::base64(format!("the picture of {window}").as_bytes());
    let told = json!({ "ok": true, "reason": "a picture of the frame", "evidence": { "frame": format!("frame-of-{window}"), "window": window } });
    (json!({ "content": [{ "type": "text", "text": told.to_string() }, { "type": "image", "data": data, "mimeType": "image/png" }], "isError": false }), data)
}

/// The bytes of each picture that an answer of the server hands over, in order: all that an agent is given to see by it.
fn pictures_in(answer: &Value) -> Vec<String> {
    let parts = answer["result"]["content"].as_array().cloned().unwrap_or_default();
    parts.iter().filter(|part| part["type"] == "image").filter_map(|part| part["data"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_picture_made_under_one_yes_is_not_handed_over_when_the_window_is_lent_under_another_even_to_the_same_window_and_the_agent_is_given_one_picture_of_what_holds() {
    let ((of_a, bytes_of_a), (of_b, bytes_of_b)) = (pictured_in("w-a"), pictured_in("w-b"));
    assert_ne!(bytes_of_a, bytes_of_b, "the two pictures are two");
    let stand = Stand::new(true, Ok(of_a));
    stand.is_lent_under(yes("yes-a"));
    let server = server_of(&stand);
    // The picture is made under the first yes. Before it is handed over the person stops, and says yes again to the same window (or to another that has a button of the same name): the window is
    // lent as it was, and the tool is listed as it was, under another yes. What the call found is nothing that the new yes allowed.
    stand.is_lent_under_after_the_answer(yes("yes-b"));
    let stale = call(&server, json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
    let result = result_of(&stale);
    assert_eq!(result["isError"], true, "{stale}");
    assert_eq!(code_of(result), "stale_recipient");
    assert_eq!(result["content"].as_array().map(Vec::len), Some(1), "words only: {stale}");
    assert!(pictures_in(&stale).is_empty() && !stale.to_string().contains(&bytes_of_a) && !stale.to_string().contains("w-a"), "none of what the old yes was shown went on: {stale}");
    assert_eq!(stand.asked().len(), 1, "a call is made once, and is not made again to get what was lost");
    assert_eq!(stand.probes(), 2, "the window was asked whether it is lent before the call and before the answer, as ever");

    // The agent looks again, in the same session, and is given the picture that was made under the yes that holds now, once.
    *stand.answer.lock().unwrap() = Ok(of_b);
    let fresh = call(&server, json!({"op": "preview", "frame": "frame-of-w-b", "image": {}}));
    assert_eq!(pictures_in(&fresh), [bytes_of_b.clone()], "{fresh}");
    assert_eq!(stand.asked().len(), 2, "one call for the new picture, and the old one was not made again");

    // Everything that the agent was handed, in the order that it was: not one byte of the first window's picture, and exactly one picture, the second's.
    let output = [stale, fresh];
    assert!(output.iter().all(|reply| !reply.to_string().contains(&bytes_of_a)), "no byte of the first picture reached the agent");
    assert_eq!(output.iter().flat_map(pictures_in).collect::<Vec<_>>(), [bytes_of_b], "the agent was handed one picture");
}

#[test]
fn a_picture_is_not_handed_over_when_the_window_is_lent_under_a_yes_that_is_not_named_any_more_or_cannot_be_told() {
    // The agent of the Thread was switched, and the window lent to the one that took the Thread over, while the answer of the one that went was on its way; or the window's process could not be asked
    // after the answer: what it is lent under is not known, which is no yes that the answer was asked under.
    let cases = [("another yes", yes("yes-b")), ("a yes that is not named", Under::Unnamed), ("a yes that cannot be told", Under::Unknown)];
    for (what, after) in cases {
        let (of_a, bytes_of_a) = pictured_in("w-a");
        let stand = Stand::new(true, Ok(of_a));
        stand.is_lent_under(yes("yes-a"));
        stand.is_lent_under_after_the_answer(after);
        let server = server_of(&stand);
        let answer = call(&server, json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
        let result = result_of(&answer);
        assert_eq!((result["isError"].clone(), code_of(result)), (json!(true), "stale_recipient".to_string()), "{what}: {answer}");
        assert!(pictures_in(&answer).is_empty() && !answer.to_string().contains(&bytes_of_a), "{what}: {answer}");
        assert_eq!(stand.asked().len(), 1, "{what}: made once");
    }
}

#[test]
fn a_window_whose_yes_cannot_be_told_is_asked_nothing_and_two_askings_that_both_failed_are_not_one_yes() {
    // Before the call: the window's process cannot say which yes the window is lent under, and nothing is asked of it.
    let (of_a, bytes_of_a) = pictured_in("w-a");
    let stand = Stand::new(true, Ok(of_a.clone()));
    stand.is_lent_under(Under::Unknown);
    let answer = call(&server_of(&stand), json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
    let result = result_of(&answer);
    assert_eq!((result["isError"].clone(), code_of(result)), (json!(true), "not_connected".to_string()), "{answer}");
    assert!(stand.asked().is_empty(), "no call was made for a yes that is not known: {:?}", stand.asked());
    assert!(pictures_in(&answer).is_empty() && !answer.to_string().contains(&bytes_of_a), "{answer}");

    // Before and after: a process that cannot be asked either time is no process that names one yes twice. The answer was made, and is not handed over; and it is not made again.
    let stand = Stand::new(true, Ok(of_a));
    stand.is_lent_under(Under::Unnamed);
    stand.is_lent_under_after_the_answer(Under::Unknown);
    let answer = call(&server_of(&stand), json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
    assert_eq!((result_of(&answer)["isError"].clone(), code_of(result_of(&answer))), (json!(true), "stale_recipient".to_string()), "{answer}");
    assert!(pictures_in(&answer).is_empty() && !answer.to_string().contains(&bytes_of_a), "{answer}");
    assert_eq!(stand.asked().len(), 1);
}

#[test]
fn an_answer_is_handed_over_while_the_window_is_lent_under_the_yes_that_it_was_made_under_and_a_process_that_names_none_is_served_as_before() {
    let (of_a, bytes_of_a) = pictured_in("w-a");
    let stand = Stand::new(true, Ok(of_a.clone()));
    stand.is_lent_under(yes("yes-a"));
    let server = server_of(&stand);
    for _ in 0..2 {
        let answer = call(&server, json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
        assert_eq!(pictures_in(&answer), [bytes_of_a.clone()], "a yes that stands is nothing to hold an answer back for: {answer}");
    }

    // A window's process that answers and names no yes (a host that was built before this) is asked what it was asked: whether a window is lent, before and after.
    let plain = Stand::new(true, Ok(of_a));
    let answer = call(&server_of(&plain), json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
    assert_eq!(pictures_in(&answer), [bytes_of_a], "{answer}");
    assert_eq!(plain.probes(), 2);
}

#[test]
fn a_window_that_does_not_answer_is_told_so_and_the_call_is_not_made_again() {
    let stand = Stand::new(true, Err(Lost::Unanswered("it hung up".to_string())));
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "act"}));
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert_eq!(code_of(result), "not_connected");
    let words = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(words.contains("it hung up") && words.contains("may have been done") && words.contains("told with your next call"), "{words}");
    assert_eq!(stand.asked().len(), 1);
}

#[test]
fn a_call_that_never_reached_the_window_says_that_nothing_was_asked_of_it() {
    let stand = Stand::new(true, Err(Lost::NotSent("it is not there".to_string())));
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "act"}));
    let result = result_of(&answer);
    assert_eq!((result["isError"].clone(), code_of(result)), (json!(true), "not_connected".to_string()), "{answer}");
    let words = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(words.contains("it is not there") && words.contains("Nothing was asked") && !words.contains("may have been done"), "{words}");
}

#[test]
fn one_picture_is_handed_over_as_a_part_of_its_own_and_nothing_else_of_the_answer_is() {
    let stand = Stand::new(true, Ok(with_picture()));
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "preview", "frame": "frame-1", "image": {}}));
    let result = result_of(&answer);
    let mut keys: Vec<&str> = result.as_object().expect("a result").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["content", "isError"], "no structuredContent, which Codex reads alone and leaves the picture out of: {answer}");
    assert_eq!(
        result["content"],
        json!([
            { "type": "text", "text": "{\"ok\":true,\"reason\":\"a picture of the frame\"}" },
            { "type": "image", "data": PICTURE, "mimeType": "image/png" },
        ]),
        "the words, and one picture with its three keys and no path"
    );
    assert!(!answer.to_string().contains("/tmp/shot.png"), "{answer}");
}

#[test]
fn a_picture_whose_data_is_not_base64_is_not_handed_over_and_an_answer_without_words_is_not_one() {
    let path_as_data = json!({
        "content": [{ "type": "text", "text": "{\"ok\":true}" }, { "type": "image", "data": "/tmp/shot.png", "mimeType": "image/png" }],
        "isError": false,
    });
    let stand = Stand::new(true, Ok(path_as_data));
    let server = server_of(&stand);
    let answer = call(&server, json!({"op": "preview"}));
    assert_eq!(result_of(&answer)["content"].as_array().map(Vec::len), Some(1), "words only: {answer}");
    assert!(!answer.to_string().contains("/tmp/shot.png"), "{answer}");

    for not_a_result in [
        json!({ "hello": 1 }),
        json!({ "content": [{ "type": "image", "data": PICTURE, "mimeType": "image/png" }], "isError": false }),
        json!({ "content": "words", "isError": false }),
        json!({ "content": [{ "type": "text", "text": "x" }] }),
    ] {
        *stand.answer.lock().unwrap() = Ok(not_a_result.clone());
        let answer = call(&server, json!({"op": "preview"}));
        assert_eq!((result_of(&answer)["isError"].clone(), code_of(result_of(&answer))), (json!(true), "bad_answer".to_string()), "{not_a_result}: {answer}");
    }
}

#[test]
fn a_call_that_the_hold_ends_before_the_window_answers_says_so_and_hands_nothing_over() {
    let (release, gate) = mpsc::channel();
    let stand = Stand::new(true, Ok(with_picture()));
    *stand.gate.lock().unwrap() = Some(gate);
    let window: Arc<dyn Lent> = stand.clone();
    let server = Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window)).with_hold(Some(Duration::from_millis(60)));
    let answer = call(&server, json!({"op": "act"}));
    let result = result_of(&answer);
    assert_eq!(result["isError"], false, "the hold ended the wait: nothing went wrong ({answer})");
    let words = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(words.contains("op preview") && words.contains("not known"), "{words}");
    assert!(!answer.to_string().contains(PICTURE), "{answer}");
    assert!(words.contains("next call"), "a step that is carried out later is told with the next call: {words}");
    // The window's call is told to stop waiting and lets go of the window's process, which then finds nobody to tell and keeps what the step came to for the Thread.
    assert!(stand.gave_up_soon(), "the call was left waiting for an answer that nobody takes");
    assert_eq!(stand.asked().len(), 1, "and was made once");
    drop(release);
}

// Mended to a new fact: a call whose client took it back before it was made used to be made all the same and let go of at once, which is a call that the window carries out and keeps the result of
// for whoever it finds at the Thread next. It is not made now (the next two tests); this one is the call that the client takes back while the window has it.
#[test]
fn a_call_that_the_client_takes_back_while_the_window_has_it_lets_go_of_it_and_hands_nothing_over() {
    let (release, gate) = mpsc::channel();
    let stand = Stand::new(true, Ok(with_picture()));
    *stand.gate.lock().unwrap() = Some(gate);
    let server = server_of(&stand);
    let cancel = Cancel::default();
    let taking_back = {
        let (cancel, stand) = (Arc::clone(&cancel), Arc::clone(&stand));
        std::thread::spawn(move || {
            let began = std::time::Instant::now();
            while stand.asked().is_empty() && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)) {
                std::thread::sleep(Duration::from_millis(10));
            }
            cancel.store(true, Ordering::SeqCst);
        })
    };
    let answer = server.answer(&call_message(json!({"op": "act"})), &cancel).expect("an answer");
    taking_back.join().expect("the client's thread ends");
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert!(!answer.to_string().contains(PICTURE), "{answer}");
    assert!(stand.gave_up_soon(), "the call let go of the window when the client took it back");
    assert_eq!(stand.asked().len(), 1, "and was made once");
    drop(release);
}

#[test]
fn a_call_that_the_client_had_taken_back_before_it_was_made_is_never_made_and_hands_nothing_over() {
    let stand = Stand::new(true, Ok(with_picture()));
    let server = server_of(&stand);
    let cancel = Cancel::default();
    cancel.store(true, Ordering::SeqCst);
    let answer = server.answer(&call_message(json!({"op": "act"})), &cancel).expect("an answer");
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert!(!answer.to_string().contains(PICTURE), "{answer}");
    assert!(stand.asked().is_empty(), "the window was never asked: a call that arrives after its door was shut is not carried out for whoever the window is lent to by then");
    assert!(!stand.gave_up.load(Ordering::SeqCst), "there was no call to let go of");
}

#[test]
fn a_call_that_the_client_gives_up_while_the_window_is_asked_whether_it_is_lent_is_not_made_either() {
    let stand = Stand::new(true, Ok(with_picture()));
    let cancel = Cancel::default();
    *stand.cancels_when_asked.lock().unwrap() = Some(Arc::clone(&cancel));
    let server = server_of(&stand);
    let answer = server.answer(&call_message(json!({"op": "act"})), &cancel).expect("an answer");
    let result = result_of(&answer);
    assert_eq!(result["isError"], true, "{answer}");
    assert!(!answer.to_string().contains(PICTURE), "{answer}");
    assert!(stand.asked().is_empty(), "the call was given up before it was made, and was not made");
    assert_eq!(stand.probes(), 1, "the window was asked once whether it is lent, and not again for an answer that there was none of");
}

#[test]
fn a_call_that_was_answered_is_not_told_to_give_up_while_it_waits_for_the_window() {
    let (release, gate) = mpsc::channel();
    let stand = Stand::new(true, Ok(looked()));
    *stand.gate.lock().unwrap() = Some(gate);
    let server = server_of(&stand);
    // The person takes a moment (the call waits at the gate for a time longer than the server looks at it), and then answers.
    let waiting = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        release.send(()).expect("the call waits for it");
    });
    let answer = call(&server, json!({"op": "preview"}));
    waiting.join().expect("the waiting thread ends");
    assert_eq!(result_of(&answer)["isError"], false, "{answer}");
    assert!(!stand.gave_up.load(Ordering::SeqCst), "a call that is waited for to its answer is not told to stop");
}

#[test]
fn a_change_of_what_is_lent_is_told_once_and_only_to_a_client_that_was_sent_a_list() {
    let stand = Stand::new(false, Ok(looked()));
    let server = server_of(&stand);
    stand.lend(true);
    assert!(!server.check_window_changed(), "no list was sent: there is nothing to put right");
    assert!(listed_names(&server).iter().any(|name| name == window::NAME));
    assert!(!server.check_window_changed(), "the client was told what is so");
    stand.lend(false);
    assert!(server.check_window_changed(), "the window was taken back after the client was told of it");
    assert!(!server.check_window_changed(), "told once");
    stand.lend(true);
    assert!(server.check_window_changed(), "lent again");
}

#[test]
fn each_stream_of_the_door_is_told_of_a_change_once_and_apart_from_the_others_and_from_the_stdio_line() {
    let stand = Stand::new(false, Ok(looked()));
    let server = server_of(&stand);
    // A list was sent while nothing was lent: a stream begins from that.
    assert!(!listed_names(&server).iter().any(|name| name == window::NAME));
    let (mut first, mut second) = (server.watch_window(), server.watch_window());
    assert!(!server.window_moved(&mut first), "nothing changed");
    stand.lend(true);
    assert!(server.window_moved(&mut first), "lent after the stream opened");
    assert!(!server.window_moved(&mut first), "told once");
    assert!(server.window_moved(&mut second), "the other stream has its own: it was not told by the first");
    assert!(server.check_window_changed(), "and the one line of the stdio server is not used up by the streams");
    // A client listed the tools while the window was lent, it was taken back, and only then did its stream open: it is told what its list lacks.
    assert!(listed_names(&server).iter().any(|name| name == window::NAME));
    stand.lend(false);
    let mut late = server.watch_window();
    assert!(server.window_moved(&mut late), "a grant taken back between the last list and the stream is told as the stream begins");
    assert!(!server.window_moved(&mut late), "once");
}

/// What a server wrote, as a test reads it.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_change_is_said_to_the_client_as_a_change_of_its_list_and_only_once() {
    let stand = Stand::new(false, Ok(looked()));
    let server = server_of(&stand);
    let sink = Sink::default();
    let output: Box<dyn Write + Send> = Box::new(sink.clone());
    let out = Out { to: Mutex::new(output), log: None };
    listed_names(&server);
    announce_window(&server, &out);
    assert!(sink.0.lock().unwrap().is_empty(), "nothing changed");
    stand.lend(true);
    announce_window(&server, &out);
    let said = String::from_utf8(sink.0.lock().unwrap().clone()).expect("text");
    assert_eq!(serde_json::from_str::<Value>(said.trim()).expect("one JSON line"), json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}));
    announce_window(&server, &out);
    assert_eq!(sink.0.lock().unwrap().len(), said.len(), "told once");
}

#[test]
fn only_an_agent_that_is_offered_a_window_on_this_computer_has_a_tool_for_one() {
    use crate::vendors::VendorId;
    // Where this computer has no window to lend, or the agent is not one that is offered it, there is no window to ask for, and so no tool.
    assert!(window::relayed_for(VendorId::Pi).is_none());
    assert!(window::relayed_for(VendorId::Cursor).is_none());
    for agent in [VendorId::Claude, VendorId::Codex, VendorId::Omp] {
        assert_eq!(window::relayed_for(agent).is_some(), cfg!(target_os = "macos"), "{agent:?}");
    }
    assert_eq!(window::relayed_here().is_some(), cfg!(target_os = "macos"));
}

#[test]
fn a_plugin_tool_cannot_take_the_name_of_the_window_tool() {
    assert!(Server::new(&Options::default(), Box::new(Quiet)).own_tool_names().contains(&window::NAME));
}

#[cfg(unix)]
mod relayed {
    //! The question and the call as they go to the window's process over its socket: a process of the test's own listens and answers as the window's process does (the answer of the adapter,
    //! one line), and the server's side is the real one. Who is asking, and whether a window is lent to them, is that process's to say (`attended_host`); what is held here is that the server
    //! takes nothing for a lent window but the one refusal that says so.

    use super::*;
    use crate::mcp::window::{self, Lent, Lost, Under};
    use crate::screen::attended_agent::mcp::{PROBE, lent_under, says_lent};
    use crate::testkit::scratch::Scratch;
    use std::io::{BufRead, Write};
    use std::os::unix::net::UnixListener;
    use std::path::Path;

    /// A folder for the socket of a test, made so that the socket's whole path is within what the system takes.
    fn room(name: &str) -> Scratch {
        Scratch::for_socket_in(&std::env::temp_dir(), name, "y.sock")
    }

    /// A wait that nobody ends.
    fn patient() -> AtomicBool {
        AtomicBool::new(false)
    }

    /// The refusal that the adapter gives to a call that says a key of the host's, as the window's process answers it.
    fn host_key() -> String {
        refusal("host_key")
    }

    fn refusal(code: &str) -> String {
        let told = json!({ "ok": false, "reason": "a refusal", "evidence": { "code": code } });
        json!({ "content": [{ "type": "text", "text": told.to_string() }], "isError": true }).to_string()
    }

    /// The refusal that says that a window is lent, with the name of the yes that it is lent under, as the window's process puts it in its answer to the question.
    fn host_key_named(name: &str) -> String {
        let mut told: Value = serde_json::from_str(&host_key()).expect("a tool's answer");
        told["lent_under"] = json!(name);
        told.to_string()
    }

    /// A process that listens at `path` and answers each call with the line that `answer` makes of it. What it was told is kept. None where the place does not let a program listen on a socket.
    fn listening(path: &Path, answer: impl Fn(&str) -> Option<String> + Send + 'static) -> Option<Arc<Mutex<Vec<String>>>> {
        let listener = match UnixListener::bind(path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return None;
            }
            Err(error) => panic!("{error}"),
        };
        let heard = Arc::new(Mutex::new(Vec::new()));
        let told = Arc::clone(&heard);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut line = String::new();
                let _ = std::io::BufReader::new(&stream).read_line(&mut line);
                let line = line.trim().to_string();
                told.lock().unwrap().push(line.clone());
                if let Some(answer) = answer(&line) {
                    let _ = writeln!(stream, "{answer}");
                }
            }
        });
        Some(heard)
    }

    #[test]
    fn only_the_refusal_of_a_host_key_says_that_a_window_is_lent() {
        assert!(says_lent(&host_key()));
        assert!(says_lent(&format!("{}\n", host_key())));
        for other in [
            refusal("not_connected"),
            refusal("no_lease"),
            refusal("malformed"),
            refusal("bad_request"),
            looked().to_string(),
            "{\"content\":[{\"type\":\"text\",\"text\":\"not JSON\"}],\"isError\":true}".to_string(),
            "{\"isError\":true}".to_string(),
            "{}".to_string(),
            "not JSON".to_string(),
            String::new(),
        ] {
            assert!(!says_lent(&other), "{other}");
        }
        let refused_as_ok = host_key().replace("\"isError\":true", "\"isError\":false");
        assert!(!says_lent(&refused_as_ok), "a result that is not an error is no refusal: {refused_as_ok}");
    }

    #[test]
    fn a_window_is_lent_where_the_process_answers_the_question_with_that_refusal_and_in_no_other_case() {
        let scratch = room("wtool");
        let folder = scratch.create();
        let (yes, no, mute, absent) = (folder.join("y.sock"), folder.join("n.sock"), folder.join("m.sock"), folder.join("a.sock"));
        let Some(heard) = listening(&yes, |_| Some(host_key())) else { return };
        listening(&no, |_| Some(refusal("not_connected"))).expect("a second process listens");
        listening(&mute, |_| None).expect("a third process listens");
        assert!(window::Relayed::at(&yes).is_lent());
        assert_eq!(*heard.lock().unwrap(), [PROBE.to_string()], "what is asked is the one question, as the adapter has it");
        assert!(!window::Relayed::at(&no).is_lent(), "the process says that no window is lent");
        assert!(!window::Relayed::at(&mute).is_lent(), "the process hangs up without an answer");
        assert!(!window::Relayed::at(&absent).is_lent(), "no process listens: there is no window to lend, and nobody is asked");
    }

    #[test]
    fn a_call_goes_to_the_process_as_one_line_and_its_answer_comes_back_as_one() {
        let scratch = room("wcall");
        let folder = scratch.create();
        let (talks, hangs_up) = (folder.join("t.sock"), folder.join("h.sock"));
        let Some(heard) = listening(&talks, |line| Some(if line == PROBE { host_key() } else { looked().to_string() })) else { return };
        listening(&hangs_up, |_| None).expect("a second process listens");

        let lent = window::Relayed::at(&talks);
        let said = json!({"op": "preview", "scope": "window"});
        assert_eq!(lent.call(&said, &patient()), Ok(looked()));
        assert_eq!(*heard.lock().unwrap(), [said.to_string()]);

        let hung = window::Relayed::at(&hangs_up).call(&said, &patient());
        assert!(matches!(hung, Err(Lost::Unanswered(_))), "a process that hangs up after it was told gave no answer, and may have done what it was asked: {hung:?}");
        let nowhere = window::Relayed::at(&folder.join("none.sock")).call(&said, &patient());
        assert!(matches!(nowhere, Err(Lost::NotSent(_))), "nothing listens, so nothing was said: {nowhere:?}");
        let too_long = json!({"op": "act", "action": {"kind": "set_value", "value": "x".repeat(300 * 1024)}});
        assert!(matches!(lent.call(&too_long, &patient()), Err(Lost::NotSent(_))), "a call longer than the window's process takes is not sent");
        assert_eq!(heard.lock().unwrap().len(), 1, "and was never sent");
    }

    #[test]
    fn a_call_that_was_given_up_before_it_was_said_is_not_said() {
        let scratch = room("wprior");
        let folder = scratch.create();
        let path = folder.join("p.sock");
        let Some(heard) = listening(&path, |line| Some(if line == PROBE { host_key() } else { looked().to_string() })) else { return };
        let lent = window::Relayed::at(&path);
        let given_up = AtomicBool::new(true);
        let lost = lent.call(&json!({"op": "act"}), &given_up);
        assert!(matches!(lost, Err(Lost::NotSent(_))), "a call that was given up before it was said did nothing: {lost:?}");
        // The process takes the connections in the order that they came: the question that is put now is heard after any call that was said when it should not have been.
        assert!(lent.is_lent());
        assert_eq!(*heard.lock().unwrap(), [PROBE.to_string()], "nothing was said but the question");
    }

    #[test]
    fn a_call_that_is_given_up_lets_go_of_the_connection_so_that_the_window_finds_nobody_to_tell() {
        let scratch = room("wgive");
        let folder = scratch.create();
        let path = folder.join("g.sock");
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        let wait = crate::testkit::slack_for(Duration::from_secs(10));
        let (heard, heard_by_the_test) = mpsc::channel();
        let (closed, closed_for_the_test) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else { return };
            let _ = stream.set_read_timeout(Some(wait));
            let mut reader = std::io::BufReader::new(&stream);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            let _ = heard.send(line);
            // The window's process is with the person. What it learns when it has an answer is whether anybody still waits: a connection that was let go of reads as the end of the stream.
            let mut more = String::new();
            let _ = closed.send(matches!(reader.read_line(&mut more), Ok(0)));
        });
        let give_up = Arc::new(AtomicBool::new(false));
        let said = json!({"op": "act"});
        let calling = {
            let (give_up, path, said) = (Arc::clone(&give_up), path.clone(), said.clone());
            std::thread::spawn(move || window::Relayed::at(&path).call(&said, &give_up))
        };
        let line = heard_by_the_test.recv_timeout(wait).expect("the call reached the process");
        assert_eq!(line.trim(), said.to_string());
        give_up.store(true, Ordering::SeqCst);
        let lost = calling.join().expect("the call ends");
        assert!(matches!(lost, Err(Lost::Unanswered(_))), "a call that was said and given up may have been carried out: {lost:?}");
        assert_eq!(closed_for_the_test.recv_timeout(wait), Ok(true), "the connection was let go of, and the process finds nobody to tell");
    }

    #[test]
    fn a_server_of_the_real_socket_lists_the_tool_only_while_the_process_says_a_window_is_lent() {
        let scratch = room("wlist");
        let folder = scratch.create();
        let path = folder.join("w.sock");
        let lent = Arc::new(AtomicBool::new(false));
        let says = Arc::clone(&lent);
        let Some(_) = listening(&path, move |line| {
            Some(if line == PROBE {
                if says.load(Ordering::SeqCst) { host_key() } else { refusal("no_lease") }
            } else {
                looked().to_string()
            })
        }) else {
            return;
        };
        let window: Arc<dyn Lent> = Arc::new(window::Relayed::at(&path));
        let server = Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window));
        assert!(!listed_names(&server).iter().any(|name| name == window::NAME));
        lent.store(true, Ordering::SeqCst);
        assert!(listed_names(&server).iter().any(|name| name == window::NAME));
        let answer = call(&server, json!({"op": "preview"}));
        assert_eq!(result_of(&answer)["content"], looked()["content"], "{answer}");
        lent.store(false, Ordering::SeqCst);
        assert!(!listed_names(&server).iter().any(|name| name == window::NAME));
        assert_eq!(code_of(result_of(&call(&server, json!({"op": "preview"})))), "no_lease");
    }

    #[test]
    fn the_yes_that_a_window_is_lent_under_is_the_name_that_its_process_gives_and_no_other_word_of_an_answer() {
        let name = "0123456789abcdef";
        assert_eq!(lent_under(&host_key_named(name)), Some(Some(name.to_string())));
        assert_eq!(lent_under(&format!("{}\n", host_key_named(name))), Some(Some(name.to_string())));
        assert_eq!(lent_under(&host_key()), Some(None), "a process that says that a window is lent and names no yes is a build that gives no name");
        for not_a_name in ["", "0123456789abcde", "0123456789abcdef0", "0123456789abcdeg", "../../../../x.sock"] {
            assert_eq!(lent_under(&host_key_named(not_a_name)), None, "{not_a_name}: it is no name that can be trusted, which is not the same as none");
        }
        let mut odd: Value = serde_json::from_str(&host_key()).expect("a tool's answer");
        odd["lent_under"] = json!(7);
        assert_eq!(lent_under(&odd.to_string()), None, "a name that is no text");
        // Only the answer that says that a window is lent can name the yes that it is lent under.
        let mut not_lent: Value = serde_json::from_str(&refusal("no_lease")).expect("a tool's answer");
        not_lent["lent_under"] = json!(name);
        assert_eq!(lent_under(&not_lent.to_string()), None);
        assert_eq!(lent_under("not JSON"), None);
    }

    #[test]
    fn what_a_process_said_of_the_yes_is_a_name_or_none_or_not_known_and_only_a_build_that_gives_no_name_is_served_as_before() {
        let name = "0123456789abcdef";
        assert_eq!(Under::of_the_answer(&host_key_named(name)), Under::Named(name.to_string()));
        assert_eq!(Under::of_the_answer(&host_key()), Under::Unnamed);
        for not_known in [host_key_named("not a name"), refusal("no_lease"), refusal("not_connected"), looked().to_string(), "not JSON".to_string(), String::new()] {
            assert_eq!(Under::of_the_answer(&not_known), Under::Unknown, "{not_known}");
        }
    }

    #[test]
    fn a_process_that_cannot_be_asked_is_told_apart_from_one_that_gives_no_name() {
        let scratch = room("wunder");
        let folder = scratch.create();
        let (named, unnamed, mute, refuses, absent) = (folder.join("n.sock"), folder.join("u.sock"), folder.join("m.sock"), folder.join("r.sock"), folder.join("a.sock"));
        let Some(_) = listening(&named, |_| Some(host_key_named("0123456789abcdef"))) else { return };
        listening(&unnamed, |_| Some(host_key())).expect("a second process listens");
        listening(&mute, |_| None).expect("a third process listens");
        listening(&refuses, |_| Some(refusal("no_lease"))).expect("a fourth process listens");
        assert_eq!(window::Relayed::at(&named).lent_under(), Under::Named("0123456789abcdef".to_string()));
        assert_eq!(window::Relayed::at(&unnamed).lent_under(), Under::Unnamed, "a build that gives no name answers, and is served as before");
        for (what, path) in [("hangs up", &mute), ("says that no window is lent", &refuses), ("is not there", &absent)] {
            assert_eq!(window::Relayed::at(path).lent_under(), Under::Unknown, "a process that {what} names no yes, and two such askings are not one yes");
        }
    }

    #[test]
    fn a_list_is_told_to_the_process_by_one_line_of_the_host_key_and_a_process_that_is_not_there_is_told_nothing() {
        use crate::screen::attended_agent::mcp::{listed_line, listed_of};
        let scratch = room("wlisted");
        let folder = scratch.create();
        let (there, absent) = (folder.join("t.sock"), folder.join("a.sock"));
        let Some(heard) = listening(&there, |_| Some(host_key())) else { return };
        let name = "0123456789abcdef";
        window::Relayed::at(&there).client_listed(name);
        window::Relayed::at(&absent).client_listed(name);
        let lines = heard.lock().unwrap().clone();
        assert_eq!(lines, [listed_line(name)], "one line to the process that listens: the host's key and the name of the yes, which is no call of the agent's");
        let said: Value = serde_json::from_str(&lines[0]).expect("a line is JSON");
        assert_eq!(listed_of(&said).as_deref(), Some(name));
        assert!(crate::screen::attended_agent::mcp::says_a_host_key(&said), "it says the host's key, so that whatever does not read it refuses it whole and it is no call of the agent's");
        // Only that line is a report: the key and one name that a yes has, and nothing else.
        for not_a_report in [json!({"v": 1}), json!({"v": 2, "listed": name}), json!({"v": 1, "listed": "0123456789abcde"}), json!({"v": 1, "listed": "0123456789abcdeg"}), json!({"v": 1, "listed": 7}), json!({"v": 1, "listed": name, "op": "preview"}), json!("0123456789abcdef")] {
            assert_eq!(listed_of(&not_a_report), None, "{not_a_report}");
        }
    }

    #[test]
    fn a_process_that_cannot_name_the_yes_is_asked_for_no_call_and_what_it_answered_to_one_is_not_handed_over() {
        let scratch = room("wblind");
        let folder = scratch.create();
        // How many of the questions are answered: the one whether a window is lent, and the one under which yes, before the call; then, after it, the same two.
        for (what, answered, code, made) in [
            ("cannot name the yes before the call", 1, "not_connected", 0),
            ("cannot name the yes after the call", 3, "stale_recipient", 1),
        ] {
            let path = folder.join(format!("b{answered}.sock"));
            let (of_a, bytes_of_a) = pictured_in("w-a");
            let asked = AtomicUsize::new(0);
            let Some(heard) = listening(&path, move |line| {
                if line != PROBE {
                    return Some(of_a.to_string());
                }
                (asked.fetch_add(1, Ordering::SeqCst) < answered).then(|| host_key_named("aaaaaaaaaaaaaaaa"))
            }) else {
                return;
            };
            let window: Arc<dyn Lent> = Arc::new(window::Relayed::at(&path));
            let server = Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window));
            let answer = call(&server, json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
            let result = result_of(&answer);
            assert_eq!((result["isError"].clone(), code_of(result)), (json!(true), code.to_string()), "{what}: {answer}");
            assert!(pictures_in(&answer).is_empty() && !answer.to_string().contains(&bytes_of_a), "{what}: no byte of the picture went on: {answer}");
            assert_eq!(heard.lock().unwrap().iter().filter(|line| line.as_str() != PROBE).count(), made, "{what}: the call was made as often as it should be, and never again");
        }
    }

    #[test]
    fn a_picture_that_the_process_made_under_one_yes_is_not_handed_over_once_it_names_another_and_the_next_call_is_given_one_picture_of_the_other() {
        let scratch = room("wyes");
        let folder = scratch.create();
        let path = folder.join("n.sock");
        let ((of_a, bytes_of_a), (of_b, bytes_of_b)) = (pictured_in("w-a"), pictured_in("w-b"));
        let (name, made) = (Arc::new(Mutex::new("aaaaaaaaaaaaaaaa")), AtomicUsize::new(0));
        let says = Arc::clone(&name);
        // The process names the yes at every question. It answers the first call with a picture of the first window, and moves to another yes as soon as it has: the person stopped and said yes again
        // while that answer was on its way to the server. What it answers after that is a picture of the other window.
        let Some(heard) = listening(&path, move |line| {
            Some(if line == PROBE {
                host_key_named(*says.lock().unwrap())
            } else if made.fetch_add(1, Ordering::SeqCst) == 0 {
                *says.lock().unwrap() = "bbbbbbbbbbbbbbbb";
                of_a.to_string()
            } else {
                of_b.to_string()
            })
        }) else {
            return;
        };
        let window: Arc<dyn Lent> = Arc::new(window::Relayed::at(&path));
        let server = Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(window));
        let calls = || heard.lock().unwrap().iter().filter(|line| line.as_str() != PROBE).count();

        let stale = call(&server, json!({"op": "preview", "frame": "frame-of-w-a", "image": {}}));
        let result = result_of(&stale);
        assert_eq!((result["isError"].clone(), code_of(result)), (json!(true), "stale_recipient".to_string()), "{stale}");
        assert!(pictures_in(&stale).is_empty() && !stale.to_string().contains(&bytes_of_a), "none of what the process answered went on: {stale}");
        assert_eq!(calls(), 1, "the call was made once");

        // The same session asks again, and is given what the process answers under the yes that it names now: one picture, of the other window.
        let fresh = call(&server, json!({"op": "preview", "frame": "frame-of-w-b", "image": {}}));
        assert_eq!(pictures_in(&fresh), [bytes_of_b.clone()], "{fresh}");
        assert_eq!(calls(), 2, "the second call is one more, and the first was not made again");

        // What the agent was handed in all: not one byte of the first window's picture, and exactly one picture, the other's.
        let output = [stale, fresh];
        assert!(output.iter().all(|reply| !reply.to_string().contains(&bytes_of_a)), "no byte of the first picture reached the agent");
        assert_eq!(output.iter().flat_map(pictures_in).collect::<Vec<_>>(), [bytes_of_b]);
    }
}
