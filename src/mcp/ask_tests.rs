//! The tool `ask_user_question` as the server serves it (build88 h4): listed only where there is someone to ask, the questions read and refused
//! in words that say what to mend, what the asker gives said as the tool's result, and a call that is taken back reaching the asker.

use super::ask::{Answer, Asker, OneModeTool, Opt, Question, Said};
use super::*;

/// An asker that is shown the questions it is given and gives what it was told to give.
#[derive(Debug)]
struct Fixed {
    gives: Mutex<Result<Said, String>>,
    seen: Mutex<Vec<Vec<Question>>>,
    cancelled: AtomicBool,
}

impl Fixed {
    fn giving(gives: Result<Said, String>) -> Arc<Fixed> {
        Arc::new(Fixed { gives: Mutex::new(gives), seen: Mutex::new(Vec::new()), cancelled: AtomicBool::new(false) })
    }

    fn asked(&self) -> Vec<Vec<Question>> {
        self.seen.lock().unwrap().clone()
    }
}

impl Asker for Fixed {
    fn ask(&self, questions: &[Question], cancel: &Cancel, _hold: Option<Duration>) -> Result<Said, String> {
        self.seen.lock().unwrap().push(questions.to_vec());
        self.cancelled.store(cancel.load(Ordering::SeqCst), Ordering::SeqCst);
        self.gives.lock().unwrap().clone()
    }
}

fn server_with(asker: Option<Arc<dyn Asker>>) -> Server {
    Server::new(&Options::default(), Box::new(NoRunner)).with_asker(asker)
}

fn say(server: &Server, message: Value) -> Value {
    server.answer(&message, &Cancel::default()).expect("an answer")
}

