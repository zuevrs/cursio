pub(super) fn options(interactive: bool) -> Options {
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
        fork_at: None,
        side: None,
        list: false,
        tools: crate::config::ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
        client_terminal: false,
        start_factor: 1,
        unspoken: false,
    }
}

/// What a sign-in that is run at the terminal adds to the agent's program: arguments, and variables that are set.
pub(super) type Added = (Vec<String>, Vec<(String, String)>);

/// A conversation, as the one who has it sees it.
pub(super) struct Talk {
    pub(super) engine: Engine,
    pub(super) now: Duration,
    pub(super) screen: String,
    pub(super) sent: Vec<Value>,
    pub(super) told: Vec<Told>,
    pub(super) chat: Vec<chat::Event>,
    pub(super) exit: Option<i32>,
    /// The sign-ins it asked to have run at the terminal, with what each adds.
    pub(super) logins: Vec<Added>,
    /// The program that each of those named for itself in place of the agent's line (`Out::Login`'s `program`), in the same order; none where the
    /// sign-in adds to the line the agent is started with.
    pub(super) login_programs: Vec<Option<String>>,
    /// How many times it asked for the agent to be begun again (`Out::Restart`): the test answers it, or not, with `Ev::Restarted`.
    pub(super) restarts: usize,
    /// How many times the agent's program was asked to be let go of (the Thread slept), and the sessions it was run again for (the wakes).
    pub(super) sleeps: usize,
    pub(super) wakes: Vec<String>,
    /// The programs that the agent left running that it asked to have signalled (`Out::Stop`): the test says if it could (`Ev::StopFailed`).
    pub(super) stops: Vec<crate::running::Do>,
    /// What the engine asked of the program about what runs under the agent, in the order it asked (`Out::TurnBegins` is `look`, `Out::EndCommands` is
    /// `end`): the test does neither.
    pub(super) tree_acts: Vec<&'static str>,
    /// Whether the snapshot of the project that the engine waits for is waited for after each event, and its wake heard (`Ev::Kept`), as the
    /// loop of the program does: a test of a snapshot that is slow turns it off, and lets the snapshot go and hears it itself (`settle`).
    pub(super) settles: bool,
    /// The folder where this Thread keeps the messages that wait in its queue for a crash, its own and taken away with it (`Engine::queue_folder`): every Thread
    /// of these tests is in `/work/project` with the session `s1`, and the state folder of the process is one for all of them, so a Thread that went back to a
    /// session was given the words that another test's Thread had left waiting under that name.
    _queues: crate::testkit::scratch::Scratch,
}

impl Talk {
    pub(super) fn new(options: Options) -> Talk {
        let queues = crate::testkit::scratch::Scratch::new("acp-queues");
        let mut engine = Engine::new(options);
        engine.queue_folder = Some(queues.path().to_path_buf());
        Talk {
            engine,
            now: Duration::ZERO,
            screen: String::new(),
            sent: Vec::new(),
            told: Vec::new(),
            chat: Vec::new(),
            exit: None,
            logins: Vec::new(),
            login_programs: Vec::new(),
            restarts: 0,
            sleeps: 0,
            wakes: Vec::new(),
            stops: Vec::new(),
            tree_acts: Vec::new(),
            settles: true,
            _queues: queues,
        }
    }

    pub(super) fn ev(&mut self, ev: Ev) {
        self.now += Duration::from_millis(50);
        let outs = self.engine.on(ev, self.now);
        self.absorb(outs);
        while self.settles && self.heard_kept() {}
    }

