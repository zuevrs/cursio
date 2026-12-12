//! The tool `request_secret` as the server serves it (b2752): listed only where an asker takes secrets, the request read and refused in words that say what
//! to mend, what the asker gives said as the tool's result with names in it and never a value, and a call that is taken back reaching the asker.

use super::ask::{Asker, Question, Said};
use super::secret::{self, Request};
use super::*;

/// A value that is made up for these tests: it is not a key of any service. It is given to nothing here; the tests that follow the value from the card to the file
/// are the engine's (`acp/tests/secret_request.rs`), and this layer must have no way to hold one.
const VALUE: &str = "sk-test-Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

/// An asker that takes secrets (or says it does not), is shown the requests it is given, and gives what it was told to give.
#[derive(Debug)]
struct Fixed {
    takes: bool,
    gives: Mutex<Result<Said, String>>,
    seen: Mutex<Vec<Request>>,
    cancelled: AtomicBool,
}

impl Fixed {
    fn giving(takes: bool, gives: Result<Said, String>) -> Arc<Fixed> {
        Arc::new(Fixed { takes, gives: Mutex::new(gives), seen: Mutex::new(Vec::new()), cancelled: AtomicBool::new(false) })
    }

    fn asked(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }
}

impl Asker for Fixed {
    fn ask(&self, _questions: &[Question], _cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        Ok(Said::Skipped)
    }

    fn takes_secrets(&self) -> bool {
        self.takes
    }

    fn secrets(&self, request: &Request, cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        self.seen.lock().unwrap().push(request.clone());
        self.cancelled.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
        self.gives.lock().unwrap().clone()
    }
}

/// The asker of an agent that asks its own questions (OpenCode 2, the unified Cursor Agent): it takes requests for secrets and no question at all.
#[derive(Debug)]
struct SecretsOnly;

impl Asker for SecretsOnly {
    fn ask(&self, _questions: &[Question], _cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        panic!("a question reached an asker that takes none");
    }

    fn takes_questions(&self) -> bool {
        false
    }

    fn takes_secrets(&self) -> bool {
        true
    }

    fn secrets(&self, _request: &Request, _cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        Ok(Said::Skipped)
    }
}

fn server_with(asker: Option<Arc<dyn Asker>>) -> Server {
    Server::new(&Options::default(), Box::new(NoRunner)).with_asker(asker)
}

fn say(server: &Server, message: Value) -> Value {
    server.answer(&message, &Cancel::default()).expect("an answer")
}

fn listed(server: &Server) -> Vec<Value> {
    let listed = say(server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    listed["result"]["tools"].as_array().expect("tools").clone()
}

fn listed_names(server: &Server) -> Vec<String> {
    listed(server).iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn call(server: &Server, arguments: Value) -> Value {
    say(server, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "request_secret", "arguments": arguments}}))
}

fn text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn is_error(answer: &Value) -> bool {
    answer["result"]["isError"].as_bool().unwrap_or(false)
}

#[test]
fn the_tool_is_listed_only_where_an_asker_takes_secrets_and_after_the_question_tool() {
    let plain = listed_names(&server_with(None));
    assert!(!plain.iter().any(|name| name == "request_secret"), "`cursio mcp` on its own has no one to ask: {plain:?}");
    // An asker of questions only: the tool that asks for a secret is not listed, so what such an asker lists is what it listed.
    let questions_only: Arc<dyn Asker> = Fixed::giving(false, Ok(Said::Skipped));
    let names = listed_names(&server_with(Some(questions_only)));
    assert!(names.iter().any(|name| name == "ask_user_question") && !names.iter().any(|name| name == "request_secret"), "{names:?}");
    // An asker that takes them: the tool, once, after everything that was listed before it.
    let both: Arc<dyn Asker> = Fixed::giving(true, Ok(Said::Skipped));
    let names = listed_names(&server_with(Some(both)));
    assert_eq!(names.iter().filter(|name| *name == "request_secret").count(), 1, "{names:?}");
    assert_eq!(names.last().map(String::as_str), Some("request_secret"), "{names:?}");
    assert_eq!(names[names.len() - 2], "ask_user_question", "{names:?}");
    assert_eq!(names[..names.len() - 2], plain[..], "the tools that were always there come first, in their order");
}

