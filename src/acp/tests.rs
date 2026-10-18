use super::*;
use crate::menu;

fn options(interactive: bool) -> Options {
    Options {
        command: vec!["/opt/fake/agent".into(), "--acp".into()],
        cwd: PathBuf::from("/work/project"),
        approve: Approve::Ask,
        prompt: None,
        once: false,
        auth: None,
        name: None,
        thoughts: false,
        interactive,
        color: false,
        width: 80,
        chat: false,
        resume: None,
        fork: None,
        list: false,
        tools: crate::config::ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
    }
}

/// What a sign-in that is run at the terminal adds to the agent's program: arguments, and variables that are set.
type Added = (Vec<String>, Vec<(String, String)>);

/// A conversation, as the one who has it sees it.
struct Talk {
    engine: Engine,
    now: Duration,
    screen: String,
    sent: Vec<Value>,
    told: Vec<Told>,
    chat: Vec<chat::Event>,
    exit: Option<i32>,
    /// The sign-ins it asked to have run at the terminal, with what each adds.
    logins: Vec<Added>,
}

impl Talk {
    fn new(options: Options) -> Talk {
        Talk {
            engine: Engine::new(options),
            now: Duration::ZERO,
            screen: String::new(),
            sent: Vec::new(),
            told: Vec::new(),
            chat: Vec::new(),
            exit: None,
            logins: Vec::new(),
        }
    }

    fn ev(&mut self, ev: Ev) {
        self.now += Duration::from_millis(50);
        for out in self.engine.on(ev, self.now) {
            match out {
                Out::Screen(text) => self.screen.push_str(&text),
                Out::Agent(line) => self.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
                Out::Told(told) => self.told.push(told),
                Out::Chat(event) => self.chat.push(event),
                Out::Exit(code) => self.exit = Some(code),
                Out::Login { args, env } => self.logins.push((args, env)),
            }
        }
    }

    fn later(&mut self, by: Duration) {
        self.now += by;
    }

    fn hears(&mut self, value: Value) {
        let message = parse(&value.to_string()).expect("a message");
        self.ev(Ev::Agent(message));
    }

    fn update(&mut self, update: Value) {
        self.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}));
    }

    fn types(&mut self, bytes: &[u8]) {
        for key in Decoder::default().feed(bytes) {
            self.ev(Ev::Key(key));
        }
    }

    fn sent_methods(&self) -> Vec<String> {
        self.sent
            .iter()
            .map(|value| text(value, "method").unwrap_or("(answer)").to_string())
            .collect()
    }

    /// Up to the point where it can be asked something.
    fn up(&mut self) {
        self.ev(Ev::Start);
        assert_eq!(self.sent[0]["method"], "initialize");
        self.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
            "agentCapabilities": {},
            "authMethods": [],
        }}));
        assert_eq!(self.sent[1]["method"], "session/new");
        self.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    }

    /// The screen as a person would read it.
    fn plain(&self) -> String {
        strip(&self.screen)
    }

    /// Whether nothing waits for the user.
    fn asks_is_empty(&self) -> bool {
        self.engine.asks.is_empty()
    }
}

/// Text without what colours and moves it.
fn strip(text: &str) -> String {
    let mut plain = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if ch != '\r' {
            plain.push(ch);
        }
    }
    plain
}

fn call(id: &str, title: &str, kind: &str, status: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": status})
}

fn said(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

fn permission_request(id: u64, call: &str, options: &[(&str, &str, &str)]) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": call},
        "options": options.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }})
}

const ALLOW_OR_NOT: [(&str, &str, &str); 3] = [
    ("once", "Allow once", "allow_once"),
    ("always", "Always allow", "allow_always"),
    ("no", "Reject", "reject_once"),
];

#[test]
fn a_message_is_read_for_what_it_is() {
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":3,"method":"session/request_permission","params":{"a":1}}"#),
        Some(Message::Request { id: json!(3), method: "session/request_permission".into(), params: json!({"a": 1}) })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#),
        Some(Message::Notice { method: "session/update".into(), params: json!({}) })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":"x","method":"m"}"#),
        Some(Message::Request { id: json!("x"), method: "m".into(), params: Value::Null })
    );
    assert_eq!(
        parse(r#"{"jsonrpc":"2.0","id":1,"result":{"sessionId":"s"}}"#),
        Some(Message::Response { id: json!(1), result: Ok(json!({"sessionId": "s"})) })
    );
    let Some(Message::Response { result: Err(failure), .. }) =
        parse(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Auth required","data":{"details":"no token"}}}"#)
    else {
        panic!("an error");
    };
    assert_eq!((failure.code, failure.said().as_str()), (-32000, "Auth required (no token)"));
    // Not messages: what a program prints when it starts.
    assert_eq!(parse("Loading..."), None);
    assert_eq!(parse(""), None);
    assert_eq!(parse("[1,2]"), None);
    assert_eq!(parse(r#"{"hello":1}"#), None);
}

#[test]
fn what_is_sent_is_one_line_of_json_rpc() {
    let line = request(7, "session/prompt", json!({"text": "a\nb"}));
    assert!(!line.contains('\n'));
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!((value["jsonrpc"].as_str(), value["id"].as_u64()), (Some("2.0"), Some(7)));
    assert_eq!(value["params"]["text"], "a\nb");
    let answer: Value = serde_json::from_str(&reply(&json!("abc"), json!({"ok": true}))).unwrap();
    assert_eq!(answer["id"], "abc");
    let refusal: Value = serde_json::from_str(&refuse(&json!(1), NO_SUCH_METHOD, "no")).unwrap();
    assert_eq!(refusal["error"]["code"], -32601);
    let said: Value = serde_json::from_str(&notice("session/cancel", json!({"sessionId": "s"}))).unwrap();
    assert!(said.get("id").is_none());
}

#[test]
fn the_command_line_says_what_to_run_and_how() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--approve read --prompt hi --once -- gemini --experimental-acp"), false, false, 80).unwrap();
    assert_eq!(options.command, ["gemini", "--experimental-acp"]);
    assert_eq!(options.approve, Approve::Read);
    assert_eq!((options.prompt.as_deref(), options.once), (Some("hi"), true));
    // Without the dashes, the first word that is not an option is the agent.
    let options = parse_args(&words("--thoughts agent --flag"), true, true, 80).unwrap();
    assert_eq!(options.command, ["agent", "--flag"]);
    assert!(options.thoughts && options.interactive && options.color);
    // What an agent is run with is not mistaken for what this is.
    let options = parse_args(&words("-- agent --approve all"), false, false, 80).unwrap();
    assert_eq!((options.command.len(), options.approve), (3, Approve::Ask));
    // A name for the rail.
    let options = parse_args(&words("--name dsh -- agent"), false, false, 80).unwrap();
    assert_eq!(options.name.as_deref(), Some("dsh"));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().name, None);
    for bad in ["", "--bogus -- a", "--approve sometimes -- a", "--once -- a", "--approve", "--name", "--cwd /no/such/place -- a"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
    assert_eq!(parse_args(&words("--help"), false, false, 80).unwrap_err(), "");
    assert_eq!(Approve::parse("ALL"), Some(Approve::All));
    assert_eq!(Approve::parse("maybe"), None);
}

#[test]
fn it_begins_with_a_greeting_and_a_session_in_the_folder() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    let hello = &talk.sent[0];
    assert_eq!(hello["id"], 1);
    assert_eq!(hello["params"]["protocolVersion"], 1);
    assert_eq!(hello["params"]["clientInfo"]["name"], "cursio");
    // What it cannot do for the agent it says it cannot.
    assert_eq!(hello["params"]["clientCapabilities"]["terminal"], false);
    assert_eq!(hello["params"]["clientCapabilities"]["fs"]["readTextFile"], false);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
    }}));
    let session = &talk.sent[1];
    assert_eq!(session["method"], "session/new");
    assert_eq!(session["params"]["cwd"], "/work/project");
    assert_eq!(session["params"]["mcpServers"], json!([]));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let screen = talk.plain();
    assert!(screen.contains("Fake Agent 1.2"), "{screen}");
    assert!(screen.contains("/work/project"), "{screen}");
    assert!(screen.contains("\u{203a} "), "the prompt: {screen}");
    // Nothing is said of the pane until there is something to say: the
    // pane is not an agent that is done, only because it started.
    assert!(talk.told.is_empty());
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_is_called_what_it_was_named_and_not_what_it_says() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), name: Some("dsh".into()), ..options(false) });
    talk.up();
    assert_eq!(talk.told[0].agent.as_deref(), Some("dsh"));
    assert!(talk.plain().contains("dsh"), "{}", talk.plain());
    assert!(!talk.plain().contains("Fake Agent"), "{}", talk.plain());
}

#[test]
fn a_prompt_goes_to_the_agent_and_what_comes_of_it_is_shown_and_told() {
    let mut talk = Talk::new(Options { prompt: Some("fix the build".into()), once: true, ..options(false) });
    talk.up();
    let prompt = talk.sent[2].clone();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["id"], 3);
    assert_eq!(prompt["params"]["sessionId"], "s1");
    assert_eq!(prompt["params"]["prompt"], json!([{"type": "text", "text": "fix the build"}]));
    assert_eq!(talk.told.len(), 1);
    assert_eq!(talk.told[0].state, Some(AgentState::Working));
    assert_eq!(talk.told[0].task.as_deref(), Some("fix the build"));
    assert_eq!(talk.told[0].agent.as_deref(), Some("Fake Agent 1.2"));

    // It says it in pieces, takes a step, and says the rest.
    talk.update(said("Looking "));
    talk.update(said("at it.\n"));
    talk.update(call("t1", "Read src/lib.rs", "read", "pending"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.update(said("Fixed it.\nAll green."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));

    let screen = talk.plain();
    let at = |needle: &str| screen.find(needle).unwrap_or_else(|| panic!("{needle:?} in\n{screen}"));
    assert!(at("\u{203a} fix the build") < at("Looking at it."));
    assert!(at("Looking at it.") < at("\u{25cf} Read src/lib.rs"));
    assert!(at("\u{25cf} Read src/lib.rs") < at("Fixed it."));
    assert!(at("Fixed it.") < at("\u{2713} done"));
    // A step is on a line of its own, and set apart from the words.
    assert!(screen.contains("\n\n\u{25cf} Read src/lib.rs"), "{screen}");
    assert!(screen.contains("Fixed it.\nAll green.\n\n\u{2713} done"), "{screen}");

    let last = talk.told.last().unwrap();
    assert_eq!(last.state, Some(AgentState::Done));
    // What it ends on is what it said after its last step.
    assert_eq!(last.message.as_deref(), Some("Fixed it."));
    assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Read src/lib.rs")));
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn a_turn_that_did_not_end_well_says_so_and_the_exit_code_does() {
    for (reason, state, code) in [
        ("end_turn", AgentState::Done, 0),
        ("cancelled", AgentState::Done, 1),
        ("max_tokens", AgentState::Done, 1),
        ("max_turn_requests", AgentState::Done, 1),
        ("refusal", AgentState::Error, 1),
    ] {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
        talk.up();
        talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": reason}}));
        assert_eq!(talk.told.last().unwrap().state, Some(state), "{reason}");
        assert_eq!(talk.exit, Some(code), "{reason}");
    }
    // An error is the agent failing at it.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": "out of credit"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert!(talk.plain().contains("out of credit"), "{}", talk.plain());
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn what_is_said_in_messages_is_set_apart_and_what_is_said_in_pieces_is_not() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "first "}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "part"}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "m2", "content": {"type": "text", "text": "second"}}));
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "x", "mimeType": "image/png"}}));
    let screen = talk.plain();
    assert!(screen.contains("first part\n\nsecond"), "{screen}");
    assert!(screen.contains("[image]"), "{screen}");
}

#[test]
fn a_step_is_shown_when_it_begins_and_what_came_of_it_when_it_ends() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit src/lib.rs", "kind": "edit", "status": "in_progress",
        "content": [{"type": "diff", "path": "src/lib.rs", "oldText": "a\nb\nc\n", "newText": "a\nB\nB2\nc\n"}],
    }));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    talk.update(call("x1", "cargo test", "execute", "in_progress"));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": "test a ... ok\ntest b ... FAILED\n"}}],
    }));
    // Told again, it is not shown again.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "x1", "status": "failed"}));
    let screen = talk.plain();
    assert!(screen.contains("\u{25cf} Edit src/lib.rs  edit"), "{screen}");
    assert!(screen.contains("~ src/lib.rs"), "{screen}");
    assert!(screen.contains("- b\n"), "{screen}");
    assert!(screen.contains("+ B\n"), "{screen}");
    assert!(screen.contains("+ B2\n"), "{screen}");
    // What is the same at the start and at the end is not shown.
    assert!(!screen.contains("- a") && !screen.contains("+ a") && !screen.contains("- c"), "{screen}");
    assert!(screen.contains("\u{25cf} cargo test  execute"), "{screen}");
    assert!(screen.contains("\u{2717} failed"), "{screen}");
    assert!(screen.contains("\u{2502} test b ... FAILED"), "{screen}");
    assert_eq!(screen.matches("failed").count(), 1, "{screen}");
    // Every step is what it is doing, for the rail.
    let doing: Vec<_> = talk.told.iter().filter_map(|told| told.activity.as_deref()).collect();
    assert_eq!(doing, ["Edit src/lib.rs", "cargo test"]);
}

#[test]
fn a_change_is_told_line_by_line_with_a_little_around_it_and_what_is_between_counted() {
    let lines = |texts: &[&str]| texts.join("\n");
    // One line of a block changed: it is that line, with two on each side, and not the whole block.
    let old = lines(&["fn f() {", "    a();", "    b();", "    c();", "    d();", "    e();", "}"]);
    let new = old.replace("c();", "C();");
    assert_eq!(
        diff_lines(&old, &new),
        [
            Detail::Same("    a();".into()),
            Detail::Same("    b();".into()),
            Detail::Removed("    c();".into()),
            Detail::Added("    C();".into()),
            Detail::Same("    d();".into()),
            Detail::Same("    e();".into()),
        ]
    );
    // Two changes with a stretch between them: the stretch is counted, with two of its lines kept on each side.
    let old = lines(&["l0", "l1", "l2", "l3", "l4", "l5", "l6", "l7", "l8", "l9", "l10", "l11"]);
    let new = old.replace("l1\n", "x1\n").replace("l9\n", "x9\n");
    assert_eq!(
        diff_lines(&old, &new),
        [
            Detail::Same("l0".into()),
            Detail::Removed("l1".into()),
            Detail::Added("x1".into()),
            Detail::Same("l2".into()),
            Detail::Same("l3".into()),
            Detail::Skip(3),
            Detail::Same("l7".into()),
            Detail::Same("l8".into()),
            Detail::Removed("l9".into()),
            Detail::Added("x9".into()),
            Detail::Same("l10".into()),
            Detail::Same("l11".into()),
        ]
    );
    // A line put in the middle is that line alone; a file that is new is all of it; the same is nothing.
    assert_eq!(
        diff_lines("a\nb\nc\nd\n", "a\nb\nX\nc\nd\n"),
        [Detail::Same("a".into()), Detail::Same("b".into()), Detail::Added("X".into()), Detail::Same("c".into()), Detail::Same("d".into())]
    );
    assert_eq!(diff_lines("", "one\ntwo\n"), [Detail::Added("one".into()), Detail::Added("two".into())]);
    assert_eq!(diff_lines("same\n", "same\r\n"), Vec::<Detail>::new());
    // What is between is told in order, though a line is moved: the longest run that both have stays.
    let moved = diff_lines("a\nb\nc\n", "b\nc\na\n");
    assert_eq!(moved.iter().filter(|detail| matches!(detail, Detail::Same(_))).count(), 2, "{moved:?}");
    // Texts that are long where they differ are not compared line by line (that is slow), and are shown as they are.
    let long_old: String = (0..500).map(|n| format!("old {n}\n")).collect();
    let long_new: String = (0..500).map(|n| format!("new {n}\n")).collect();
    let long = diff_lines(&long_old, &long_new);
    assert_eq!((long.len(), long[0].clone(), long[500].clone()), (1000, Detail::Removed("old 0".into()), Detail::Added("new 0".into())));
}

#[test]
fn a_terminal_shows_what_changed_and_how_much_more_there_is_and_a_change_is_let_have_more_lines() {
    let mut details = vec![Detail::File("a.rs".into()), Detail::Same("x".into())];
    details.extend((0..20).map(|n| Detail::Removed(format!("old {n}"))));
    details.extend([Detail::Added("new".into()), Detail::Skip(3), Detail::More(5)]);
    let shown = glance(&details);
    assert_eq!(shown.len(), MOST_DETAIL * 2 + 1);
    assert_eq!(shown[0], Detail::File("a.rs".into()));
    assert!(!shown.iter().any(|detail| matches!(detail, Detail::Same(_) | Detail::Skip(_))));
    // 1 file, 20 gone and 1 new are 22 lines, 16 shown; and 5 were beyond them already.
    assert_eq!(shown.last(), Some(&Detail::More(22 - MOST_DETAIL * 2 + 5)));
    // The cap that the engine keeps is wider for a change than for what was printed.
    let printed: Vec<Detail> = (0..30).map(|n| Detail::Output(format!("line {n}"))).collect();
    assert_eq!(cap(printed).len(), MOST_DETAIL * 2 + 1);
    let changed: Vec<Detail> = (0..30).map(|n| Detail::Added(format!("line {n}"))).collect();
    assert_eq!(cap(changed).len(), 30);
    let many: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
    assert_eq!(cap(many).last(), Some(&Detail::More(60 - MOST_DETAIL * 5)));
}

fn printed_lines(count: usize) -> Vec<Detail> {
    (0..count).map(|n| Detail::Output(format!("line {n}"))).collect()
}

#[test]
fn what_was_printed_is_cut_in_its_middle_and_it_is_said_how_much_is_left_out() {
    // What a card shows is all of it, and so is one line more: a note that it is left out would take its room.
    for count in [0, 1, HEAD + TAIL, HEAD + TAIL + 1] {
        assert_eq!(cap(printed_lines(count)), printed_lines(count), "{count}");
        assert!(!is_cut(&printed_lines(count)), "{count}");
    }
    // More than that has its first lines and its last, and how many are between.
    assert!(is_cut(&printed_lines(HEAD + TAIL + 2)));
    let capped = cap(printed_lines(60));
    assert_eq!(capped.len(), HEAD + TAIL + 1);
    assert_eq!(capped[HEAD - 1], Detail::Output(format!("line {}", HEAD - 1)));
    assert_eq!(capped[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(capped[HEAD + 1], Detail::Output(format!("line {}", 60 - TAIL)));
    assert_eq!(capped.last(), Some(&Detail::Output("line 59".into())));
    assert_eq!(chat::count_lines(&capped), (HEAD + TAIL, 60 - HEAD - TAIL));
    // A change to a file is not cut in its middle, and a terminal shows what a card does, with the end of it.
    let changed: Vec<Detail> = (0..60).map(|n| Detail::Added(format!("line {n}"))).collect();
    assert!(!is_cut(&changed) && !cap(changed).iter().any(|detail| matches!(detail, Detail::Left(_))));
    let shown = glance(&capped);
    assert_eq!(shown, capped);
}

#[test]
fn what_a_card_is_opened_to_is_far_more_than_it_shows_and_less_than_a_window_can_take() {
    assert_eq!(whole_of(&printed_lines(60)), printed_lines(60));
    let huge = whole_of(&printed_lines(5000));
    assert_eq!(huge.len(), WHOLE_HEAD + WHOLE_TAIL + 1);
    assert_eq!(huge[WHOLE_HEAD], Detail::Left(5000 - WHOLE_HEAD - WHOLE_TAIL));
    assert_eq!(huge.last(), Some(&Detail::Output("line 4999".into())));
    // Lines that are escapes, as a build in colour prints, are six times as long as JSON: fewer are kept, and the
    // event that tells them is short enough for a window to take, whatever the tool's id is.
    let dense: Vec<Detail> = (0..1000).map(|_| Detail::Output("\x1b[0m".repeat(40))).collect();
    let kept = whole_of(&dense);
    assert!(kept.len() < WHOLE_HEAD + WHOLE_TAIL && kept.len() > HEAD + TAIL, "{}", kept.len());
    let event = chat::Event::Output { id: "toolu_".repeat(20), lines: kept };
    let told = chat::event_command(&key(), &event).len();
    assert!(told < crate::osc::REPORT_LIMIT, "{told}");
    // The program keeps no more of them than it has room for.
    assert_eq!(Telling::weight(&event), 64 + 80 * match &event { chat::Event::Output { lines, .. } => lines.len(), _ => 0 });
}

#[test]
fn a_tool_that_printed_more_than_a_card_shows_has_its_first_and_last_lines_and_the_rest_to_open() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    let mut output: String = (0..59).map(|n| format!("test case_{n} ... ok\n")).collect();
    output.push_str("\ntest result: FAILED. 59 passed; 1 failed\n");
    talk.update(call("t1", "Run cargo test", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed",
        "content": [{"type": "content", "content": {"type": "text", "text": output}}]}));
    let told = talk.heard();
    let at = told.iter().position(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")).expect("it ended");
    let chat::Event::ToolEnded { ok: false, details, .. } = &told[at] else { panic!("{told:?}") };
    // The card has the first lines and the last ones, with a note of how many are not there (an empty line is no line).
    assert_eq!(details.len(), HEAD + TAIL + 1);
    assert_eq!(details[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(details.last(), Some(&Detail::Output("test result: FAILED. 59 passed; 1 failed".into())));
    // The rest is told right after it, as an event of its own, and has all sixty.
    let Some(chat::Event::Output { id, lines }) = told.get(at + 1) else { panic!("{told:?}") };
    assert_eq!(id, "t1");
    assert_eq!(lines.len(), 60);
    assert_eq!(lines[0], Detail::Output("test case_0 ... ok".into()));
    // The screen of the pane says what the card says, with the end of it.
    let screen = talk.plain();
    assert!(screen.contains("test result: FAILED") && screen.contains("44 lines left out"), "{screen}");
    assert!(!screen.contains("case_30 "), "{screen}");
    // A window that comes later is told both.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(again.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "t1")), "{again:?}");
    assert!(again.iter().any(|event| matches!(event, chat::Event::Output { id, lines } if id == "t1" && lines.len() == 60)), "{again:?}");
    // What is short enough for a card has no more to open to.
    talk.update(call("t2", "Run ls", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "a\nb\nc\n"}}]}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t2")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Output { .. })), "{told:?}");
}

#[test]
fn a_plan_that_the_agent_sends_is_told_to_a_window_that_says_how_far_it_has_come() {
    let mut talk = Talk::new(Options { prompt: Some("fix it".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    let mut tell = |talk: &mut Talk| {
        for event in talk.heard() {
            log.apply(event);
        }
        log.progress().map(|progress| (progress.done, progress.of, progress.doing))
    };
    assert_eq!(tell(&mut talk), None);
    let plan = |first: &str, second: &str| {
        json!({"sessionUpdate": "plan", "entries": [
            {"content": "Read the code", "priority": "high", "status": first},
            {"content": "Fix the bug", "priority": "high", "status": second},
        ]})
    };
    talk.update(plan("in_progress", "pending"));
    assert_eq!(tell(&mut talk), Some((0, 2, Some("Read the code".to_string()))));
    // The same again is no news; as it goes on, it is the one plan with its step that is at work now.
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("completed", "in_progress"));
    assert_eq!(tell(&mut talk), Some((1, 2, Some("Fix the bug".to_string()))));
    // The turn ends with a step not taken: the agent is not at work on it any more.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(tell(&mut talk), None);
}

#[test]
fn how_much_of_its_context_a_session_uses_and_what_it_cost_is_told_to_a_window_when_it_changes() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    let usage = |used: u64, cost: Value| json!({"sessionUpdate": "usage_update", "used": used, "size": 200000, "cost": cost});
    talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
    let first = chat::Event::Usage { used: 42_000, size: 200_000, cost: Some(chat::Cost { amount: 0.31, currency: "USD".into() }) };
    assert_eq!(talk.heard(), [first]);
    // The same again is no news; what is not the same is, in whatever number it is said.
    talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
    assert!(talk.heard().is_empty());
    talk.update(json!({"sessionUpdate": "usage_update", "used": 50_000.0, "size": 200_000}));
    assert_eq!(talk.heard(), [chat::Event::Usage { used: 50_000, size: 200_000, cost: None }]);
    // A cost has its amount and its currency or it is left out; an update that has not both counts is not taken.
    talk.update(usage(51_000, json!({"amount": 0.4})));
    assert_eq!(talk.heard(), [chat::Event::Usage { used: 51_000, size: 200_000, cost: None }]);
    talk.update(json!({"sessionUpdate": "usage_update", "used": 52_000}));
    talk.update(json!({"sessionUpdate": "usage_update", "used": "many", "size": 200_000}));
    assert!(talk.heard().is_empty());
    // A window that comes later is told what it is now, after what the agent is and before the conversation.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    assert_eq!(again.iter().filter(|event| matches!(event, chat::Event::Usage { .. })).count(), 1, "{again:?}");
    assert!(again.contains(&chat::Event::Usage { used: 51_000, size: 200_000, cost: None }), "{again:?}");
    // It is no part of what the screen of the program says; and an agent that never says it has nothing told.
    assert!(!talk.plain().contains("51000") && !talk.plain().contains("200000"), "{}", talk.plain());
    let mut quiet = Talk::new(chatty());
    quiet.up();
    quiet.update(said("Hello"));
    assert!(!quiet.heard().iter().any(|event| matches!(event, chat::Event::Usage { .. })));
}

#[test]
fn a_plan_is_shown_when_it_changes() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    let plan = |first: &str, second: &str| {
        json!({"sessionUpdate": "plan", "entries": [
            {"content": "Read the code", "priority": "high", "status": first},
            {"content": "Fix the bug", "priority": "high", "status": second},
        ]})
    };
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("completed", "in_progress"));
    let screen = talk.plain();
    assert_eq!(screen.matches("Read the code").count(), 2, "{screen}");
    assert!(screen.contains("\u{25b8} Read the code") && screen.contains("\u{25cb} Fix the bug"), "{screen}");
    assert!(screen.contains("\u{2713} Read the code") && screen.contains("\u{25b8} Fix the bug"), "{screen}");
    // How far it has come is said over the steps.
    assert!(screen.contains("Steps 0/2\n") && screen.contains("Steps 1/2\n"), "{screen}");
    // The new plan is set apart from the one it replaces.
    assert!(screen.contains("\u{25cb} Fix the bug\n\n  Steps 1/2\n  \u{2713} Read the code"), "{screen}");
}

#[test]
fn what_an_agent_writes_in_markdown_is_said_as_a_terminal_can_say_it() {
    let look = Look { color: true };
    assert_eq!(look.markdown("# The plan"), "\x1b[1mThe plan\x1b[0m");
    assert_eq!(look.markdown("### With `code`"), "\x1b[1mWith \x1b[36mcode\x1b[0m\x1b[0m");
    assert_eq!(look.markdown("- item with `code`"), "\u{2022} item with \x1b[36mcode\x1b[0m");
    assert_eq!(look.markdown("  * nested **bold** end"), "  \u{2022} nested \x1b[1mbold\x1b[0m end");
    // What is not Markdown is as it was, and so is a mark that is not closed or has nothing in it.
    for plain in ["1. Inspect the sizing.", "#hashtag", "a ` b", "**", "``", "x ** y", "snake_case and *star"] {
        assert_eq!(look.markdown(plain), plain, "{plain}");
    }
    // Where there is no colour it is left as it was written.
    let plain = Look { color: false };
    assert_eq!(plain.markdown("# The plan\n- `x` **y**"), "# The plan\n- `x` **y**");
}

#[test]
fn a_plan_is_shown_in_markdown_with_its_code_set_apart() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": 80, "method": "cursor/create_plan", "params": {
        "toolCallId": "p9", "name": "Tidy", "plan": "# Steps\n- `a` **first**\n```\n- not a bullet\n```\n- last",
    }}));
    // Plain, as a person would read it in a file.
    let screen = talk.plain();
    assert!(screen.contains("Plan: Tidy") && screen.contains("# Steps") && screen.contains("- `a` **first**"), "{screen}");
    assert!(screen.contains("- not a bullet") && screen.contains("- last"), "{screen}");
}

#[test]
fn thoughts_are_a_word_unless_they_are_asked_for() {
    let thought = |text: &str| json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}});
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(thought("secret "));
    talk.update(thought("plans"));
    let screen = talk.plain();
    assert!(screen.contains("\u{b7} thinking") && !screen.contains("secret"), "{screen}");
    assert_eq!(screen.matches("thinking").count(), 1, "{screen}");
    let mut talk = Talk::new(Options { prompt: Some("go".into()), thoughts: true, ..options(false) });
    talk.up();
    talk.update(thought("secret "));
    talk.update(thought("plans"));
    talk.update(said("Answer"));
    let screen = talk.plain();
    assert!(screen.contains("secret plans\n\nAnswer"), "{screen}");
}

#[test]
fn a_permission_is_a_list_that_the_rail_can_read_and_answer() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
        "status": "pending", "rawInput": {"command": "cargo test --release"},
    }));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    // Nothing is answered yet, and the pane is told it is waited for.
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Permission: Run cargo test"));
    assert_eq!(told.agent.as_deref(), Some("Fake Agent 1.2"));

    // The screen is a list as the agents of the terminal draw theirs.
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Allow once", "Always allow", "Reject"]);
    assert_eq!(menu.cursor, Some(0));
    assert_eq!(menu.question.as_deref(), Some("Allow \u{201c}Run cargo test\u{201d}?"));
    assert!(talk.plain().contains("$ cargo test --release"), "{}", talk.plain());

    // What the rail presses to answer "Reject" is understood.
    for press in menu::answer(&menu, 2) {
        talk.types(&press.bytes(false));
    }
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 40);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    // The list is gone from the screen, and what was chosen is said.
    assert!(strip_after_erase(&talk.screen).contains("\u{2717} Reject"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    // The turn goes on.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
}

fn cursor_asks(id: u64, questions: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "cursor/ask_question", "params": {
        "toolCallId": "q1", "title": "Need input", "questions": questions,
    }})
}