fn listed_names(server: &Server) -> Vec<String> {
    let listed = say(server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    listed["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn call(server: &Server, arguments: Value) -> Value {
    say(server, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": arguments}}))
}

fn text(answer: &Value) -> String {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn colour() -> Value {
    json!({"questions": [{
        "id": "colour", "header": "Colour", "question": "Which colour?",
        "options": [{"label": "Green", "description": "the calm one"}, {"label": "Red"}]
    }]})
}

#[test]
fn the_tool_is_listed_where_there_is_someone_to_ask_and_nowhere_else() {
    let names = listed_names(&server_with(None));
    assert!(!names.iter().any(|name| name == "ask_user_question"), "{names:?}");
    let asker: Arc<dyn Asker> = Fixed::giving(Ok(Said::Skipped));
    let names = listed_names(&server_with(Some(asker)));
    assert_eq!(names.iter().filter(|name| *name == "ask_user_question").count(), 1, "{names:?}");
    // After the tools of the level, so that the order of what an agent always had is the order it had.
    assert_eq!(names.last().map(String::as_str), Some("ask_user_question"), "{names:?}");
    // The same tools come before it, whoever is asked.
    assert_eq!(names[..names.len() - 1], listed_names(&server_with(None))[..]);
}

/// An asker of an agent whose card says that it has a question tool of its own in one mode (`own_question_tool`): the rest is `Fixed`.
#[derive(Debug)]
struct InOneMode(Arc<Fixed>, OneModeTool);

impl Asker for InOneMode {
    fn own_question_tool(&self) -> Option<OneModeTool> {
        Some(self.1)
    }

    fn ask(&self, questions: &[Question], cancel: &Cancel, hold: Option<Duration>) -> Result<Said, String> {
        self.0.ask(questions, cancel, hold)
    }
}

/// The words that a server lists for the tool, as its asker makes them.
fn words_listed_for(asker: Arc<dyn Asker>) -> String {
    let listed = say(&server_with(Some(asker)), json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    let tools = listed["result"]["tools"].as_array().expect("tools").clone();
    tools.iter().find(|tool| tool["name"] == "ask_user_question").expect("the tool is listed")["description"].as_str().expect("words").to_string()
}

#[test]
fn the_words_follow_what_the_asker_says_of_its_agents_own_question_tool_and_stay_as_they_were_when_it_says_nothing() {
    // An asker that says nothing of the kind (a Thread of an agent whose card has no such fact, and a test's own): the words of the day before,
    // which send a model to a question tool of its own first (b817).
    let plain = words_listed_for(Fixed::giving(Ok(Said::Skipped)));
    assert_eq!(plain, ask::listed()["description"].as_str().expect("words"));
    assert!(plain.contains("If you have a question tool of your own") && plain.contains("this tool is only for when you have none"), "{plain}");
    // One that says a tool and the one mode that has it: both are in the words, and the sentence that sends a model away from this tool is gone.
    let one = OneModeTool { tool: "ponder", mode: "Nightly" };
    let words = words_listed_for(Arc::new(InOneMode(Fixed::giving(Ok(Said::Skipped)), one)));
    assert!(words.contains("ponder is your own question tool in the Nightly mode only: there, use that one."), "{words}");
    assert!(words.contains("In every other mode you have no question tool of your own, and this is the question tool"), "{words}");
    assert!(!words.contains("only for when you have none") && !words.contains("AskUserQuestion"), "{words}");
    // What a card says is put in as it is said: a brace, a quote or a percent sign is a letter, never a hole of the words, and nothing panics.
    let odd = OneModeTool { tool: "a{}b{0}\"c\"", mode: "50% {x}" };
    let words = ask::listed_for(Some(&odd))["description"].as_str().expect("words").to_string();
    assert!(words.contains("a{}b{0}\"c\" is your own question tool in the 50% {x} mode only: there, use that one."), "{words}");
    // Only the words change: the name, the title, the schema and the notes of the tool are the same whoever is asked.
    let (mut without, mut with) = (ask::listed_for(None), ask::listed_for(Some(&one)));
    without.as_object_mut().expect("an object").remove("description");
    with.as_object_mut().expect("an object").remove("description");
    assert_eq!(without, with);
}

#[test]
fn a_server_with_no_one_to_ask_has_no_such_tool_to_call() {
    let answer = call(&server_with(None), colour());
    assert_eq!(answer["error"]["message"], "no tool ask_user_question", "{answer}");
}

#[test]
fn the_tool_says_what_it_takes_and_that_it_touches_nothing() {
    let asker: Arc<dyn Asker> = Fixed::giving(Ok(Said::Skipped));
    let server = server_with(Some(asker));
    let listed = say(&server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    let tool = listed["result"]["tools"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(tool["name"], "ask_user_question");
    assert_eq!(tool["inputSchema"]["required"], json!(["questions"]));
    let item = &tool["inputSchema"]["properties"]["questions"]["items"];
    assert_eq!(item["required"], json!(["id", "question", "options"]));
    assert_eq!(item["properties"]["multiSelect"]["type"], "boolean");
    assert_eq!(item["properties"]["options"]["items"]["required"], json!(["label"]));
    assert_eq!(tool["annotations"]["readOnlyHint"], true);
    assert_eq!(tool["annotations"]["destructiveHint"], false);
}

#[test]
fn the_read_only_level_has_it_too_for_it_asks_and_touches_nothing() {
    let options = Options::parse(&["--read-only".to_string()]).expect("an option");
    let asker: Arc<dyn Asker> = Fixed::giving(Ok(Said::Skipped));
    let names = listed_names(&Server::new(&options, Box::new(NoRunner)).with_asker(Some(asker)));
    assert!(names.iter().any(|name| name == "ask_user_question"), "{names:?}");
}

#[test]
fn a_call_gives_the_questions_as_they_were_read_to_the_asker_and_says_its_answers_as_json() {
    let asker = Fixed::giving(Ok(Said::Answers(vec![
        Answer { id: "colour".into(), selected: vec!["Green".into()], custom: None },
        Answer { id: "extras".into(), selected: vec!["A".into(), "B".into()], custom: Some("and C".into()) },
    ])));
    let server = server_with(Some(asker.clone()));
    let answer = call(
        &server,
        json!({"questions": [
            colour()["questions"][0].clone(),
            {"id": "extras", "question": "Which extras?", "multiSelect": true, "options": [{"label": "A"}, {"label": "B"}]},
        ]}),
    );
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    let said: Value = serde_json::from_str(&text(&answer)).expect("JSON in the text");
    assert_eq!(
        said,
        json!({"answers": [
            {"id": "colour", "selected": ["Green"]},
            {"id": "extras", "selected": ["A", "B"], "custom": "and C"},
        ]})
    );
    // Words of their own are `custom`, and where there are none the key is not there.
    assert!(said["answers"][0].get("custom").is_none(), "{said}");
    assert_eq!(
        asker.asked(),
        vec![vec![
            Question {
                id: "colour".into(),
                header: "Colour".into(),
                question: "Which colour?".into(),
                options: vec![Opt { label: "Green".into(), about: "the calm one".into() }, Opt { label: "Red".into(), about: String::new() }],
                multi: false,
            },
            Question {
                id: "extras".into(),
                header: String::new(),
                question: "Which extras?".into(),
                options: vec![Opt { label: "A".into(), about: String::new() }, Opt { label: "B".into(), about: String::new() }],
                multi: true,
            },
        ]]
    );
}

#[test]
fn a_person_who_went_by_the_questions_is_a_result_that_says_so_and_not_an_error() {
    let server = server_with(Some(Fixed::giving(Ok(Said::Skipped))));
    let answer = call(&server, colour());
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    let said: Value = serde_json::from_str(&text(&answer)).expect("JSON in the text");
    assert_eq!(said, json!({"answers": [], "skipped": true}));
}

#[test]
fn an_asker_that_has_no_answer_is_an_error_in_the_words_it_gave_and_never_an_empty_answer() {
    for words in ["cancelled", "nobody is here to answer"] {
        let server = server_with(Some(Fixed::giving(Err(words.to_string()))));
        let answer = call(&server, colour());
        assert_eq!(answer["result"]["isError"], true, "{answer}");
        assert_eq!(text(&answer), format!("ask_user_question: {words}"));
        assert!(!text(&answer).contains("selected"), "{answer}");
    }
}

#[test]
fn the_call_that_is_taken_back_is_known_to_the_asker() {
    let asker = Fixed::giving(Err("cancelled".to_string()));
    let server = server_with(Some(asker.clone()));
    let taken_back = Cancel::default();
    taken_back.store(true, Ordering::SeqCst);
    let message = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "ask_user_question", "arguments": colour()}});
    let _ = server.answer(&message, &taken_back);
    assert!(asker.cancelled.load(Ordering::SeqCst), "the flag that says the call was taken back is the asker's to see");
}

#[test]
fn questions_that_cannot_be_asked_are_refused_in_words_that_say_what_to_mend_and_nobody_is_asked() {
    let long = |n: usize| "x".repeat(n);
    let fine = |extra: Value| {
        let mut question = colour()["questions"][0].clone();
        for (key, value) in extra.as_object().unwrap() {
            question[key.as_str()] = value.clone();
        }
        json!({"questions": [question]})
    };
    let many: Vec<Value> = (0..9).map(|n| json!({"id": format!("q{n}"), "question": "?", "options": [{"label": "a"}]})).collect();
    let options: Vec<Value> = (0..13).map(|n| json!({"label": format!("o{n}")})).collect();
    let cases: Vec<(Value, &str)> = vec![
        (Value::Null, "it needs `questions`"),
        (json!({}), "it needs `questions`"),
        (json!({"questions": "x"}), "it needs `questions`"),
        (json!({"questions": []}), "at least one question"),
        (json!({"questions": many}), "up to 8 questions"),
        (json!({"questions": [7]}), "question 1 is not an object"),
        (json!({"questions": [null]}), "question 1 is not an object"),
        (fine(json!({"id": ""})), "needs an `id`"),
        (fine(json!({"id": 5})), "needs an `id`"),
        (fine(json!({"id": long(65)})), "needs an `id`"),
        (fine(json!({"question": ""})), "needs `question`"),
        (fine(json!({"question": long(601)})), "needs `question`"),
        (fine(json!({"question": ["a"]})), "needs `question`"),
        (fine(json!({"header": long(41)})), "`header`"),
        (fine(json!({"header": 3})), "`header`"),
        (fine(json!({"options": []})), "no options to choose from"),
        (fine(json!({"options": "yes or no"})), "needs `options`"),
        (fine(json!({"options": options})), "13 options and the most is 12"),
        (fine(json!({"options": [{"description": "no label"}]})), "needs a `label`"),
        (fine(json!({"options": [{"label": long(121)}]})), "needs a `label`"),
        (fine(json!({"options": [{"label": "a"}, {"label": "a"}]})), "two options named `a`"),
        (fine(json!({"options": [{"label": "a", "description": long(241)}]})), "description"),
        (json!({"questions": [colour()["questions"][0].clone(), colour()["questions"][0].clone()]}), "two questions have the id `colour`"),
    ];
    for (given, wanted) in cases {
        let asker = Fixed::giving(Ok(Said::Skipped));
        let answer = call(&server_with(Some(asker.clone())), given.clone());
        assert_eq!(answer["result"]["isError"], true, "{given}: {answer}");
        let said = text(&answer);
        assert!(said.starts_with("ask_user_question: ") && said.contains(wanted), "{given}: {said}");
        assert!(asker.asked().is_empty(), "{given}: a question that cannot be asked was put to the person");
    }
}

#[test]
fn what_is_over_the_bounds_by_one_is_still_taken_and_a_person_s_screen_is_not_moved_by_the_words() {
    let asker = Fixed::giving(Ok(Said::Skipped));
    let server = server_with(Some(asker.clone()));
    let limit = json!({"questions": [{
        "id": "x".repeat(64), "header": "h".repeat(40), "question": "q".repeat(600),
        "options": [{"label": "l".repeat(120), "description": "d".repeat(240)}],
    }]});
    assert_eq!(call(&server, limit)["result"]["isError"], false);
    // A control sign is taken out (the colours and the cursor of a screen are not for an agent to move); a line break stays.
    let hostile = json!({"questions": [{
        "id": "a", "header": "\u{1b}[2JHead", "question": "Line one\nLine two \u{1b}]0;title\u{7}",
        "options": [{"label": "\u{1b}[31mRed\u{1b}[0m", "description": "bell\u{7}"}],
    }]});
    assert_eq!(call(&server, hostile)["result"]["isError"], false);
    let seen = asker.asked();
    let question = &seen[1][0];
    assert_eq!(question.header, "[2JHead");
    assert_eq!(question.question, "Line one\nLine two ]0;title");
    assert_eq!(question.options[0], Opt { label: "[31mRed[0m".into(), about: "bell".into() });
}