#[test]
fn an_asker_that_takes_secrets_and_no_questions_is_listed_the_one_tool_and_is_served_it_alone() {
    let plain = listed_names(&server_with(None));
    let server = server_with(Some(Arc::new(SecretsOnly)));
    let names = listed_names(&server);
    assert!(!names.iter().any(|name| name == "ask_user_question"), "an agent that asks its own questions is not told of ours: {names:?}");
    assert_eq!(names.last().map(String::as_str), Some("request_secret"), "{names:?}");
    assert_eq!(names[..names.len() - 1], plain[..], "what was always listed comes first, and the tool that asks for a secret after it");
    // The question tool is refused as an unknown tool is, and never reaches the asker (which would panic); the tool that asks for a secret is served.
    let refused = say(&server, json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": {"questions": []}}}));
    assert!(is_error(&refused) || refused.get("error").is_some(), "{refused}");
    let served = call(&server, json!({"names": ["OPENAI_API_KEY"]}));
    assert!(served.get("error").is_none(), "{served}");
}

#[test]
fn a_call_is_refused_by_the_server_where_no_asker_takes_secrets_as_an_unknown_tool_is() {
    for asker in [None, Some(Fixed::giving(false, Ok(Said::Skipped)) as Arc<dyn Asker>)] {
        let server = server_with(asker);
        let answer = call(&server, json!({"names": ["OPENAI_API_KEY"]}));
        assert!(is_error(&answer) || answer.get("error").is_some(), "{answer}");
        assert!(!text(&answer).contains("stored"), "{answer}");
    }
}

#[test]
fn the_words_of_the_tool_say_where_the_values_go_and_that_the_agent_is_not_given_them() {
    let both: Arc<dyn Asker> = Fixed::giving(true, Ok(Said::Skipped));
    let tools = listed(&server_with(Some(both)));
    let tool = tools.iter().find(|tool| tool["name"] == "request_secret").expect("listed");
    let words = tool["description"].as_str().expect("words");
    assert!(words.contains(crate::dotenv::FILE), "it says the file: {words}");
    assert!(words.contains("never the values") || words.contains("never ask for a value"), "it says the agent is not given them: {words}");
    assert_eq!(tool["inputSchema"]["required"], json!(["names"]));
    assert_eq!(tool["inputSchema"]["properties"]["names"]["maxItems"], secret::MOST_NAMES);
    assert!(tool["inputSchema"]["properties"].get("value").is_none() && tool["inputSchema"]["properties"].get("values").is_none(), "no argument can carry a value");
    assert_eq!(tool["annotations"]["destructiveHint"], false);
    assert!(!tool.to_string().contains(VALUE));
}

#[test]
fn a_request_is_read_and_a_bad_one_is_refused_in_words_that_say_what_to_mend_and_never_reaches_the_asker() {
    let asker = Fixed::giving(true, Ok(Said::Skipped));
    let server = server_with(Some(asker.clone() as Arc<dyn Asker>));
    let long_reason = "w".repeat(241);
    let nine: Vec<String> = (1..=9).map(|n| format!("KEY_{n}")).collect();
    let cases = [
        ("no names", json!({}), "`names`"),
        ("names that are not a list", json!({"names": "OPENAI_API_KEY"}), "`names`"),
        ("an empty list", json!({"names": []}), "at least one"),
        ("nine names", json!({"names": nine}), "up to 8"),
        ("a name that is a number", json!({"names": [7]}), "name 1"),
        ("a name that begins with a digit", json!({"names": ["1KEY"]}), "name 1"),
        ("a name with a dash", json!({"names": ["OPENAI-KEY"]}), "name 1"),
        ("a name with a space", json!({"names": ["A", "B C"]}), "name 2"),
        ("an empty name", json!({"names": [""]}), "name 1"),
        ("a name with an equals sign", json!({"names": ["A=B"]}), "name 1"),
        ("the same name twice", json!({"names": ["A", "A"]}), "twice"),
        ("a reason that is too long", json!({"names": ["A"], "reason": long_reason}), "`reason`"),
        ("a reason that is not text", json!({"names": ["A"], "reason": 5}), "`reason`"),
        ("a file that is not text", json!({"names": ["A"], "file": 5}), "`file`"),
        ("a file in another folder", json!({"names": ["A"], "file": "../.env"}), "`file`"),
        ("a file that is a path", json!({"names": ["A"], "file": "sub/.env"}), "`file`"),
        ("a file that is shared in the repository", json!({"names": ["A"], "file": ".env.example"}), "`file`"),
        ("a file that is not a dotenv file", json!({"names": ["A"], "file": "package.json"}), "`file`"),
        ("arguments that are not an object", json!("OPENAI_API_KEY"), "`names`"),
        ("arguments that are a list", json!(["OPENAI_API_KEY"]), "`names`"),
    ];
    for (what, arguments, mend) in cases {
        let answer = call(&server, arguments);
        let words = text(&answer);
        assert!(is_error(&answer), "{what}: {answer}");
        assert!(words.starts_with("request_secret: "), "{what}: {words}");
        assert!(words.contains(mend), "{what}: the words say what to mend ({mend}): {words}");
    }
    assert!(asker.asked().is_empty(), "no refused request reached the asker: {:?}", asker.asked());
}

#[test]
fn a_request_that_is_read_reaches_the_asker_as_it_is_with_the_file_that_the_tool_names_by_default() {
    let asker = Fixed::giving(true, Ok(Said::Skipped));
    let server = server_with(Some(asker.clone() as Arc<dyn Asker>));
    call(&server, json!({"names": [" OPENAI_API_KEY ", "STRIPE_KEY"], "reason": " to run the tests \u{7} "}));
    call(&server, json!({"names": ["A"], "file": ".env.local", "reason": null}));
    let seen = asker.asked();
    assert_eq!(
        seen,
        [
            Request { names: vec!["OPENAI_API_KEY".into(), "STRIPE_KEY".into()], reason: "to run the tests".into(), file: ".env".into() },
            Request { names: vec!["A".into()], reason: String::new(), file: ".env.local".into() },
        ]
    );
}

#[test]
fn what_the_asker_gives_is_said_as_the_tools_result_with_names_and_never_a_value() {
    let server_giving = |gives: Result<Said, String>| server_with(Some(Fixed::giving(true, gives) as Arc<dyn Asker>));
    let ask = json!({"names": ["OPENAI_API_KEY", "STRIPE_KEY"]});
    // Stored: the names and the file, and words that say the values are not shown.
    let stored = call(&server_giving(Ok(Said::Stored { file: ".env".into(), names: vec!["OPENAI_API_KEY".into(), "STRIPE_KEY".into()] })), ask.clone());
    assert!(!is_error(&stored), "{stored}");
    let said: Value = serde_json::from_str(&text(&stored)).expect("JSON");
    assert_eq!(said["stored"], json!(["OPENAI_API_KEY", "STRIPE_KEY"]));
    assert_eq!(said["file"], ".env");
    assert!(said["note"].as_str().is_some_and(|note| note.contains("not shown to you")), "{said}");
    assert_eq!(said.as_object().map(|object| object.len()), Some(3), "stored, file and note, and no member that could hold a value: {said}");
    // The person gave none: not an error, and nothing stored.
    let declined = call(&server_giving(Ok(Said::Skipped)), ask.clone());
    assert!(!is_error(&declined), "{declined}");
    let said: Value = serde_json::from_str(&text(&declined)).expect("JSON");
    assert_eq!((said["stored"].clone(), said["declined"].clone()), (json!([]), json!(true)), "{said}");
    // The hold ended and the card stays: the agent is told to call again with the same arguments.
    let pending = call(&server_giving(Ok(Said::Pending)), ask.clone());
    assert!(!is_error(&pending), "{pending}");
    assert_eq!(text(&pending), secret::PENDING);
    let said: Value = serde_json::from_str(secret::PENDING).expect("JSON");
    assert_eq!((said["pending"].clone(), said["call_again"].clone(), said["stored"].clone()), (json!(true), json!(true), json!([])));
    // Words of why not are the call's error, as the other tools say them.
    let failed = call(&server_giving(Err("the turn ended before the person answered".into())), ask.clone());
    assert!(is_error(&failed), "{failed}");
    assert_eq!(text(&failed), "request_secret: the turn ended before the person answered");
    // What an asker of questions gives is no answer to this tool.
    let wrong = call(&server_giving(Ok(Said::Answers(Vec::new()))), ask);
    assert!(is_error(&wrong), "{wrong}");
}

#[test]
fn a_call_that_is_taken_back_reaches_the_asker_as_one() {
    let asker = Fixed::giving(true, Err("the call was taken back".into()));
    let server = server_with(Some(asker.clone() as Arc<dyn Asker>));
    let cancel = Cancel::default();
    cancel.store(true, Ordering::SeqCst);
    let message = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "request_secret", "arguments": {"names": ["A"]}}});
    let answer = server.answer(&message, &cancel).expect("an answer");
    assert!(is_error(&answer), "{answer}");
    assert!(asker.cancelled.load(Ordering::SeqCst));
}