fn two_questions() -> Value {
    json!([
        {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
        {"id": "tests", "prompt": "Run the tests?", "allowMultiple": true,
         "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
    ])
}

#[test]
fn cursors_questions_are_asked_one_after_the_other_and_answered_together() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(cursor_asks(50, two_questions()));
    // The agent waits, and the pane says it does.
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Which mode?"));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Agent", "Plan"]);
    assert_eq!(menu.question.as_deref(), Some("Which mode?"));
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
    // The rail answers it as it answers any list: the second option.
    for press in menu::answer(&menu, 1) {
        talk.types(&press.bytes(false));
    }
    // The next is asked; still nothing is answered.
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Run the tests?"));
    let menu = menu::find(&strip_after_erase(&talk.screen)).expect("the next list");
    assert_eq!(menu.options, ["Yes", "No"]);
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.types(b"1");
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 50);
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "answered", "answers": [
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ]}})
    );
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    let screen = talk.plain();
    assert!(screen.contains("Which mode?: Plan") && screen.contains("Run the tests?: Yes"), "{screen}");
}

#[test]
fn cursors_questions_can_be_left_and_are_skipped_where_nobody_is() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(cursor_asks(51, two_questions()));
    talk.ev(Ev::Key(Key::Esc));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 51);
    assert_eq!(answer["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.asks_is_empty());
    // Where there is nobody to ask, it is said, and the agent goes on.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(cursor_asks(52, two_questions()));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.plain().contains("not answered: Which mode? (nobody to ask)"), "{}", talk.plain());
    // A question with nothing to choose from is no question.
    talk.hears(cursor_asks(53, json!([{"id": "x", "prompt": "Well?", "options": []}])));
    assert_eq!(talk.sent.last().unwrap()["id"], 53);
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert_eq!(queries_of(&json!({})), []);
}

#[test]
fn cursors_plan_is_shown_and_accepted_or_not() {
    let plan = |id: u64| {
        json!({"jsonrpc": "2.0", "id": id, "method": "cursor/create_plan", "params": {
            "toolCallId": "p1", "name": "Refactor tabs layout", "overview": "Tighten layout.",
            "plan": "1. Inspect the sizing.\n2. Update the maths.\n3. Verify.",
            "todos": [
                {"id": "1", "content": "Inspect the sizing", "status": "completed"},
                {"id": "2", "content": "Update the maths", "status": "in_progress"},
                {"id": "3", "content": "Verify", "status": "pending"},
            ],
        }})
    };
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(plan(60));
    let screen = talk.plain();
    assert!(screen.contains("Plan: Refactor tabs layout") && screen.contains("2. Update the maths."), "{screen}");
    assert!(screen.contains("\u{2713} Inspect the sizing") && screen.contains("\u{25b8} Update the maths"), "{screen}");
    let told = talk.told.last().unwrap();
    assert_eq!((told.state, told.message.as_deref()), (Some(AgentState::Waiting), Some("Plan: Refactor tabs layout")));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["Accept the plan", "Not this plan"]);
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["id"], 60);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"outcome": {"outcome": "accepted"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    // Not this one.
    talk.hears(plan(61));
    talk.types(b"2");
    let outcome = &talk.sent.last().unwrap()["result"]["outcome"];
    assert_eq!(outcome["outcome"], "rejected");
    assert!(outcome["reason"].as_str().unwrap().contains("did not accept"), "{outcome}");
    // Leaving the list answers with nothing.
    talk.hears(plan(62));
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
    // Where nobody is, it is not accepted, and it is said why.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(plan(63));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
}

#[test]
fn cursors_todos_helpers_and_pictures_are_shown_and_answered_when_asked_for() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    let todos = json!([
        {"id": "1", "content": "Set up", "status": "completed"},
        {"id": "2", "content": "Add auth", "status": "in_progress"},
        {"id": "3", "content": "Old idea", "status": "cancelled"},
        {"id": "4", "content": "Write tests", "status": "pending"},
    ]);
    // As a notice: shown, not answered.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": todos, "merge": false}}));
    let screen = talk.plain();
    assert!(screen.contains("\u{2713} Set up") && screen.contains("\u{25b8} Add auth"), "{screen}");
    assert!(screen.contains("\u{2713} Old idea (cancelled)") && screen.contains("\u{25cb} Write tests"), "{screen}");
    // What is cancelled is done with.
    assert!(screen.contains("Steps 2/4"), "{screen}");
    let before = talk.sent.len();
    // As a request: answered as it was taken.
    talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "cursor/update_todos", "params": {"toolCallId": "u2", "todos": todos, "merge": true}}));
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "accepted");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["todos"], todos);
    // A helper that did a task, and what it is called.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
        "toolCallId": "k1", "description": "Explore codebase", "prompt": "find auth", "subagentType": "explore", "durationMs": 3200,
    }}));
    assert!(talk.plain().contains("explore: Explore codebase"), "{}", talk.plain());
    let note = talk.told.last().unwrap().subagent.clone().expect("the rail is told of the helper");
    assert_eq!((note.name.as_deref(), note.task.as_deref(), note.done), (Some("explore"), Some("Explore codebase"), true));
    // A kind of its own.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
        "toolCallId": "k2", "description": "Lint", "prompt": "lint", "subagentType": {"custom": "linter"},
    }}));
    assert!(talk.plain().contains("linter: Lint"), "{}", talk.plain());
    // A picture it made; this client makes none, and says so when asked to.
    talk.hears(json!({"jsonrpc": "2.0", "id": 71, "method": "cursor/generate_image", "params": {
        "toolCallId": "g1", "description": "An icon", "filePath": "/tmp/icon.png",
    }}));
    assert!(talk.plain().contains("picture: An icon"), "{}", talk.plain());
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
}

/// The screen as it is left: what was erased is not on it.
fn strip_after_erase(screen: &str) -> String {
    match screen.rfind("\x1b[J") {
        Some(at) => strip(&screen[at..]),
        None => strip(screen),
    }
}

#[test]
fn the_cursor_and_return_choose_too() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Write a file", "edit", "pending"));
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    talk.types(b"\x1b[B");
    assert!(talk.screen.ends_with('\n'));
    let again = strip_after_erase(&talk.screen);
    assert!(again.contains("\u{276f} 2. Always allow"), "{again}");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "always");
    assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"));
    // Escape says no, when no is offered.
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    talk.types(b"\x1b");
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "no");
    // And a number is the option it names.
    talk.hears(permission_request(43, "t1", &ALLOW_OR_NOT));
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
}

#[test]
fn something_pasted_and_a_return_are_not_a_yes() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "rm -rf build", "execute", "pending"));
    talk.hears(permission_request(44, "t1", &ALLOW_OR_NOT));
    // What the rail does with words typed into its card: a paste, and a
    // moment later a Return. That Return was meant for a question, and
    // is not what allows this.
    let before = talk.sent.len();
    talk.ev(Ev::Key(Key::Paste("sure, go ahead".into())));
    talk.later(Duration::from_millis(160));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.sent.len(), before, "nothing was answered");
    // A Return that is the user's own, a while after, is.
    talk.later(Duration::from_secs(3));
    talk.ev(Ev::Key(Key::Enter));
    assert_eq!(talk.sent.len(), before + 1);
}

#[test]
fn what_may_be_done_without_asking_is_what_was_said() {
    let run = |approve: Approve, kind: &str| {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), approve, ..options(true) });
        talk.up();
        talk.update(call("t1", "Some tool", kind, "pending"));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        talk
    };
    // Asked: it waits.
    let talk = run(Approve::Ask, "read");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // Looking is allowed without asking, changing and running are not.
    for (kind, allowed) in [("read", true), ("search", true), ("fetch", true), ("think", true), ("edit", false), ("execute", false), ("delete", false), ("other", false)] {
        let talk = run(Approve::Read, kind);
        let answered = talk.sent.last().unwrap()["id"] == 40;
        assert_eq!(answered, allowed, "{kind}");
        if allowed {
            assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
            assert_ne!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
        } else {
            assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting), "{kind}");
        }
    }
    let talk = run(Approve::All, "execute");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "once");
    assert!(talk.plain().contains("(--approve)"));
    // An agent that offers only to allow always is allowed that.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
    talk.up();
    talk.hears(permission_request(9, "unknown", &[("a", "Always", "allow_always"), ("n", "No", "reject_once")]));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "a");
}

#[test]
fn a_change_that_was_allowed_without_asking_is_shown_when_it_is_made() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), approve: Approve::All, ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
        "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
    }));
    talk.hears(permission_request(61, "e1", &ALLOW_OR_NOT));
    assert!(!talk.plain().contains("+ new line"), "it was not asked about, so not shown yet");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"), "{}", talk.plain());
}

#[test]
fn with_nobody_to_ask_the_answer_is_no() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.update(call("t1", "rm -rf /", "execute", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    assert!(talk.plain().contains("not allowed: rm -rf /"), "{}", talk.plain());
    // And when it offers no way of saying no, the turn is what is given up.
    talk.hears(permission_request(41, "t1", &[("a", "Yes", "allow_once")]));
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "cancelled"}));
}

#[test]
fn several_permissions_are_asked_one_at_a_time() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "First", "edit", "pending"));
    talk.update(call("t2", "Second", "edit", "pending"));
    talk.hears(permission_request(50, "t1", &ALLOW_OR_NOT));
    talk.hears(permission_request(51, "t2", &ALLOW_OR_NOT));
    assert!(talk.plain().contains("Allow \u{201c}First\u{201d}?"));
    assert!(!talk.plain().contains("Allow \u{201c}Second\u{201d}?"));
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["id"], 50);
    // The next is asked, and the pane still waits.
    assert!(strip_after_erase(&talk.screen).contains("Allow \u{201c}Second\u{201d}?"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Permission: Second"));
    talk.types(b"3");
    assert_eq!(talk.sent.last().unwrap()["id"], 51);
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
}

#[test]
fn the_diff_asked_about_is_not_shown_twice() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "e1", "title": "Edit a.rs", "kind": "edit", "status": "pending",
        "content": [{"type": "diff", "path": "a.rs", "oldText": "old line", "newText": "new line"}],
    }));
    talk.hears(permission_request(60, "e1", &ALLOW_OR_NOT));
    assert!(talk.plain().contains("- old line") && talk.plain().contains("+ new line"));
    talk.types(b"1");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    let after = strip_after_erase(&talk.screen);
    assert!(!after.contains("a.rs") && !after.contains("+ new line"), "{after}");
}

#[test]
fn ctrl_c_stops_the_turn_and_a_second_one_leaves() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Long thing", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ALLOW_OR_NOT));
    talk.types(&[0x03]);
    let methods = talk.sent_methods();
    // What was asked of the user is answered with nothing, and the agent is told to stop.
    let n = methods.len();
    assert_eq!(methods[n - 2], "(answer)");
    assert_eq!(talk.sent[n - 2]["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(methods[n - 1], "session/cancel");
    assert_eq!(talk.sent[n - 1]["params"]["sessionId"], "s1");
    assert!(talk.sent[n - 1].get("id").is_none());
    assert_eq!(talk.exit, None);
    // It ends the turn, as cancelled; that is a turn that went well enough
    // for a person to go on.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Cancelled"));
    assert!(talk.plain().contains("cancelled"));
    assert_eq!(talk.exit, None);
    // Another turn, which does not stop, and is left.
    talk.types(b"again\r");
    talk.types(&[0x03]);
    assert_eq!(talk.exit, None);
    talk.later(Duration::from_secs(11));
    talk.ev(Ev::Tick);
    assert!(talk.plain().contains("it is not stopping"), "{}", talk.plain());
    talk.types(&[0x03]);
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_line_is_typed_edited_and_sent_and_the_agent_works_below_it() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.types("привет, мир".as_bytes());
    assert!(talk.plain().contains("привет, мир"));
    talk.types(b"\x7f\x7f\x7f");
    talk.types("агент".as_bytes());
    talk.types(b"\r");
    let prompt = talk.sent.last().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "привет, агент");
    assert_eq!(talk.told.last().unwrap().task.as_deref(), Some("привет, агент"));
    // The next thing written is below the line that was sent.
    talk.update(said("Здравствуйте"));
    assert!(talk.plain().contains("привет, агент\n\nЗдравствуйте"), "{}", talk.plain());
    // What is typed while it works is not a line.
    talk.types(b"more\r");
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    assert_eq!(talk.sent.len(), 3);
    // And when it is done the prompt is back, to say the next thing.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert!(talk.plain().trim_end().ends_with("\u{203a}"), "{:?}", talk.plain());
    talk.types(b"ok\r");
    assert_eq!(talk.sent.last().unwrap()["id"], 4);
}

#[test]
fn a_pasted_prompt_may_have_lines_and_ctrl_d_leaves() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.types(b"\x1b[200~line one\nline two\x1b[201~");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "line one\nline two");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.types(&[0x04]);
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn at_work_there_is_a_line_that_shows_it_and_it_is_taken_away_for_what_is_written() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Searching", "search", "in_progress"));
    talk.later(Duration::from_millis(300));
    talk.ev(Ev::Tick);
    assert!(talk.screen.ends_with("Searching \u{b7} <1s\u{1b}[0m") || talk.screen.contains("Searching \u{b7} "), "{:?}", talk.screen);
    let drawn = talk.screen.len();
    talk.update(said("found it"));
    // What is written next starts by taking the line away.
    assert!(talk.screen[drawn..].starts_with("\r\x1b[K"), "{:?}", &talk.screen[drawn..]);
    // Not while there is a question: the list is not to be written over.
    talk.update(call("t2", "Edit", "edit", "pending"));
    talk.hears(permission_request(80, "t2", &ALLOW_OR_NOT));
    let drawn = talk.screen.len();
    talk.later(Duration::from_millis(300));
    talk.ev(Ev::Tick);
    assert_eq!(talk.screen.len(), drawn);
    // And not without a person, who is the one to see it.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.ev(Ev::Tick);
    assert!(!talk.screen.contains("\r\x1b[K"));
}

#[test]
fn the_agent_that_ends_is_an_error_with_what_it_said_last() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.ev(Ev::Log("Error: no API key".into()));
    talk.ev(Ev::Gone(Some(1)));
    let screen = talk.plain();
    assert!(screen.contains("the agent ended (exit code 1)") && screen.contains("no API key"), "{screen}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn an_agent_that_never_answers_is_not_waited_for_for_ever() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.ev(Ev::Noise("npm WARN something".into()));
    talk.later(Duration::from_secs(25));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    // It printed something, and the first of it is what is said (a stack trace says what went wrong in its first line): the
    // question is for an agent that said nothing.
    assert!(talk.plain().contains("the first it printed was: npm WARN something"), "{}", talk.plain());
    assert!(!talk.plain().contains("does it speak the Agent Client Protocol"), "{}", talk.plain());
    let mut silent = Talk::new(options(true));
    silent.ev(Ev::Start);
    silent.later(Duration::from_secs(35));
    silent.ev(Ev::Tick);
    assert_eq!(silent.exit, Some(1));
    assert!(silent.plain().contains("does it speak the Agent Client Protocol"), "{}", silent.plain());
}

#[test]
fn an_agent_that_dies_on_a_stack_trace_says_what_it_printed_first_and_not_what_it_printed_last() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("node:internal/process: EPERM: operation not permitted, uv_cwd".into()));
    for frame in 0..12 {
        talk.ev(Ev::Log(format!("    at frame {frame} (node:internal/x:{frame})")));
    }
    talk.ev(Ev::Gone(Some(1)));
    let screen = talk.plain();
    assert!(screen.contains("the agent ended (exit code 1); the first it printed was: node:internal/process: EPERM"), "{screen}");
    // An agent that was up and ends is worded as it was.
    let mut up = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    up.up();
    up.ev(Ev::Log("Error: first".into()));
    up.ev(Ev::Log("Error: second".into()));
    up.ev(Ev::Gone(Some(1)));
    assert!(up.plain().contains("the agent ended (exit code 1)") && !up.plain().contains("the first it printed"), "{}", up.plain());
}

#[test]
fn another_version_of_the_protocol_is_not_spoken() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 2}}));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("version 2"), "{}", talk.plain());
}

#[test]
fn an_agent_that_wants_signing_in_is_signed_in_or_told_how() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "authMethods": [{"id": "oauth", "name": "Sign in with Google"}, {"id": "key", "name": "key"}],
    }});
    // Not asked to sign in: the way it fails says how.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
    let screen = talk.plain();
    assert!(screen.contains("--auth: oauth (Sign in with Google), key"), "{screen}");
    assert_eq!(talk.exit, Some(1));
    // Asked to: it does, before the session.
    let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(hello);
    assert_eq!(talk.sent[1]["method"], "authenticate");
    assert_eq!(talk.sent[1]["params"]["methodId"], "oauth");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert_eq!(talk.sent[2]["method"], "session/new");
}

#[test]
fn an_agent_that_wants_signing_in_offers_the_ways_to_a_person_who_is_there() {
    let hello = json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}],
    }});
    let wants = |id: u64| json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "API key is missing"}});
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(wants(2));
    // Not the end: the ways are asked, in the window and on the screen, and nothing is sent yet.
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert!(title.starts_with("Sign in to Gemini CLI"), "{title}");
    assert_eq!(offers, ["Log in with Google", "API key"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. } if details == &vec![Detail::Output("API key is missing".into())])),
        "what the agent said goes with the question: {told:?}"
    );
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Waiting)), "{:?}", talk.told);
    // The second way: it signs in with it, and goes on to the session when that is done.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
    let id = sent["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    assert_eq!(talk.exit, None);
    // The rail was told it was at work, while it signed in; once it is up, that is not left said of it.
    assert!(talk.told.iter().any(|told| told.activity.as_deref() == Some("Signing in\u{2026}")), "{:?}", talk.told);
    assert_eq!(talk.told.last().unwrap().state, None, "{:?}", talk.told);

    // A way that fails is not the end: the ways are asked again, with what went wrong.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    talk.hears(wants(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "no key in the environment"}}));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers.len(), 2);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "signing in failed: no key in the environment")),
        "{told:?}"
    );
    // Given up, it ends, and says how to sign in by hand.
    talk.says(chat::Input::Answer { ask: again, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("--auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());

    // Given up the first time, it ends as it did before there was a question.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello.clone());
    talk.hears(wants(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session: API key is missing; sign in with --auth: oauth (Log in with Google), key (API key)"), "{}", talk.plain());
    assert!(!talk.sent_methods().contains(&"authenticate".to_string()));

    // Where nobody is to ask (not at a keyboard), it is said how, as it was.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(hello);
    talk.hears(wants(2));
    assert_eq!(talk.exit, Some(1));
    assert!(!talk.sent_methods().contains(&"authenticate".to_string()));
}

// ---- signing in at a terminal

/// What `initialize` says of an agent whose way to sign in is to run its own program, as pi's is, and of one it does itself.
fn pi_hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "pi", "title": "pi"},
        "authMethods": [
            {"id": "pi_terminal_login", "name": "Launch pi in the terminal", "description": "Start pi to configure API keys or login",
             "type": "terminal", "args": ["--terminal-login"], "env": {"PI_X": "1"}},
            {"id": "key", "name": "API key"},
        ],
    }})
}

/// What `session/new` says of an agent that is not signed in.
fn wants_signing_in(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}})
}

/// The id of the last thing that was sent: what its answer is told by.
fn last_id(talk: &Talk) -> u64 {
    talk.sent.last().unwrap()["id"].as_u64().unwrap()
}

const BY_HAND: &str = "sign in with --auth: pi_terminal_login (Launch pi in the terminal), key (API key); or by hand: `PI_X=1 /opt/fake/agent --acp --terminal-login`";

#[test]
fn a_way_that_is_a_terminal_is_never_the_agents_to_sign_in_by() {
    // Asked for by `--auth` where nobody is at a terminal: not gone through, and not sent to the agent either.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert!(talk.logins.is_empty());
    assert_eq!(talk.exit, Some(1));
    let screen = talk.plain();
    assert!(screen.contains("Launch pi in the terminal wants a person at a terminal"), "{screen}");
    assert!(screen.contains("or by hand: `PI_X=1 /opt/fake/agent --acp --terminal-login`"), "{screen}");

    // Where a person is, it is gone through at the terminal, and still not sent to the agent.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert_eq!(talk.logins, [(vec!["--terminal-login".to_string()], vec![("PI_X".to_string(), "1".to_string())])]);
    // It was not asked for from a list, so a sign-in that fails is the end, with how to do it by hand.
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: it ended with exit code 1; {BY_HAND}")), "{}", talk.plain());
    // One that works is not gone through twice: the agent is greeted again, and the session follows.
    let mut talk = Talk::new(Options { auth: Some("pi_terminal_login".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods(), ["initialize", "initialize"]);
    talk.hears(pi_hello(last_id(&talk)));
    assert_eq!(talk.sent_methods(), ["initialize", "initialize", "session/new"]);
    assert_eq!(talk.logins.len(), 1);
}

#[test]
fn every_way_is_offered_as_the_agent_names_it_with_what_it_says_of_it() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (_, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert!(title.starts_with("Sign in to pi"), "{title}");
    assert_eq!(offers, ["Launch pi in the terminal", "API key"]);
    // What it says is under the name in a window (the way that says nothing has nothing), and after it on the screen.
    let notes = told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { shape, .. } => Some(shape.notes.clone()),
        _ => None,
    });
    assert_eq!(notes, Some(vec!["Start pi to configure API keys or login".to_string(), String::new()]));
    let screen = talk.plain();
    assert!(screen.contains("Launch pi in the terminal") && screen.contains("Start pi to configure API keys"), "{screen}");

    // The agent of Cursor names one way and says what is to be done first: that is shown too, with no word of Cursor in it.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "authMethods": [{"id": "cursor_login", "name": "Cursor Login", "description": "Run 'agent login' first"}],
    }}));
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (.., offers) = ask_of(&told);
    assert_eq!(offers, ["Cursor Login"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { shape, .. } if shape.notes == ["Run 'agent login' first"])),
        "{told:?}"
    );
    assert!(talk.plain().contains("Run 'agent login' first"), "{}", talk.plain());

    // Where none of them says anything, there are no notes: the card is what it was.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "authMethods": [{"id": "key", "name": "API key"}]}}));
    talk.hears(wants_signing_in(2));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Ask { shape, .. } if shape.notes.is_empty())));
}

#[test]
fn choosing_the_terminal_way_runs_the_agents_program_there_and_begins_again_once_signed_in() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    // A sign-in that nobody waits for ending is nothing.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    assert!(talk.logins.is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The agent is not asked to sign in: the way is run here, with what it adds, and the window is told to show the screen.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.logins, [(vec!["--terminal-login".to_string()], vec![("PI_X".to_string(), "1".to_string())])]);
    let told = talk.heard();
    let at = |wanted: &chat::Event| told.iter().position(|event| event == wanted);
    assert!(at(&chat::Event::Login { on: true }) > at(&chat::Event::Answered { id: ask, label: Some("Launch pi in the terminal".into()), ok: true }), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("Signing in with Launch pi in the terminal"))), "{told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // While it goes on nothing is written to the terminal, and nothing is said to the window: not even a beat.
    let written = talk.screen.len();
    talk.later(Duration::from_secs(120));
    talk.ev(Ev::Tick);
    assert_eq!((talk.screen.len(), talk.exit, talk.heard().len()), (written, None, 0));

    // It ended well: the agent that was is not the one that is signed in, so it is greeted again, and the session follows.
    talk.ev(Ev::LoginDone(Ok(())));
    assert!(talk.heard().contains(&chat::Event::Login { on: false }));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "initialize"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["clientInfo"]["name"], "cursio");
    assert!(talk.plain().contains("signed in: Launch pi in the terminal"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().activity.as_deref(), Some("Signing in\u{2026}"));
    talk.hears(pi_hello(last_id(&talk)));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "s2"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("s2"))));
    assert_eq!((talk.exit, talk.told.last().unwrap().state), (None, None));
    // Not asked again, and only once: the way is not run a second time.
    assert_eq!(talk.logins.len(), 1);
    assert!(talk.asks_is_empty());
}

#[test]
fn a_terminal_sign_in_that_does_not_end_well_is_said_with_how_to_do_it_by_hand_and_is_asked_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    talk.ev(Ev::LoginDone(Err("it ended with exit code 1".into())));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Login { on: false }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: it ended with exit code 1; {BY_HAND}"))),
        "{told:?}"
    );
    // The ways are asked again, what went wrong with them, and the agent is not begun again.
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers, ["Launch pi in the terminal", "API key"]);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    // Another way is the agent's own, and goes the way it did before: it is asked to sign itself in.
    talk.says(chat::Input::Answer { ask: again, choice: Some(1) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("key")));
    // Given up, it ends with the same words.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.ev(Ev::LoginDone(Err("it was ended by signal 2 (interrupt)".into())));
    let (again, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask: again, choice: None });
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: it was ended by signal 2 (interrupt); {BY_HAND}")), "{}", talk.plain());
    assert_eq!(talk.logins.len(), 1);
}

#[test]
fn an_agent_that_wants_signing_in_and_offers_no_way_says_to_start_it_by_hand() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "dsh"}, "authMethods": []}}));
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session: Authentication required; dsh wants you signed in and offers no way: start it by hand"), "{}", talk.plain());
    assert!(talk.logins.is_empty());
}

#[test]
fn what_the_agent_asks_that_this_does_not_do_is_refused_not_ignored() {
    let mut talk = Talk::new(options(false));
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": "r1", "method": "fs/read_text_file", "params": {"path": "/x"}}));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], "r1");
    assert_eq!(answer["error"]["code"], -32601);
    // A notice of another session, or one it does not know, is nothing.
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "other", "update": said("not for us")}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "unheard/of", "params": {}}));
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    assert!(!talk.plain().contains("not for us"));
}

#[test]
fn lines_said_while_it_is_busy_wait_their_turn_and_the_end_of_them_ends_it() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    // Said before there is a session: kept.
    talk.ev(Ev::Said("first".into()));
    talk.ev(Ev::Said("second".into()));
    talk.ev(Ev::InputEnd);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent[2]["params"]["prompt"][0]["text"], "first");
    // Not sent while the first is worked on.
    assert_eq!(talk.sent.len(), 3);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.sent[3]["params"]["prompt"][0]["text"], "second");
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.exit, Some(0));
}

#[test]
fn a_stranger_s_words_are_shown_without_what_could_move_the_screen() {
    // An agent's text is what it is; a plan or a title is cut to what fits.
    let long = "x".repeat(300);
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(call("t1", &long, "other", "pending"));
    let screen = talk.plain();
    let line = screen.lines().find(|line| line.starts_with('\u{25cf}')).unwrap();
    assert!(line.chars().count() <= 80, "{}", line.chars().count());
    assert!(line.ends_with('\u{2026}'));
    // The pane is told it in a few words.
    assert!(talk.told.last().unwrap().activity.as_deref().unwrap().len() > 100);
}

#[test]
fn colours_are_there_when_asked_for_and_not_when_not() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), color: true, ..options(false) });
    talk.up();
    talk.update(call("t1", "Read", "read", "pending"));
    assert!(talk.screen.contains("\x1b[36m"));
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(call("t1", "Read", "read", "pending"));
    assert!(!talk.screen.contains('\x1b'), "{:?}", talk.screen);
}

#[test]
fn a_step_that_was_cancelled_is_not_shown_as_done() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.types(&[0x03]);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    assert!(!talk.plain().contains("failed"));
    assert_eq!(talk.exit, None);
}

// ---- what is asked by elicitation

fn elicits(id: u64, message: &str, properties: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

/// What omp sends for a question that has answers to choose from, and one with answers of which any may be chosen.
fn dialog_of_two() -> Value {
    elicits(
        60,
        "Answer 2 questions",
        json!({
            "q0": {"type": "string", "title": "What to work on?", "description": "mp-skills",
                   "oneOf": [{"const": "Clean", "title": "Clean", "description": "Check what is in progress"},
                             {"const": "Review", "title": "Review"}],
                   "default": "Review"},
            "q0__other": {"type": "string", "title": "Other (type your own)"},
            "q1": {"type": "array", "title": "Which parts?",
                   "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
            "q1__other": {"type": "string", "title": "Other (type your own)"},
        }),
    )
}

#[test]
fn what_is_said_of_the_client_has_the_form_only_where_somebody_can_fill_it_in() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["elicitation"], json!({"form": {}, "url": {}}));
    let mut talk = Talk::new(Options { once: true, prompt: Some("go".into()), ..options(false) });
    talk.ev(Ev::Start);
    assert!(talk.sent[0]["params"]["clientCapabilities"].get("elicitation").is_none());
}