    fn absorb(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Screen(text) => self.screen.push_str(&text),
                Out::Agent(line) => self.sent.push(serde_json::from_str(&line).expect("a line of JSON")),
                Out::Told(told) => self.told.push(told),
                Out::Chat(event) => self.chat.push(event),
                Out::Exit(code) => self.exit = Some(code),
                Out::Login { args, env, program } => {
                    self.logins.push((args, env));
                    self.login_programs.push(program);
                }
                Out::Restart => self.restarts += 1,
                Out::Sleep => self.sleeps += 1,
                Out::Wake { session } => self.wakes.push(session),
                Out::Stop(stop) => self.stops.push(stop),
                Out::TurnBegins => self.tree_acts.push("look"),
                Out::EndCommands => self.tree_acts.push("end"),
                Out::Answer { reply, said } => {
                    let _ = reply.send(said);
                }
            }
        }
    }

    /// Waits for the snapshot of the project that the engine waits for, and hears its wake (`Ev::Kept`) at the time it is, as the loop of the program
    /// does. False where the engine waits for none, or the snapshot is not made in time (a test that holds it says so by what it reads after).
    pub(super) fn heard_kept(&mut self) -> bool {
        if !self.engine.keep_waits_for(Duration::from_secs(30)) {
            return false;
        }
        let outs = self.engine.on(Ev::Kept, self.now);
        self.absorb(outs);
        true
    }

    /// The snapshots that the engine waits for are waited for, one after the other, and their wakes heard.
    pub(super) fn settle(&mut self) {
        while self.heard_kept() {}
    }

    pub(super) fn later(&mut self, by: Duration) {
        self.now += by;
    }

    pub(super) fn hears(&mut self, value: Value) {
        let message = parse(&value.to_string()).expect("a message");
        self.ev(Ev::Agent(message));
    }

    pub(super) fn update(&mut self, update: Value) {
        self.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}));
    }

    pub(super) fn types(&mut self, bytes: &[u8]) {
        for key in Decoder::default().feed(bytes) {
            self.ev(Ev::Key(key));
        }
    }

    pub(super) fn sent_methods(&self) -> Vec<String> {
        self.sent
            .iter()
            .map(|value| text(value, "method").unwrap_or("(answer)").to_string())
            .collect()
    }

    /// Up to the point where it can be asked something.
    pub(super) fn up(&mut self) {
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
    pub(super) fn plain(&self) -> String {
        strip(&self.screen)
    }

    /// Whether nothing waits for the user.
    pub(super) fn asks_is_empty(&self) -> bool {
        self.engine.asks.is_empty()
    }
}

/// Text without what colours and moves it.
pub(super) fn strip(text: &str) -> String {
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

pub(super) fn call(id: &str, title: &str, kind: &str, status: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": status})
}

pub(super) fn said(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

pub(super) fn permission_request(id: u64, call: &str, options: &[(&str, &str, &str)]) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": call},
        "options": options.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }})
}

pub(super) const ALLOW_OR_NOT: [(&str, &str, &str); 3] = [
    ("once", "Allow once", "allow_once"),
    ("always", "Always allow", "allow_always"),
    ("no", "Reject", "reject_once"),
];
pub(super) fn cursor_asks(id: u64, questions: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "cursor/ask_question", "params": {
        "toolCallId": "q1", "title": "Need input", "questions": questions,
    }})
}

pub(super) fn two_questions() -> Value {
    json!([
        {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
        {"id": "tests", "prompt": "Run the tests?", "allowMultiple": true,
         "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
    ])
}

/// The screen as it is left: what was erased is not on it.
pub(super) fn strip_after_erase(screen: &str) -> String {
    match screen.rfind("\x1b[J") {
        Some(at) => strip(&screen[at..]),
        None => strip(screen),
    }
}
// ---- signing in at a terminal

/// What `initialize` says of an agent whose way to sign in is to run its own program, as pi's is, and of one it does itself.
pub(super) fn pi_hello(id: u64) -> Value {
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
pub(super) fn wants_signing_in(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}})
}

/// The id of the last thing that was sent: what its answer is told by.
pub(super) fn last_id(talk: &Talk) -> u64 {
    talk.sent.last().unwrap()["id"].as_u64().unwrap()
}

pub(super) const BY_HAND: &str = "sign in with --auth: pi_terminal_login (Launch pi in the terminal), key (API key); or by hand: `PI_X=1 /opt/fake/agent --acp --terminal-login`";

// ---- what can be changed in the session

impl Talk {
    /// Up to the point where it can be asked something, with what the agent says of its session.
    pub(super) fn up_saying(&mut self, session: Value) {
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

pub(super) fn omps_options() -> Value {
    json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
         "options": [{"value": "default", "name": "Default", "description": "Standard"},
                     {"value": "plan", "name": "Plan", "description": "Read-only planning"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m1",
         "options": [{"group": "g", "name": "Group", "options": [{"value": "m1", "name": "Model One"}, {"value": "m2", "name": "Model Two"}]}]},
        {"id": "verbose", "name": "Verbose", "type": "boolean", "currentValue": true},
    ]})
}

pub(super) fn settings_told(told: &[chat::Event]) -> Vec<chat::Setting> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("settings in {told:?}"))
}

pub(super) fn commands_told(told: &[chat::Event]) -> Option<Vec<chat::Command>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Commands { items } => Some(items.clone()),
        _ => None,
    })
}
// ---- what a window is told

pub(super) fn chatty() -> Options {
    Options { chat: true, ..options(true) }
}

/// A Thread of a chatty agent that has been told to go and has answered.
pub(super) fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// A Thread of omp that has started a session and been told its model.
pub(super) fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.heard();
    talk
}

/// How each turn that the Thread was told about ended, and the words that went with it.
pub(super) fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

/// The notes that the Thread was told, with whether each is a bad one.
pub(super) fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

/// How many times the agent was sent `session/cancel`.
pub(super) fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

/// The id of the last `session/prompt` that was sent.
pub(super) fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent")
}