#[test]
fn two_calls_that_ask_for_the_same_names_of_the_same_file_are_one_whatever_the_reason() {
    let one = secret::request_of(&json!({"names": ["A", "B"], "reason": "for the tests"})).unwrap();
    let again = secret::request_of(&json!({"names": ["A", "B"], "reason": "to run the suite"})).unwrap();
    assert_eq!(secret::held_key(&one), secret::held_key(&again));
    let other_file = secret::request_of(&json!({"names": ["A", "B"], "file": ".env.local"})).unwrap();
    assert_ne!(secret::held_key(&one), secret::held_key(&other_file));
    let other_names = secret::request_of(&json!({"names": ["B", "A"]})).unwrap();
    assert_ne!(secret::held_key(&one), secret::held_key(&other_names), "the order is the order the person is asked in");
}

#[test]
fn hostile_arguments_never_panic_and_are_refused() {
    let server = server_with(Some(Fixed::giving(true, Ok(Said::Skipped)) as Arc<dyn Asker>));
    let long_name = "A".repeat(1_000_000);
    let many: Vec<Value> = (0..100_000).map(|n| json!(format!("K{n}"))).collect();
    let hostile = [
        json!({"names": [long_name]}),
        json!({"names": many}),
        json!({"names": [["A"]]}),
        json!({"names": [{"a": 1}]}),
        json!({"names": [null]}),
        json!({"names": ["A\u{0}B"]}),
        json!({"names": ["\u{202e}A"]}),
        json!({"names": ["\u{1F468}\u{200D}\u{1F469}"]}),
        json!({"names": ["A"], "file": "\u{0}"}),
        json!({"names": ["A"], "file": "x".repeat(100_000)}),
        json!({"names": ["A"], "reason": "r".repeat(1_000_000)}),
        Value::Null,
        json!(1),
    ];
    for arguments in hostile {
        let answer = call(&server, arguments);
        assert!(is_error(&answer), "{answer}");
    }
}