#[test]
fn a_way_to_sign_in_at_the_terminal_is_said_to_be_one_only_where_somebody_is_at_one() {
    let mut talk = Talk::new(options(true));
    talk.ev(Ev::Start);
    let said = &talk.sent[0]["params"]["clientCapabilities"];
    assert_eq!(said["auth"], json!({"terminal": true}));
    // What else is said is what it was: the agent is not to run terminals for it.
    assert_eq!((&said["terminal"], &said["elicitation"]), (&json!(false), &json!({"form": {}, "url": {}})));
    // Nobody to go through it: not said.
    let mut talk = Talk::new(Options { once: true, prompt: Some("go".into()), ..options(false) });
    talk.ev(Ev::Start);
    assert!(talk.sent[0]["params"]["clientCapabilities"].get("auth").is_none());
    // The connection that is begun again after a sign-in says the same as the first.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize");
    assert_eq!(talk.sent.last().unwrap()["params"]["clientCapabilities"], talk.sent[0]["params"]["clientCapabilities"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["clientCapabilities"]["auth"], json!({"terminal": true}));
}

#[test]
fn a_select_is_a_list_and_a_number_answers_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(61, "Pick one", json!({"value": {"type": "string", "enum": ["alpha", "beta"]}})));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting));
    assert_eq!(told.message.as_deref(), Some("Question: Pick one"));
    let menu = menu::find(&talk.plain()).expect("a list to choose from");
    assert_eq!(menu.options, ["alpha", "beta"]);
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nothing is answered yet");
    // The rail answers it as it answers any list.
    for press in menu::answer(&menu, 1) {
        talk.types(&press.bytes(false));
    }
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 61);
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"value": "beta"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
    assert!(talk.asks_is_empty());
    assert!(talk.plain().contains("Pick one: beta"), "{}", talk.plain());
}

#[test]
fn a_tool_that_begins_after_the_question_is_asked_does_not_take_the_agent_back_to_work() {
    // What omp really sends: the question first, and then the tool call that is the asking.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(63, "Which colour?", json!({"value": {"type": "string", "enum": ["Red", "Blue"]}})));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting));
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "q1", "title": "Asking which colour", "kind": "other",
        "status": "pending",
    }));
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Waiting), "it is still waited for");
    assert_eq!(told.message.as_deref(), Some("Question: Which colour?"));
    // Answered, it is at work, and at what it began.
    talk.types(b"2");
    let told = talk.told.last().unwrap();
    assert_eq!(told.state, Some(AgentState::Working));
    assert_eq!(told.activity.as_deref(), Some("Asking which colour"));
}

#[test]
fn a_confirmation_is_a_yes_or_a_no_and_a_line_is_written() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(62, "Delete it?\n\nIt cannot be undone.", json!({"value": {"type": "boolean"}})));
    let shown = talk.plain();
    assert!(shown.contains("Delete it?") && shown.contains("It cannot be undone.") && shown.contains("1. Yes"), "{shown}");
    talk.types(b"2");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": false}}));
    assert!(talk.plain().contains("Delete it?: No"), "{}", talk.plain());

    // A line of text: typed, and sent with Return; what is typed is not taken for choosing.
    talk.hears(elicits(63, "What name?", json!({"value": {"type": "string", "description": "for the branch"}})));
    assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
    talk.types(b"12 j");
    assert!(!talk.asks_is_empty(), "typing is not answering");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["id"], 63);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "12 j"}}));

    // Escape lets go of it, and the agent is told so.
    talk.hears(elicits(64, "What name?", json!({"value": {"type": "string"}})));
    talk.ev(Ev::Key(Key::Esc));
    assert_eq!(talk.sent.last().unwrap()["id"], 64);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    assert!(talk.asks_is_empty());
}

#[test]
fn a_number_that_is_not_one_is_asked_again_with_what_was_typed() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(elicits(65, "How many?", json!({"value": {"type": "integer"}})));
    talk.types(b"1.5\r");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "1.5 is not a whole number");
    assert!(!talk.asks_is_empty());
    // What was typed is there to be mended.
    talk.types(b"\x7f\x7f");
    talk.types(b"\r");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": 1}}));
}

#[test]
fn the_questions_of_omp_are_asked_one_after_the_other_and_answered_together() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    let shown = talk.plain();
    assert!(shown.contains("What to work on? (1/2)") && shown.contains("mp-skills"), "{shown}");
    assert!(shown.contains("1. Clean \u{2014} Check what is in progress") && shown.contains("3. Other (type your own)"), "{shown}");
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: What to work on?"));
    // The recommended one is where the cursor is.
    assert!(shown.contains("\u{276f} 2. Review"), "{shown}");
    // The rail reads the first of two as one that goes on, so that the card stays for the second.
    let first = menu::find(&shown).expect("a list");
    assert!(first.more && menu::leaves_it_open(&first, 0), "{shown}");
    talk.types(b"1");
    // The next, a list in which more than one can be marked.
    let shown = strip_after_erase(&talk.screen);
    assert!(shown.contains("Which parts? (2/2)") && shown.contains("1. [ ] Docs") && shown.contains("4. Send"), "{shown}");
    // The last of them: a box that is marked leaves it open, and the row that sends does not.
    let second = menu::find(&shown).expect("a list of boxes");
    assert!(!second.more && menu::leaves_it_open(&second, 0) && !menu::leaves_it_open(&second, 3), "{shown}");
    assert_eq!(talk.told.last().unwrap().message.as_deref(), Some("Question: Which parts?"));
    talk.types(b"1");
    talk.types(b"2");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "marking is not answering");
    talk.types(b"4");
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 60);
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"q0": "Clean", "q1": ["docs", "tests"]}}));
    assert!(talk.asks_is_empty());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Working));
}

#[test]
fn words_of_the_users_own_stand_beside_the_choices() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    // The row that is for them asks for the words, and Escape goes back to the list.
    talk.types(b"3");
    assert!(talk.plain().contains("Type the answer"), "{}", talk.plain());
    talk.ev(Ev::Key(Key::Esc));
    assert!(!talk.asks_is_empty());
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "Escape in the words goes back to the list");
    talk.types(b"3");
    talk.types(b"tidy up\r");
    // Docs is marked; the row for their own words is marked, then what is marked is sent.
    talk.types(b"1");
    talk.types(b"3");
    talk.types(b"4");
    talk.types(b"and more\r");
    let answer = talk.sent.last().unwrap();
    // What they wrote is sent beside the field, and the field has no choice in it.
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"q0__other": "tidy up", "q1": ["docs"], "q1__other": "and more"}})
    );
}

#[test]
fn a_window_answers_a_form_by_clicking_by_picking_and_by_writing() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(dialog_of_two());
    let told = talk.heard();
    let Some(chat::Event::Ask { id, what, title, offers, shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question in {told:?}");
    };
    assert_eq!((*what, title.as_str()), (chat::AskKind::Question, "What to work on?"));
    // The offers are the choices, with the words that go with them, and no row for words of their own.
    assert_eq!(offers, &["Clean", "Review"]);
    assert_eq!(shape.notes, ["Check what is in progress", ""]);
    assert_eq!((shape.pick, shape.head.as_deref(), shape.step), (Some(1), Some("mp-skills"), Some((0, 2))));
    assert_eq!(shape.free.as_deref(), Some("Other (type your own)"));
    assert!(!shape.multi);
    let first = *id;
    // Words are the answer, where the field lets them be.
    talk.says(chat::Input::Reply { ask: first, text: "something else".into() });
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id: answered, label: Some(label), ok: true } if *answered == first && label == "something else")), "{told:?}");
    let (second, _, title, offers) = ask_of(&told);
    assert_ne!(second, first);
    assert_eq!((title.as_str(), offers.as_slice()), ("Which parts?", &["Docs".to_string(), "Tests".to_string()][..]));
    let Some(chat::Event::Ask { shape, .. }) = told.iter().rev().find(|event| matches!(event, chat::Event::Ask { .. })) else {
        panic!("a question");
    };
    assert!(shape.multi);
    assert_eq!(shape.step, Some((1, 2)));
    // An answer to what is not asked any more is nothing.
    talk.says(chat::Input::Pick { ask: first, chosen: vec![0], text: None });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.says(chat::Input::Pick { ask: second, chosen: vec![1, 0, 1, 9], text: Some("  and docs  ".into()) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"q0__other": "something else", "q1": ["tests", "docs"], "q1__other": "and docs"}})
    );
    assert!(talk.asks_is_empty());
    // A question of one choice is answered by a click on it, and one that is let go of is let go of.
    talk.hears(elicits(66, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"value": "b"}}));
    talk.hears(elicits(67, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Answer { ask: id, choice: None });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    // Words to a question that wants a choice and has no place for words are not an answer.
    talk.hears(elicits(68, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    let told = talk.heard();
    let (id, _, _, _) = ask_of(&told);
    talk.says(chat::Input::Reply { ask: id, text: "c".into() });
    assert!(!talk.asks_is_empty());
    assert_eq!(talk.sent.last().unwrap()["id"], 67);
}

#[test]
fn a_form_is_given_up_with_the_turn_and_declined_where_nobody_is_or_it_is_not_one() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(dialog_of_two());
    talk.types(&[0x03]);
    let answers: Vec<&Value> = talk.sent.iter().filter(|value| value["id"] == 60).collect();
    assert_eq!(answers[0]["result"], json!({"action": "cancel"}));
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()));
    // Nobody to ask: it is declined, and said.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), once: true, ..options(false) });
    talk.up();
    talk.hears(elicits(69, "Pick one", json!({"value": {"type": "string", "enum": ["a", "b"]}})));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    assert!(talk.plain().contains("not answered: Pick one (nobody to ask)"), "{}", talk.plain());
    // What is not a form is declined.
    talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "elicitation/create",
        "params": {"mode": "url", "message": "Sign in", "url": "https://example.com"}}));
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    // A link is no form either, and where nobody is to ask it is not opened.
    talk.hears(opens(71, "Sign in", "https://example.com/login"));
    assert_eq!(talk.sent.last().unwrap()["id"], 71);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "decline"}));
    assert!(talk.plain().contains("not answered: Open example.com in your browser? (nobody to ask)"), "{}", talk.plain());
}

/// What an agent sends to have a link opened (`elicitation/create` of `mode: "url"`).
fn opens(id: u64, message: &str, url: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "url", "sessionId": "s1", "elicitationId": "e-1", "message": message, "url": url,
    }})
}

const LOGIN: &str = "https://github.com/login/device?code=AB-12";

fn opened(told: &[chat::Event]) -> Vec<&String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::OpenUrl { url } => Some(url),
            _ => None,
        })
        .collect()
}

#[test]
fn a_link_that_the_agent_asks_to_open_is_shown_and_opened_when_the_user_says_yes_and_not_before() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(opens(70, "Sign in to GitHub to go on", LOGIN));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!((what, offers.as_slice()), (chat::AskKind::Question, ["Open link".to_string(), "Cancel".to_string()].as_slice()));
    // What it says and where it leads are what the person decides by: the domain, the whole address, and the agent's words.
    assert!(title.contains("github.com"), "{title}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, shape, .. }
            if details == &vec![Detail::Output(LOGIN.into())] && shape.head.as_deref() == Some("Sign in to GitHub to go on"))),
        "{told:?}"
    );
    // Nothing is opened, and nothing is answered, until the person has said.
    assert!(opened(&told).is_empty(), "{told:?}");
    assert!(talk.sent.iter().all(|sent| sent["id"] != 70), "{:?}", talk.sent);
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let answer = talk.sent.last().unwrap();
    assert_eq!((&answer["id"], &answer["result"]), (&json!(70), &json!({"action": "accept"})));
    let told = talk.heard();
    assert_eq!(opened(&told), [LOGIN], "{told:?}");
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some("Open link".into()), ok: true }), "{told:?}");
    assert!(talk.asks_is_empty());
    // A window that comes later is told what was said, and is not told to open it again.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)), "{told:?}");
    assert!(opened(&told).is_empty(), "{told:?}");
}

#[test]
fn a_link_that_the_user_does_not_want_is_not_opened() {
    // The row that says no is a decline; a question that is let go of is a cancel.
    for (choice, answer) in [(Some(1), json!({"action": "decline"})), (None, json!({"action": "cancel"}))] {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.hears(opens(71, "Sign in", LOGIN));
        let (ask, ..) = ask_of(&talk.heard());
        talk.says(chat::Input::Answer { ask, choice });
        let sent = talk.sent.last().unwrap();
        assert_eq!((&sent["id"], &sent["result"]), (&json!(71), &answer), "{choice:?}");
        let told = talk.heard();
        assert!(opened(&told).is_empty(), "{told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == ask)), "{told:?}");
        assert!(talk.asks_is_empty());
    }
    // So is one that the turn's end gives up.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(opens(72, "Sign in", LOGIN));
    talk.types(&[0x03]);
    let answers: Vec<&Value> = talk.sent.iter().filter(|value| value["id"] == 72).collect();
    assert_eq!(answers[0]["result"], json!({"action": "cancel"}));
}

#[test]
fn a_link_is_answered_at_the_keyboard_and_said_on_the_screen_where_there_is_no_window() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(opens(73, "Sign in", LOGIN));
    let screen = talk.plain();
    assert!(screen.contains("Open github.com in your browser?") && screen.contains(LOGIN) && screen.contains("Sign in"), "{screen}");
    assert!(screen.contains("Open link") && screen.contains("Cancel"), "{screen}");
    talk.types(b"1");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept"}));
    assert!(talk.plain().contains(&format!("\u{2713} Open link: {LOGIN}")), "{}", talk.plain());
    assert!(talk.asks_is_empty());
}

#[test]
fn a_link_that_is_not_a_plain_web_address_is_declined_without_asking() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    let urls = ["file:///etc/passwd", "javascript:alert(1)", "https://good.example@evil.example/", "https://exa mple.com", ""];
    for (at, url) in urls.into_iter().enumerate() {
        let id = 80 + at as u64;
        talk.hears(opens(id, "Open it", url));
        let sent = talk.sent.last().unwrap();
        assert_eq!((&sent["id"], &sent["result"]), (&json!(id), &json!({"action": "decline"})), "{url:?}");
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. } | chat::Event::OpenUrl { .. })), "{url:?}: {told:?}");
        assert!(talk.asks_is_empty());
    }
}

#[test]
fn the_end_of_an_elicitation_that_the_agent_tells_of_is_no_answer_and_no_harm() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.hears(opens(74, "Sign in", LOGIN));
    let (ask, ..) = ask_of(&talk.heard());
    let sent = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "method": "elicitation/complete", "params": {"elicitationId": "e-1"}}));
    assert_eq!(talk.sent.len(), sent, "{:?}", talk.sent);
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    // The question stays for the person to answer.
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept"}));
}

// ---- what can be changed in the session

impl Talk {
    /// Up to the point where it can be asked something, with what the agent says of its session.
    fn up_saying(&mut self, session: Value) {
        self.ev(Ev::Start);
        self.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": [],
        }}));
        let mut result = json!({"sessionId": "s1"});
        for (key, value) in session.as_object().expect("an object") {
            result[key] = value.clone();
        }
        self.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
    }
}

fn omps_options() -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
         "options": [{"value": "default", "name": "Default", "description": "Standard"},
                     {"value": "plan", "name": "Plan", "description": "Read-only planning"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m1",
         "options": [{"group": "g", "name": "Group", "options": [{"value": "m1", "name": "Model One"}, {"value": "m2", "name": "Model Two"}]}]},
        {"id": "verbose", "name": "Verbose", "type": "boolean", "currentValue": true},
    ]})
}

fn settings_told(told: &[chat::Event]) -> Vec<chat::Setting> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("settings in {told:?}"))
}

#[test]
fn what_can_be_changed_is_told_to_a_window_and_the_user_changes_it() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    let items = settings_told(&talk.heard());
    // What is a choice among values; the values of a group are in one list; what is a switch is a choice of two (On, Off), last.
    assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["mode", "model", "verbose"]);
    assert_eq!(items[2].current, "true");
    assert_eq!(items[2].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["true", "false"]);
    assert_eq!(items[0].current_name(), "Default");
    assert_eq!(items[1].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["m1", "m2"]);
    assert_eq!(items[1].choices.iter().map(|choice| choice.group.as_str()).collect::<Vec<_>>(), ["Group", "Group"]);
    assert_eq!(items[0].choices[1].note, "Read-only planning");
    // A change is asked of the agent, and the window is told that it is so at once.
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": "m2"}));
    assert_eq!(settings_told(&talk.heard())[1].current, "m2");
    // What the agent answers is what the settings are.
    let call = asked["id"].clone();
    let mut after = omps_options();
    after["configOptions"][1]["currentValue"] = json!("m2");
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "result": {"configOptions": after["configOptions"]}}));
    assert!(talk.plain().contains("model: Model Two"), "{}", talk.plain());
    // A value that is none of the values, and the one that is, are no change.
    let sent = talk.sent.len();
    talk.says(chat::Input::Set { id: "model".into(), value: "nope".into() });
    talk.says(chat::Input::Set { id: "model".into(), value: "m2".into() });
    talk.says(chat::Input::Set { id: "unknown".into(), value: "x".into() });
    assert_eq!(talk.sent.len(), sent);
    // A window that comes later is told what it is now, with the rest.
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(settings_told(&told)[1].current, "m2");
    assert!(matches!(told[0], chat::Event::Reset), "{told:?}");
}

fn commands_told(told: &[chat::Event]) -> Option<Vec<chat::Command>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Commands { items } => Some(items.clone()),
        _ => None,
    })
}

#[test]
fn the_commands_of_the_agent_are_told_to_a_window_once_and_again_to_one_that_comes_later() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    let list = json!([
        {"name": "compact", "description": "Free up\n room  by summing up"},
        {"name": "/review", "description": "Review a change", "input": {"hint": "a branch or a commit"}},
        {"name": "two words"},
        {"name": ""},
        {"name": "compact", "description": "the same name again"},
    ]);
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
    let told = commands_told(&talk.heard()).expect("the commands are told");
    // A name is a word without its slash, said once; what it does is on one line; what it takes is its hint.
    assert_eq!(
        told,
        vec![
            chat::Command { name: "compact".into(), about: "Free up room by summing up".into(), hint: None },
            chat::Command { name: "review".into(), about: "Review a change".into(), hint: Some("a branch or a commit".into()) },
        ]
    );
    // The same list again is no news.
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": list}));
    assert!(commands_told(&talk.heard()).is_none());
    // A window that comes later is told them after what the agent is, and before the conversation.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(commands_told(&again), Some(told));
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    // They are no part of what the screen of the program says.
    assert!(!talk.plain().contains("compact"), "{}", talk.plain());
    // An agent that has none says so, and the window is told that there are none now.
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}));
    assert_eq!(commands_told(&talk.heard()), Some(Vec::new()));
}

#[test]
fn a_change_that_the_agent_refuses_is_undone_and_said() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omps_options());
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    assert_eq!(settings_told(&talk.heard())[0].current, "plan");
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32602, "message": "no such mode"}}));
    let told = talk.heard();
    assert_eq!(settings_told(&told)[0].current, "default");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("no such mode"))), "{told:?}");
}

#[test]
fn the_older_ways_of_saying_modes_and_models_are_changed_the_older_ways() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(json!({
        "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}, {"id": "code", "name": "Code"}]},
        "models": {"currentModelId": "a", "availableModels": [{"modelId": "a", "name": "A"}, {"modelId": "b", "name": "B"}]},
    }));
    let items = settings_told(&talk.heard());
    assert_eq!(items.iter().map(|item| (item.id.as_str(), item.current.as_str())).collect::<Vec<_>>(), [("mode", "ask"), ("model", "a")]);
    talk.says(chat::Input::Set { id: "mode".into(), value: "code".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_mode");
    assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modeId": "code"}));
    talk.says(chat::Input::Set { id: "model".into(), value: "b".into() });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/set_model");
    assert_eq!(talk.sent.last().unwrap()["params"], json!({"sessionId": "s1", "modelId": "b"}));
    // What the agent says of itself changes them too.
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "ask"}));
    assert_eq!(settings_told(&talk.heard())[0].current, "ask");
    // An agent that says nothing has nothing to change, and a window is told nothing of it.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Settings { .. })));
}

// ---- what a window is told

fn chatty() -> Options {
    Options { chat: true, ..options(true) }
}

/// The key of a chat pane, as a server makes one: the frames that the tests measure are written with it, as `cursio acp` writes
/// them in a pane, and the key is part of what a window takes.
fn key() -> chat::Token {
    chat::Token::parse("00112233445566778899aabbccddeeff").expect("a key")
}

impl Talk {
    /// What a window says, as it reaches the program.
    fn says(&mut self, input: chat::Input) {
        let json = serde_json::to_string(&input).expect("JSON");
        self.ev(Ev::Key(Key::Chat(json)));
    }

    /// What it was told since it last looked.
    fn heard(&mut self) -> Vec<chat::Event> {
        std::mem::take(&mut self.chat)
    }
}

fn ask_of(told: &[chat::Event]) -> (u64, chat::AskKind, String, Vec<String>) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { id, what, title, offers, .. } => Some((*id, *what, title.clone(), offers.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

#[test]
fn a_window_is_told_how_the_conversation_goes() {
    let mut talk = Talk::new(chatty());
    talk.up();
    let told = talk.heard();
    assert!(matches!(&told[0], chat::Event::Hello { ready: false, .. }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event,
            chat::Event::Hello { ready: true, who, cwd, session } if who == "Fake Agent 1.2" && cwd == "/work/project" && session.as_deref() == Some("s1"))),
        "{told:?}"
    );
    // What it says is a prompt, and the window hears it was taken up.
    talk.says(chat::Input::Say { text: "fix it".into(), files: vec![] });
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "fix it");
    assert_eq!(talk.heard(), [chat::Event::User { text: "fix it".into(), queued: false, files: vec![] }, chat::Event::Started]);
    talk.update(said("Looking "));
    talk.update(said("now."));
    talk.update(call("t1", "Read main.rs", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Said { text: "Looking ".into(), fresh: false });
    assert_eq!(told[1], chat::Event::Said { text: "now.".into(), fresh: false });
    assert!(
        matches!(&told[2], chat::Event::ToolBegan { id, title, kind, .. } if id == "t1" && title == "Read main.rs" && kind == "read"),
        "{told:?}"
    );
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing == "Read main.rs")),
        "{told:?}"
    );
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "t1")), "{told:?}");
    assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    // And the screen of the pane has it all the same.
    assert!(talk.plain().contains("Looking now."), "{}", talk.plain());
}

#[test]
fn what_is_not_asked_for_is_not_said_and_what_a_window_says_is_not_heard() {
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.says(chat::Input::Resend);
    talk.update(said("Hi"));
    assert!(talk.chat.is_empty(), "{:?}", talk.chat);
    assert!(!talk.sent_methods().contains(&"session/prompt".to_string()));
    // Not typed either: the screen has nothing of it.
    assert!(!talk.plain().contains("7701"), "{}", talk.plain());
}

#[test]
fn a_permission_is_asked_of_a_window_and_answered_by_it() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run cargo test", "kind": "execute",
        "status": "pending", "rawInput": {"command": "cargo test"},
    }));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(title, "Run cargo test");
    assert_eq!(offers, ["Allow once", "Always allow", "Reject"]);
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Ask { details, .. }
            if details.contains(&Detail::Output("$ cargo test".into())))),
        "{told:?}"
    );
    // An answer to something else is not the answer.
    talk.says(chat::Input::Answer { ask: ask + 7, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: Some(9) });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{:?}", talk.sent);
    // The offer at 1 is a yes.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 40);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "always"}));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Always allow".into()), ok: true }]);
    assert!(talk.asks_is_empty());
    // The screen of the pane has said so too.
    assert!(strip_after_erase(&talk.screen).contains("\u{2713} Always allow"), "{}", talk.plain());
}

#[test]
fn a_question_let_go_of_is_a_no() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Run it", "execute", "pending"));
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "no"}));
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Reject".into()), ok: false }]);
}

#[test]
fn questions_come_to_a_window_one_after_the_other_as_one_ask_that_is_answered_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(50, two_questions()));
    let (first, what, title, offers) = ask_of(&talk.heard());
    assert_eq!((what, title.as_str()), (chat::AskKind::Question, "Which mode?"));
    assert_eq!(offers, ["Agent", "Plan"]);
    talk.says(chat::Input::Answer { ask: first, choice: Some(1) });
    let told = talk.heard();
    // The same ask is told again at the next question, and nothing is said to be answered before all of them are.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Answered { .. })), "{told:?}");
    let (second, _, title, offers) = ask_of(&told);
    assert_eq!(first, second);
    assert_eq!((title.as_str(), offers.as_slice()), ("Run the tests?", ["Yes".to_string(), "No".to_string()].as_slice()));
    // What was not asked is no more to answer.
    talk.says(chat::Input::Answer { ask: first + 1, choice: Some(0) });
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()));
    talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
    assert!(talk.heard().contains(&chat::Event::Answered { id: first, label: Some("Plan \u{b7} Yes".into()), ok: true }));
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 50);
    assert_eq!(
        answer["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "tests", "selectedOptionIds": ["yes"]},
        ])
    );
}

#[test]
fn a_plan_is_a_message_with_the_choices_of_what_to_do_with_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 60, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": "Tidy up", "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Said { text, fresh: true }
            if text.contains("Plan: Tidy up") && text.contains("Two small steps.") && text.contains("2. Change"))),
        "{told:?}"
    );
    let (ask, what, ..) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Plan);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.heard(), [chat::Event::Answered { id: ask, label: Some("Plan accepted".into()), ok: true }]);
    assert_eq!(talk.sent.last().unwrap()["id"], 60);
}

#[test]
fn what_is_said_while_it_works_waits_and_is_taken_up_in_its_turn() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    assert_eq!(talk.heard(), [chat::Event::User { text: "second".into(), queued: true, files: vec![] }]);
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    // One that waited is not told again as said: it is taken up.
    assert!(matches!(&told[0], chat::Event::Done { how: chat::How::Fine, .. }), "{told:?}");
    assert_eq!(told[1], chat::Event::Started);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "{told:?}");
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 2);
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"][0]["text"], "second");
}

/// The words of each prompt that went to the agent, in the order they went.
fn prompts_sent(talk: &Talk) -> Vec<String> {
    talk.sent
        .iter()
        .filter(|value| value["method"] == "session/prompt")
        .map(|value| value["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_message_that_waits_is_taken_back_and_is_then_never_said_to_the_agent() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    // It is the place the window says that is taken back, and the window is told.
    talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 1 }]);
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    // The hand was on its way while the one before was taken up: the words find it where it moved to.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Unqueue { at: 1, text: "third".into() });
    assert_eq!(talk.heard(), [chat::Event::Unqueued { at: 0 }]);
    // What is not waiting (it is at work, or was taken back already) is nothing to take back.
    talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
    talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
    assert!(talk.heard().is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn stop_drops_what_waits_instead_of_starting_it_at_once() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "third".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| **event == chat::Event::Unqueued { at: 0 }).count(), 2, "{told:?}");
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
    assert!(talk.plain().contains("2 messages that waited were dropped"), "{}", talk.plain());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(matches!(told.last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    assert!(!told.contains(&chat::Event::Started), "the next one is not begun: {told:?}");
    assert_eq!(prompts_sent(&talk), ["go"]);
    // What a window that comes later is told of it leaves nothing waiting.
    talk.says(chat::Input::Resend);
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::User { queued: true, .. })), "{:?}", log.describe());
    // The agent is free for what comes next: it is taken up at once.
    talk.says(chat::Input::Say { text: "after".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["go", "after"]);
}

#[test]
fn it_says_now_and_then_that_it_is_there_and_does_not_keep_what_it_says_so() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.ev(Ev::Tick);
    assert!(talk.heard().is_empty(), "not yet");
    talk.later(Duration::from_secs(2));
    talk.ev(Ev::Tick);
    assert_eq!(talk.heard(), [chat::Event::Beat]);
    talk.ev(Ev::Tick);
    assert!(talk.heard().is_empty(), "not again at once");
    // What is told again to a window that comes later is the conversation, not this.
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert!(matches!(told.first(), Some(chat::Event::Reset)) && !told.contains(&chat::Event::Beat), "{told:?}");
    // A program that has no window to tell says nothing of the kind.
    let mut quiet = Talk::new(options(true));
    quiet.up();
    quiet.later(Duration::from_secs(5));
    quiet.ev(Ev::Tick);
    assert!(quiet.chat.is_empty(), "{:?}", quiet.chat);
}

#[test]
fn what_an_agent_numbers_its_tools_by_may_begin_again_in_the_next_turn() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
    talk.update(call("t1", "Read a", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
    talk.update(call("t1", "Read b", "read", "in_progress"));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, title, .. } if id == "t1" && title == "Read b")),
        "{told:?}"
    );
}

#[test]
fn a_window_stops_the_agent_and_what_was_asked_is_let_go_of() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Cancel);
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent_methods());
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing.starts_with("cancelling"))),
        "{told:?}"
    );
    // What it was in the middle of is not left running, and is not said to have failed: it was stopped.
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: false, stopped: true, .. } if id == "t1")),
        "{told:?}"
    );
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert!(matches!(talk.heard().last(), Some(chat::Event::Done { how: chat::How::Stopped, .. })));
}

/// The asks among what a window was told, in the order they were told.
fn asks_told(told: &[chat::Event]) -> Vec<(u64, String, chat::Shape)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { id, title, shape, .. } => Some((*id, title.clone(), shape.clone())),
            _ => None,
        })
        .collect()
}

fn parser_question(id: u64) -> Value {
    elicits(id, "Which parser?", json!({"parser": {"type": "string", "title": "Which parser?", "oneOf": [
        {"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]}}))
}

#[test]
fn what_was_answered_stays_in_what_a_window_is_told_again() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(parser_question(70));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some("Hand-written".into()), ok: true }), "{told:?}");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"parser": "hand"}}));
    // A window that comes late, or that asks again after its link was cut, is told the question and then its answer: what was answered
    // is a line of the conversation that it does not lose.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    let asked = told.iter().position(|event| matches!(event, chat::Event::Ask { id, .. } if *id == ask)).expect("the question");
    let answered = told
        .iter()
        .position(|event| matches!(event, chat::Event::Answered { id, label: Some(label), ok: true } if *id == ask && label == "Hand-written"))
        .expect("the answer");
    assert!(asked < answered, "{told:?}");
    // It is told once: a window that reads it twice does not have two lines.
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Ask { id, .. } if *id == ask)).count(), 1, "{told:?}");
}