/// The key of a chat pane, as a server makes one: the frames that the tests measure are written with it, as `cursio acp` writes
/// them in a pane, and the key is part of what a window takes.
pub(super) fn key() -> chat::Token {
    chat::Token::parse("00112233445566778899aabbccddeeff").expect("a key")
}

impl Talk {
    /// What a window says, as it reaches the program.
    pub(super) fn says(&mut self, input: chat::Input) {
        let json = serde_json::to_string(&input).expect("JSON");
        self.ev(Ev::Key(Key::Chat(json)));
    }

    /// What it was told since it last looked.
    pub(super) fn heard(&mut self) -> Vec<chat::Event> {
        std::mem::take(&mut self.chat)
    }
}

pub(super) fn ask_of(told: &[chat::Event]) -> (u64, chat::AskKind, String, Vec<String>) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { id, what, title, offers, .. } => Some((*id, *what, title.clone(), offers.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

/// The words of each prompt that went to the agent, in the order they went.
pub(super) fn prompts_sent(talk: &Talk) -> Vec<String> {
    talk.sent
        .iter()
        .filter(|value| value["method"] == "session/prompt")
        .map(|value| value["params"]["prompt"][0]["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

// ---- going back to a session, and files that go along

/// An agent that has said what it can do, and is asked for nothing yet.
pub(super) fn up_with(talk: &mut Talk, capabilities: Value) {
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": capabilities,
        "authMethods": [],
    }}));
}

/// What an agent tells of a session it was asked to load.
pub(super) fn in_session(talk: &mut Talk, session: &str, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
}

pub(super) fn user_said(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
}
/// The titles that a screen was told, one after another (`ESC ] 2 ; title BEL` is how a program names its terminal).
pub(super) fn titles_of(screen: &str) -> Vec<String> {
    screen.split("\x1b]2;").skip(1).filter_map(|rest| rest.split_once('\x07').map(|(title, _)| title.to_string())).collect()
}

pub(super) fn titled(title: Value) -> Value {
    json!({"sessionUpdate": "session_info_update", "title": title})
}


// ---- Cursio's tools, for the agent of a chat

/// The tool server that a chat is given, as the tests have it: a program, and the pane it is in.
pub(super) fn cursio_server(args: &[&str]) -> McpServerSpec {
    McpServerSpec {
        name: "cursio".into(),
        command: "/opt/cursio/cursio".into(),
        args: args.iter().map(|word| word.to_string()).collect(),
        env: vec![("CURSIO_PANE".into(), "7".into())],
    }
}

pub(super) fn with_tools(options: Options) -> Options {
    Options { mcp_servers: vec![cursio_server(&["mcp", "--read-only"])], ..options }
}

/// What an agent that takes no tools answers to the request that begins its session (pi-acp does).
pub(super) fn refuses_servers(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "Invalid params",
        "data": {"details": "mcpServers: this agent does not take tool servers"}}})
}

// ---- omp: what its ACP server says of a session, and what a person can change and see in the chat
//
// Written from the source of omp's ACP server (acp-agent.ts of omp 18.6.1: `#buildConfigOptions`, `newSession`, `loadSession`,
// `setSessionConfigOption`) and of its event mapper (acp-event-mapper.ts: the `todo` tool's result and the flat plan), not recorded.

/// What omp's ACP server answers to `session/new`, `session/load` and `session/resume`: the options (the mode, the model as `provider/id`
/// with the same words as its description, the thinking levels that the model has after Off and Auto) and the older `modes` too.
pub(super) fn omp_session(model: &str, thinking: &str, levels: &[&str], mode: &str) -> Value {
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

pub(super) fn omp_capabilities() -> Value {
    json!({
        "loadSession": true,
        "mcpCapabilities": {"http": true, "sse": true},
        "promptCapabilities": {"embeddedContext": true, "image": true},
        "sessionCapabilities": {"list": {}, "fork": {}, "resume": {}, "close": {}},
    })
}

/// The picked value of the setting with this id, in what was told (which has the settings in it).
pub(super) fn picked(told: &[chat::Event], id: &str) -> String {
    settings_told(told).into_iter().find(|setting| setting.id == id).map(|setting| setting.current).unwrap_or_default()
}

/// What a window that came now would be told the settings are: the agent says nothing again of what did not change, so what was told
/// last is asked for by being told everything again.
pub(super) fn settings_now(talk: &mut Talk) -> Vec<chat::Setting> {
    talk.heard();
    talk.says(chat::Input::Resend);
    settings_told(&talk.heard())
}

pub(super) fn picked_now(talk: &mut Talk, id: &str) -> String {
    settings_now(talk).into_iter().find(|setting| setting.id == id).map(|setting| setting.current).unwrap_or_default()
}