#[test]
fn an_ask_that_was_let_go_of_says_skipped_and_one_that_was_stopped_says_nothing() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    // A question let go of is Skipped, and the agent is told it was not answered.
    talk.hears(parser_question(71));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: Some(chat::SKIPPED.into()), ok: false }), "{told:?}");
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "cancel"}));
    // A permission let go of is refused where the agent offers a refusal, and says Skipped where it offers none.
    talk.update(call("t1", "Run it", "execute", "in_progress"));
    talk.hears(permission_request(72, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: Some("Reject".into()), ok: false }));
    talk.hears(permission_request(73, "t1", &[("once", "Allow once", "allow_once")]));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: Some(chat::SKIPPED.into()), ok: false }));
    // What was stopped with the turn was not answered by anybody: it says nothing, and the window words it "Not answered".
    talk.hears(permission_request(74, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Cancel);
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: None, ok: false }));
}

#[test]
fn a_second_ask_waits_behind_the_first_and_never_takes_its_place() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.update(call("t1", "Run a", "execute", "in_progress"));
    talk.update(call("t2", "Run b", "execute", "in_progress"));
    talk.heard();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "{told:?}");
    let first = asks[0].0;
    // What the window needs to word each offer is told with it, so that it does not guess from the names.
    assert_eq!(asks[0].2.ways, ["allow_once", "allow_always", "reject_once"]);
    assert_eq!(asks[0].2.behind, 0);
    // A second request while the first is open: the first is told again with how many wait behind it, and the second is not asked yet.
    talk.hears(permission_request(43, "t2", &ALLOW_OR_NOT));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "{told:?}");
    assert_eq!((asks[0].0, asks[0].2.behind), (first, 1));
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "nobody has answered yet");
    // Answered, the first goes to its own request, and the second is asked with nobody behind it.
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"]["optionId"].clone()), (json!(42), json!("once")));
    let told = talk.heard();
    let (second, ..) = ask_of(&told);
    assert_ne!(second, first);
    assert_eq!(asks_told(&told).last().unwrap().2.behind, 0);
    talk.says(chat::Input::Answer { ask: second, choice: Some(2) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"]["optionId"].clone()), (json!(43), json!("no")));
    assert!(talk.asks_is_empty());
    // A window that comes late is told the first once, with the answer it got, and not the first twice.
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.iter().map(|(id, ..)| *id).collect::<Vec<_>>(), [first, second], "{told:?}");
}

#[test]
fn the_questions_of_one_form_are_asked_in_order_and_answered_in_order() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(elicits(
        80,
        "Answer 3 questions",
        json!({
            "q0": {"type": "string", "title": "Which parser?", "oneOf": [{"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]},
            "q1": {"type": "array", "title": "Which checks?", "items": {"anyOf": [{"const": "fmt", "title": "Format"}, {"const": "lint", "title": "Lint"}]}},
            "q2": {"type": "string", "title": "Which branch?", "oneOf": [{"const": "main", "title": "main"}, {"const": "dev", "title": "dev"}]},
        }),
    ));
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!((asks.len(), asks[0].1.as_str(), asks[0].2.step), (1, "Which parser?", Some((0, 3))), "{told:?}");
    talk.says(chat::Input::Answer { ask: asks[0].0, choice: Some(1) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: asks[0].0, label: Some("pest".into()), ok: true }), "{told:?}");
    let asks_two = asks_told(&told);
    assert_eq!((asks_two.len(), asks_two[0].1.as_str(), asks_two[0].2.step, asks_two[0].2.multi), (1, "Which checks?", Some((1, 3)), true), "{told:?}");
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "the agent is told when the last one is answered, not before");
    talk.says(chat::Input::Pick { ask: asks_two[0].0, chosen: vec![1, 0], text: None });
    let told = talk.heard();
    let asks_three = asks_told(&told);
    assert_eq!((asks_three.len(), asks_three[0].1.as_str(), asks_three[0].2.step), (1, "Which branch?", Some((2, 3))), "{told:?}");
    // The first of them does not come back, and the three ids are three.
    assert!(asks[0].0 < asks_two[0].0 && asks_two[0].0 < asks_three[0].0);
    talk.says(chat::Input::Answer { ask: asks_three[0].0, choice: Some(1) });
    assert_eq!(
        talk.sent.last().unwrap()["result"],
        json!({"action": "accept", "content": {"q0": "pest", "q1": ["lint", "fmt"], "q2": "dev"}})
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn a_window_that_comes_late_is_told_it_all_again() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(said("One "));
    talk.update(said("two."));
    talk.update(call("t1", "Read", "read", "in_progress"));
    talk.heard();
    talk.later(Duration::from_secs(5));
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(told[0], chat::Event::Reset);
    assert!(matches!(&told[1], chat::Event::Hello { ready: true, .. }), "{told:?}");
    // What came in pieces is one message now.
    assert!(told.contains(&chat::Event::Said { text: "One two.".into(), fresh: false }), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
    // And it is at work still, for as long as it has been.
    assert!(
        matches!(told.last(), Some(chat::Event::Working { doing: Some(doing), secs: 5.. }) if doing == "Read"),
        "{told:?}"
    );
    // Replayed on a model, it is what the first window saw.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::Said(text) if text == "One two.")));
}

#[test]
fn what_is_kept_for_a_window_that_comes_late_is_bounded() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let piece = "x".repeat(1000);
    for _ in 0..3000 {
        talk.update(said(&piece));
    }
    // 3 MB of words are kept as a part of 1 MB: with the end of it.
    assert!(talk.engine.chat.size <= MOST_KEPT + MOST_PIECE + 1000, "{}", talk.engine.chat.size);
    assert!(talk.engine.chat.kept.iter().all(|event| match event {
        chat::Event::Said { text, .. } => text.len() <= MOST_PIECE + 1000,
        _ => true,
    }));
    for index in 0..5000 {
        talk.update(call(&format!("t{index}"), "Step", "read", "in_progress"));
    }
    assert!(talk.engine.chat.kept.len() <= MOST_KEPT_EVENTS);
}

#[test]
fn one_update_heavier_than_all_that_is_kept_does_not_take_the_newest_turns_with_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    for index in 0..50 {
        talk.update(call(&format!("t{index}"), "Step", "read", "in_progress"));
    }
    // One update of 3 MB, which is all that is kept three times over, and one small one after it.
    talk.update(said(&format!("{}THE END", "y".repeat(3 << 20))));
    talk.update(call("last", "Step", "read", "in_progress"));
    let chat = &talk.engine.chat;
    assert!(chat.size <= MOST_KEPT + 2 * MOST_PIECE + 1000, "{}", chat.size);
    assert!(matches!(chat.kept.back(), Some(chat::Event::ToolBegan { id, .. }) if id == "last"), "the newest is kept");
    let words: String = chat
        .kept
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(words.ends_with("THE END"), "the end of the heavy one is kept");
    assert!(words.len() > MOST_KEPT / 2, "{}", words.len());
    // No event of what is told again is too long for a window to take.
    assert!(chat.kept.iter().all(|event| Telling::weight(event) <= 2 * MOST_PIECE + 1000));
    // A message of the user that long is cut where a character ends, and the turn after it is there.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "\u{20ac}".repeat(MOST_PIECE), files: vec![] });
    talk.update(said("and the answer"));
    let user = talk
        .engine
        .chat
        .kept
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .max_by_key(String::len);
    assert!(user.is_some_and(|text| text.len() <= MOST_PIECE + 3 && text.ends_with('\u{2026}')));
    assert!(talk.engine.chat.kept.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text.contains("and the answer"))));
}

#[test]
fn an_agent_that_ends_says_so_to_the_window_too() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.ev(Ev::Gone(Some(3)));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over));
}

// ---- going back to a session, and files that go along

/// An agent that has said what it can do, and is asked for nothing yet.
fn up_with(talk: &mut Talk, capabilities: Value) {
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": capabilities,
        "authMethods": [],
    }}));
}

/// What an agent tells of a session it was asked to load.
fn in_session(talk: &mut Talk, session: &str, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
}

fn user_said(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
}

#[test]
fn a_session_that_is_gone_back_to_is_loaded_and_what_was_said_in_it_is_shown_again() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    assert_eq!((&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]), (&json!("sess-9"), &json!("/work/project")));
    // It tells what was said in it: the user's words in pieces of a message, what it said, what it did.
    in_session(&mut talk, "sess-9", user_said("m1", "fix the "));
    in_session(&mut talk, "sess-9", user_said("m1", "build"));
    in_session(&mut talk, "sess-9", said("Looking."));
    in_session(&mut talk, "sess-9", call("t1", "Read main.rs", "read", "completed"));
    in_session(&mut talk, "sess-9", user_said("m2", "thanks"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    let users: Vec<&str> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(users, ["fix the build", "thanks"], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Looking.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    // What was done long ago is not what is being done: no turn, and the rail is not told it works.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started)), "{told:?}");
    assert!(talk.told.iter().all(|told| told.state != Some(AgentState::Working)), "{:?}", talk.told);
    // What is said next goes to that session.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("sess-9")));
    let screen = talk.plain();
    assert!(screen.contains("\u{203a} fix the build") && screen.contains("Looking.") && screen.contains("thanks"), "{screen}");
}

fn waiting_notes(told: &[chat::Event]) -> usize {
    told.iter()
        .filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("waiting for the program")))
        .count()
}

#[test]
fn a_session_that_another_program_still_holds_is_asked_for_again_until_it_is_let_go_of() {
    let held = json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32600, "message": "Invalid request: This Codex session is in use by another Codex client. (thread x already has an active writer)"}});
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(held);
    // Not the end: it is said that it waits, and nothing was asked yet.
    assert_eq!(talk.exit, None);
    assert!(talk.plain().contains("waiting for the program that has this session open"), "{}", talk.plain());
    // The window is told, so that it does not show a chat that is starting for a minute without a word.
    let told = talk.heard();
    assert_eq!(waiting_notes(&told), 1, "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    // A moment later it is asked for again, with a new id, and now it is let go of.
    talk.later(Duration::from_millis(500));
    talk.ev(Ev::Tick);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "too early");
    talk.later(HELD_RETRY_AFTER);
    talk.ev(Ev::Tick);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
    let again = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": again, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    assert_eq!(talk.exit, None);

    // One that is held for good is given up on, with what the agent said.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for id in 2..=u64::from(HELD_RETRIES) + 2 {
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "the session is in use by another client"}}));
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
    }
    // A window shows why, with the ways out, and the program stays for that.
    assert_eq!(talk.exit, None);
    assert!(talk.plain().contains("no session: the session is in use by another client"), "{}", talk.plain());
    // It was said once that it waits, and not at every try.
    let told = talk.heard();
    assert_eq!(waiting_notes(&told), 1, "{told:?}");
    // (The program is there still, and says so now and then.)
    assert_eq!(told.iter().rev().find(|event| **event != chat::Event::Beat), Some(&chat::Event::Over), "{told:?}");
    // What is another kind of failure is not asked again.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "no such session"}}));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
}

#[test]
fn a_session_is_resumed_where_it_cannot_be_loaded_and_not_at_all_where_it_can_be_neither() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
    assert_eq!(talk.sent[1]["method"], "session/resume");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-9");

    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent.len(), 1, "{:?}", talk.sent);
    // The window says why (the program stays for it); where nobody is there, it ends.
    assert_eq!(talk.exit, None);
    assert!(talk.plain().contains("cannot go back to a session"), "{}", talk.plain());
    let mut alone = Talk::new(Options { resume: Some("sess-9".into()), ..options(true) });
    up_with(&mut alone, json!({}));
    assert_eq!(alone.exit, Some(1));
}

#[test]
fn a_session_that_could_not_be_gone_back_to_is_told_to_the_window_once_and_the_program_stays_until_it_is_let_go_of() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": "ACP session load was cancelled: sess-9"}}}));
    let told = talk.heard();
    let bad: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(bad, ["no session: Internal error (ACP session load was cancelled: sess-9)"], "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{told:?}");
    assert_eq!(talk.exit, None);
    // The agent that is gone after that, and the time that goes by, say nothing more.
    talk.ev(Ev::Gone(Some(1)));
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    let later = talk.heard();
    assert!(!later.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over)), "{later:?}");
    assert_eq!(talk.exit, None);
    // The window letting go of it (the terminal going away, or Ctrl-C there) is the end.
    talk.ev(Ev::Key(Key::Ctrl('c')));
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_session_that_was_gone_back_to_tells_the_window_how_it_went() {
    // Loaded: what it told, counted.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-9", user_said("m1", "hello"));
    in_session(&mut talk, "sess-9", said("Hi."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Resumed { loaded: true, told: 2 }), "{told:?}");
    // Loaded, and nothing told: that is said as it is.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().contains(&chat::Event::Resumed { loaded: true, told: 0 }));
    // Only resumed: what was said is not shown, and that is said.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"resume": {}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(talk.heard().contains(&chat::Event::Resumed { loaded: false, told: 0 }));
    // A new session is not one that was gone back to.
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Resumed { .. })));
}

#[test]
fn a_session_to_go_back_to_is_named_on_the_command_line() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--resume 0f5c-12ab_9 -- agent"), false, false, 80).unwrap();
    assert_eq!(options.resume.as_deref(), Some("0f5c-12ab_9"));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().resume, None);
    for bad in ["--resume", "--resume a;b -- agent", "--resume $(x) -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

#[test]
fn files_go_along_with_what_is_said_a_picture_in_itself_and_another_file_as_a_link() {
    let dir = std::env::temp_dir().join(format!("cursio-acp-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (picture, note, gone) = (dir.join("shot one.png"), dir.join("note.md"), dir.join("gone.txt"));
    std::fs::write(&picture, [0x89, b'P', b'N', b'G']).unwrap();
    std::fs::write(&note, "# hello").unwrap();
    let named = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let files = vec![named(&picture), named(&note), named(&gone)];

    // An agent that takes pictures is given the picture.
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({"promptCapabilities": {"image": true}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: "what is this".into(), files: files.clone() });
    let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
    assert_eq!(prompt[0], json!({"type": "text", "text": "what is this"}));
    assert_eq!((&prompt[1]["type"], &prompt[1]["mimeType"]), (&json!("image"), &json!("image/png")));
    assert_eq!(prompt[1]["data"], crate::mcp::base64(&[0x89, b'P', b'N', b'G']));
    assert_eq!((&prompt[2]["type"], &prompt[2]["name"], &prompt[2]["mimeType"]), (&json!("resource_link"), &json!("note.md"), &json!("text/markdown")));
    assert_eq!(prompt[2]["uri"], format!("file://{}/note.md", dir.display()));
    // A file that is not there is not sent.
    assert_eq!(prompt.as_array().unwrap().len(), 3, "{prompt}");
    // A window is told of it, files and all.
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, files: sent, .. } if text == "what is this" && sent == &files)),
        "{told:?}"
    );
    assert!(talk.plain().contains("[shot one.png, note.md, gone.txt]"), "{}", talk.plain());

    // An agent that does not is given any other file as a link, which every agent takes (the address is written out), and the
    // picture is left out, with a note that says so: there is no message of nothing else.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: String::new(), files: vec![named(&picture)] });
    assert!(talk.sent.iter().all(|frame| frame["method"] != "session/prompt"), "{:?}", talk.sent);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("shot one.png was not sent"))), "{told:?}");
    talk.says(chat::Input::Say { text: String::new(), files: vec![named(&picture), named(&note)] });
    let prompt = talk.sent.last().unwrap()["params"]["prompt"].clone();
    assert_eq!(prompt.as_array().unwrap().len(), 1, "{prompt}");
    assert_eq!((&prompt[0]["type"], &prompt[0]["mimeType"]), (&json!("resource_link"), &json!("text/markdown")));
    assert!(prompt[0]["uri"].as_str().unwrap().ends_with("/note.md"), "{prompt}");
    // Nothing at all is not a message.
    let before = talk.sent.len();
    talk.says(chat::Input::Say { text: "  ".into(), files: Vec::new() });
    assert_eq!(talk.sent.len(), before);
    std::fs::remove_dir_all(&dir).ok();
}

/// A file in a folder of the test's own, which is deleted when it goes out of scope.
struct Scrap(PathBuf);

impl Scrap {
    fn next_id() -> usize {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn own(name: &str, bytes: &[u8]) -> Scrap {
        let dir = std::env::temp_dir().join(format!("cursio-shapes-{}-{}", std::process::id(), Self::next_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Scrap(path)
    }

    fn context(name: &str, bytes: &[u8]) -> Scrap {
        let ctx = crate::chat::context_dir();
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&ctx);
            let _ = std::fs::set_permissions(&ctx, std::fs::Permissions::from_mode(0o700));
        }
        #[cfg(not(unix))]
        let _ = std::fs::create_dir_all(&ctx);
        let dir = ctx.join(format!("test-{}-{}", std::process::id(), Self::next_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        Scrap(path)
    }

    fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Scrap {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// The prompt that an agent with these capabilities is given for `files`, said with `words`; the agent is the command `command`.
fn prompt_for(command: &str, capabilities: Value, words: &str, files: Vec<String>) -> (Value, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { command: vec![command.into(), "acp".into()], ..chatty() });
    up_with(&mut talk, capabilities);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let began = talk.heard();
    talk.says(chat::Input::Say { text: words.into(), files });
    let told = talk.heard();
    let prompt = talk.sent.iter().rev().find(|frame| frame["method"] == "session/prompt").map_or(Value::Null, |frame| frame["params"]["prompt"].clone());
    (prompt, [began, told].concat())
}

#[test]
fn what_an_agent_says_it_takes_in_a_prompt_is_told_to_the_window() {
    let (_, told) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "hi", Vec::new());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
    let (_, told) = prompt_for("agent", json!({}), "hi", Vec::new());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: false })), "{told:?}");
    // And it is no part of the conversation: a window that comes later is told it as well.
    let mut log = chat::ChatLog::default();
    assert!(!log.no_images);
    log.apply(chat::Event::Takes { image: false });
    assert!(log.no_images);
    log.apply(chat::Event::Reset);
    assert!(log.no_images, "what the agent can do is not forgotten with the conversation");
    log.apply(chat::Event::Takes { image: true });
    assert!(!log.no_images);
}

#[test]
fn a_picture_goes_in_the_message_for_an_agent_that_takes_pictures_and_is_left_out_with_a_note_for_one_that_does_not() {
    let picture = Scrap::own("shot.png", &[0x89, b'P', b'N', b'G']);
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "look", vec![picture.text()]);
    assert_eq!(prompt[1]["type"], "image", "{prompt}");
    assert_eq!(prompt[1]["mimeType"], "image/png");
    let (prompt, told) = prompt_for("agent", json!({"promptCapabilities": {"image": false}}), "look", vec![picture.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "look"}]), "the words go and the picture does not");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "shot.png was not sent: Fake Agent 1.2 takes no pictures")),
        "{told:?}"
    );
}

#[test]
fn what_a_mention_read_goes_in_the_message_as_text_for_an_agent_that_takes_it_and_as_a_link_for_one_that_does_not() {
    let kept = Scrap::context("diff-test.md", b"# changes\n+ one line\n");
    // An agent that takes embedded context is given the text itself, which it cannot fail to find.
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "review", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource", "{prompt}");
    assert_eq!(prompt[1]["resource"]["text"], "# changes\n+ one line\n");
    assert_eq!(prompt[1]["resource"]["mimeType"], "text/markdown");
    assert!(prompt[1]["resource"]["uri"].as_str().unwrap().starts_with("file://"), "{prompt}");
    // One that does not is given a link to the file.
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "review", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // A file of the person's own is a link in either case: only what Cursio wrote for the message is put in it.
    let own = Scrap::own("notes.md", b"mine");
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "read", vec![own.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // And text that is too much for a message is a link too.
    let big = Scrap::context("terminal-big.txt", &vec![b'x'; (dialect::MOST_EMBEDDED + 1) as usize]);
    let (prompt, _) = prompt_for("agent", json!({"promptCapabilities": {"embeddedContext": true}}), "read", vec![big.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
}

#[test]
fn omp_is_given_the_path_of_a_file_in_words_as_its_link_loses_the_address() {
    let own = Scrap::own("plan.md", b"steps");
    let (prompt, _) = prompt_for("omp", json!({"promptCapabilities": {"embeddedContext": true}}), "follow", vec![own.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "follow"}, {"type": "text", "text": format!("Attached file: {}", own.text())}]));
    // The others keep the address of a link, and are given one.
    let (prompt, _) = prompt_for("codex-acp", json!({}), "follow", vec![own.text()]);
    assert_eq!(prompt[1]["type"], "resource_link", "{prompt}");
    // What a mention read is the text itself for omp too, where it takes it.
    let kept = Scrap::context("terminal-omp.txt", b"$ cargo test\nok\n");
    let (prompt, _) = prompt_for("omp", json!({"promptCapabilities": {"embeddedContext": true}}), "why", vec![kept.text()]);
    assert_eq!(prompt[1]["type"], "resource", "{prompt}");
}

#[test]
fn a_file_over_the_most_that_goes_with_a_message_is_left_out_with_a_note() {
    let huge = Scrap::own("huge.bin", &[]);
    std::fs::File::create(&huge.0).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let (prompt, told) = prompt_for("agent", json!({"promptCapabilities": {"image": true}}), "here", vec![huge.text()]);
    assert_eq!(prompt, json!([{"type": "text", "text": "here"}]));
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == "huge.bin was not sent: it is larger than 50 MB")), "{told:?}");
}

// ---- how a command ended, whose agent it is, and what an agent calls its chat

fn text_of(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// What omp says of a command that is over: an echo of it and its output (with the notices that omp writes behind it) in the
/// content, and the same output, with the details of how it went, in the raw output.
fn omp_update(id: &str, status: &str, command: &str, printed: &str, details: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
        "content": [text_of(&format!("$ {command}")), text_of(printed)],
        "rawOutput": {"content": [{"type": "text", "text": printed}], "details": details}})
}

/// A tool call that ended, as a window was told of it: whether it went well, and what its card has.
fn ended(told: &[chat::Event], tool: &str) -> (bool, Vec<Detail>) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, ok, details, .. } if id == tool => Some((*ok, details.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{tool} ended in {told:?}"))
}

#[test]
fn a_command_that_did_not_end_with_0_is_told_with_its_code_whichever_agent_runs_it() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    // OpenCode says what it printed and the code in its raw output, and nothing in the content.
    talk.update(call("t1", "Run false", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "rawOutput": {"output": "boom\n", "metadata": {"exit": 1, "output": "boom\n"}}}));
    // omp has an echo and its notices in the content, and the code in the details.
    talk.update(call("t2", "Run ./build", "execute", "in_progress"));
    let notices = "error: nope\n\nWall time: 0.2 seconds\n\nCommand exited with code 2";
    talk.update(omp_update("t2", "failed", "./build", notices, json!({"exitCode": 2, "wallTimeMs": 200})));
    // A command that went well says no code in omp's details, and none is told; in OpenCode's it is 0, and none is told.
    talk.update(call("t3", "Run ./test", "execute", "in_progress"));
    talk.update(omp_update("t3", "completed", "./test", "all fine\n\nWall time: 1.5 seconds", json!({"wallTimeMs": 1500})));
    talk.update(call("t4", "Run true", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t4", "status": "completed",
        "rawOutput": {"output": "fine\n", "metadata": {"exit": 0, "output": "fine\n"}}}));
    let told = talk.heard();
    assert_eq!(ended(&told, "t1"), (true, vec![Detail::Output("boom".into()), Detail::Exit(1)]));
    assert_eq!(ended(&told, "t2"), (false, vec![Detail::Output("error: nope".into()), Detail::Exit(2)]));
    assert_eq!(ended(&told, "t3"), (true, vec![Detail::Output("all fine".into())]));
    assert_eq!(ended(&told, "t4"), (true, vec![Detail::Output("fine".into())]));
    // The screen of the pane has the output and the code in words, and nothing that only omp wrote.
    let screen = talk.plain();
    for said in ["boom", "exit 1", "error: nope", "exit 2", "all fine"] {
        assert!(screen.contains(said), "{said}: {screen}");
    }
    for not_said in ["exit 0", "$ ./build", "$ ./test", "Command exited", "Wall time"] {
        assert!(!screen.contains(not_said), "{not_said}: {screen}");
    }
}

#[test]
fn the_code_of_a_command_that_printed_a_lot_is_the_last_line_of_its_card_and_no_part_of_the_cut() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..chatty() });
    talk.up();
    talk.heard();
    let printed: String = (0..60).map(|n| format!("line {n}\n")).collect();
    talk.update(call("t1", "Run make", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "rawOutput": {"output": printed, "metadata": {"exit": 1}}}));
    let told = talk.heard();
    let (_, details) = ended(&told, "t1");
    assert_eq!(details.len(), HEAD + TAIL + 2);
    assert_eq!(details[HEAD], Detail::Left(60 - HEAD - TAIL));
    assert_eq!(details[details.len() - 2], Detail::Output("line 59".into()));
    assert_eq!(details.last(), Some(&Detail::Exit(1)));
    // What the card opens to is what it printed, with no code among the lines.
    let Some(chat::Event::Output { lines, .. }) = told.iter().find(|event| matches!(event, chat::Event::Output { .. })) else {
        panic!("{told:?}")
    };
    assert_eq!(lines.len(), 60);
    assert!(!lines.iter().any(|line| matches!(line, Detail::Exit(_))));
    // On the screen it comes after the line that says how many were left out.
    let screen = talk.plain();
    let (left, exit) = (screen.find("lines left out").expect("a cut"), screen.find("exit 1").expect("a code"));
    assert!(left < exit, "{screen}");
    // A window that comes later is told the same.
    talk.says(chat::Input::Resend);
    assert_eq!(ended(&talk.heard(), "t1").1, details);
}

#[test]
fn an_omp_that_is_not_signed_in_is_said_to_be_so_in_one_plain_line() {
    let line = "omp is not signed in: start omp in a pane and use /login, or set the provider's key";
    let unsigned = ["No model selected.\n\nUse /login to sign in, or /model to choose one.", "No API key found for anthropic.\n\nUse /login or set ANTHROPIC_API_KEY."];
    for details in unsigned {
        let mut talk = Talk::new(Options { command: vec!["/usr/local/bin/omp".into(), "acp".into()], prompt: Some("hi".into()), ..chatty() });
        talk.up();
        talk.heard();
        let id = talk.sent.last().unwrap()["id"].clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}}));
        // The pane says the line, and not what omp said: that is for nobody to read.
        let screen = talk.plain();
        assert!(screen.contains(&format!("\u{2717} {line}")), "{screen}");
        assert!(!screen.contains("Internal error") && !screen.contains("No model") && !screen.contains("No API key"), "{screen}");
        // So does the window, and so does whoever is told of the agent.
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, words, .. } if words == line)), "{told:?}");
        assert_eq!(talk.told.iter().rev().find_map(|told| told.message.as_deref()), Some(line));
        assert_eq!(talk.told.iter().rev().find_map(|told| told.state), Some(AgentState::Error));
    }
    // Another internal error is another failure, and is said as it was.
    let mut talk = Talk::new(Options { command: vec!["/usr/local/bin/omp".into(), "acp".into()], prompt: Some("hi".into()), ..chatty() });
    talk.up();
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": "the model is overloaded"}}}));
    let screen = talk.plain();
    assert!(screen.contains("it failed: Internal error (the model is overloaded)") && !screen.contains("not signed in"), "{screen}");
}

/// The titles that a screen was told, one after another (`ESC ] 2 ; title BEL` is how a program names its terminal).
fn titles_of(screen: &str) -> Vec<String> {
    screen.split("\x1b]2;").skip(1).filter_map(|rest| rest.split_once('\x07').map(|(title, _)| title.to_string())).collect()
}

fn titled(title: Value) -> Value {
    json!({"sessionUpdate": "session_info_update", "title": title})
}

#[test]
fn the_title_an_agent_gives_its_session_is_the_title_of_the_pane_unless_the_owner_named_it() {
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(titles_of(&talk.screen).is_empty());
    talk.update(titled(json!("Fix the build")));
    assert_eq!(titles_of(&talk.screen), ["Fix the build"]);
    // The same title is not said again, and an update with no title (the time of the last change, say) changes nothing.
    talk.update(titled(json!("Fix the build")));
    talk.update(json!({"sessionUpdate": "session_info_update", "updatedAt": "2026-10-12T10:25:00Z"}));
    assert_eq!(titles_of(&talk.screen), ["Fix the build"]);
    // A new one is, and one that is taken away (null, or no words) gives the pane its own name back: the title is nothing.
    talk.update(titled(json!("Fix the tests")));
    talk.update(titled(Value::Null));
    talk.update(titled(json!("  ")));
    assert_eq!(titles_of(&talk.screen), ["Fix the build", "Fix the tests", ""]);
    // What a stranger wrote is one line of words and no more than that to the terminal.
    let before = talk.screen.len();
    talk.update(titled(json!("bad\x1b]0;evil\x07 title\nof two lines")));
    let said = &talk.screen[before..];
    assert_eq!((said.matches('\x1b').count(), said.matches('\x07').count()), (1, 1), "{said:?}");
    assert_eq!(titles_of(said), ["bad title of two lines"]);
    // Where there is no chat it is not told.
    let mut talk = Talk::new(options(true));
    talk.up();
    talk.update(titled(json!("Fix the build")));
    assert!(titles_of(&talk.screen).is_empty(), "{:?}", talk.screen);
}

// ---- Cursio's tools, for the agent of a chat

/// The tool server that a chat is given, as the tests have it: a program, and the pane it is in.
fn cursio_server(args: &[&str]) -> McpServerSpec {
    McpServerSpec {
        name: "cursio".into(),
        command: "/opt/cursio/cursio".into(),
        args: args.iter().map(|word| word.to_string()).collect(),
        env: vec![("CURSIO_PANE".into(), "7".into())],
    }
}

fn with_tools(options: Options) -> Options {
    Options { mcp_servers: vec![cursio_server(&["mcp", "--read-only"])], ..options }
}

/// What an agent that takes no tools answers to the request that begins its session (pi-acp does).
fn refuses_servers(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "Invalid params",
        "data": {"details": "mcpServers: this agent does not take tool servers"}}})
}

#[test]
fn how_many_of_the_tools_a_chat_has_is_named_on_the_command_line_and_is_none_unless_asked() {
    use crate::config::ChatTools;
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().tools, ChatTools::None);
    for (level, tools) in [("none", ChatTools::None), ("read", ChatTools::Read), ("panes", ChatTools::Panes), ("all", ChatTools::All), ("ALL", ChatTools::All)] {
        let options = parse_args(&words(&format!("--tools {level} --name x -- agent --tools none")), false, false, 80).unwrap();
        assert_eq!(options.tools, tools, "{level}");
        // What the agent is run with is not mistaken for what this is; and the servers are made where the program is known,
        // not by reading the words.
        assert_eq!(options.command, ["agent", "--tools", "none"]);
        assert!(options.mcp_servers.is_empty());
    }
    for bad in ["--tools", "--tools everything -- agent", "--tools --name x -- agent", "--tools 1 -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

#[test]
fn the_tool_servers_of_a_chat_go_in_the_requests_that_begin_its_session_and_none_is_the_empty_list() {
    let server = cursio_server(&["mcp", "--read-only"]).to_json();
    let mut talk = Talk::new(with_tools(chatty()));
    talk.up();
    assert_eq!(talk.sent[1]["method"], "session/new");
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([server]));
    assert_eq!(talk.sent[1]["params"]["mcpServers"][0]["env"], json!([{"name": "CURSIO_PANE", "value": "7"}]));
    // A chat that was given no tools sends the list, empty, as it always did.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
    // A session that is gone back to carries them too, however the agent lets it be gone back to.
    for (capabilities, method) in
        [(json!({"loadSession": true}), "session/load"), (json!({"sessionCapabilities": {"resume": {}}}), "session/resume")]
    {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..with_tools(chatty()) });
        up_with(&mut talk, capabilities);
        assert_eq!(talk.sent[1]["method"], method);
        assert_eq!(talk.sent[1]["params"]["sessionId"], "sess-9");
        assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([server]), "{method}");
    }
}

#[test]
fn an_agent_that_takes_no_tools_is_asked_again_without_them_once_and_the_chat_says_so_quietly() {
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let mut told = talk.heard();
    talk.hears(refuses_servers(2));
    // Not the end: the same request again, with a new id and no tool servers.
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    let again = talk.sent.last().unwrap();
    assert_eq!(again["id"], 3);
    assert_eq!((&again["params"]["cwd"], &again["params"]["mcpServers"]), (&json!("/work/project"), &json!([])));
    // One line that says why there are none: on the screen at once.
    assert_eq!(talk.plain().matches("does not take tools").count(), 1, "{}", talk.plain());
    told.extend(talk.heard());
    // And the chat is one like any other after it. A window is told when the chat is up and not before, which is no
    // error: a chat takes back what it was told while it started, and this is to stay.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    let up = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("up");
    let said = told.iter().position(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("does not take tools")));
    assert!(said > Some(up), "{told:?}");
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let kept = log.items.iter().filter(|item| matches!(item, chat::Item::Note { text, bad: false } if text.contains("does not take tools")));
    assert_eq!(kept.count(), 1, "{:?}", log.describe());
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt");
    assert_eq!(talk.exit, None);

    // The same refusal again is not asked about again: it is a failure like any other.
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    talk.hears(refuses_servers(3));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("no session:"), "{}", talk.plain());

    // A refusal that is not of the tools is not taken for one, and a chat that was given none has none to leave out.
    let mut talk = Talk::new(with_tools(chatty()));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "no model is set up"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, Some(1));
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn a_session_that_is_gone_back_to_is_asked_for_again_without_the_tools_an_agent_does_not_take() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..with_tools(chatty()) });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
    let again = talk.sent.last().unwrap();
    assert_eq!((&again["params"]["sessionId"], &again["params"]["mcpServers"]), (&json!("sess-9"), &json!([])));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
}

#[test]
fn a_permission_that_offers_nothing_to_choose_is_cancelled_and_not_asked() {
    // Enter on a list with no row used to answer row 0, and `ask.offers[0]` was not there: the chat panicked.
    for offered in [json!([]), json!([{"name": "no id", "kind": "allow_once"}]), Value::Null] {
        let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
        talk.up();
        let mut request = permission_request(40, "t1", &[]);
        request["params"]["options"] = offered.clone();
        talk.hears(request);
        talk.types(b"\r");
        assert!(talk.asks_is_empty(), "{offered}: nothing can be chosen, so nothing is asked");
        let answer = talk.sent.last().unwrap();
        assert_eq!(answer["id"], 40, "{offered}");
        assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}), "{offered}");
        assert_eq!(talk.exit, None, "{offered}");
    }
}

#[test]
fn a_permission_that_comes_after_stop_is_cancelled_and_not_asked() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.types(&[0x03]);
    assert!(talk.sent_methods().contains(&"session/cancel".to_string()), "{:?}", talk.sent);
    // The turn is being cancelled: a request that arrives now is for a turn that is over, and Ctrl-C at its list would leave.
    talk.hears(permission_request(41, "t1", &ALLOW_OR_NOT));
    assert!(talk.asks_is_empty());
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 41);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(talk.exit, None);
}

// ---- what an agent says reaches a screen

#[test]
fn what_an_agent_says_cannot_act_on_the_terminal_it_is_shown_on() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    // The clipboard, a command to a window, a move up and an erase over a question, a colour, a device string, a lone return.
    talk.update(said("ok \u{1b}]52;c;aGFja2Vk\u{7} \u{1b}]7700;{}\u{1b}\\\u{1b}[2A\u{1b}[J\u{1b}[31mred\u{1b}[0m \u{1b}P1;2|x\u{1b}\\end\r\nnext\rlone"));
    talk.update(call("t1", "Run \u{1b}]52;c;aGFja2Vk\u{7}ls", "execute", "in_progress"));
    talk.ev(Ev::Log("Error: \u{1b}]52;c;aGFja2Vk\u{7}\u{1b}[31mno API key\u{1b}[0m".into()));
    talk.ev(Ev::Gone(Some(1)));
    for acts in ["\x1b]", "\x07", "\x1bP", "\x1b[2A", "\x1b[J"] {
        assert!(!talk.screen.contains(acts), "{acts:?} in {:?}", talk.screen);
    }
    let screen = talk.plain();
    assert!(screen.contains("ok  red end\nnextlone") && screen.contains("Run ls") && screen.contains("Error: no API key"), "{screen}");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "ok  red end\r\nnextlone")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { title, .. } if title == "Run ls")), "{told:?}");
}

// ---- what an agent says without end is kept within bounds

#[test]
fn a_message_and_a_plan_that_never_end_are_kept_within_bounds() {
    // A message that goes on in pieces: what is kept of it is its end, and not all of it.
    let mut transcript = Transcript::default();
    let piece = "word ".repeat(200);
    for n in 0..5000 {
        transcript.update(&said(&format!("{n} {piece}")));
    }
    let kept = transcript.answer();
    assert!((64 * 1024..=200 * 1024).contains(&kept.len()), "{}", kept.len());
    assert!(kept.ends_with(&piece) && kept.contains("4999 word"), "its end is what is kept");
    // A plan of a hundred thousand steps is a plan of the first thousand, and each step is a few lines at most.
    let entries: Vec<Value> = (0..100_000).map(|n| json!({"content": format!("step {n} {}", "x".repeat(5000)), "status": "pending"})).collect();
    let Some(Draw::Plan(steps)) = transcript.update(&json!({"sessionUpdate": "plan", "entries": entries})).into_iter().next() else {
        panic!("no plan");
    };
    assert_eq!(steps.len(), 1000);
    assert!(steps.iter().all(|step| step.what.chars().count() <= 2000) && steps[999].what.starts_with("step 999 "));
    // The same of the todos that Cursor sends.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    let todos: Vec<Value> = (0..3000).map(|n| json!({"id": n.to_string(), "content": format!("todo {n}"), "status": "completed"})).collect();
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": todos, "merge": false}}));
    let screen = talk.plain();
    assert!(screen.contains("Steps 1000/1000") && screen.contains("todo 999") && !screen.contains("todo 1000"), "{}", screen.len());
}

// ---- what is left at the end of a turn, and a session that is never opened

#[test]
fn a_permission_that_is_still_asked_when_the_turn_ends_is_answered_cancelled() {
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.up();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    assert!(!talk.asks_is_empty(), "the user is asked");
    // The agent ends the turn without waiting for the answer.
    let turn = talk.sent.iter().find(|value| value["method"] == "session/prompt").expect("a prompt").clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn["id"], "result": {"stopReason": "end_turn"}}));
    assert!(talk.asks_is_empty(), "nothing is asked of the user any more");
    let answer = talk.sent.iter().find(|value| value["id"] == 42 && value.get("method").is_none()).expect("the request was answered");
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "cancelled"}));
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_that_never_opens_the_session_is_given_up_on_and_one_that_goes_on_saying_things_is_not() {
    // Silent for the time there is: it is said, and the chat ends.
    let mut talk = Talk::new(Options { prompt: Some("test it".into()), ..options(true) });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.later(SESSION_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "not yet");
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains("said nothing for 120 seconds"), "{}", talk.plain());

    // Loading a session tells all of it, for longer than that: what is heard is not silence.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    for n in 0..6 {
        talk.later(SESSION_WITHIN / 2);
        in_session(&mut talk, "sess-9", user_said(&format!("m{n}"), "hello"));
        talk.ev(Ev::Tick);
    }
    assert_eq!(talk.exit, None, "{}", talk.plain());
}

// ---- an agent that does not read what is said to it

/// The line that the engine said last, as the world gives it back when it could not be written to the agent.
fn unwritten(talk: &Talk) -> Ev {
    Ev::NotRead(talk.sent.last().expect("something was said").to_string())
}

const NOT_READ_WORDS: &str = "the agent does not read what is said to it";

/// How many times a window was told that the agent does not read.
fn notes_of_not_reading(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: true } if text == NOT_READ_WORDS)).count()
}

#[test]
fn a_request_that_could_not_be_written_is_answered_as_a_failure_and_the_pane_says_the_agent_does_not_read_once() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "fix it".into(), files: vec![] });
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    // The agent does not read, and the prompt is given back: the turn is over with the failure, and nothing waits for the agent.
    let ev = unwritten(&talk);
    talk.ev(ev);
    let screen = talk.plain();
    assert!(screen.contains(&format!("\u{2717} {NOT_READ_WORDS}")), "{screen}");
    assert!(screen.contains(&format!("it failed: {NOT_READ_WORDS}")), "{screen}");
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 1, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, .. })), "{told:?}");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, None);
    // What is said next is a turn of its own and fails the same, and the pane does not say it again.
    talk.says(chat::Input::Say { text: "and again".into(), files: vec![] });
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 2);
    let ev = unwritten(&talk);
    talk.ev(ev);
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 0, "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, .. })), "{told:?}");
    assert_eq!(talk.plain().matches(&format!("\u{2717} {NOT_READ_WORDS}")).count(), 1, "{}", talk.plain());
    assert_eq!(talk.plain().matches(&format!("it failed: {NOT_READ_WORDS}")).count(), 2, "{}", talk.plain());
    // An agent that reads again is said to, and the turn goes as any: the answer to this prompt is taken up.
    talk.says(chat::Input::Say { text: "now".into(), files: vec![] });
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })));
}

#[test]
fn an_answer_or_a_notice_that_could_not_be_written_is_left_out_with_nothing_to_wait_for_and_the_pane_says_it_once() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
    talk.heard();
    let turn = last_id(&talk);
    // The answer to a request of the agent's (what an agent that floods them is answered with), and the notice that cancels.
    for line in [refuse(&json!(7), NO_SUCH_METHOD, "x: this client does not do that"), notice("session/cancel", json!({"sessionId": "s1"}))] {
        talk.ev(Ev::NotRead(line));
    }
    for n in 0..100 {
        talk.ev(Ev::NotRead(refuse(&json!(100 + n), NO_SUCH_METHOD, "y: this client does not do that")));
    }
    // A line that is not one is nothing either.
    talk.ev(Ev::NotRead("not json".to_string()));
    let told = talk.heard();
    assert_eq!(notes_of_not_reading(&told), 1, "{told:?}");
    assert_eq!(told.len(), 1, "nothing else came of it: {told:?}");
    assert!(!talk.plain().contains("it failed"), "{}", talk.plain());
    assert_eq!(talk.plain().matches(NOT_READ_WORDS).count(), 1, "{}", talk.plain());
    assert_eq!(talk.exit, None);
    // The turn that was going on is still going on, and ends as the agent says.
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })));
}

#[test]
fn a_connection_that_is_not_read_is_said_so_once_each_and_an_initialize_that_was_not_written_is_the_end() {
    // The first request, given back: it is the end, said with why.
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    let ev = unwritten(&talk);
    talk.ev(ev);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("the agent did not take `initialize`: {NOT_READ_WORDS}")), "{}", talk.plain());

    // A connection that is begun again after a sign-in is another one: it is said of it too.
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    assert_eq!(notes_of_not_reading(&talk.heard()), 1);
    talk.ev(Ev::LoginDone(Ok(())));
    talk.heard();
    talk.ev(Ev::NotRead(r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#.to_string()));
    assert_eq!(notes_of_not_reading(&talk.heard()), 1);
}

// ---- a sign-in that is not waited for for ever

fn gemini_hello() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "gemini", "title": "Gemini CLI"},
        "authMethods": [{"id": "oauth", "name": "Log in with Google"}, {"id": "key", "name": "API key"}]}})
}

const NO_SIGN: &str = "no sign of the sign-in for 15 minutes; run it again";

/// A chat where a person chose the first way from the list, and the agent was asked to sign itself in: the answer to that is waited for.
fn signing_in_by_the_agent() -> (Talk, Value) {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(gemini_hello());
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "authenticate");
    talk.heard();
    (talk, asked)
}

/// What a window was told since it last looked, but for the beat that says the program is there.
fn told_but_beats(talk: &mut Talk) -> Vec<chat::Event> {
    talk.heard().into_iter().filter(|event| !matches!(event, chat::Event::Beat)).collect()
}

#[test]
fn a_sign_in_that_the_agent_does_is_given_up_on_for_want_of_a_sign_of_life_and_is_run_again_by_the_person() {
    let (mut talk, asked) = signing_in_by_the_agent();
    // Nearly the time that there is, with nothing at all: not yet.
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    assert!(talk.asks_is_empty() && told_but_beats(&mut talk).is_empty());
    // Past it: it failed as a sign-in does, with the ways to begin again asked, and what went wrong said.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let (again, _, _, offers) = ask_of(&told);
    assert_eq!(offers, ["Log in with Google", "API key"]);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: {NO_SIGN}"))), "{told:?}");
    assert!(talk.plain().contains(&format!("signing in failed: {NO_SIGN}")), "{}", talk.plain());
    assert_eq!(talk.exit, None);
    // The person is asked, and is not hurried: it is not said again however long the question is left.
    talk.later(SIGN_IN_WITHIN * 3);
    talk.ev(Ev::Tick);
    assert!(told_but_beats(&mut talk).is_empty());
    // What the agent says to the request that was given up on is not heard: the session is not begun by it.
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {}}));
    assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/new").count(), 1, "{:?}", talk.sent_methods());
    // The person runs it again, by the same way: the agent is asked again, and is waited for as it was.
    talk.says(chat::Input::Answer { ask: again, choice: Some(0) });
    let sent = talk.sent.last().unwrap().clone();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("oauth")));
    assert_ne!(sent["id"], asked["id"]);
    talk.later(SIGN_IN_WITHIN / 2);
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"], "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
}

#[test]
fn what_the_agent_says_and_a_key_that_is_pressed_are_signs_of_life_of_a_sign_in_and_ctrl_c_leaves_at_any_time() {
    let (mut talk, _) = signing_in_by_the_agent();
    let almost = SIGN_IN_WITHIN - Duration::from_secs(60);
    let notice = parse(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#).expect("a message");
    // After each sign nearly all of the time goes by, and it is not over: forty minutes and more, in all.
    let signs = [
        Ev::Agent(notice),
        Ev::Log("Waiting for you to sign in at https://example.com/device".into()),
        Ev::Noise("still here".into()),
        Ev::Key(Key::Char('a')),
    ];
    for sign in signs {
        talk.ev(sign);
        talk.later(almost);
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None);
        assert!(talk.asks_is_empty(), "given up on though there was a sign of life: {}", talk.plain());
    }
    // No sign for the time: it is over, as it is without any.
    talk.later(Duration::from_secs(120));
    talk.ev(Ev::Tick);
    assert!(!talk.asks_is_empty());

    // Ctrl-C leaves at any time while it is waited for.
    let (mut talk, _) = signing_in_by_the_agent();
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(30));
    talk.types(&[0x03]);
    assert_eq!(talk.exit, Some(130));
}

#[test]
fn a_sign_in_that_was_asked_for_by_name_is_the_end_of_the_chat_when_it_is_given_up_on() {
    let mut talk = Talk::new(Options { auth: Some("oauth".into()), ..options(false) });
    talk.ev(Ev::Start);
    talk.hears(gemini_hello());
    assert_eq!(talk.sent.last().unwrap()["method"], "authenticate");
    talk.later(SIGN_IN_WITHIN - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None);
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.plain().contains(&format!("signing in failed: {NO_SIGN}")), "{}", talk.plain());
}

#[test]
fn a_terminal_sign_in_that_was_given_up_on_is_said_with_how_to_do_it_by_hand_and_is_asked_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(pi_hello(1));
    talk.hears(wants_signing_in(2));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    // What `cli::run_login` ends with when there was no sign of the person at the terminal for the time.
    talk.ev(Ev::LoginDone(Err(no_sign_of_it(SIGN_IN_WITHIN))));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &format!("signing in failed: {NO_SIGN}; {BY_HAND}"))),
        "{told:?}"
    );
    let (again, _, _, offers) = ask_of(&told);
    assert_ne!(again, ask);
    assert_eq!(offers, ["Launch pi in the terminal", "API key"]);
    assert_eq!(talk.exit, None);
}

// ---- omp: what its ACP server says of a session, and what a person can change and see in the chat
//
// Written from the source of omp's ACP server (acp-agent.ts of omp 18.6.1: `#buildConfigOptions`, `newSession`, `loadSession`,
// `setSessionConfigOption`) and of its event mapper (acp-event-mapper.ts: the `todo` tool's result and the flat plan), not recorded.

/// What omp's ACP server answers to `session/new`, `session/load` and `session/resume`: the options (the mode, the model as `provider/id`
/// with the same words as its description, the thinking levels that the model has after Off and Auto) and the older `modes` too.
fn omp_session(model: &str, thinking: &str, levels: &[&str], mode: &str) -> Value {
    let modes = json!([
        {"id": "default", "name": "Default", "description": "Standard ACP headless mode"},
        {"id": "plan", "name": "Plan", "description": "Read-only planning mode that drafts a plan to a markdown file before any code changes"},
    ]);
    let mut thinking_options = vec![json!({"value": "off", "name": "Off"}), json!({"value": "auto", "name": "Auto", "description": "Auto-detect per prompt"})];
    thinking_options.extend(levels.iter().map(|level| json!({"value": level, "name": level})));
    json!({
        "sessionId": "s1",
        "configOptions": [
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode,
             "options": modes.as_array().unwrap().iter().map(|m| json!({"value": m["id"], "name": m["name"], "description": m["description"]})).collect::<Vec<_>>()},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": model, "options": [
                {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "description": "anthropic/claude-sonnet-4-5"},
                {"value": "openrouter/anthropic/claude-sonnet-4.5", "name": "Claude Sonnet 4.5", "description": "openrouter/anthropic/claude-sonnet-4.5"},
                {"value": "openai/gpt-5.2", "name": "GPT-5.2", "description": "openai/gpt-5.2"},
            ]},
            {"id": "thinking", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": thinking, "options": thinking_options},
        ],
        "modes": {"availableModes": modes, "currentModeId": mode},
    })
}

fn omp_capabilities() -> Value {
    json!({
        "loadSession": true,
        "mcpCapabilities": {"http": true, "sse": true},
        "promptCapabilities": {"embeddedContext": true, "image": true},
        "sessionCapabilities": {"list": {}, "fork": {}, "resume": {}, "close": {}},
    })
}

/// The picked value of the setting with this id, in what was told (which has the settings in it).
fn picked(told: &[chat::Event], id: &str) -> String {
    settings_told(told).into_iter().find(|setting| setting.id == id).map(|setting| setting.current).unwrap_or_default()
}

/// What a window that came now would be told the settings are: the agent says nothing again of what did not change, so what was told
/// last is asked for by being told everything again.
fn settings_now(talk: &mut Talk) -> Vec<chat::Setting> {
    talk.heard();
    talk.says(chat::Input::Resend);
    settings_told(&talk.heard())
}

fn picked_now(talk: &mut Talk, id: &str) -> String {
    settings_now(talk).into_iter().find(|setting| setting.id == id).map(|setting| setting.current).unwrap_or_default()
}

#[test]
fn omps_model_mode_and_thinking_are_what_omp_says_and_each_change_is_asked_the_way_omp_takes_it() {
    let mut talk = Talk::new(chatty());
    talk.up_saying(omp_session("anthropic/claude-sonnet-4-5", "auto", &["minimal", "low", "medium", "high"], "default"));
    let items = settings_told(&talk.heard());
    // All three, by what each is for, in omp's order; the older `modes` that come with them are not a second picker.
    assert_eq!(
        items.iter().map(|item| (item.id.as_str(), item.category.as_str())).collect::<Vec<_>>(),
        [("mode", "mode"), ("model", "model"), ("thinking", "thought_level")]
    );
    assert_eq!(items.iter().map(|item| item.current_name()).collect::<Vec<_>>(), ["Default", "Claude Sonnet 4.5", "Auto"]);
    // The same model by two providers has one name: what tells them apart is the description, `provider/id`, which is also the value.
    let sonnets: Vec<(&str, &str)> =
        items[1].choices.iter().filter(|choice| choice.name == "Claude Sonnet 4.5").map(|choice| (choice.value.as_str(), choice.note.as_str())).collect();
    assert_eq!(sonnets, [("anthropic/claude-sonnet-4-5", "anthropic/claude-sonnet-4-5"), ("openrouter/anthropic/claude-sonnet-4.5", "openrouter/anthropic/claude-sonnet-4.5")]);
    assert_eq!(items[2].choices.iter().map(|choice| choice.value.as_str()).collect::<Vec<_>>(), ["off", "auto", "minimal", "low", "medium", "high"]);
    assert_eq!((items[2].choices[0].name.as_str(), items[2].choices[1].note.as_str()), ("Off", "Auto-detect per prompt"));
    assert_eq!(items[0].choices[1].note, "Read-only planning mode that drafts a plan to a markdown file before any code changes");

    // The effort is a config option like the other two: there is no `session/set_model` or `set_mode` for omp to be asked.
    talk.says(chat::Input::Set { id: "thinking".into(), value: "high".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "thinking", "value": "high"}));
    assert_eq!(picked(&talk.heard(), "thinking"), "high", "the window is told that it is so at once");
    let high = omp_session("anthropic/claude-sonnet-4-5", "high", &["minimal", "low", "medium", "high"], "default");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": high["configOptions"]}}));
    assert_eq!(picked_now(&mut talk, "thinking"), "high");
    assert!(talk.plain().contains("thinking: high"), "{}", talk.plain());

    // A model whose value has slashes in it is asked for by that value. A model that does not reason has no levels: omp answers
    // with the options as they are now, the effort is Off and the list of it is shorter.
    talk.says(chat::Input::Set { id: "model".into(), value: "openrouter/anthropic/claude-sonnet-4.5".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "model", "value": "openrouter/anthropic/claude-sonnet-4.5"}));
    talk.heard();
    let plain = omp_session("openrouter/anthropic/claude-sonnet-4.5", "off", &[], "default");
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {"configOptions": plain["configOptions"]}}));
    let items = settings_now(&mut talk);
    assert_eq!((items[1].current.as_str(), items[2].current.as_str(), items[2].choices.len()), ("openrouter/anthropic/claude-sonnet-4.5", "off", 2), "{items:?}");

    // omp changes the model by itself (it falls back to another when one fails) and says so as an update of the options.
    talk.update(json!({"sessionUpdate": "config_option_update",
        "configOptions": omp_session("openai/gpt-5.2", "medium", &["low", "medium", "high"], "default")["configOptions"]}));
    let items = settings_now(&mut talk);
    assert_eq!((items[1].current_name(), items[2].current.as_str(), items[2].choices.len()), ("GPT-5.2", "medium", 5), "{items:?}");

    // The mode is asked the same way, and what omp says of it (`current_mode_update`) is the mode.
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!((asked["method"].as_str(), &asked["params"]), (Some("session/set_config_option"), &json!({"sessionId": "s1", "configId": "mode", "value": "plan"})));
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    assert_eq!(picked_now(&mut talk, "mode"), "plan");
    // omp refuses what it does not have (`Unknown ACP model`): the choice goes back, and it is said.
    talk.says(chat::Input::Set { id: "model".into(), value: "anthropic/claude-sonnet-4-5".into() });
    let call = talk.sent.last().unwrap()["id"].clone();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": call, "error": {"code": -32603, "message": "Internal error", "data": {"details": "Unknown ACP model: anthropic/claude-sonnet-4-5"}}}));
    let told = talk.heard();
    assert_eq!(picked(&told, "model"), "openai/gpt-5.2");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("Unknown ACP model"))), "{told:?}");
    // A window that comes later is told what it all is now.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!((picked(&again, "model"), picked(&again, "mode"), picked(&again, "thinking")), ("openai/gpt-5.2".into(), "plan".into(), "medium".into()));
}

#[test]
fn an_omp_with_nothing_signed_in_offers_no_model_and_the_pickers_it_has_stay() {
    // `models.length > 0` is what puts the model in the options (acp-agent.ts:1757): signed out, there is none.
    let mut session = omp_session("", "off", &[], "default");
    let options = session["configOptions"].as_array_mut().unwrap();
    options.retain(|option| option["id"] != "model");
    let mut talk = Talk::new(chatty());
    talk.up_saying(session);
    let items = settings_told(&talk.heard());
    assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["mode", "thinking"]);
}

#[test]
fn an_omp_session_that_is_gone_back_to_is_loaded_with_its_pickers_its_commands_and_its_title() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // omp tells both ways of going back; the one that tells what was said is the one that is asked for.
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    assert_eq!(talk.sent[1]["params"]["sessionId"], id);
    // omp replays the session as updates (`#replaySessionHistory`): what the user said, what it thought and said, each tool call.
    in_session(&mut talk, id, user_said("m1", "plan the parser"));
    in_session(&mut talk, id, json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "A look first."}}));
    in_session(&mut talk, id, call("t1", "Read main.rs", "read", "completed"));
    in_session(&mut talk, id, said("Here it is."));
    // Its answer has no `sessionId` of its own: the session is the one that was asked for.
    let mut session = omp_session("anthropic/claude-sonnet-4-5", "high", &["minimal", "low", "medium", "high"], "plan");
    session.as_object_mut().unwrap().remove("sessionId");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(known), .. } if known == id)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told } if *told >= 4)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: false, .. } if text == "plan the parser")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Here it is.")), "{told:?}");
    // The pickers are what the loaded session is in, and not what a new one would be.
    assert_eq!((picked(&told, "mode"), picked(&told, "model"), picked(&told, "thinking")), ("plan".into(), "anthropic/claude-sonnet-4-5".into(), "high".into()));
    // What omp adds after it answered: its commands, and the title that the pane is called by.
    in_session(&mut talk, id, json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "compact", "description": "Compact the context"}, {"name": "plan", "description": "Plan mode"}]}));
    in_session(&mut talk, id, json!({"sessionUpdate": "session_info_update", "title": "Plan the parser", "updatedAt": "2026-10-12T10:00:00.000Z"}));
    let later = talk.heard();
    assert_eq!(commands_told(&later).map(|items| items.into_iter().map(|command| command.name).collect::<Vec<_>>()), Some(vec!["compact".to_string(), "plan".to_string()]));
    assert_eq!(titles_of(&talk.screen), ["Plan the parser"], "the pane is called by the session's title");
    // What is said next goes to that session.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!(id)));
}

#[test]
fn an_omp_session_that_is_not_there_is_said_with_omps_words_and_not_asked_for_again() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // What omp throws (`ACP session not found`, acp-agent.ts:1249) reaches a client as an internal error with the words in its details.
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": format!("ACP session not found: {id}")}}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "not asked for again");
    assert_eq!(talk.exit, None, "the window stays, to say why and to offer the way out");
    let told = talk.heard();
    let bad: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(bad, [format!("no session: Internal error (ACP session not found: {id})")], "{told:?}");
    assert_eq!(told.last(), Some(&chat::Event::Over), "{told:?}");
}

#[test]
fn omps_usage_comes_when_a_turn_ends_and_the_usage_in_the_answer_to_the_prompt_is_not_the_chip() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    let prompt = last_id(&talk);
    talk.heard();
    talk.update(said("Hi."));
    // omp says the context and the cost of the session at the end of a turn, before it answers the prompt; the answer has the tokens
    // of that turn (`usage`), which are not what is in the context.
    talk.update(json!({"sessionUpdate": "usage_update", "used": 12345, "size": 200000, "cost": {"amount": 0.0123, "currency": "USD"}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {
        "stopReason": "end_turn", "usage": {"inputTokens": 1200, "outputTokens": 340, "totalTokens": 1540, "thoughtTokens": 0}}}));
    let told = talk.heard();
    let chips: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Usage { .. })).collect();
    let chip = chat::Event::Usage { used: 12_345, size: 200_000, cost: Some(chat::Cost { amount: 0.0123, currency: "USD".into() }) };
    assert_eq!(chips, [&chip], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
}

// ---- omp's todo list and the subagents it runs, as data (`acp::plan`)
//
// The `todo` tool's result has the whole list, with its phases, in `details.phases` (acp-event-mapper.ts `extractTodoPhases`), where the
// `plan` update that is made of it has only the tasks; the `task` tool says the subagents it runs in `details.progress` of its updates.

/// The result of omp's `todo` tool, as its ACP server tells it (`rawOutput` of the update that ends the call): the whole list is in
/// `details.phases` (`extractTodoPhases` of acp-event-mapper.ts), each task as `TodoItem` of omp's RPC wire.
fn omp_todo_result() -> Value {
    json!({"content": [{"type": "text", "text": "Todo list updated"}], "details": {"phases": [
        {"name": "Setup", "tasks": [{"content": "Read the spec", "status": "completed"}, {"content": "Write the parser", "status": "in_progress"}]},
        {"name": "Ship", "tasks": [{"content": "Get a review", "status": "blocked", "blocker": "waits for CI"}, {"content": "An old idea", "status": "abandoned"}]},
    ]}})
}

/// The flat plan that omp's event mapper makes of it: abandoned is completed, blocked is pending (`todoStatusMap`).
fn omp_flat_plan() -> Value {
    json!({"sessionUpdate": "plan", "entries": [
        {"content": "Read the spec", "priority": "medium", "status": "completed"},
        {"content": "Write the parser", "priority": "medium", "status": "in_progress"},
        {"content": "Get a review", "priority": "medium", "status": "pending"},
        {"content": "An old idea", "priority": "medium", "status": "completed"},
    ]})
}

fn todos_told(told: &[chat::Event]) -> Vec<Vec<plan::Phase>> {
    told.iter().filter_map(|event| if let chat::Event::Todos { phases } = event { Some(phases.clone()) } else { None }).collect()
}

#[test]
fn omps_todo_list_is_told_whole_with_its_phases_and_cleared_when_omp_clears_it() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "plan it".into(), files: vec![] });
    talk.heard();
    talk.update(call("t1", "Update todos", "other", "in_progress"));
    let ended = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": omp_todo_result()});
    talk.update(ended.clone());
    talk.update(omp_flat_plan());
    let told = talk.heard();
    let lists = todos_told(&told);
    assert_eq!(lists.len(), 1, "{told:?}");
    // What the flat plan loses is there: the names of the phases, what blocks a task, what was given up.
    assert_eq!(lists[0].iter().map(|phase| phase.name.as_str()).collect::<Vec<_>>(), ["Setup", "Ship"]);
    assert_eq!(lists[0][1].tasks[0].blocker.as_deref(), Some("waits for CI"));
    assert_eq!(lists[0][1].tasks[1].status, plan::TodoStatus::Abandoned);
    // The flat plan is told as it was before, for the row of the plan and its chip.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Plan { steps } if steps.len() == 4)), "{told:?}");
    // The window reads it, and a script can: the same lines as for the plan chip, and the list.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let lines = log.describe();
    assert!(lines.contains(&"todos 2/4, 1 blocked".to_string()), "{lines:?}");
    assert!(lines.contains(&"  [!] Get a review (blocked: waits for CI)".to_string()), "{lines:?}");
    assert!(lines.contains(&"todo at: Write the parser".to_string()), "{lines:?}");

    // The same list told again is no news; a call that failed says no list; what is not a list is not one.
    talk.update(ended);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "failed", "rawOutput": {"details": {"phases": []}}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t3", "status": "completed", "rawOutput": {"details": {"path": "a.rs"}}}));
    assert!(todos_told(&talk.heard()).is_empty());
    // A window that comes later is told the list, after what the agent is.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(todos_told(&again), lists);
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    // omp clears the list (`todo_auto_clear`, a plan with no entries) and the window is told that there is none.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    assert_eq!(todos_told(&talk.heard()), vec![Vec::<plan::Phase>::new()]);
    // An agent that has no list and says a plan with nothing in it says nothing new.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    assert!(todos_told(&talk.heard()).is_empty());

    // A `todo_write` call with phases in `rawInput` or a `todo_reminder` update emits `Event::Plan` even without a separate `plan` update.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "t4",
        "title": "todo_write",
        "kind": "other",
        "status": "in_progress",
        "rawInput": {"phases": [{"id": "p1", "name": " Verify ", "tasks": [
            {"id": "task-1", "content": "Check plan steps", "status": "in_progress"},
            {"id": "task-2", "content": "Ship commit", "status": "pending"},
        ]}]}
    }));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(
            event,
            chat::Event::Plan { steps }
                if steps == &[
                    chat::Step { what: "Check plan steps".into(), status: chat::StepStatus::Doing },
                    chat::Step { what: "Ship commit".into(), status: chat::StepStatus::Pending },
                ]
        )),
        "{told:?}"
    );
}

#[test]
fn an_agent_that_is_not_omp_has_no_todo_list_to_tell() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(omp_flat_plan());
    talk.update(call("t1", "Read main.rs", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": {"content": [], "details": {"path": "main.rs"}}}));
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    let told = talk.heard();
    assert!(todos_told(&told).is_empty() && !told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "{told:?}");
}

#[test]
fn the_subagents_that_omps_task_tool_says_it_runs_are_told_to_the_window_as_a_roster() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "look into it".into(), files: vec![] });
    talk.heard();
    talk.update(call("t1", "Searching the loaders", "other", "in_progress"));
    let running = |first: &str, second: &str, tokens: u64| {
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress", "rawOutput": {"content": [], "details": {"results": [], "progress": [
            {"id": "FindLoader", "index": 0, "agent": "explore", "agentSource": "bundled", "status": first, "task": "FindLoader", "description": "Find the loader",
             "toolCount": 2, "tokens": tokens, "durationMs": 1500, "currentTool": "grep"},
            {"id": "FindWriter", "index": 1, "agent": "explore", "agentSource": "bundled", "status": second, "task": "FindWriter", "description": "Find the writer"},
        ]}}})
    };
    let roster_of = |told: &[chat::Event]| -> Vec<Vec<plan::Subagent>> {
        told.iter().filter_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).collect()
    };
    talk.update(running("running", "pending", 900));
    let told = talk.heard();
    let rosters = roster_of(&told);
    assert_eq!(rosters.len(), 1, "{told:?}");
    assert_eq!(rosters[0].iter().map(|agent| (agent.id.as_str(), agent.status)).collect::<Vec<_>>(), [("FindLoader", plan::AgentStatus::Running), ("FindWriter", plan::AgentStatus::Pending)]);
    assert_eq!(rosters[0][0].parent_call.as_deref(), Some("t1"), "the card it belongs to");
    assert_eq!(rosters[0][0].glance.as_ref().map(|glance| (glance.tokens, glance.tool.as_deref())), Some((900, Some("grep"))));
    // The same again is no news; what moves on is told whole.
    talk.update(running("running", "pending", 900));
    assert!(roster_of(&talk.heard()).is_empty());
    talk.update(running("completed", "running", 2400));
    let told = talk.heard();
    let rosters = roster_of(&told);
    assert_eq!(rosters.len(), 1, "{told:?}");
    assert_eq!((rosters[0][0].status, rosters[0][1].status), (plan::AgentStatus::Completed, plan::AgentStatus::Running));
    // The window reads it, and so does a script.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.subagents.len(), 2);
    let lines = log.describe();
    assert!(lines.contains(&"subagents 1/2 running".to_string()), "{lines:?}");
    assert!(lines.contains(&"subagent running explore#1: Find the writer".to_string()), "{lines:?}");
    // A window that comes later is told the roster.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(roster_of(&again), rosters);
    // A call that failed says no roster.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "failed", "rawOutput": {"details": {"progress": [{"id": "x", "status": "running"}]}}}));
    assert!(roster_of(&talk.heard()).is_empty());
}

#[test]
fn omps_task_tool_and_subagent_progress_link_spawned_subagents_into_the_parent_tool_tree() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "inspect repo".into(), files: vec![] });
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "task-1",
        "title": "Task (explore)",
        "kind": "other",
        "status": "in_progress",
        "rawInput": {
            "agent": "explore",
            "context": "Inspect the ACP adapter",
            "tasks": [
                {"id": "FindLoader", "description": "Find the loader", "assignment": "Locate loader"},
                {"id": "FindWriter", "description": "Find the writer", "assignment": "Locate writer"}
            ]
        }
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "task-1",
        "status": "in_progress",
        "rawOutput": {
            "content": [],
            "details": {
                "results": [],
                "progress": [
                    {
                        "id": "FindLoader",
                        "index": 0,
                        "agent": "explore",
                        "status": "running",
                        "task": "FindLoader",
                        "description": "Find the loader",
                        "toolCount": 2,
                        "tokens": 900,
                        "durationMs": 1500,
                        "currentTool": "grep"
                    },
                    {
                        "id": "FindWriter",
                        "index": 1,
                        "agent": "code-review",
                        "status": "aborted",
                        "task": "FindWriter",
                        "description": "Find the writer",
                        "toolCount": 1,
                        "durationMs": 800,
                        "recentTools": [{"tool": "read"}]
                    }
                ]
            }
        }
    }));
    talk.update(json!({
        "sessionUpdate": "subagent_progress",
        "toolCallId": "task-1",
        "progress": {
            "id": "FindLoader",
            "index": 0,
            "agent": "explore",
            "status": "completed",
            "task": "FindLoader",
            "description": "Find the loader",
            "toolCount": 4,
            "tokens": 1800,
            "durationMs": 2500
        }
    }));

    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    #[cfg(feature = "gui")]
    {
        let tree = crate::chat_tools::Tree::of(&log.items);
        assert_eq!(tree.steps(0), &[1, 2], "{:?}", log.items);
    }
    let chat::Item::Tool(parent) = &log.items[0] else { panic!("{:?}", log.items) };
    assert_eq!(parent.kind, "subagent");
    assert_eq!(parent.agent.as_deref(), Some("explore"));
    assert_eq!(parent.title, "Find the loader (+1 more)");

    let chat::Item::Tool(first) = &log.items[1] else { panic!("{:?}", log.items) };
    assert_eq!(first.id, "task-1:FindLoader");
    assert_eq!(first.parent.as_deref(), Some("task-1"));
    assert_eq!(first.agent.as_deref(), Some("explore"));
    assert_eq!(first.state, chat::ToolState::Done);
    assert_eq!(first.args.as_deref(), Some("4 tools \u{b7} 2.5s"));

    let chat::Item::Tool(second) = &log.items[2] else { panic!("{:?}", log.items) };
    assert_eq!(second.id, "task-1:FindWriter");
    assert_eq!(second.parent.as_deref(), Some("task-1"));
    assert_eq!(second.agent.as_deref(), Some("code-review"));
    assert_eq!(second.state, chat::ToolState::Stopped);
    assert_eq!(second.args.as_deref(), Some("aborted \u{b7} read \u{b7} 1 tool \u{b7} 800ms"));
}

#[test]
fn the_todo_list_that_an_omp_session_had_is_there_when_it_is_gone_back_to() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // The result of the `todo` tool is replayed with the rest, and has the whole list in it; the flat plan follows it.
    in_session(&mut talk, id, user_said("m1", "plan the parser"));
    in_session(&mut talk, id, call("t1", "Update todos", "other", "in_progress"));
    in_session(&mut talk, id, json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": omp_todo_result()}));
    in_session(&mut talk, id, omp_flat_plan());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"configOptions": omp_session("openai/gpt-5.2", "medium", &["low", "medium", "high"], "default")["configOptions"]}}));
    let told = talk.heard();
    let lists = todos_told(&told);
    assert_eq!(lists.len(), 1, "the list it had comes back with the conversation: {told:?}");
    assert_eq!(lists[0].iter().map(|phase| phase.name.as_str()).collect::<Vec<_>>(), ["Setup", "Ship"]);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{told:?}");
    // A window that comes later is told it as well.
    talk.says(chat::Input::Resend);
    assert_eq!(todos_told(&talk.heard()), lists);
}

#[test]
fn a_long_message_is_told_live_in_events_that_a_window_takes_whole_as_it_is_kept_for_one_that_comes_late() {
    // Words are a byte each as JSON, a quote is two, and a line end, a tab and a backslash are two as well (the engine takes the other
    // control characters out of what an agent says): the same length of each is a different size to take.
    for (what, unit, count) in [("words", "y", 3usize << 20), ("quotes", "\"", 1 << 20), ("mixed", "a\n\"\t\\", 400_000)] {
        let long = unit.repeat(count);
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.update(said(&long));
        talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": long}}));
        let live = talk.heard();
        talk.says(chat::Input::Resend);
        let again = talk.heard();
        for (when, told) in [("live", live), ("told again", again)] {
            let widest = told.iter().map(|event| chat::event_command(&key(), event).len()).max().unwrap_or(0);
            assert!(widest < crate::osc::REPORT_LIMIT, "{what}, {when}: an event of {widest} bytes is more than a window takes");
            // What the window puts together from the pieces is what the agent said.
            let mut log = chat::ChatLog::default();
            for event in told {
                log.apply(event);
            }
            let words: String = log.items.iter().filter_map(|item| match item { chat::Item::Said(text) => Some(text.as_str()), _ => None }).collect();
            let thought: String = log.items.iter().filter_map(|item| match item { chat::Item::Thought(text) => Some(text.as_str()), _ => None }).collect();
            if when == "live" {
                assert_eq!((words.len(), thought.len()), (long.len(), long.len()), "{what}, {when}");
            } else {
                // What is kept is the end of it, as much as is kept: what the agent did last (the thought) is there to its end, and what it
                // said before that may have gone to make room for it.
                assert!(thought.ends_with(&long[long.len() - 1000..]), "{what}, {when}");
                assert!(words.is_empty() || words.ends_with(&long[long.len() - 1000..]), "{what}, {when}");
            }
        }
    }
    // The user's own message of 100 KiB is told in what a window takes, cut as the one that is kept is.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "x".repeat(100 << 10), files: vec![] });
    let told = talk.heard();
    assert!(told.iter().all(|event| chat::event_command(&key(), event).len() < crate::osc::REPORT_LIMIT), "{:?}", told.iter().map(|event| chat::event_command(&key(), event).len()).max());
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text.starts_with("xxxx") && text.ends_with('\u{2026}'))), "the message is shown, cut");
    // A control character is six bytes as JSON, and the cut is made by that size too.
    talk.says(chat::Input::Say { text: "\u{1}".repeat(100 << 10), files: vec![] });
    let told = talk.heard();
    assert!(told.iter().all(|event| chat::event_command(&key(), event).len() < crate::osc::REPORT_LIMIT), "{:?}", told.iter().map(|event| chat::event_command(&key(), event).len()).max());
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text.starts_with('\u{1}') && text.ends_with('\u{2026}'))), "the message is shown, cut: {told:?}");
}

// ---- the checkpoints of a turn

/// A git project in a folder of its own that is taken away when the test is done, for a chat to work in. None where there is no git.
struct Repo {
    dir: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Option<Repo> {
        static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let git = crate::disk::git()?;
        let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-acp-keep-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        for args in [&["init", "-q"][..], &["add", "-A"], &["-c", "user.name=T", "-c", "user.email=t@example.invalid", "commit", "-q", "--allow-empty", "-m", "first"]] {
            let done = std::process::Command::new(&git).args(args).current_dir(&dir).output().unwrap();
            assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
        }
        Some(Repo { dir })
    }

    fn write(&self, rel: &str, text: &str) {
        std::fs::write(self.dir.join(rel), text).unwrap();
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The result of the prompt that a chat sent, as the agent says it ends.
fn prompt_ends(talk: &mut Talk) {
    let id = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("a prompt was sent")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

fn checkpoints_on() -> Option<fn() -> Option<crate::checkpoint::Limits>> {
    Some(|| Some(crate::checkpoint::Limits::default()))
}

#[test]
fn a_chat_that_is_asked_to_keeps_the_files_when_a_turn_begins_and_when_it_ends_and_tells_a_window_how_many_the_turn_changed() {
    let Some(project) = Repo::new("turns") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "change things".into(), files: vec![] });
    // The start is kept before the agent is told: it is in the project's git by the time the prompt is written.
    let scope = "chat-s1";
    let turns = crate::checkpoint::turns(&project.dir, scope).unwrap();
    assert_eq!((turns.len(), turns[0].n, turns[0].start.is_some(), turns[0].end.is_some()), (1, 1, true, false));
    // The agent edits one file and makes another; the person has touched nothing.
    project.write("a.txt", "two\n");
    project.write("b.txt", "new\n");
    prompt_ends(&mut talk);
    let told = talk.heard();
    let at = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("done");
    assert_eq!(
        told[at + 1],
        chat::Event::Checkpoint { turn: 1, scope: scope.into(), root: project.dir.to_string_lossy().into_owned(), files: 2 },
        "{told:?}"
    );
    // It is a row in the conversation, right under the footer, and a window that comes later is told it again.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.describe().iter().any(|line| line == "checkpoint 1: 2 files"), "{:?}", log.describe());
    talk.says(chat::Input::Resend);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 1, files: 2, .. })));
    // The second turn is the next number in the same scope, and one that changed nothing says so.
    talk.says(chat::Input::Say { text: "and again".into(), files: vec![] });
    prompt_ends(&mut talk);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 2, files: 0, .. })));
    // The turns can be taken back: what the first did is what the plan says.
    let turns = crate::checkpoint::turns(&project.dir, scope).unwrap();
    let (start, end) = (turns[0].start.clone().unwrap(), turns[0].end.clone().unwrap());
    let plan = crate::checkpoint::undo_plan(&project.dir, &start, &end, &[]).unwrap();
    assert_eq!((plan.restored, plan.deleted), (vec!["a.txt".to_string()], vec!["b.txt".to_string()]));
}

#[test]
fn a_chat_that_is_not_asked_to_keeps_nothing_and_says_nothing_of_it() {
    let Some(project) = Repo::new("off") else { return println!("SKIPPED: git is not here") };
    for checkpoints in [None, Some((|| None) as fn() -> Option<crate::checkpoint::Limits>)] {
        let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints, ..chatty() });
        talk.up();
        talk.heard();
        talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
        project.write("a.txt", "x\n");
        prompt_ends(&mut talk);
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. } | chat::Event::Note { .. })), "{told:?}");
        assert!(matches!(told.last(), Some(chat::Event::Done { .. })), "{told:?}");
    }
    assert!(crate::checkpoint::scopes(&project.dir).unwrap().is_empty());
}

#[test]
fn a_chat_in_a_folder_that_cannot_keep_checkpoints_says_so_once_and_quietly_and_goes_on() {
    static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-acp-keep-nogit-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A folder that git knows nothing of, in a temp folder that is no repository either (unless the machine made it one).
    let mut talk = Talk::new(Options { cwd: dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.up();
    talk.heard();
    let mut notes = 0;
    for turn in ["first", "second"] {
        talk.says(chat::Input::Say { text: turn.into(), files: vec![] });
        // The prompt went to the agent all the same.
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
        prompt_ends(&mut talk);
        let told = talk.heard();
        notes += told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text.starts_with("Undo is not available here: "))).count();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. } | chat::Event::Note { bad: true, .. })), "{told:?}");
    }
    // (Where the temp folder is inside a repository after all, the checkpoints were made and nothing was said.)
    let in_a_repository = crate::disk::git()
        .is_some_and(|git| std::process::Command::new(git).args(["rev-parse", "--is-inside-work-tree"]).current_dir(&dir).output().is_ok_and(|done| done.status.success()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(notes, if in_a_repository { 0 } else { 1 }, "said {notes} times");
}

#[test]
fn a_session_to_fork_is_named_on_the_command_line_and_is_not_one_to_go_back_to() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let options = parse_args(&words("--fork 0f5c-12ab_9 -- agent"), false, false, 80).unwrap();
    assert_eq!((options.fork.as_deref(), options.resume), (Some("0f5c-12ab_9"), None));
    assert_eq!(parse_args(&words("-- agent"), false, false, 80).unwrap().fork, None);
    for bad in ["--fork", "--fork a;b -- agent", "--fork $(x) -- agent", "--fork a --resume b -- agent", "--fork a --list -- agent"] {
        assert!(parse_args(&words(bad), false, false, 80).is_err(), "{bad}");
    }
}

/// What an agent that can fork a session, and go back to one, says it can.
fn forkable() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"fork": {}}})
}

fn bad_notes(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn what_an_agent_says_of_forking_is_told_to_the_window_and_again_to_one_that_comes_later() {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, forkable());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    talk.says(chat::Input::Resend);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    // An agent that says nothing of it cannot: the window has no button for it, and says so where it is asked.
    let mut talk = Talk::new(chatty());
    talk.up();
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Forkable { can: false })));
}

#[test]
fn a_session_is_forked_from_its_end_and_the_one_it_made_is_gone_back_to_so_that_what_was_said_in_it_is_shown() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"]);
    assert_eq!((&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]), (&json!("sess-9"), &json!("/work/project")));
    // The protocol has no way to name a message to fork from: the fork is of the whole of it.
    assert!(talk.sent[1]["params"].get("messageId").is_none(), "{}", talk.sent[1]);
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/load"]);
    assert_eq!(talk.sent[2]["params"]["sessionId"], "sess-10");
    in_session(&mut talk, "sess-10", user_said("m1", "fix the build"));
    in_session(&mut talk, "sess-10", said("Looking."));
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "fix the build")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "Looking.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{told:?}");
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    // What is said next goes to the new session, and the first is left as it was.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    let prompt = talk.sent.last().unwrap();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!("sess-10")));
    assert!(talk.sent_methods().iter().all(|method| method != "session/cancel" && method != "session/close"), "{:?}", talk.sent_methods());
}

#[test]
fn a_fork_that_cannot_be_shown_is_up_in_the_new_session_at_once_and_the_window_is_told_that_nothing_is_shown() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"sessionCapabilities": {"fork": {}}}));
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "an agent that cannot load is not asked to");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: false, told: 0 })), "{told:?}");
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "sess-10");
}

#[test]
fn a_fork_that_was_made_and_cannot_be_gone_back_to_is_up_all_the_same_and_says_what_the_agent_said() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10"}}));
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "error": {"code": -32603, "message": "ACP session not found: sess-10"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "sess-10")), "{told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("would not show") && text.contains("ACP session not found: sess-10"))),
        "{told:?}"
    );
    assert!(bad_notes(&told).is_empty(), "it is a chat that works: {told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn an_agent_that_cannot_fork_is_not_asked_to_and_one_that_fails_it_is_shown_failing_with_the_pane_kept_for_it() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert_eq!(talk.exit, None, "the window shows why");
    assert!(talk.plain().contains("cannot fork a session"), "{}", talk.plain());
    assert!(bad_notes(&talk.heard()).iter().any(|words| words.contains("cannot fork a session")));

    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, forkable());
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "error": {"code": -32603, "message": "ACP session cannot be forked before it is persisted: sess-9"}}));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    assert!(bad_notes(&told).iter().any(|words| words.contains("cannot be forked before it is persisted")), "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"], "nothing is begun in its place");
}

#[test]
fn a_line_the_window_wants_kept_is_kept_with_the_conversation_and_told_again_to_a_window_that_comes_later() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Note { text: "  Handed off to Codex ".into() });
    let said = |told: &[chat::Event]| told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text == "Handed off to Codex")).count();
    assert_eq!(said(&talk.heard()), 1);
    talk.says(chat::Input::Resend);
    assert_eq!(said(&talk.heard()), 1, "kept like what the agent said");
    // Nothing is a line of nothing.
    talk.says(chat::Input::Note { text: "   ".into() });
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })));
}

#[test]
fn omp_usage_reports_and_task_done_updates_populate_session_tokens_and_cost() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "usage_update",
        "inputTokens": 14_000,
        "outputTokens": 2_000,
        "cacheReadTokens": 4_000,
        "contextWindow": 200_000,
        "cost": {"total": 0.085, "input": 0.06, "output": 0.025}
    }));
    assert_eq!(
        talk.heard(),
        [chat::Event::Usage {
            used: 20_000,
            size: 200_000,
            cost: Some(chat::Cost { amount: 0.085, currency: "USD".into() }),
        }]
    );

    talk.update(json!({
        "sessionUpdate": "task_done",
        "usage": {
            "total_tokens": 35_000,
            "context_window": 200_000,
            "cost_usd": 0.14
        }
    }));
    assert_eq!(
        talk.heard(),
        [chat::Event::Usage {
            used: 35_000,
            size: 200_000,
            cost: Some(chat::Cost { amount: 0.14, currency: "USD".into() }),
        }]
    );
}

#[test]
fn omp_unstable_fork_session_is_invoked_when_advertised_and_falls_back_to_handoff_replay_on_failure() {
    let omp_caps = json!({
        "loadSession": true,
        "sessionCapabilities": {"unstable_forkSession": {}, "list": {}, "resume": {}}
    });
    let mut talk = Talk::new(Options { fork: Some("omp-sess-1".into()), ..chatty() });
    up_with(&mut talk, omp_caps.clone());
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"]);
    assert_eq!(
        (&talk.sent[1]["params"]["sessionId"], &talk.sent[1]["params"]["cwd"]),
        (&json!("omp-sess-1"), &json!("/work/project"))
    );
    let fork_id = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": fork_id, "result": {"sessionId": "omp-sess-2"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession", "session/load"]);
    let load_id = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load_id, "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Forkable { can: true })));
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if id == "omp-sess-2")));

    // When `unstable_forkSession` fails, Engine falls back to `session/new` and replays the handoff prompt.
    let mut fallback = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief from omp-sess-1".into()),
        ..chatty()
    });
    up_with(&mut fallback, omp_caps);
    assert_eq!(fallback.sent_methods(), ["initialize", "unstable_forkSession"]);
    let fork_id = fallback.sent[1]["id"].clone();
    fallback.hears(json!({"jsonrpc": "2.0", "id": fork_id, "error": {"code": -32601, "message": "Method not found"}}));
    assert_eq!(fallback.sent_methods(), ["initialize", "unstable_forkSession", "session/new"]);
    let new_id = fallback.sent[2]["id"].clone();
    fallback.hears(json!({"jsonrpc": "2.0", "id": new_id, "result": {"sessionId": "omp-sess-new"}}));
    assert_eq!(
        fallback.sent_methods(),
        ["initialize", "unstable_forkSession", "session/new", "session/prompt"]
    );
    assert_eq!(fallback.sent[3]["params"]["sessionId"], "omp-sess-new");
    let mut log = chat::ChatLog::default();
    for event in fallback.heard() {
        log.apply(event);
    }
    assert!(
        log.items.iter().any(|item| matches!(item, chat::Item::Note { text, bad: false } if text.contains("falling back to transcript-replay handoff"))),
        "fork fallback note must survive Hello(ready=true) in ChatLog: {:?}",
        log.items
    );
}

#[test]
fn fork_retries_without_mcp_servers_or_after_session_lock_before_falling_back() {
    let omp_caps = json!({
        "loadSession": true,
        "sessionCapabilities": {"unstable_forkSession": {}, "list": {}, "resume": {}}
    });
    // 1. Agent rejects `mcpServers` on `unstable_forkSession`: Engine retries `unstable_forkSession` without `mcpServers` instead of abandoning the fork.
    let mut talk = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief".into()),
        mcp_servers: vec![cursio_server(&["mcp", "--read-only"])],
        ..chatty()
    });
    up_with(&mut talk, omp_caps.clone());
    assert_eq!(talk.sent_methods(), ["initialize", "unstable_forkSession"]);
    let first_id = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": first_id, "error": {"code": -32602, "message": "mcpServers is not supported"}}));
    assert_eq!(
        talk.sent_methods(),
        ["initialize", "unstable_forkSession", "unstable_forkSession"],
        "must retry native fork without mcpServers before falling back to session/new"
    );
    assert_eq!(talk.sent[2]["params"]["mcpServers"], json!([]));

    // 2. Source session is briefly held by another process: Engine schedules a lock retry instead of abandoning the fork.
    let mut held = Talk::new(Options {
        fork: Some("omp-sess-1".into()),
        prompt: Some("Handoff brief".into()),
        ..chatty()
    });
    up_with(&mut held, omp_caps);
    let fork_id = held.sent[1]["id"].clone();
    held.hears(json!({"jsonrpc": "2.0", "id": fork_id, "error": {"code": -32000, "message": "session is locked by another process"}}));
    assert_eq!(
        held.sent_methods(),
        ["initialize", "unstable_forkSession"],
        "must wait for held session instead of immediately falling back to session/new"
    );
    held.later(HELD_RETRY_AFTER);
    held.ev(Ev::Tick);
    assert_eq!(
        held.sent_methods(),
        ["initialize", "unstable_forkSession", "unstable_forkSession"]
    );
}

#[test]
fn clearing_plan_clears_chat_log_plan_and_arbitrary_tool_calls_do_not_hijack_todos() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "plan".into(), files: vec![] });
    talk.heard();

    talk.update(omp_flat_plan());
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    let plan_steps = |log: &chat::ChatLog| -> Vec<Step> {
        log.items
            .iter()
            .rev()
            .find_map(|item| match item {
                chat::Item::Plan(steps) => Some(steps.clone()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(plan_steps(&log).len(), 4);

    // Clearing the plan via `plan` with `entries: []` emits `Event::Plan { steps: [] }` and clears the plan item.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(plan_steps(&log).is_empty(), "plan must be cleared when plan entries become empty: {:?}", plan_steps(&log));

    // Re-emitting the exact same plan after clearing must not be suppressed by Transcript.
    talk.update(omp_flat_plan());
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(plan_steps(&log).len(), 4);

    // Populate via `todo_state` and clear via `todo_auto_clear`.
    talk.update(json!({
        "sessionUpdate": "todo_state",
        "todos": [{"content": "Step one", "status": "in_progress"}]
    }));
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(plan_steps(&log).len(), 1);
    assert_eq!(log.todos.len(), 1);

    talk.update(json!({"sessionUpdate": "todo_auto_clear"}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(plan_steps(&log).is_empty(), "plan must be cleared by todo_auto_clear");
    assert!(log.todos.is_empty(), "log.todos must be cleared by todo_auto_clear");

    // An unrelated tool call whose output contains a `steps` or `entries` array must not hijack `log.todos` or `log.plan`.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "search-1",
        "title": "Search workflow",
        "kind": "search",
        "status": "completed",
        "rawOutput": {
            "steps": [{"title": "Build", "status": "completed"}],
            "entries": [{"content": "Deploy", "status": "pending"}]
        }
    }));
    let told = talk.heard();
    assert!(
        !told.iter().any(|ev| matches!(ev, chat::Event::Todos { .. } | chat::Event::Plan { .. })),
        "arbitrary tool output must not emit Todos or Plan: {told:?}"
    );
}

#[test]
fn boolean_config_options_mixed_modes_and_subagent_compaction_notice_updates_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "cursor-agent"}}}));
    // Verify initialize advertised subagents, boolean configOptions, notices, compaction.
    let caps = &talk.sent[0]["params"]["clientCapabilities"];
    assert_eq!(caps["subagents"], json!({}));
    assert_eq!(caps["session"]["configOptions"]["boolean"], json!({}));
    assert_eq!(caps["session"]["notices"], json!({}));
    assert_eq!(caps["session"]["compaction"], json!({}));

    // session/new returns configOptions with model + boolean fast_mode AND a separate modes block (as cursor-agent does).
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": {
            "sessionId": "s1",
            "configOptions": [
                {
                    "id": "model",
                    "name": "Model",
                    "category": "model",
                    "type": "select",
                    "currentValue": "sonnet-4.6",
                    "options": [{"value": "sonnet-4.6", "name": "Sonnet 4.6"}]
                },
                {
                    "id": "fast_mode",
                    "name": "Fast Mode",
                    "type": "boolean",
                    "currentValue": false
                }
            ],
            "modes": {
                "currentModeId": "agent",
                "availableModes": [
                    {"id": "agent", "name": "Agent"},
                    {"id": "plan", "name": "Plan"}
                ]
            }
        }
    }));
    let settings = talk
        .heard()
        .into_iter()
        .rev()
        .find_map(|ev| match ev {
            chat::Event::Settings { items } => Some(items),
            _ => None,
        })
        .expect("settings emitted");
    assert!(settings.iter().any(|s| s.id == "model"), "{settings:?}");
    assert!(settings.iter().any(|s| s.id == "mode" && s.current == "agent"), "modes must be merged beside configOptions: {settings:?}");
    let fast = settings.iter().find(|s| s.id == "fast_mode").expect("boolean fast_mode learned");
    assert_eq!(fast.current, "false");
    assert_eq!(fast.choices.len(), 2);

    // Toggling boolean configOption sends JSON boolean in session/set_config_option.
    talk.says(chat::Input::Set { id: "fast_mode".into(), value: "true".into() });
    let last_sent = talk.sent.last().unwrap();
    assert_eq!(last_sent["method"], "session/set_config_option");
    assert_eq!(last_sent["params"]["configId"], "fast_mode");
    assert_eq!(last_sent["params"]["value"], json!(true));

    // Subagent spawned + state update + compaction + notice updates.
    talk.update(json!({
        "sessionUpdate": "subagent_spawned",
        "subagentId": "sub-1",
        "title": "Explore auth module"
    }));
    talk.update(json!({
        "sessionUpdate": "subagent_state_update",
        "subagentId": "sub-1",
        "status": "completed",
        "summary": "Found 3 handlers"
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_update",
        "status": "in_progress",
        "title": "Compacting conversation"
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_summary_chunk",
        "content": {"type": "text", "text": "Summary of earlier turns"}
    }));
    talk.update(json!({
        "sessionUpdate": "compaction_update",
        "status": "completed"
    }));
    talk.update(json!({
        "sessionUpdate": "notice",
        "level": "warning",
        "message": "Rate limit approaching"
    }));
    let events = talk.heard();
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "sub-1" && title == "Explore auth module")));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, ok: true, .. } if id == "sub-1")));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Thought { text } if text.contains("Summary of earlier turns"))));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Context compacted")));
    assert!(events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: true } if text.contains("Rate limit approaching"))));
}

#[test]
fn claude_code_and_codex_subagent_session_id_routing_terminal_delta_notice_description_and_turn_usage_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "claude-agent-acp"}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "inspect repo".into(), files: vec![] });
    let _ = talk.heard();

    // Claude Code / Codex subagent_spawned uses subagentSessionId + name + task.
    talk.update(json!({
        "sessionUpdate": "subagent_spawned",
        "subagentSessionId": "s1:subagent:a1",
        "name": "Explore",
        "task": "Search auth handlers"
    }));
    // Child tool call arrives on params.sessionId = s1:subagent:a1 (not s1).
    talk.hears(json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1:subagent:a1",
            "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": "child-tc-1",
                "title": "Read",
                "kind": "read",
                "status": "in_progress",
                "locations": [{"path": "/work/src/auth.rs", "line": 12}]
            }
        }
    }));
    // Codex-acp streams command output via _meta.terminal_output_delta and _meta.terminal_exit on tool_call_update.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "exec-1",
        "title": "cargo test",
        "kind": "execute",
        "status": "in_progress"
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "exec-1",
        "status": "in_progress",
        "_meta": {"terminal_output_delta": "running 1 test\n"}
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "exec-1",
        "status": "completed",
        "_meta": {
            "terminal_output_delta": "test result: ok\n",
            "terminal_exit": {"exit_code": 0}
        }
    }));
    // Subagent finishes with subagent_state_update using subagentSessionId.
    talk.update(json!({
        "sessionUpdate": "subagent_state_update",
        "subagentSessionId": "s1:subagent:a1",
        "status": "completed",
        "summary": "Auth handlers verified"
    }));
    // Notice with title + description combines both.
    talk.update(json!({
        "sessionUpdate": "notice",
        "level": "info",
        "title": "Fast mode active",
        "description": "Using cached credentials"
    }));
    // Prompt turn ends with usage in result.usage.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "result": {
            "stopReason": "end_turn",
            "usage": {
                "inputTokens": 1500,
                "outputTokens": 300,
                "cachedReadTokens": 200
            }
        }
    }));

    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "s1:subagent:a1" && title == "Search auth handlers")),
        "subagent_spawned with subagentSessionId and task must begin tool: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, parent: Some(p), title, .. } if id == "child-tc-1" && p == "s1:subagent:a1" && title == "Read /work/src/auth.rs:12")),
        "child tool_call on subagentSessionId must route under parent subagent and extract locations: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. } if id == "exec-1" && details.contains(&Detail::Output("running 1 test".into())) && details.contains(&Detail::Output("test result: ok".into())))),
        "Codex _meta.terminal_output_delta must accumulate on ToolEnded: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, ok: true, details, .. } if id == "s1:subagent:a1" && details.contains(&Detail::Output("Auth handlers verified".into())))),
        "subagent_state_update with subagentSessionId must finish tool with summary: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Subagents { items } if items.iter().any(|a| a.id == "s1:subagent:a1" && a.agent == "Explore" && a.status == crate::acp::plan::AgentStatus::Completed))),
        "subagent_state_update must update Subagents roster: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Fast mode active: Using cached credentials")),
        "notice with title + description must preserve both: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Usage { used: 2000, .. })),
        "turn-end result.usage must emit chat::Event::Usage when no usage_update preceded it: {events:?}"
    );
}

#[test]
fn a_question_of_cursor_has_the_row_for_words_of_the_users_own_and_what_is_written_goes_as_freeform_text() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(60, json!([{"id": "name", "prompt": "What to call it?", "options": [{"id": "a", "label": "Alpha"}, {"id": "b", "label": "Beta"}]}])));
    let events = talk.heard();
    let (ask, shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("the question");
    assert_eq!(shape.free.as_deref(), Some("Other"), "a window shows the row, as Cursor's questions have it");
    // What is written in its place is the answer, and the agent is told it as the words they are.
    talk.says(chat::Input::Reply { ask, text: "  Gamma  ".into() });
    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Answered { id, label: Some(l), ok: true } if *id == ask && l == "Gamma")),
        "{events:?}"
    );
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 60);
    assert_eq!(reply["result"]["outcome"]["answers"], json!([{"questionId": "name", "selectedOptionIds": [], "freeformText": "Gamma"}]));
}

#[test]
fn cursor_ask_question_supports_multi_select_title_step_and_todo_merge_and_raw_output_summaries() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["_meta"]["terminal-auth"], json!(true));
    talk.heard();

    // 1. Cursor Agent diagnosticsToolCall rawOutput summary (`totalDiagnostics` + `totalFiles`)
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "diag-1",
        "title": "Diagnostics src/lib.rs",
        "kind": "read",
        "status": "completed",
        "rawInput": {"_toolName": "diagnosticsToolCall", "path": "src/lib.rs"},
        "rawOutput": {"totalDiagnostics": 3, "totalFiles": 2}
    }));
    let diag_events = talk.heard();
    assert!(
        diag_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "diag-1" && details.contains(&Detail::Output("3 diagnostics in 2 files".into())))),
        "diagnosticsToolCall rawOutput should summarize diagnostics and files: {diag_events:?}"
    );

    // 2. `cursor/ask_question` with `title`, two questions, and `allowMultiple: true` on the first
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 70,
        "method": "cursor/ask_question",
        "params": {
            "toolCallId": "q-call-1",
            "title": "Feature Setup",
            "questions": [
                {
                    "id": "features",
                    "prompt": "Pick features",
                    "allowMultiple": true,
                    "options": [
                        {"id": "a", "label": "Alpha"},
                        {"id": "b", "label": "Beta"},
                        {"id": "c", "label": "Gamma"}
                    ]
                },
                {
                    "id": "confirm",
                    "prompt": "Proceed?",
                    "allowMultiple": false,
                    "options": [
                        {"id": "yes", "label": "Yes"},
                        {"id": "no", "label": "No"}
                    ]
                }
            ]
        }
    }));
    let q1_events = talk.heard();
    let (ask1, shape1) = q1_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("first question ask");
    assert_eq!(shape1.head.as_deref(), Some("Feature Setup"));
    assert!(shape1.multi);
    assert_eq!(shape1.step, Some((0, 2)));

    // Multi-select answer via `Input::Pick` with options 0 and 2 plus freeform text
    talk.says(chat::Input::Pick { ask: ask1, chosen: vec![0, 2], text: Some("Custom".into()) });
    let q2_events = talk.heard();
    // One ask for the set: the second question is the same ask told again, and the set is answered when the last is.
    assert!(!q2_events.iter().any(|ev| matches!(ev, chat::Event::Answered { .. })), "{q2_events:?}");
    let (ask2, shape2) = q2_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .expect("second question ask");
    assert!(!shape2.multi);
    assert_eq!(shape2.step, Some((1, 2)));
    assert_eq!(ask2, ask1);
    talk.says(chat::Input::Answer { ask: ask2, choice: Some(0) });
    let reply = talk.sent.last().unwrap();
    assert_eq!(reply["id"], 70);
    assert_eq!(
        reply["result"]["outcome"]["answers"],
        json!([
            {"questionId": "features", "selectedOptionIds": ["a", "c"], "freeformText": "Custom"},
            {"questionId": "confirm", "selectedOptionIds": ["yes"]}
        ])
    );

    // 3. `cursor/create_plan` with `todos` and `cursor/update_todos` with `merge: true`
    talk.heard();
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 71,
        "method": "cursor/create_plan",
        "params": {
            "toolCallId": "p-call-1",
            "name": "Rollout",
            "overview": "Two steps",
            "plan": "1. First\n2. Second",
            "todos": [
                {"id": "1", "content": "First step", "status": "completed"},
                {"id": "2", "content": "Second step", "status": "in_progress"}
            ]
        }
    }));
    let plan_events = talk.heard();
    assert!(
        plan_events.iter().any(|ev| matches!(ev, chat::Event::Todos { phases } if phases.len() == 1 && phases[0].tasks.len() == 2)),
        "cursor/create_plan with todos should emit Todos: {plan_events:?}"
    );
    let (plan_ask, ..) = ask_of(&plan_events);
    talk.says(chat::Input::Answer { ask: plan_ask, choice: Some(0) });
    talk.heard();

    talk.hears(json!({
        "jsonrpc": "2.0",
        "method": "cursor/update_todos",
        "params": {
            "toolCallId": "t-call-1",
            "merge": true,
            "todos": [
                {"id": "2", "content": "Second step", "status": "completed"},
                {"id": "3", "content": "Third step", "status": "pending"}
            ]
        }
    }));
    let todo_events = talk.heard();
    assert!(
        todo_events.iter().any(|ev| matches!(ev, chat::Event::Todos { phases }
            if phases.len() == 1
                && phases[0].tasks.len() == 3
                && phases[0].tasks[0].status == crate::acp::plan::TodoStatus::Completed
                && phases[0].tasks[1].status == crate::acp::plan::TodoStatus::Completed
                && phases[0].tasks[2].content == "Third step")),
        "cursor/update_todos with merge: true should merge into existing todos: {todo_events:?}"
    );
}

#[test]
fn opencode_apply_patch_files_diff_task_subagent_and_pi_startup_notify_and_extension_ui_work() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();

    // 1. Pre-turn `pi-acp` startup notification (`_meta.piAcp.notify`) becomes a Note instead of an assistant bubble
    talk.update(json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "[pi] Loaded extension pi-git\n"},
        "_meta": {"piAcp": {"notify": "info", "source": "startup"}}
    }));
    let pre_turn = talk.heard();
    assert!(
        pre_turn.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "[pi] Loaded extension pi-git")),
        "pre-turn _meta.piAcp.notify should emit a Note: {pre_turn:?}"
    );
    assert!(
        !pre_turn.iter().any(|ev| matches!(ev, chat::Event::Said { .. })),
        "pre-turn _meta.piAcp.notify must not emit Said: {pre_turn:?}"
    );

    // Start a turn
    talk.says(chat::Input::Say { text: "run".into(), files: vec![] });
    talk.heard();

    // 2. OpenCode `apply_patch` with `rawOutput.metadata.files`
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "oc-patch-1",
        "title": "apply_patch",
        "kind": "edit",
        "status": "completed",
        "rawOutput": {
            "output": "Applied patch",
            "metadata": {
                "files": [
                    {
                        "filePath": "/work/src/main.rs",
                        "before": "fn old() {}\n",
                        "after": "fn new() {}\n"
                    }
                ]
            }
        }
    }));
    let patch_events = talk.heard();
    assert!(
        patch_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "oc-patch-1"
                && details.contains(&Detail::File("/work/src/main.rs".into()))
                && details.contains(&Detail::Removed("fn old() {}".into()))
                && details.contains(&Detail::Added("fn new() {}".into())))),
        "OpenCode metadata.files should produce File/Removed/Added details: {patch_events:?}"
    );

    // 3. OpenCode `task` with `rawOutput.metadata.sessionId`
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "oc-task-1",
        "title": "Explore codebase",
        "kind": "other",
        "status": "completed",
        "rawInput": {"subagent_type": "explore", "description": "Explore codebase", "prompt": "Find all tests"},
        "rawOutput": {"output": "Found 10 tests", "metadata": {"sessionId": "ses_child_99"}}
    }));
    let task_events = talk.heard();
    assert!(
        task_events.iter().any(|ev| matches!(ev, chat::Event::Subagents { items }
            if items.iter().any(|a| a.id == "ses_child_99" && a.agent == "explore"))),
        "OpenCode task with metadata.sessionId should populate Subagents roster: {task_events:?}"
    );

    // 4. Pi string `rawOutput` fallback and `pi-ui-*` select prompt
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "pi-custom-1",
        "title": "my_pi_tool",
        "kind": "other",
        "status": "completed",
        "rawOutput": "Plain string result from pi"
    }));
    let pi_tool_events = talk.heard();
    assert!(
        pi_tool_events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, details, .. }
            if id == "pi-custom-1" && details.contains(&Detail::Output("Plain string result from pi".into())))),
        "Pi plain string rawOutput should become Detail::Output: {pi_tool_events:?}"
    );

    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 88,
        "method": "session/request_permission",
        "params": {
            "sessionId": "s1",
            "toolCall": {
                "toolCallId": "pi-ui-1",
                "title": "Extension Ask: Pick target",
                "kind": "other",
                "status": "pending",
                "rawInput": {"method": "select", "title": "Pick target", "options": ["Staging", "Prod"]}
            },
            "options": [
                {"optionId": "choice-0", "name": "Staging", "kind": "allow_once"},
                {"optionId": "choice-1", "name": "Prod", "kind": "allow_once"},
                {"optionId": "cancel", "name": "Cancel", "kind": "reject_once"}
            ]
        }
    }));
    let ui_events = talk.heard();
    let (ui_ask, ui_offers, ui_shape) = ui_events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, offers, shape, .. } => Some((*id, offers.clone(), shape.clone())),
            _ => None,
        })
        .expect("pi-ui-1 ask");
    assert_eq!(ui_shape.head.as_deref(), Some("Extension UI"));
    assert_eq!(ui_offers, ["Staging", "Prod", "Cancel"]);
    talk.says(chat::Input::Answer { ask: ui_ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["optionId"], "choice-1");
}




// ---- Send now: a message that waits is said first, and the turn is asked to stop for it

/// What `Talk::says(SendNow)` leaves of the queue: the words that wait, in order.
fn waiting(talk: &Talk) -> Vec<String> {
    talk.engine.waiting()
}

/// A conversation with a turn at work and these messages waiting behind it.
fn at_work_with(waiting: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.up();
    for words in waiting {
        talk.says(chat::Input::Say { text: (*words).into(), files: vec![] });
    }
    talk.heard();
    talk
}

fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

#[test]
fn send_now_stops_the_turn_and_says_the_message_first_and_the_others_stay_in_order() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 2, text: "fourth".into() });
    // The window is told where it went, and the agent is asked to stop: the message is not said while the turn goes on.
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::QueueMoved { .. })).count(), 2, "{told:?}");
    assert_eq!(cancels(&talk), 1);
    assert_eq!(prompts_sent(&talk), ["first"]);
    assert_eq!(waiting(&talk), ["fourth", "second", "third"]);
    // What the window keeps of it is the same order.
    let mut log = chat::ChatLog::default();
    for event in [chat::Event::User { text: "second".into(), queued: true, files: vec![] }, chat::Event::User { text: "third".into(), queued: true, files: vec![] }, chat::Event::User { text: "fourth".into(), queued: true, files: vec![] }] {
        log.apply(event);
    }
    for event in told {
        log.apply(event);
    }
    let rows: Vec<&str> = log.items.iter().filter_map(|item| match item { chat::Item::User { text, queued: true, .. } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(rows, ["fourth", "second", "third"]);
    // The agent stops: the turn says why, and the message goes, and the others after it.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "Stopped to send your message")),
        "{told:?}"
    );
    assert!(talk.plain().contains("Stopped to send your message"), "{}", talk.plain());
    assert_eq!(prompts_sent(&talk), ["first", "fourth"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first", "fourth", "second", "third"]);
}

#[test]
fn send_now_answers_what_is_asked_as_cancelled_before_the_agent_is_asked_to_stop() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
    // The answer to the agent's own request goes before the word that stops the turn.
    let answered = talk.sent.iter().position(|value| value["id"] == 42).expect("the permission was answered");
    let stopped = talk.sent.iter().position(|value| value["method"] == "session/cancel").expect("the agent was asked to stop");
    assert!(answered < stopped, "{:?}", talk.sent_methods());
    assert_eq!(talk.sent[answered]["result"]["outcome"]["outcome"], "cancelled");
}

#[test]
fn send_now_pressed_twice_on_the_same_message_asks_the_agent_once() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.heard();
    // It is the first that waits now: the second press finds it there, and so does one that was on its way with the old place.
    talk.says(chat::Input::SendNow { at: 0, text: "third".into() });
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    assert!(talk.heard().is_empty());
    assert_eq!(cancels(&talk), 1);
    assert_eq!(waiting(&talk), ["third", "second"]);
    // A message that is not there (it was said already, or taken back) is nothing.
    talk.says(chat::Input::SendNow { at: 5, text: "nobody".into() });
    assert!(talk.heard().is_empty());
}

#[test]
fn send_now_pressed_on_a_second_message_goes_behind_the_first_and_does_not_ask_again() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.says(chat::Input::SendNow { at: 2, text: "fourth".into() });
    assert_eq!(waiting(&talk), ["third", "fourth", "second"]);
    assert_eq!(cancels(&talk), 1);
}

#[test]
fn send_now_to_an_agent_that_does_not_stop_says_so_and_the_message_stays_queued() {
    let mut talk = at_work_with(&["second"]);
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    talk.heard();
    talk.later(Duration::from_secs(8));
    talk.ev(Ev::Tick);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })), "its time is not over");
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("has not stopped") && text.contains("stays in the queue"))),
        "{told:?}"
    );
    // Said once, and the message is where it was.
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Note { .. })));
    assert_eq!(waiting(&talk), ["second"]);
    assert_eq!(prompts_sent(&talk), ["first"]);
    // A press once more asks it again; when it stops at last the message goes.
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    assert_eq!(cancels(&talk), 2);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn send_now_when_the_agent_ends_the_turn_by_itself_is_a_turn_that_ended_well_and_the_message_goes() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.heard();
    // It had finished at the moment the word reached it: no stop, and no line that says one.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert!(!talk.plain().contains("Stopped to send your message"), "{}", talk.plain());
    assert_eq!(prompts_sent(&talk), ["first", "third"]);
    assert_eq!(waiting(&talk), ["second"]);
    // The next turn is not one that a message was hurried for.
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
}

#[test]
fn send_now_while_the_queue_is_edited_keeps_what_is_left_in_order() {
    let mut talk = at_work_with(&["second", "third", "fourth"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    // The message that is being sent is taken back while the agent stops; another is said meanwhile.
    talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
    talk.says(chat::Input::Say { text: "fifth".into(), files: vec![] });
    assert_eq!(waiting(&talk), ["second", "fourth", "fifth"]);
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    // No message is being sent for: it is a turn that was cancelled.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
    assert_eq!(waiting(&talk), ["fourth", "fifth"]);
}

#[test]
fn send_now_then_stop_drops_what_waited_and_the_turn_is_cancelled() {
    let mut talk = at_work_with(&["second", "third"]);
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    // The turn is being stopped already, for a message: the person's Stop is their first, and does not end the program.
    talk.says(chat::Input::Cancel);
    assert!(talk.exit.is_none());
    assert!(waiting(&talk).is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, words, .. } if words == "cancelled")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"]);
}

#[test]
fn send_now_while_the_agent_is_starting_leaves_the_message_first_in_line_and_asks_nothing_to_stop() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "version": "1"}, "agentCapabilities": {}, "authMethods": []}}));
    // The session is being asked for: what is said waits.
    talk.says(chat::Input::Say { text: "one".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "two".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "two".into() });
    assert_eq!(waiting(&talk), ["two", "one"]);
    assert_eq!(cancels(&talk), 0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["two"]);
    assert_eq!(waiting(&talk), ["one"]);
}

#[test]
fn pi_acp_session_new_synthesizes_a_mode_setting_from_legacy_thinking_modes() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "pi-acp", "version": "0.0.25"},
            "agentCapabilities": {"loadSession": true},
            "authMethods": []
        }
    }));
    // Shape from pi-acp 0.0.25 dist/index.js:2735-2791 (getSessionConfiguration + buildConfigOptions + getThinkingState):
    // configOptions has only "model" and "thought_level" (no "mode"), while legacy "modes" holds the thinking levels.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": crate::chat_options::fixtures::pi()
    }));
    let items = talk
        .heard()
        .into_iter()
        .find_map(|ev| match ev {
            chat::Event::Settings { items } => Some(items),
            _ => None,
        })
        .expect("settings event from session/new");
    let summary: Vec<(&str, &str, &str, &str)> = items
        .iter()
        .map(|s| (s.id.as_str(), s.category.as_str(), s.current.as_str(), s.current_name()))
        .collect();
    // learn_settings (src/acp/engine/session.rs:520-539) skips synthesizing a "mode" setting from said["modes"]
    // when modes_repeat_thinking sees that modes merely repeat the agent's own thought_level values.
    assert_eq!(
        summary,
        vec![
            ("model", "model", "anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5"),
            ("thought_level", "thought_level", "medium", "Thinking: medium"),
        ]
    );

    // current_mode_update for Pi is a no-op when there is no mode setting.
    talk.heard();
    talk.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "high"}));
    assert!(!talk.heard().iter().any(|ev| matches!(ev, chat::Event::Settings { .. })));

    // Changing Pi's level through thought_level still reaches the window and asks the agent.
    talk.says(chat::Input::Set { id: "thought_level".into(), value: "high".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "pi-s1", "configId": "thought_level", "value": "high"}));
    assert_eq!(picked(&talk.heard(), "thought_level"), "high");
}

#[test]
fn session_info_update_with_name_flag_reaches_the_window_without_overwriting_who() {
    let mut talk = Talk::new(Options { name: Some("omp".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for ev in talk.heard() {
        log.apply(ev);
    }
    assert_eq!(log.who, "omp");
    assert_eq!(log.title, None);

    talk.update(titled(json!("Fix login race")));
    for ev in talk.heard() {
        log.apply(ev);
    }
    assert_eq!(titles_of(&talk.screen), ["Fix login race"]);
    assert_eq!(log.title.as_deref(), Some("Fix login race"));
    assert_eq!(log.who, "omp", "the agent product identity stays omp");
    assert_eq!(talk.told.last().and_then(|t| t.task.as_deref()), Some("Fix login race"));

    // A window that connects later also learns the session title.
    talk.says(chat::Input::Resend);
    let mut late = chat::ChatLog::default();
    for ev in talk.heard() {
        late.apply(ev);
    }
    assert_eq!(late.title.as_deref(), Some("Fix login race"));
    assert_eq!(late.who, "omp");
}

#[test]
fn compact_turn_status_replies_become_quiet_notes_instead_of_assistant_bubbles() {
    let mut talk = Talk::new(Options { name: Some("omp".into()), ..chatty() });
    talk.up();
    talk.heard();

    // 1. "Compaction failed: Nothing to compact" -> non-error Note ("Nothing to compact yet", bad: false)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Nothing to compact"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Nothing to compact yet")),
        "{events:?}"
    );

    // 2. "Compaction failed: Already compacted" -> non-error Note ("Already compacted", bad: false)
    talk.says(chat::Input::Say { text: "/compact focus on auth".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Already compacted"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Already compacted")),
        "{events:?}"
    );

    // 3. "Context compacted." -> non-error Note ("Context compacted.", bad: false)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Context compacted."));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text == "Context compacted.")),
        "{events:?}"
    );

    // 4. Real compaction failure -> error Note (bad: true)
    talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Compaction failed: Rate limit exceeded"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let events = talk.heard();
    assert!(!events.iter().any(|ev| matches!(ev, chat::Event::Said { .. })), "{events:?}");
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: true } if text.contains("Rate limit exceeded"))),
        "{events:?}"
    );
}

// ---- pictures that an agent sends in what it says and in what a tool gives back

/// A picture of one pixel (a PNG), as an agent sends it: in base64.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn pixel() -> Value {
    json!({"type": "image", "data": PIXEL, "mimeType": "image/png"})
}

/// The file that a picture said as `![image](file://...)` is kept in.
fn picture_in(text: &str) -> std::path::PathBuf {
    let uri = text.strip_prefix("![image](").and_then(|rest| rest.strip_suffix(')')).unwrap_or_else(|| panic!("a picture in {text:?}"));
    crate::osc::file_path(uri.as_bytes()).unwrap_or_else(|| panic!("a file in {uri:?}")).into()
}

fn said_in(told: &[chat::Event]) -> String {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("words in {told:?}"))
}

/// What a tool shows of what it gave back, as a line of its output.
fn output_of(told: &[chat::Event]) -> Vec<Detail> {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { details, .. } => Some(details.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a tool that ended in {told:?}"))
}

fn is_the_pixel_kept_privately(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt as _;
    assert_eq!(std::fs::read(path).expect("the file"), crate::term_images::decode_base64(PIXEL.as_bytes()).unwrap());
    assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600, "{path:?}");
    assert_eq!(std::fs::metadata(path.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700, "{path:?}");
    assert_eq!(path.extension().and_then(|extension| extension.to_str()), Some("png"));
}

#[test]
fn a_picture_that_the_agent_says_is_kept_in_a_file_of_the_users_alone_and_said_as_a_link_to_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    let text = said_in(&talk.heard());
    assert!(text.starts_with("![image](file:///"), "{text}");
    let path = picture_in(&text);
    is_the_pixel_kept_privately(&path);
    // It is named by what it is made of: the same picture again is the one file, and it still is whole.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    assert_eq!(picture_in(&said_in(&talk.heard())), path);
    is_the_pixel_kept_privately(&path);
    // Words that go with it stay what they were.
    talk.update(said("Here it is: "));
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": pixel()}));
    assert!(said_in(&talk.heard()).starts_with("![image](file:///"));
}

#[test]
fn a_picture_that_a_tool_gives_back_is_a_link_to_a_file_in_what_the_tool_shows() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(call("t1", "Take a screenshot", "other", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
        "content": [{"type": "content", "content": pixel()}]}));
    let details = output_of(&talk.heard());
    let [Detail::Output(line)] = details.as_slice() else { panic!("{details:?}") };
    assert!(line.starts_with("![image](file:///"), "{line}");
    is_the_pixel_kept_privately(&picture_in(line));
}

#[test]
fn a_picture_that_cannot_be_kept_is_said_as_it_was() {
    let too_big = "A".repeat((crate::acp::wire::MOST_IMAGE * 4 / 3 + 64) as usize);
    let blocks = [
        ("not base64", json!({"type": "image", "data": "!!not base64!!", "mimeType": "image/png"})),
        ("too short to be a picture", json!({"type": "image", "data": "x", "mimeType": "image/png"})),
        ("empty", json!({"type": "image", "data": "", "mimeType": "image/png"})),
        ("no data", json!({"type": "image", "mimeType": "image/png"})),
        ("no kind", json!({"type": "image", "data": PIXEL})),
        ("not a picture", json!({"type": "image", "data": PIXEL, "mimeType": "text/html"})),
        ("a drawing, which can ask for more", json!({"type": "image", "data": PIXEL, "mimeType": "image/svg+xml"})),
        ("too big", json!({"type": "image", "data": too_big, "mimeType": "image/png"})),
    ];
    for (why, block) in blocks {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        talk.heard();
        talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": block.clone()}));
        assert_eq!(said_in(&talk.heard()), "[image]", "{why}");
        talk.update(call("t1", "Take a screenshot", "other", "in_progress"));
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "content": [{"type": "content", "content": block}]}));
        assert_eq!(output_of(&talk.heard()), [Detail::Output("[image]".into())], "{why}");
    }
}

#[test]
fn omp_model_presets_and_roles_synthesize_preset_setting_and_slash_commands() {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
    let dir = std::env::temp_dir().join(format!(
        "cursio-acp-omp-presets-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("config.yml");
    std::fs::write(
        &cfg_path,
        "\
modelRoles:
  default: anthropic/claude-sonnet-4-5
  smol: anthropic/claude-haiku-4-5
  slow: openai/gpt-5.3-codex
  plan: anthropic/claude-opus-4-6
modelPresets:
  fast:
    default: anthropic/claude-sonnet-4-5
    smol: anthropic/claude-haiku-4-5
    slow: openai/gpt-5.3-codex
    plan: anthropic/claude-opus-4-6
  deep:
    default: anthropic/claude-opus-4-6
    smol: anthropic/claude-sonnet-4-5
    slow: openai/gpt-5.3-codex:xhigh
    plan: anthropic/claude-opus-4-6:high
",
    )
    .unwrap();

    super::omp_rpc::with_test_omp_agent_dir(&dir, || {
        let mut talk = Talk::new(Options {
            command: vec!["omp".into()],
            omp_rpc: true,
            ..chatty()
        });
        talk.ev(Ev::Start);
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "omp", "version": "13.17.0"},
                "agentCapabilities": {"loadSession": true},
                "authMethods": []
            }
        }));
        talk.hears(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "sessionId": "omp-s1",
                "configOptions": [
                    {
                        "id": "model",
                        "name": "Model",
                        "category": "model",
                        "type": "select",
                        "currentValue": "anthropic/claude-sonnet-4-5",
                        "options": [
                            {"value": "anthropic/claude-sonnet-4-5", "name": "Claude Sonnet 4.5"},
                            {"value": "anthropic/claude-opus-4-6", "name": "Claude Opus 4.6"}
                        ]
                    }
                ]
            }
        }));

        let events = talk.heard();
        let settings = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Settings { items } => Some(items.clone()),
                _ => None,
            })
            .expect("settings event from session/new");
        let preset_setting = settings.iter().find(|s| s.id == "omp_preset").expect("omp_preset synthesized");
        assert_eq!(preset_setting.name, "Preset");
        assert_eq!(preset_setting.category, "model_config");
        assert_eq!(preset_setting.current, "fast");
        let choice_values: Vec<&str> = preset_setting.choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(choice_values, vec!["fast", "deep"]);

        let cmds = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Commands { items } => Some(items.clone()),
                _ => None,
            })
            .expect("commands event");
        for expected in ["modelpreset", "smol", "slow", "role"] {
            assert!(cmds.iter().any(|c| c.name == expected), "missing /{expected} in {cmds:?}");
        }

        // 1. Switch omp_preset via footer menu (chat::Input::Set): sends session/set_config_option for "model",
        // updates config.yml atomically, and emits a summary Note.
        talk.says(chat::Input::Set { id: "omp_preset".into(), value: "deep".into() });
        let asked = talk.sent.last().expect("session/set_config_option sent").clone();
        assert_eq!(asked["method"], "session/set_config_option");
        assert_eq!(
            asked["params"],
            json!({"sessionId": "omp-s1", "configId": "model", "value": "anthropic/claude-opus-4-6"})
        );
        let events = talk.heard();
        assert_eq!(picked(&events, "omp_preset"), "deep");
        assert_eq!(picked(&events, "model"), "anthropic/claude-opus-4-6");
        let note = events
            .iter()
            .find_map(|ev| match ev {
                chat::Event::Note { text, bad: false } => Some(text.clone()),
                _ => None,
            })
            .expect("summary note after preset switch");
        for role_part in ["default", "smol", "slow", "plan", "anthropic/claude-opus-4-6", "openai/gpt-5.3-codex:xhigh"] {
            assert!(note.contains(role_part), "note missing {role_part}: {note}");
        }
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("default").map(String::as_str), Some("anthropic/claude-opus-4-6"));
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(reloaded.roles.get("slow").map(String::as_str), Some("openai/gpt-5.3-codex:xhigh"));
        assert_eq!(reloaded.roles.get("plan").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));

        // 2. Switch via /modelpreset fast
        talk.says(chat::Input::Say { text: "/modelpreset fast".into(), files: vec![] });
        let asked = talk.sent.last().expect("session/set_config_option sent from /modelpreset").clone();
        assert_eq!(asked["method"], "session/set_config_option");
        assert_eq!(
            asked["params"],
            json!({"sessionId": "omp-s1", "configId": "model", "value": "anthropic/claude-sonnet-4-5"})
        );
        let events = talk.heard();
        assert_eq!(picked(&events, "omp_preset"), "fast");
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("default").map(String::as_str), Some("anthropic/claude-sonnet-4-5"));
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("anthropic/claude-haiku-4-5"));

        // 3. /smol, /slow, and /role <role> <model> update config.yml and emit a quiet Note without starting a prompt turn.
        let sent_before = talk.sent.len();
        talk.says(chat::Input::Say { text: "/smol openai/gpt-5.4-mini".into(), files: vec![] });
        assert_eq!(talk.sent.len(), sent_before, "/smol should not send a prompt turn");
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("smol") && text.contains("openai/gpt-5.4-mini"))),
            "expected quiet note for /smol: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("smol").map(String::as_str), Some("openai/gpt-5.4-mini"));

        talk.says(chat::Input::Say { text: "/slow anthropic/claude-opus-4-6:high".into(), files: vec![] });
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("slow") && text.contains("anthropic/claude-opus-4-6:high"))),
            "expected quiet note for /slow: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("slow").map(String::as_str), Some("anthropic/claude-opus-4-6:high"));

        talk.says(chat::Input::Say { text: "/role plan openai/gpt-5.3-codex:xhigh".into(), files: vec![] });
        let events = talk.heard();
        assert!(
            events.iter().any(|ev| matches!(ev, chat::Event::Note { text, bad: false } if text.contains("plan") && text.contains("openai/gpt-5.3-codex:xhigh"))),
            "expected quiet note for /role plan: {events:?}"
        );
        let reloaded = super::omp_rpc::OmpModelConfig::load_from_dir(&dir);
        assert_eq!(reloaded.roles.get("plan").map(String::as_str), Some("openai/gpt-5.3-codex:xhigh"));
    });

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn truncate_input_sends_omp_branch_with_user_turn_index_only_when_omp_rpc_is_enabled() {
    let end_turn = |id: u64| json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}});
    // 1. Without omp_rpc: Truncate emits Event::Truncated without sending omp/branch, and can_rewind is false.
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.says(chat::Input::Say { text: "first turn".into(), files: vec![] });
    plain.update(said("first reply"));
    plain.hears(end_turn(3));
    plain.says(chat::Input::Say { text: "second turn".into(), files: vec![] });
    plain.update(said("second reply"));
    plain.hears(end_turn(4));

    let mut plain_log = chat::ChatLog::default();
    for ev in plain.heard() {
        plain_log.apply(ev);
    }
    assert!(!plain_log.can_rewind, "standard ACP session should have can_rewind == false");
    let second_user_ix = plain_log
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, chat::Item::User { queued: false, .. }))
        .nth(1)
        .map(|(ix, _)| ix)
        .expect("second user item");

    let sent_before = plain.sent.len();
    plain.says(chat::Input::Truncate { keep: second_user_ix });
    assert_eq!(plain.sent.len(), sent_before, "non-omp_rpc session must not send omp/branch");
    assert!(plain.heard().iter().any(|ev| matches!(ev, chat::Event::Truncated { keep } if *keep == second_user_ix)));

    // 2. With omp_rpc: can_rewind is true and Truncate sends omp/branch with the user_turn_index in items[..keep].
    let mut rpc = Talk::new(Options { omp_rpc: true, ..chatty() });
    rpc.up();
    rpc.says(chat::Input::Say { text: "turn zero".into(), files: vec![] });
    rpc.update(said("reply zero"));
    rpc.hears(end_turn(3));
    rpc.says(chat::Input::Say { text: "turn one".into(), files: vec![] });
    rpc.update(said("reply one"));
    rpc.hears(end_turn(4));
    rpc.says(chat::Input::Say { text: "turn two".into(), files: vec![] });
    rpc.update(said("reply two"));
    rpc.hears(end_turn(5));

    let mut rpc_log = chat::ChatLog::default();
    for ev in rpc.heard() {
        rpc_log.apply(ev);
    }
    assert!(rpc_log.can_rewind, "omp_rpc session must expose can_rewind == true");

    // Truncating before the 2nd user turn (turn one, index 1) has 1 prior user turn in items[..keep].
    let turn_one_ix = rpc_log
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, chat::Item::User { queued: false, .. }))
        .nth(1)
        .map(|(ix, _)| ix)
        .expect("turn one item");
    rpc.says(chat::Input::Truncate { keep: turn_one_ix });
    let last_sent = rpc.sent.last().expect("omp/branch notice sent");
    assert_eq!(last_sent["method"], "omp/branch");
    assert_eq!(last_sent["params"]["userTurnIndex"], 1);

    // Truncating to keep = 0 (before turn zero, index 0) has 0 prior user turns in items[..0].
    rpc.says(chat::Input::Truncate { keep: 0 });
    let last_sent = rpc.sent.last().expect("omp/branch notice sent for turn 0");
    assert_eq!(last_sent["method"], "omp/branch");
    assert_eq!(last_sent["params"]["userTurnIndex"], 0);
}

#[test]
fn extract_pictures_accepts_local_and_file_uri_strips_tokens_caps_at_four_and_downscales_large_png() {
    let base = std::env::temp_dir().join(format!("cursio-ask-pic-ok-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    let small_png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap();
    for i in 1..=5 {
        std::fs::write(base.join(format!("p{i}.png")), &small_png).unwrap();
    }
    let file_uri_2 = super::wire::file_uri(&std::fs::canonicalize(base.join("p2.png")).unwrap());
    let prompt = format!(
        "Compare these designs:\n\n![One]({})\n![Two]({file_uri_2})\n![Three](p3.png)\n![Four](p4.png)\n![Five](p5.png)\n\nWhich one?",
        base.join("p1.png").display()
    );
    let (cleaned, pics) = super::transcript::extract_pictures(&prompt, &base);
    assert_eq!(cleaned, "Compare these designs:\n\nWhich one?");
    assert_eq!(pics.len(), 4, "capped at 4 pictures");
    assert_eq!(pics[0].alt, "One");
    assert_eq!(pics[1].alt, "Two");
    assert_eq!(pics[2].alt, "Three");
    assert_eq!(pics[3].alt, "Four");
    for pic in &pics {
        assert!(pic.uri.starts_with("file:///"), "uri = {}", pic.uri);
        let data = pic.data_uri.as_deref().expect("small png has data_uri");
        assert!(data.starts_with("data:image/png;base64,"), "data_uri = {data}");
        assert!(data.len() <= 128 * 1024);
    }

    // A PNG larger than 128 KiB is downscaled so data_uri <= 128 KiB.
    let big_rgb = vec![180u8; 320 * 320 * 3];
    let big_png = crate::term_images::encode_uncompressed_png(320, 320, 2, &big_rgb).unwrap();
    assert!(big_png.len() > 128 * 1024, "big_png len = {}", big_png.len());
    let big_path = base.join("big.png");
    std::fs::write(&big_path, &big_png).unwrap();
    let (big_text, big_pics) = super::transcript::extract_pictures(&format!("Big:\n![Big]({})", big_path.display()), &base);
    assert_eq!(big_text, "Big:");
    assert_eq!(big_pics.len(), 1);
    let big_data = big_pics[0].data_uri.as_ref().expect("downscaled data_uri");
    assert!(big_data.starts_with("data:image/png;base64,"));
    assert!(big_data.len() <= 128 * 1024, "downscaled data_uri len = {}", big_data.len());

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn extract_pictures_refuses_https_svg_oversize_parent_escape_and_symlink_outside_cwd() {
    let root = std::env::temp_dir().join(format!("cursio-ask-pic-refuse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cwd = root.join("project");
    let outside = root.join("outside");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(&outside).unwrap();

    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[1, 2, 3]).unwrap();
    let outside_png = outside.join("secret.png");
    std::fs::write(&outside_png, &png).unwrap();

    let svg_path = cwd.join("vector.svg");
    std::fs::write(&svg_path, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();

    let fake_png = cwd.join("not-really.png");
    std::fs::write(&fake_png, b"<svg>not a png</svg>").unwrap();

    let huge_path = cwd.join("huge.png");
    let mut huge = png.clone();
    huge.resize((10 << 20) + 64, 0);
    std::fs::write(&huge_path, &huge).unwrap();

    let symlink_path = cwd.join("linked.png");
    std::os::unix::fs::symlink(&outside_png, &symlink_path).unwrap();

    for token in [
        "![web](https://example.com/pic.png)".to_string(),
        format!("![svg]({})", svg_path.display()),
        format!("![fake]({})", fake_png.display()),
        format!("![huge]({})", huge_path.display()),
        "![escape](../outside/secret.png)".to_string(),
        format!("![outside]({})", outside_png.display()),
        format!("![symlink]({})", symlink_path.display()),
    ] {
        let input = format!("Check this: {token}");
        let (cleaned, pics) = super::transcript::extract_pictures(&input, &cwd);
        assert!(pics.is_empty(), "must refuse {token}, got {pics:?}");
        assert_eq!(cleaned, input, "refused token must stay in text: {token}");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ask_question_elicit_and_request_permission_carry_pictures_in_ask_event() {
    let cwd = std::env::temp_dir().join(format!("cursio-ask-pic-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cwd);
    std::fs::create_dir_all(&cwd).unwrap();
    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[9, 9, 9]).unwrap();
    let pic_path = cwd.join("shot.png");
    std::fs::write(&pic_path, &png).unwrap();

    let mut talk = Talk::new(Options { cwd: cwd.clone(), ..chatty() });
    talk.up();

    // 1. cursor/ask_question with ![alt](/abs/path.png) in prompt (and an image token in option label that must NOT be stripped).
    let opt_with_img = format!("Keep ![opt]({})", pic_path.display());
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 41,
        "method": "cursor/ask_question",
        "params": {
            "toolCallId": "q-call-1",
            "questions": [{
                "id": "q1",
                "prompt": format!("Which design should we ship?\n\n![Mock A]({})", pic_path.display()),
                "options": [
                    {"id": "a", "label": opt_with_img},
                    {"id": "b", "label": "Discard"}
                ]
            }]
        }
    }));
    let events = talk.heard();
    let (ask_id, title, offers, shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, title, offers, shape, .. } => {
                Some((*id, title.clone(), offers.clone(), shape.clone()))
            }
            _ => None,
        })
        .expect("cursor/ask_question Event::Ask");
    assert_eq!(title, "Which design should we ship?");
    assert_eq!(offers[0], opt_with_img, "option labels must not be inspected");
    assert_eq!(shape.pictures.len(), 1);
    assert_eq!(shape.pictures[0].alt, "Mock A");
    talk.says(chat::Input::Answer { ask: ask_id, choice: Some(0) });

    // 2. elicitation/create with ![alt](/abs/path.png) in message.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 42,
        "method": "elicitation/create",
        "params": {
            "mode": "form",
            "message": format!("Approve this diagram?\n\n![Diagram]({})", pic_path.display()),
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "confirm": {"type": "boolean", "title": "confirm"}
                }
            }
        }
    }));
    let events = talk.heard();
    let (elicit_id, elicit_title, elicit_shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { id, what: chat::AskKind::Question, title, shape, .. } => {
                Some((*id, title.clone(), shape.clone()))
            }
            _ => None,
        })
        .expect("elicitation/create Event::Ask");
    assert_eq!(elicit_title, "Approve this diagram?");
    assert_eq!(elicit_shape.pictures.len(), 1);
    assert_eq!(elicit_shape.pictures[0].alt, "Diagram");
    talk.says(chat::Input::Answer { ask: elicit_id, choice: Some(0) });

    // 3. session/request_permission with an image block in toolCall.content.
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 43,
        "method": "session/request_permission",
        "params": {
            "sessionId": "s1",
            "toolCall": {
                "toolCallId": "perm-pic-1",
                "title": "Click Submit button",
                "kind": "other",
                "status": "pending",
                "content": [
                    {"type": "content", "content": {"type": "text", "text": "About to click (240, 180)"}},
                    {"type": "content", "content": {"type": "image", "mimeType": "image/png", "data": crate::mcp::base64(&png)}},
                    {"type": "content", "content": {"type": "image", "mimeType": "image/svg+xml", "data": crate::mcp::base64(b"<svg/>")}}
                ]
            },
            "options": [
                {"optionId": "once", "name": "Allow once", "kind": "allow_once"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"}
            ]
        }
    }));
    let events = talk.heard();
    let (perm_details, perm_shape) = events
        .iter()
        .find_map(|ev| match ev {
            chat::Event::Ask { what: chat::AskKind::Permission, details, shape, .. } => Some((details.clone(), shape.clone())),
            _ => None,
        })
        .expect("session/request_permission Event::Ask");
    assert_eq!(perm_shape.pictures.len(), 1);
    assert!(perm_shape.pictures[0].uri.starts_with("file:///"));
    assert!(perm_shape.pictures[0].data_uri.as_deref().is_some_and(|d| d.starts_with("data:image/png;base64,")));
    assert!(
        !perm_details.iter().any(|d| matches!(d, Detail::Output(line) if line.contains("![image]("))),
        "accepted permission image must not also appear as ![image](file:///...) in details: {perm_details:?}"
    );
    assert!(perm_details.contains(&Detail::Output("About to click (240, 180)".into())));
    assert!(
        perm_details.contains(&Detail::Output("[image]".into())),
        "rejected permission image block must remain [image] in details: {perm_details:?}"
    );

    let _ = std::fs::remove_dir_all(&cwd);
}

// ---- a set of questions that can be paged through (`Shape::kept`, `Input::Step`) ----------------------------------------------

/// Three questions of Cursor's: a choice of one, a choice of several, and a choice of one.
fn three_questions() -> Value {
    json!([
        {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
        {"id": "parts", "prompt": "Which parts?", "allowMultiple": true,
         "options": [{"id": "docs", "label": "Docs"}, {"id": "tests", "label": "Tests"}, {"id": "lint", "label": "Lint"}]},
        {"id": "run", "prompt": "Run the tests?", "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
    ])
}

/// A conversation in which a window is told a set of three questions: the number the window knows the set by, and what it was told.
fn asked_three() -> (Talk, u64, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(80, three_questions()));
    let told = talk.heard();
    let (id, ..) = ask_of(&told);
    (talk, id, told)
}

/// Every ask a window was told, as (id, title, shape), and how many times it was told that something was answered.
fn asks_and_answers(told: &[chat::Event]) -> (Vec<(u64, String, chat::Shape)>, usize) {
    (asks_told(told), told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).count())
}

/// What the agent was answered to its request `rpc` (the set of `asked_three` is request 80).
fn the_answer_to_the_agent(talk: &Talk, rpc: u64) -> Option<&Value> {
    talk.sent.iter().rev().find(|value| value["id"] == rpc)
}

#[test]
fn a_set_of_questions_is_one_ask_for_the_window_from_the_first_question_to_the_last() {
    let (mut talk, id, told) = asked_three();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].1.as_str()), (1, 0, "Which mode?"), "{told:?}");
    assert_eq!((asks[0].2.step, asks[0].2.kept, asks[0].2.picked.is_empty()), (Some((0, 3)), true, true), "{told:?}");
    // The first is answered: the same ask is told again at the second, and nothing is said to have been answered.
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered), (1, 0), "{told:?}");
    assert_eq!((asks[0].0, asks[0].1.as_str(), asks[0].2.step, asks[0].2.multi), (id, "Which parts?", Some((1, 3)), true), "{told:?}");
    // The second, in which several are chosen.
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0, 1], text: None });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].0, asks[0].1.as_str(), asks[0].2.step), (1, 0, id, "Run the tests?", Some((2, 3))), "{told:?}");
    assert!(the_answer_to_the_agent(&talk, 80).is_none(), "the agent is told when the last is answered, not before");
    // The last: the set is answered once, and the agent is told all of it.
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered), (0, 1), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id: was, ok: true, .. } if *was == id)), "{told:?}");
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"],
        json!({"outcome": {"outcome": "answered", "answers": [
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "parts", "selectedOptionIds": ["docs", "tests"]},
            {"questionId": "run", "selectedOptionIds": ["yes"]},
        ]}})
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn a_step_keeps_what_is_picked_and_written_and_going_back_tells_it_again() {
    let (mut talk, id, _) = asked_three();
    // On to the second with the first picked and nothing said to the agent.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].0, asks[0].2.step), (1, 0, id, Some((1, 3))), "{told:?}");
    assert!(asks[0].2.picked.is_empty(), "the second has not been answered: {told:?}");
    // Back from it, with two rows and words picked in it: the first comes again as it was left.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0, 2], text: Some("and the rest".into()) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks.len(), answered, asks[0].1.as_str(), asks[0].2.step), (1, 0, "Which mode?", Some((0, 3))), "{told:?}");
    assert_eq!((asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), (&[1][..], None), "{told:?}");
    // Forward again: the second comes with the rows and the words that were kept when it was left.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    let told = talk.heard();
    let (asks, _) = asks_and_answers(&told);
    assert_eq!((asks[0].1.as_str(), asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), ("Which parts?", &[0, 2][..], Some("and the rest")), "{told:?}");
    assert!(the_answer_to_the_agent(&talk, 80).is_none(), "no step said anything to the agent");
    assert!(!talk.asks_is_empty());
    // A step to where it is, and one past the end, keep nothing and move nothing.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![2], text: None });
    talk.says(chat::Input::Step { ask: id, to: 7, chosen: vec![2], text: None });
    talk.says(chat::Input::Step { ask: id + 50, to: 0, chosen: vec![1], text: None });
    let told = talk.heard();
    assert!(asks_told(&told).iter().all(|(_, _, shape)| shape.step == Some((1, 3)) && shape.picked == [0, 2]), "{told:?}");
}

#[test]
fn the_answer_that_goes_to_the_agent_has_what_was_changed_in_an_earlier_question() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![2], text: None });
    // The third is asked. Back to the first, and the first is changed: Plan in place of Agent.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: None });
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![2], text: None });
    talk.heard();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let told = talk.heard();
    let (asks, answered) = asks_and_answers(&told);
    assert_eq!((asks[0].1.as_str(), asks[0].2.step, asks[0].2.picked.as_slice()), ("Which parts?", Some((1, 3)), &[2][..]), "{told:?}");
    assert_eq!(answered, 0, "{told:?}");
    talk.says(chat::Input::Step { ask: id, to: 2, chosen: vec![2], text: None });
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "parts", "selectedOptionIds": ["lint"]},
            {"questionId": "run", "selectedOptionIds": ["no"]},
        ]),
        "the changed first answer is in the reply, with the other two"
    );
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Answered { ok: true, .. })).count(), 1, "{told:?}");
    // What is said of the set after it was answered is not heard.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    assert!(talk.heard().is_empty());
    assert_eq!(talk.sent.iter().filter(|value| value["id"] == 80).count(), 1, "answered once");
}

#[test]
fn a_set_that_is_let_go_of_is_answered_once_as_skipped() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    talk.heard();
    talk.says(chat::Input::Answer { ask: id, choice: None });
    let told = talk.heard();
    let answers: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).collect();
    assert_eq!(answers, [&chat::Event::Answered { id, label: Some(chat::SKIPPED.into()), ok: false }], "{told:?}");
    assert_eq!(the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["outcome"], "skipped");
    assert!(talk.asks_is_empty());
    // The turn that ends while a set waits lets it go the same way, once.
    let (mut talk, _, _) = asked_three();
    talk.types(&[0x03]);
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Answered { ok: false, .. })).count(), 1, "{told:?}");
}

#[test]
fn a_pick_and_words_are_sent_together_and_the_label_says_both_in_that_order() {
    // A question that is asked alone: the choice and the words of the user's own are one answer.
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(81, json!([{"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]}])));
    let told = talk.heard();
    let (id, _, title, _) = ask_of(&told);
    assert_eq!(title, "Which mode?");
    let shape = &asks_told(&told)[0].2;
    assert_eq!((shape.step, shape.kept), (None, true), "a set of one has no pager, and its pick still carries words: {told:?}");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: Some("  but read it twice  ".into()) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id, label: Some("Plan, but read it twice".into()), ok: true }), "{told:?}");
    assert_eq!(
        the_answer_to_the_agent(&talk, 81).unwrap()["result"]["outcome"]["answers"],
        json!([{"questionId": "mode", "selectedOptionIds": ["plan"], "freeformText": "but read it twice"}])
    );
    // In a set, the first of three carries both through to the one reply.
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("quickly".into()) });
    let told = talk.heard();
    assert_eq!(asks_told(&told)[0].2.step, Some((1, 3)));
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let told = talk.heard();
    let shape = &asks_told(&told)[0].2;
    assert_eq!((shape.picked.as_slice(), shape.typed.as_deref()), (&[0][..], Some("quickly")), "{told:?}");
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: Some("quickly".into()) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: None });
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(
        the_answer_to_the_agent(&talk, 80).unwrap()["result"]["outcome"]["answers"][0],
        json!({"questionId": "mode", "selectedOptionIds": ["agent"], "freeformText": "quickly"})
    );
}

#[test]
fn a_window_that_comes_late_is_told_the_question_that_the_set_is_at() {
    let (mut talk, id, _) = asked_three();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: Some("more".into()) });
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!(asks.len(), 1, "the set once, as it is now: {told:?}");
    assert_eq!((asks[0].0, asks[0].1.as_str(), asks[0].2.step, asks[0].2.kept), (id, "Run the tests?", Some((2, 3)), true), "{told:?}");
    // Back to the second: what it was given comes with it.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: None });
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    let asks = asks_told(&told);
    assert_eq!((asks.len(), asks[0].2.step, asks[0].2.picked.as_slice(), asks[0].2.typed.as_deref()), (1, Some((1, 3)), &[1][..], Some("more")), "{told:?}");
}

#[test]
fn the_questions_of_a_form_do_not_page_and_keep_one_id_for_each() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(elicits(
        82,
        "Answer 2 questions",
        json!({
            "q0": {"type": "string", "title": "Which parser?", "oneOf": [{"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]},
            "q1": {"type": "string", "title": "Which branch?", "oneOf": [{"const": "main", "title": "main"}, {"const": "dev", "title": "dev"}]},
        }),
    ));
    let told = talk.heard();
    let first = asks_told(&told).pop().unwrap();
    assert_eq!((first.2.step, first.2.kept), (Some((0, 2)), false), "{told:?}");
    talk.says(chat::Input::Answer { ask: first.0, choice: Some(0) });
    let told = talk.heard();
    let second = asks_told(&told).pop().unwrap();
    assert_ne!(second.0, first.0);
    assert_eq!((second.2.step, second.2.kept), (Some((1, 2)), false), "{told:?}");
}




