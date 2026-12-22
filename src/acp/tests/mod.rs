pub(super) use super::*;
pub(super) use crate::menu;

mod asks;
mod form_many_default;
mod form_many_least;
mod form_pages;
mod ask_paths;
// Every ask as each agent words it, driven for the cells (a), (b), (c), (e) and (f) of the audit `night_ask_cards_all_agents`.
mod ask_cells;
mod auth;
// Google's refusal of a personal account on Gemini CLI, which comes under the code of a want of sign-in: the Thread ends once with Google's words and asks nobody to sign in again.
mod account_refused;
// The twelve ways that an agent fails, one table for each agent, and what the Thread tells of each.
mod twelve_failures;
// A program that a signal ends is told to the engine with the code that a shell shows for it.
#[cfg(unix)] mod signal_end;
mod cursor_pairs;
mod cursor_unified_sign_in;
mod cursor_unified_helper;
mod cursor_unified_background_helper;
mod cursor_unified_wake;
mod own_turn_stops;
mod background_exits;
// What a helper of the unified Cursor Agent says and thinks is rows of its card, by the call that its brief names.
mod helper_words_cursor;
mod cursor_unified_context;
mod cursor_unified_asks;
mod start_without_unknown_flag;
mod dead_ends;
mod hostile;
// A line of JavaScript's JSON that holds half of a letter in a string is read, with the replacement character in the place of the half.
mod lone_halves;
mod device_rows;
mod dialects;
mod windows_exit_codes;
// A folder that this program may not look into is said at the start (b5975).
#[cfg(unix)] mod closed_folder;
// An error that an agent answers with no id (JSON-RPC 2.0, a line it could not read) names none of the Thread's requests: the one start or opening that waits is ended by it, and a turn is not.
mod null_id;
mod options;
mod models_odd_turn;
mod models_cut_told;
mod omp_host_tools;
mod plans;
pub(crate) mod sessions;
mod steering;
mod stop_leaves_command;
mod tool_pictures;
mod tool_titles;
mod tools;
mod picture_alone;
mod inline_pictures;
// One large picture goes as a smaller copy of itself, in the request only, so that it cannot fail the whole turn.
mod picture_sent_smaller;
mod annotations;
// The passages of the Thread that the person picked and wrote something about go to the agent as ONE block of words after their own.
mod cited_prompt;
// A session that an agent tells again puts the chips back where the block of passages stands, for a block that this computer sent and for no other text.
mod replay_citations;
// Two passages and two pictures in the words of one message: each picture stays with its paragraph through an edit, paragraphs that change places, a combination and the way back to the field, and the passages stay ONE block.
#[cfg(unix)] mod cited_pictures;
mod send_now_compact;
mod folder_removed;
// The folders that a Project keeps beside its own, given to a Thread by the ids on its line and told back by what the engine did (`project_folders`).
mod project_folders;
mod steer_files;
mod mcp_library;
// A Library server goes to the agent by the whole path of its program.
mod mcp_library_paths;
mod turns;
// A Thread's turn under thousands of seeded random sequences of what a person and an agent do, in orders that nobody planned, with a stand-in agent of each way of taking a message into a turn.
mod turn_sequences;
// A Stop that is pressed while a message is on its way into the turn: it is not sent after the Stop.
mod steer_after_stop;
mod perf_thread;
mod model_start;
mod profile_start;
// A level of effort that only the model being changed to offers is asked after that model's answer, at the start and on a wake.
mod effort_after_model;
// The same start against the shape of Droid's recorded session, with an old word that comes late.
mod droid_effort_start;
mod loaded_history;
mod swap_session;
mod omp_switch;
mod omp_resume_new;
mod model_facts;
mod omp_config_files;
mod omp_config_shapes;
mod omp_retry_line;
mod omp_config_backup;
mod start_prompt;
mod start_studies;
mod launcher_start;
mod log_line_cut;
mod currency_cut;
mod goal_end;
mod failed_start_screen;
mod still_starting;
mod hostile_bounds;
mod goal_dropped;
// How often the program ticks the engine: quickly while it counts something, once for each beat while the Thread waits for its person.
mod tick_rate;
#[cfg(unix)] mod keys_wait;
mod held_wakes_dropped;
mod omp_windows;
mod roster_thousands;
mod account_restart;
// The same restarts of a program that runs, on Windows, where the stand-in is a copy of the test program (the shell one of the Unix tests cannot run there).
#[cfg(windows)] mod account_restart_windows;
mod start_stages;
// The budget of each stage of a start (the stand-in's own delay and the half of it that the engine may add), and `Stop waiting` on the line of a start that goes on.
mod start_budget;
mod stop_waiting;
mod slow_start;
mod bidi_words;
// A fork that the agent refuses or answers with no session: nothing is begun in its place without a brief, and no message of Cursio's own is said.
mod fork_refusal;
mod side;
// A side with no fork: the session of a review by another agent.
mod side_fresh;
// A side of Devin: its recorded session start, the option `mode` and the older `modes` together.
mod side_devin;
// A side of Droid: its real session start, the option `autonomy_level` and the older `modes` together, and `spec` as the mode that reads.
mod side_droid;
// A side of the unified Cursor Agent: its recorded session start, which has the older `modes` and no option `mode`.
mod side_cursor_unified;
mod side_answer_contradicts;
mod retry_turns;
mod asleep;
mod asleep_opencode;
mod checkpoints_by_folder;
mod tools_door;
mod tool_ask;
mod tool_lists;
mod unknown_tool_notes;
mod command_tail;
mod command_tail_bounds;
mod unread_asks;
mod tool_hold;
mod tool_cancel;
mod dsh_tool_titles;
// The answer of dsh's read tool is shown as the lines of the file, without its tags, the numbers of its lines and the note of its end.
mod dsh_read;
mod interactions;
mod interactions_sweep;
mod quiet_start;
// The scope of one window: the session is begun with Cursio's server of one window and no other server.
mod attended_scope;
// The waits that have a clock and a way out: an agent that says nothing, one that dies or says garbage, and a Stop that the agent does not answer (`engine/waits.rs`).
mod waits_way_out;
mod extra_dirs;
// A helper that a helper starts, in the older form of the helper frames: it nests under the session it was announced on.
mod nested_helpers;
// A folder that is added for a Thread of omp reaches omp as its own flag, on the line that starts it.
mod omp_folders;
// The paragraph that tells an agent where it runs, as the system prompt of its session (b1544).
mod system_paragraph;
mod self_compaction;
// The adapter's own compaction of an idle Claude Code session (build224, A4).
mod adapter_idle_compaction;
mod goal_stop;
mod assignments;
mod command_description;
mod command_purpose;
mod agent_pipes;
mod own_log;
mod allowed_edit_diff;
mod failures_told;
mod cache_numbers;
mod told_once_kept;
mod client_terminal;
mod client_terminal_oem;
mod secret_asks;
mod tray;
mod traffic_log;
mod adapter_env;
// A start that ends because its adapter could not be put on the computer (`adapters::Ready::Stopped`): the events it tells.
mod adapter_stopped;
mod forced_level_respected;
// A held adapter and the Thread that takes it (build226); it is held on a Unix socket.
#[cfg(unix)]
mod warm;
// A real stand-in run through a real engine, and the three ways a held adapter fails (build226).
#[cfg(unix)]
mod drive;
#[cfg(unix)]
mod warm_fails;
// The first start of an adapter that `npx` fetches is a wait that the Thread says (build226); one test runs a stand-in process.
#[cfg(unix)]
mod npx_first_start;
// What the card of a first start says when the adapter's package has to be fetched, and the Stop that is heard while it is (`pack_adapter_first_start_offline_1203`); stand-in processes.
#[cfg(unix)] mod npx_fetch_card;
// A computer that is connected to a second time: its adapter is in place, so the window is told nothing to wait for and npm is asked for nothing; stand-in programs.
#[cfg(unix)] mod computer_second_connect;
// What an agent is told of the comments put on lines of a change: ONE text block of the very words, after the person's own (b2077).
mod review_notes;
// Antigravity's `agy acp` through the engine from the frames that a stand-in of it sends: its sign-in, its four modes, a plan, a command that asks, a Stop and a failed turn (`antigravity.rs`).
mod antigravity;
// The plan that Antigravity's `plan` mode writes as a file: no row for the file, the plan as words, and a card with one button, `Proceed` (`antigravity_plan.rs`).
mod antigravity_plan;
// The refusal of a service that Antigravity says as its whole answer and ends the turn well with: the card reads it, the turn fails, and the window words its cause (`antigravity_failure_answer.rs`).
mod antigravity_failure_answer;
// The command that a real Antigravity asks about stands under the question (it names the argument `CommandLine`), as the command of every other agent's ask does (`antigravity_command_ask.rs`).
mod antigravity_command_ask;
// The command that a real Devin asks about is under the question once, though the agent gives it twice (in its input and as the preview in the content of the call) (`devin_command_once.rs`).
mod devin_command_once;
// What a Thread begun with `--client-terminal` does with the commands that Devin CLI asks it to run, and how it reads Devin's handshake (the card of Devin).
mod devin_terminals;
// A signed-out Devin of 2026-11-21 refused `session/new` with the code -32000 and `Authentication failed:`: the Thread asks to sign in, or ends in one line when nobody is there to ask. (The Devin of 2026-12-08 answers `session/new` and refuses the first message: `real_signed_out`.)
mod devin_signed_out;
// The signed-out first message of twelve real programs, frame by frame from `real_signed_out/` (2026-12-08 to 2026-12-11): the card that asks to sign in, with its ways and the agent's own words, for the seven that refuse `session/new`; a Thread that opens ready and a first message that ends as not signed in, for Devin, Claude's adapter and omp; and, for OpenCode, the refusal of its provider with the agent's own sentence.
mod real_signed_out;
// Devin's `/logout` run in a Thread (a real run of 2026-12-12): the agent says it stopped with the cause `shutdown` and that it logged out, and the Thread says that it is signed out and how to sign in again.
mod devin_logout;
// The bad days that no real run has recorded (a sign-in or a usage cap said in the middle of a turn, a model that is gone, a helper that is not there), said by a stand-in with the frames of the recordings and of the providers' tables: the turn ends once, as the cause it is, and is not sent again.
mod bad_day_wires;
// What the Thread tells of the days that a Hermes Agent's provider refused a turn (a model gone, a key refused, a cap reached): the cause that the agent says before its closing sentence, read as any provider's words are.
mod hermes_failed_days;
// The twelve ways an agent fails, held against what a Thread tells and offers of each, as one printed table for each of omp, OpenCode, dsh, pi, Droid, Hermes Agent and Antigravity.
mod twelve_failures_kit;
mod twelve_failures_seven;
// A read in the shape that the real Devin made over ACP (a `tool_call` of kind `read` titled `Read file`, three updates, no ask): the card needs no way to read its results, and says the row from the file the call named (b5377).
mod devin_read_turn;
// How many Threads may work at once: a turn past the limit waits for room, in its Thread's own queue, and begins when a Thread stops.
mod room;
// A Thread that is started with its first message holds its place from the moment its program begins, through a start that fails, a Stop, a turn sent again, a late agent, an input that ends and a program that is gone.
mod launch_place;
// How long a Thread waits for the session that it asks for, and the card that says its first start is longer (Hermes Agent: b2793).
mod first_session_wait;
// What a start that gave no session offers under its words: not a line of the agent's own log of what it was doing, and our own sentence where that was all it printed.
mod start_chatter;
mod ask_second_answer;
mod ask_same_words;
mod ask_stale_step;
// The sign-in card as the rail's card reads it off the pane's screen: its question is its own words, never the shell's echo of the line that started the agent.
mod sign_in_screen;
// Devin takes the tool servers of a new session and starts none of them, only those of its own list: a Thread of it is sent none, is not told that Cursio's tools are there, and says so in its footer (b5379).
mod devin_tools_door;
mod droid_tools_round_trip;
// How long an agent is given to answer `initialize` on a computer that is busy: the usual 30 s times the factor that the options carry.
mod start_load;
// A command that Droid, Hermes Agent, Grok, Gemini CLI or Devin put in the background goes on after its call, its turn and a Stop: the Thread keeps it as a row of the session until its end is said, or the program's.
mod background_commands;
// What each agent offers about its settings, held against what a Thread of it lets a person set (the recordings of all thirteen, read as the card of each agent reads them).
mod settings_parity;
// A starter whose first session comes late (Hermes Agent), and a past Thread whose replay is slow to begin: what the Thread tells and what the agent is sent, in order.
mod slow_load;
mod slow_starter;
// A window that comes to a Thread whose adapter is alive is told it from memory and asks the agent nothing.
mod alive_thread;
// What a Thread whose agent was let go of says to the agent when it is back: a message that is sent after a Stop and the report of a helper go once, and nothing stays drawn as waiting.
mod wake_delivery;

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

// ---- the checkpoints of a turn

/// A git project in a folder of its own that is taken away when the test is done, for a chat to work in. None where there is no git.
struct Repo {
    dir: PathBuf,
    /// The turn of this test among the ones that keep real snapshots, for as long as it has its project (see `Repo::new`).
    #[cfg(windows)]
    _alone: std::sync::MutexGuard<'static, ()>,
}

impl Repo {
    fn new(name: &str) -> Option<Repo> {
        static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let git = crate::disk::git()?;
        // The tests that keep real snapshots wait for them by the wall clock (the end of a turn is given `END_WITHIN`, the harness waits 30 seconds), and a
        // snapshot is about ten starts of git. On Windows a start of git is a quarter of a second when it is alone, and a dozen that start together take most of
        // a second each, so the tests of a batch that run at once make one another late, and the one that waits ten seconds for ten starts gives up while it
        // is green alone. They take turns here, so that each is as slow as it is alone; where git starts in a few milliseconds there is no queue to make.
        #[cfg(windows)]
        let alone = {
            static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
            TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-acp-keep-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = crate::os_fs::canonical(&dir).unwrap();
        // The commit has an identity and no signing of its own: a person's global settings may sign every commit with a key that is not there (b988).
        let commit = ["-c", "user.name=T", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "first"];
        for args in [&["init", "-q"][..], &["add", "-A"], &commit] {
            let done = std::process::Command::new(&git).args(args).current_dir(&dir).output().unwrap();
            assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
        }
        Some(Repo {
            dir,
            #[cfg(windows)]
            _alone: alone,
        })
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
pub(super) fn prompt_ends(talk: &mut Talk) {
    let id = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("a prompt was sent")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

pub(super) fn checkpoints_on() -> Option<fn(&Path) -> Option<crate::checkpoint::Limits>> {
    Some(|_| Some(crate::checkpoint::Limits::default()))
}

#[test]
fn a_chat_that_is_asked_to_keeps_the_files_when_a_turn_begins_and_when_it_ends_and_tells_a_window_how_many_the_turn_changed() {
    let Some(project) = Repo::new("turns") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "change things".into(), files: vec![] });
    // The start is kept as the turn begins (the agent is told at once, and what it asks for a tool waits for this): it is in the project's git by now.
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
    for checkpoints in [None, Some((|_: &Path| None) as fn(&Path) -> Option<crate::checkpoint::Limits>)] {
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
fn a_chat_in_a_folder_that_cannot_keep_checkpoints_says_undo_off_once_in_the_footer_and_puts_no_note_in_the_conversation() {
    static NEXT_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cursio-acp-keep-gone-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // A folder that is not on disk cannot keep checkpoints: the engine says so once, as a word of the footer, and lets the conversation go on.
    let mut talk = Talk::new(Options { cwd: dir.clone(), checkpoints: checkpoints_on(), ..chatty() });
    talk.up();
    talk.heard();
    let mut said_off = 0;
    for turn in ["first", "second"] {
        talk.says(chat::Input::Say { text: turn.into(), files: vec![] });
        // The prompt went to the agent all the same.
        assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
        prompt_ends(&mut talk);
        let told = talk.heard();
        said_off += told
            .iter()
            .filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(quiet) } if quiet.word == "Undo off"))
            .count();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Checkpoint { .. } | chat::Event::Note { .. })), "no note, quiet or red: {told:?}");
    }
    assert_eq!(said_off, 1, "said {said_off} times");
    // A window that comes later is told the word again, once, and has no note in its conversation either.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(again.iter().filter(|event| matches!(event, chat::Event::Quiet { .. })).count(), 1, "{again:?}");
    let mut log = chat::ChatLog::default();
    for event in again {
        log.apply(event);
    }
    assert_eq!(log.quiet_of(chat::QuietKey::Undo).map(|quiet| quiet.word.as_str()), Some("Undo off"));
    assert!(log.items.iter().all(|item| !matches!(item, chat::Item::Note { .. })), "{:?}", log.describe());
}

/// The limits of a chat that are too small to keep anything until the test says otherwise (a `fn` has no state of its own to carry that).
static TOO_SMALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn small_and_then_enough(_: &Path) -> Option<crate::checkpoint::Limits> {
    let limits = crate::checkpoint::Limits::default();
    Some(if TOO_SMALL.load(std::sync::atomic::Ordering::SeqCst) { crate::checkpoint::Limits { max_files: 0, ..limits } } else { limits })
}

#[test]
fn the_word_that_undo_is_off_goes_when_a_later_turn_keeps_its_files_and_the_turn_is_said_to_be_undoable() {
    let Some(project) = Repo::new("off-then-on") else { return println!("SKIPPED: git is not here") };
    project.write("a.txt", "one\n");
    let mut talk = Talk::new(Options { cwd: project.dir.clone(), checkpoints: Some(small_and_then_enough), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "first".into(), files: vec![] });
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: Some(_) })), "the folder is too big for the limits: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "{told:?}");
    TOO_SMALL.store(false, std::sync::atomic::Ordering::SeqCst);
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    prompt_ends(&mut talk);
    let told = talk.heard();
    assert_eq!(
        told.iter().filter(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Undo, quiet: None })).count(),
        1,
        "undo works again, and the word goes: {told:?}"
    );
    assert!(told.iter().any(|event| matches!(event, chat::Event::Checkpoint { turn: 1, .. })), "{told:?}");
    // A window that comes after is told no word.
    talk.says(chat::Input::Resend);
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Quiet { .. })));
}
mod helper_quiet;
mod done_for_now;
mod omp_wire_18_13;
mod answer_files;
mod door_unreached;
mod preview;
mod answer_files_set;
mod wires_guard;
mod cassette;
mod recorded_dsh;
mod recorded_handshakes;
mod recorded_omp_rpc;
mod recorded_readme;
// What a run of an agent says of itself, told to a window as one `Said` (`vendors::session_actions`): the recorded starts, a start begun again, a refusal of a steer.
mod said;
// The same for the ten other agents of the registry: their recorded starts, the stand-ins of Cursio's two bridges, and what is known and unknown of each.
mod said_others;
mod real_options;
mod strict;
mod strict_modes;
mod strict_names;
mod strict_suite;
mod strict_wires;
mod steer_claude;
mod steer_opencode;
mod omp_note_by_name;
mod vendor_names;
mod omp_unworded_events;
mod omp_mounts;
mod failure_secrets;
mod folder_gone;
mod folder_gone_frames;
mod kept_images;
// Both of its tests start this test program again for tests that a Unix alone has (the folder of the pictures is shut by a mode), so on Windows the new run finds none.
#[cfg(unix)]
mod kept_images_order;
mod turn_end_compaction;
mod omp_steer_files;
mod echo_before_snapshot;
mod first_snapshot_wait;
mod late_start_kept;
mod omp_plan_is_no_prompt;
mod omp_message_once;
mod omp_stale_list;
mod omp_stop_steer;
mod titles;
mod omp_standin;
mod omp_home;
mod omp_resume_id;
mod omp_continue;
mod omp_resume_missing;
mod omp_bun_version;
mod omp_redirect;
mod omp_replay_failed;
mod omp_secret_input;
mod omp_live;
mod omp_surface;
mod omp_lease;
mod hostile_results;
mod omp_manual_compaction;
mod omp_stats_facts;
mod omp_live_intent;
// What the row of a command of omp's says over `--mode rpc`: the lines it printed and its code, and none of omp's notices.
mod omp_command_words;
// A command that its agent called done whose last lines are a shell's words for a command that did not run ends as failed; a code that the agent told wins over the words.
mod command_failed_by_words;
// The code that omp ran: a cell of its `eval`, and a command that it words by what it is for.
mod omp_eval_row;
// A picture that a call of omp printed, told again from the session's messages.
mod omp_picture_told_again;
// The files that an omp `edit` changed, told from its result where the call ran and where it is told again.
mod omp_edit_told;
// A call of Claude Code that its adapter has no words for, told with what it was given.
mod claude_unworded_tools;
mod omp_fork_copy;
mod instruction_files;
mod plan_body;
mod codex_waits;
mod codex_note_late;
mod plan_holds;
mod stop_marker_replay;
mod replay_context;
// The person's standing instructions, told with the first turn, are no message of the person: a replay and a title leave them out.
mod replay_note;
mod claude_helpers_visible;
mod codex_spare_row;
mod claude_rate_limit;
mod omp_fallback_events;
mod wire_gaps;
mod omp_rpc_ui;
mod omp_rpc_ui_choice;
mod omp_rpc_ui_dialogs;
mod omp_rpc_ui_unread;
// A question that omp asks by a method this build does not name is cancelled at once and said in the Thread (b3295, step 1).
mod omp_unknown_request;
// `help://` is an address of omp's as `xd://` is: a read of a page of it is a quiet row, and no file (b3296).
mod omp_help_scheme;
mod omp_rpc_ui_fallback;
mod omp_rpc_ui_side;
mod doors;
mod failure_line;
mod cursor_task_title;
mod tidy_home;
mod text_only_model;
mod plan_document;
mod plan_subagent;
mod plan_replay;
mod plan_replay_window;
mod own_log_real;
mod context_reads;
mod change_held;
// A choice that waits for its answer is not moved by what the agent says of the old value meanwhile (`engine/change_waits.rs`).
mod change_waits;
// What the Thread says of a change that the agent refused: the engine's note is by the agent's ids, and the window draws it by the names of the menu.
mod refused_change_words;
mod stop_may_run;
mod stop_dsh_jobs;
mod silent_start_note;
mod start_matrix_cells;
mod start_matrix_omp;
mod start_matrix_process;
mod start_words_run;
mod start_words_oem;
mod start_words_exit;
mod start_words_sites;
mod start_words_folder;
mod empty_turn;
mod cursor_helper_task;
mod codex_refusal_answer;
mod client_terminal_orphan;
#[cfg(unix)]
mod adapter_group;
// What an agent's commands do when its Thread is over: a command in a group of its own is ended with the agent, and a program that detached itself is not.
#[cfg(unix)]
mod agent_commands;
// What a close of a Thread with a turn at work says to an agent whose own Stop is what ends its commands (Hermes Agent), before the agent is ended.
mod close_says_stop;
// The same where a pane is a console and no signal ends it: the Stop is said by the handler of a console that is closed (Windows), and by the end of the loop on every system.
mod close_by_console;
mod omp_chip_once;
mod busy_turns;
mod failed_turn_queue;
mod gentle_end;
mod tree_snapshot;
mod tree_windows;
mod start_windows;
mod stop_ends_commands;
mod start_again;
mod first_task_sender;
mod proxy_env;
mod windows_programs;
mod omp_requires_effort;
mod session_picks_load;
mod session_rows;
mod big_diff;
mod web_search;
mod compaction_failed;
mod picture_apart;
mod content_blocks;
mod reused_call_ids;
// A bare word for a call that this turn never saw begin (the echo of a call of the turn before) draws no card.
mod echo_of_earlier_call;
mod ink;
mod fork_settings;
mod thread_corners;
mod omp_form_kinds;
mod omp_frames;
mod omp_helper_card;
mod client_rules;
mod hostile_second;
mod prompt_file;
mod first_prompt_working;
mod omp_delta;
mod omp_login;
mod omp_logout;
mod omp_navigate;
mod hostile_third;
mod hostile_third_inputs;
mod hostile_third_pipes;
// The Scribe is the window's own writer (`acp::write`), which the headless build does not have.
#[cfg(feature = "gui")]
mod hostile_third_scribe;
mod hostile_third_lists;
mod printed_returns;
mod reply_lines_one_rule;
mod streamed_bar_whole;
mod slash_reply;
mod stop_cancel_first;
mod stop_error_answer;
mod hostile_wire_parts;
mod hostile_fourth;
mod hostile_fifth;
mod air;
mod air_later;
mod reasoning_efforts;
mod prompt_suggestions_update;
// A question that the agent does not wait for is released with the turn that asked it, and holds no place against the asks that wait (b2831).
mod air_later_turn;
// A form of more fields than a person is asked in one card is cut there, with a line that says so (b2831).
mod form_fields;
// The calls that the file of a helper holds are cut at a bound, with a line that says so (b2831).
mod omp_helper_calls;
// A tool server of omp's session that does not start is told once, in one quiet line of the Thread's own words (b2948).
mod omp_tool_server;#[cfg(windows)]
mod odd_picture_tests;
// OpenCode's models are asked for by their ids, and its refusal of any other word is a failure of the model and not an answer (b2375).
mod opencode_model_ids;
mod codex_helper_card;
mod codex_helper_model;
// A picture at a path with parentheses in it is taken in with its words (b2468).
mod paren_picture_tests;
// The first message of a turn goes to the agent at once, and only its first ask for a tool waits for the snapshot of the turn's start (b2160).
mod first_prompt_goes;
// What a person typed is what the agent is sent, byte for byte, in the first message of a Thread and in every one after it.
mod prompt_exact;
// What a Thread does with the async tasks that the two bridges report once the card names `asyncTasks`: a roster row that goes on with the turn over, no second card (b2482).
mod async_tasks;
// A helper of Claude Code that goes on in the background after the turn's answer: the prompt is answered at the result, the helper's rows are rows, and the model's follow-up is a turn of its own.
mod claude_background_helpers;
// The turn that the adapter begins by itself says that it is open with a task of the kind `turn`: a model that thinks for long is not done, and the cycle that was ended is over a quiet after.
mod claude_own_turn_row;
mod claude_helper_hand_over;
// The Stop of a background task in the tray: the agent's own request, only where the frame of the task said it takes one, and what the agent says when it does not (b4762).
mod async_task_stop;
// The file that a background task prints to, a task with no name and a task with no id of its own (the tray's Log and its words for what the agent did not say).
mod async_tasks_unnamed;
// omp's running background commands as rows of the tray, with the Stop that is omp's own `/jobs kill`: what the engine makes of the bridge's update.
mod omp_jobs;
// What the transcript copies each time that an agent tells of a call again: a telling that says what is held is not copied for each telling (b2714).
mod tool_update_copies;
// OpenCode's models are asked for by their ids, and its refusal of any other word is a failure of the model and not an answer (b2375).
// A picture at a path with parentheses in it is taken in with its words (b2468).
mod places_bound;
mod held_by_dsh;
// The adapter's group is held by a job on Windows, so a `cursio acp` that is killed outright leaves nothing of its agent (b2484; `adapter_group` is the same on a Unix).
#[cfg(windows)]
mod adapter_job;
// A warm adapter on Windows: held on the loopback socket and taken through its key file, started with no console window, gone with its holder however that ends, and the key file of a killed holder not trusted.
#[cfg(windows)] mod warm_windows;
// Gemini CLI against the engine, one line at a time (the card's own line and what the two ACP pages and the handshake of 0.68.0 say).
// Gemini CLI and Grok against the engine, one line at a time (the card's own line and what the pages and the answers to `initialize` of 0.68.0 and 1.0.89 say).
mod dialect_helpers;
mod gemini_dialect;
// The address that an attached file goes in: Gemini CLI opens it as a path as it is, every other agent is given an address.
mod gemini_links;
// The same address for the names that are hard (a space, letters beyond ASCII, an `@`, the marks of a pattern), for two files of one name, and for a message that is combined or sent again; a path of Windows that no address tells goes in words.
mod gemini_links_names;
// The address of an attached file for every other agent, as an ordinary reader of addresses reads it: a path that no address tells as it is (a volume that has no letter, a name that only the long prefix keeps) goes in words, and never as a computer that is not there or as another file.
mod escaped_addresses;
mod escaped_links;
// Gemini CLI 0.68.0 against the engine with the lines that the real program said: its handshake, two turns and its ask; and the list of sessions that it does not give.
mod gemini_real_list;
mod gemini_real_wires;
// The ask of a real Gemini CLI to be let call Cursio's question tool, with the lines that it said on 2026-12-06: let go once, and the one card is the question.
mod gemini_real_leave;
mod grok_dialect;
// What a real Grok Build 1.0.89 answered to `initialize`, `session/new` and `session/list`, and the turn of a read, typed from the scrubbed records (no tap wire of it is kept).
pub(in crate::acp) mod grok_real_wire;
// A real process in the place of Gemini CLI and of Grok, run through a real engine.
#[cfg(unix)]
mod gemini_grok_standins;
// The first message of a helper stands in its window at once, as the row of a message that waits, and the turn that says it is that row (b1798).
mod first_prompt_waits;
// What the holder of a warm adapter makes of a read of what the Thread says: a read that ran out of time is no end, a read that failed is (b2797).
#[cfg(unix)]
mod warm_look;
// What the process of Droid is given besides what it inherits: the two variables that keep it from updating itself in a Thread, and nothing of the person's own overwritten.
mod droid_env;
// What the process of Claude Code's adapter is given besides what it inherits: tool search turned on, and nothing of the person's own overwritten.
mod claude_launch_env;
mod fence;
// The character set of what an agent runs: named where the app was opened from the Dock and has no locale, left alone where the person's environment names one.
mod locale_env;
// The program of an agent of one's own in a folder with a space in its name is one argument of the process that starts it, which no shell reads.
mod program_with_space;
// What the one real fact of Droid (its answer to `initialize`) makes of a Thread: its name, its fork and pictures, the two ways to sign in, an ask and a Stop.
mod droid_dialect;
// Hermes Agent as its card and a stand-in of its handshake say it is: greeted, a read, a change asked about, a stop, a fork and its terminal sign-in.
mod hermes_wire;
// A Hermes Agent that was never set up refuses `session/new` as a fault of its own beside its one terminal way: the Thread asks to set it up, and the same words anywhere else are a failure like any other.
mod hermes_never_set_up;
// The Thread that the switch from a Hermes screen opens asks for the WHOLE id of the session that the screen's hook told, never the eight characters of its banner.
mod hermes_screen_session;
// A Hermes Agent that says on its error output that it is syncing its dependencies before it answers is counted to the Thread, a second at a time, as the first install of an adapter is.
mod hermes_preparing;
// How long a Thread waits for `initialize`: 30 s, and what a card that says its start is long is given (b3472: the launcher of Hermes Agent syncs a new data root first).
mod first_start_wait;
// A first start of dsh or Hermes Agent that takes minutes: waited for to a quarter of an hour while the agent shows a sign of life, told by what is true of it when it ends, and the question about the protocol kept for an agent that has no long start.
mod slow_first_start;
mod dsh_no_key;
// A picture attached in a Thread of dsh (its real start says it takes none): not sent, and the person is told in one line.
mod dsh_no_pictures;
// A file that is no program is told in the words of Cursio and not by a window of the system, for a program that began as `main` does (b2823).
mod start_error_mode;
// The agent's own machinery, told apart from what its commands left: the engine keeps what began outside every command and tells it as its own (b2648).
mod tray_own;
// OpenCode's manager of terminals is the agent's own machinery and no leaving of a command, though it began in a command's call (`own_programs`).
mod tray_opencode_pty;
// The person's own instructions, one text of Settings that every agent is told: in the system prompt where the agent takes it, as a note at the first turn where it does not (b2751).
mod custom_instructions;
// Cursio's tool that asks the person for a secret at the Thread's door: the values go to the project's dotenv file and to nothing else, in no event, row, log or file of the run (b2752).
mod secret_request;
// The sentence of the paragraph about the visuals that a reply may draw, said only while the switch is on.
mod system_paragraph_visuals;
// The sentence about the window that the person may lend, which only the agents that window control is offered to are told, by the field or by the note of the first turn.
mod system_paragraph_window;
// The chip `Transcript` of a finished helper of Claude Code reads what the helper said from the file that Claude Code keeps of it (b2854).
mod claude_helper_record;
// A choice of many that omp 19.0.0 asks as a list of ticks (a `select` that is asked again after every pick) is one card, and the bridge makes its picks; tested against the recorded wire.
mod omp_multi_select_tests;
// Where a Thread of a test keeps the messages that wait in its queue for a crash: in a folder of its own, so that a Thread that goes back to a session is not given the words of another test.
mod queue_in_its_own_folder;
// The messages that wait are kept for the session, as one list: two Threads that go back to it are given the same, with the files of each, and what the person emptied is not given again.
mod queue_shared_session;
// A message said again while one in the same words was taken into the turn is a message of its own, in the window and in the Thread that a window that comes later is told; a steer that comes back says so by its own event.
mod steered_twins;
// The same list for the folders of a Windows laptop (a drive, a case, spaces, Cyrillic letters): a folder is the one it was said in by its spelling, and a spelling that is another is given nothing and loses nothing.
mod windows_targets;
// omp 19.1.0 asks its `ask` tool as one `form` request with a page of HTML: the form read, the card, the answer and the bridge (b3661).
mod omp_form_tests;
// A field of that form that its page does not require is skipped by Skip and by Escape, and only a Stop or a field that is required lets the form go (b3681).
mod omp_form_skip;
// The pattern of a line of text of that form, said when it is too long to be said whole, is cut between letters and never inside one.
mod omp_form_pattern_cut;
// Where `Sign in` of a Thread goes when the agent's page ends in a code: the card's own line at the terminal of the pane, and the way out of the agent's own attempt; the way back after it.
mod sign_in_route;
// A Claude Thread whose agent asked to be woken later (`ScheduleWakeup`, `CronCreate`) is not let go of while the wakeup is to come.
mod wakeups;
// The title that a tool of a server is told with when the adapter of Claude Code words it as its two names, and the titles with a colon that stay plain (b2981).
mod mcp_title_names;
// The recorded wire of a Gemini CLI session told again with a command that was stopped in it: three typed messages come back as three, and the placeholder of the command's answer is no message (b3468).
mod gemini_replay_wire;
// omp's protocol 2 (a frame over 1 MiB comes as pieces that the bridge puts together) and the history of a long session in pages: a session that protocol 1 could not replay is replayed (b1524).
mod omp_protocol_two;
// A change that comes with an exact patch of its file (AIR `diffPatch`) says where in the file it is, and the lines between its hunks are counted (b2200).
mod diff_patch;
// What Claude Code tells of its allowance is also kept in the folder of the account the Thread runs on, where the list of accounts reads the windows of an account (b2756, the Accounts page).
mod account_limits;
// The replay of a dsh session is held to the size that every other reader of a dsh log is held to.
mod dsh_replay_size;
// A to-do with no words does not take the list of the others with it, and the time of a subagent that rounds up to sixty seconds is a minute.
mod todo_list_and_minute;
// `Send now` that stops the turn (`Input::SendNowStopping`, the choice `interrupt` of `queue_send_now`): no agent is steered by it, every agent is asked to stop.
mod send_now_stopping;
// One account for a project: the agent that starts in a project that has an account of its own runs on it, and one that starts elsewhere on the one in use.
mod account_project;
// A choice of several that is sent with nothing ticked is answered with the empty list and not skipped: a question in Cursor's words and a form.
mod empty_ticks;
// What a Thread that a Sessions row's Fork starts makes of the two answers that Hermes Agent's `session/fork` can give: a session that it made, and an empty id (with and without words to begin a new session with).
mod hermes_fork;
// Side questions of omp over its RPC (`btw`, `btw_cancel`, `get_btw_history` and the frames `btw_record` and `btw_delta`): what the bridge sends, what the engine tells the window, and the whole way with a stand-in omp (b2395).
mod omp_btw;
// Two copies of omp that are programs, one from before side questions and one with them, for `omp_btw`: what a Thread is told by the one that the PATH finds first, over a real pipe.
#[cfg(unix)] mod omp_btw_programs;
// What a tool of a server that answers with JSON on one line shows: the text set out over lines, and a text that is not JSON left as it was said (b1695).
mod server_json;
// The turn that Codex's `turn/steer` names is the one that this session last gave: an update of another session, or of a sub-agent of this one, does not change it.
mod own_turn_id;
// The answers kept for held questions of `ask_user_question` are each kept three minutes from when they were given: the older one is dropped and said, and the newer one stays for the agent.
mod kept_answers_expire;
// A session whose first message has the note many times over is titled by the words after the last one, with no frame of the stack for each note.
mod title_repeated_notes;
// OpenCode asks with Cursio's own question tool at the address its card gives it (its own tool is switched off for `opencode acp`): what it is given, the card a call makes, and what an OpenCode that takes no address is given (b4733).
mod opencode_asks;
// omp's word on whether its session is settled: the bridge holds the answer of a yielded end for `prompt_result` and tells the engine the flag ahead of it, the engine tells a Done with something that could wake the session as done for now and tells the Done again when omp says it is quiet (b4798).
mod omp_settle;
// A move of the queue names the words of the message that moves: the program finds it by them where the queue moved on the way, and swaps nothing where it is not waiting (b4841).
mod queue_move_words;
// Where the Thread of Claude Code runs the person's own `claude` that Cursio found, each request that begins a session asks for the MCP servers and the settings as flags, and nothing else is told this.
mod claude_delivery;
// While the switch `Thinking summaries` is on, each request that begins a session of Claude Code asks for a summary of each thought, beside the keys above, and no other agent is asked.
mod thinking_summaries;
// A Thread forked at one message of the agent (`--fork-point`): the fork request names the message in the words of the AIR bridges, the fork is not replayed, and a message that the bridge cannot place ends the Thread in words.
mod fork_point;
// The mandate that a superagent gave a dsh worker is the first words of its Thread, said as one quiet note and not as a message of the person's (b3851).
mod mandate_note;
// The helpers of OpenCode 2: the call that starts one says its agent and what it was sent to do, its steps sit under that call, and its own words are not the agent's.
mod opencode_helpers;
// The helper that OpenCode 2 launches and says no end of: its call stays at work, the roster keeps it through the turn that launched it and the next, and the turns, a Stop and a replay close it as stopped.
mod opencode_held_helpers;
// The helpers that dsh's ACP profile launches and says no more of than three answers (the call `subagent`, `list_agents`, `wait_agent`): the call stays at work, the roster has the helper running apart, a list or a wait ends it, and the turns close what no answer ended.
mod dsh_helpers_held;
// The helper that Droid's `Task` call starts and that runs on after the turn (the call is answered `Running in background` and ends later with the helper's report): the roster has it running apart, the parent is done for now and not done while it works, and the end of the call is its end.
mod droid_helpers_held;
// The helpers that Hermes Agent and Antigravity start with a call that is answered at once and that no frame names again: the call stays at work, the roster has the helper running apart, the parent is done for now and not done while it works, and the turns and a Stop close it as stopped.
mod hermes_antigravity_helpers_held;
// An update of a kind that nothing in the program has a name for: counted by name (the window's log says it), and nothing drawn is changed; the kinds that are read, and those real agents send and no row is made of, are not counted.
mod unheard_kinds;
// The cold first boot of dsh over its SDK: waited for as long as a start of its card is, with the load of the computer in it, and told as a start that was given up on where it goes past that.
mod sdk_first_boot;
mod printing_start;
mod mode_notes;
mod refused_calls_loaded;
// What a helper of OpenCode 2 says and thinks, from the updates of the turn that carry its mark: rows of its card.
mod helper_words_opencode;
// A Stop of ONE helper of the unified Cursor Agent: the program is asked about the helper's own session, and the row says `Stopping` until the program says the end.
mod helper_stop_cursor;
// OpenCode 2 begins turns by itself (a helper that ended in the background reports to it): the Thread takes them for work, and a message said meanwhile waits or is sent again.
mod opencode_own_turns;
mod own_turns_loops;
// The helper that Grok's `/loop` runs for each fire of its schedule is the turn of the loop and no helper of the person's: no row and no count, and only after a fire of the same session.
mod grok_loop_helper;
// OpenCode 2 asks its own questions, so a Thread of it is given none of Cursio's question tool.
mod opencode_asks_two;
// The answer of OpenCode 2's read tool is shown as the lines of the file, without its header and the numbers of its lines.
mod opencode_read;
// OpenCode 2 says its own waits before it asks its provider again (`_meta["opencode/retry"]`), and the Thread says them on its working line.
mod opencode_retry;
// The turn of Grok Build 1.0.89 that read a file, line by line from its real wire: the row, the number before the first line that the card leaves out, and the interaction notices that are no ask (b5361).
mod grok_read_real;
// The permission asks that Gemini CLI 0.72.1, Grok 1.0.106 and Droid 1.25.0 really made, frame by frame from `real_asks/`: their options as they came, the id that goes back, how the turn ends, the row of the call that was turned down.
mod real_asks;
// The questions that Devin, OpenCode and Droid really asked, from their recordings: the form as it came, the choices that the Thread shows for it, and the answer that goes back.
mod recorded_questions;
// The fork of a Hermes Agent session as its protocol really answered it, line by line from the recording: the session that is gone back to, the late updates of the old one that are not the Thread's, and what is said next (b5360).
mod hermes_fork_real;
// No recording in `src/vendors/traces/` holds the address of the computer that made it: Grok's own `hostname` is the fixed sample `host`, and a private-range address in any file fails.
mod trace_files_clean;
// A session that begins with a command (`/mcp`, `/goal ...`) is not named by the command's text, which Claude Code's adapter sends as the title: the name waits for the real one.
mod title_of_a_command;
// The usage ring of a Claude Code Thread says the window that Claude Code said in its answer to `/context`, for the model that answered.
mod claude_context_window;
mod context_parts_told;
// Which words are read as the parts of the context, by the agent and the road they come on, and what the totals that follow do to them.
mod context_parts_transport;
// A loop that Claude Code's `/loop` makes is told in a line when it is made and one when it is ended, which say that it goes with the session.
mod claude_loop_note;
// The answer of Claude Code's `/list-agents` has the folders of the person's other sessions left out of the rows, and nothing else changed.
mod claude_list_agents;
// `/mcp` for a server that needs a sign-in: the Thread says that the sign-in is on the agent's own screen, after Codex's refusal of a login and Claude Code's failure for such a server.
mod mcp_sign_in;
// `/recap` in a Codex Thread: offered in the menu and asked of the model in words, where the adapter has no command of the name.
mod codex_recap;
// Grok's question tool (`_x.ai/ask_user_question`): one card for the request, and the answer in the shape that Grok reads (`outcome`, `answers`, `annotations`), with a Stop and a dismissed card answered `cancelled`.
mod grok_ask_question;
// Droid and Devin take a message into the turn that runs, as a second prompt, when their handshake says so: no stop, both answers together end the turn once; Hermes Agent and Grok keep holding the message.
mod prompt_in_turn;
// Gemini CLI is given Cursio's question tool at the Thread's address (its real handshake allows one): a call is a card and its answer the result of the call; its ask to be let call that tool is let go once, with no card of its own.
// dsh over its SDK, the whole way: the engine of a Thread, the bridge and a stand-in for the server, the message into a turn that runs, a Stop that ends the process and begins another, the helpers, the decisions.
mod dsh_sdk_wired;
// The same over real programs: a stand-in server that is this test program run again, a message into a turn, and a Stop that ends the first process and begins the second, which takes the session back by the same id.
mod dsh_sdk_process;
// Gemini CLI is given Cursio's question tool at the Thread's address (its real handshake allows one): a call is a card and its answer the result of the call; Hermes Agent stays without.
mod gemini_question_tool;
// Hermes Agent is given Cursio's question tool at the Thread's address as well, though its real handshake says no `mcpCapabilities`: its card says the address, the person's own servers go beside it, and a call is a card.
mod hermes_question_tool;
// Hermes Agent keeps the tools of a server behind its own search and reads no `instructions`, so the note of its first turn says how to find the tool that starts an agent and what goes after it (the frames are the recorded ones).
mod hermes_starts_agents;
// Gemini CLI's `[MODE_UPDATE] NAME` message is a change of mode, said where `current_mode_update` says it, and no words of the agent's; the same text inside other words or from another agent stays.
mod gemini_mode_words;
// Grok tells its own prompts (the plan writer of `/goal`, the fires of `/loop`) in the voice of the person: in a live session only what this window sent is the person's, a fire is one quiet note, and a replay is untouched.
mod grok_own_prompts;
// A line that begins with the agent's command and that the agent ends with no frame at all (Grok's `/context`) is one quiet note, `NAME answered nothing to /context`; a sentence, a compaction, a stop and a failure are not.
mod answered_nothing;
// What the agent says of a session that is not the Thread's is no answer to a line: a command that it answers with nothing in the Thread's own session is still answered with nothing.
mod answered_nothing_sessions;
// The call that hands work to a helper is a helper row for Antigravity (`invoke_subagent`, its frames' `name`) and for Devin (`run_subagent`, in `_meta`), and no other call of theirs is.
mod helper_names;
// The usage ring of Grok Build, which says no `usage_update`: the count of tokens beside each update over the window that each model says in `session/new`, and no ring where either is not known.
mod total_tokens_ring;
// What the tests of the helper cards of Devin, Antigravity, Hermes Agent, Gemini CLI and Grok share.
mod helper_card_support;
// The call of Devin that hands work to a helper, from the frames of a real turn: one card with its kind and its task, the helper's own call under it, and its end with the summary and then the last words.
mod devin_helper_card;
// The call of Antigravity that hands work to a helper, from the frames of a real turn: its capitalised input keys make the card's name, prompt and kind, and where the helper works is one quiet fact of the card.
mod antigravity_helper_card;
// The `delegate_task` call of Hermes Agent, from the frames of a real turn: one helper card with the goals as its prompt, and its dispatch said in plain words and not as the raw JSON that the agent sends.
mod hermes_helper_card;
// The call of Gemini CLI that hands work to a helper, named by its id: a refusal that no call began is a failed helper entry with the policy's own words, and no row titled `tool call`.
mod gemini_helper_card;
// Grok's helper call ends with a line of the program's own bookkeeping in its text: the card leaves it out of what the helper said, and keeps every other text whole.
mod grok_helper_meta;
// What a Codex helper says on the session of its own: kept as rows of its card up to a bound, the count of what was left out said on its row of the roster, and the hostile cases (a flood, a helper that never ends or says nothing, words that come after it is over).
mod codex_helper_words;
// `Ask to stop` and `Ask to steer` on a helper that has no stop of its own: the sentence that names it and the way it goes to the agent that holds it.
mod helper_ask_parent;
// What the card of a Cursor Agent helper call leaves out of the helper's answer: the two blocks that the program writes after it for its model, where it wrote them (at the end) and nowhere else.
mod cursor_helper_blocks;
// A start that Claude Code's adapter refuses for an invalid settings file of its own, as it really said it: the Thread says the file, the key and the fix, and does not ask again with fewer tool servers.
mod claude_bad_settings;
// What the Thread draws of the reviews that Codex's Auto review makes of each command (a second call, `Guardian Review`), from the frames of a real adapter 2.13.0: none while awaited and none when approved, the command's row untouched, any other verdict a row; and the mode's words as the adapter said them.
mod codex_guardian;
// The yes/no cards of omp 19.4's `<booldeck>`: one row for each card, worded by the deck, and `true` or `false` under the name of each card that was answered, as omp's own window sends them.
mod omp_form_deck;
// The words that omp says when a helper of its has ended and no prompt of ours is open: a turn of the Thread's own, with Working and a second Done; and no turn for a helper's progress or a late end of a call.
mod omp_own_turns;
// The plan that Gemini CLI's plan mode asks to approve: the plan that the session wrote to the file the approval names, drawn as the plan of any agent, and the card it was where there is no such write.
mod gemini_plan_card;
// A compaction that the agent runs and says nothing of (Hermes Agent's /compress, Antigravity's /compact): the live line the Thread puts itself and the one note that ends it.
mod compaction_own_command;
// A helper of Codex that answered and was closed, from the frames of a real adapter 2.13.0 that never ends the call that began it: the close that says `completed` ends the card as done, and every other end is as it was.
mod codex_helper_closed;
// The scan of an agent's question for the pictures it names, over text made of openers that never close: read once, never again from each opener.
mod picture_scan_hostile;
// A permission whose call the agent ended while the card still stood: the card goes, the agent is answered as given up, and the question behind it is asked.
mod permission_overtaken;
mod duplicate_choices;
// The tool rows of every agent, made from what the agent really sent (src/acp/tests/captures/): every call a row that says what the agent said of it.
pub(crate) mod capture_rows;
// What a Thread draws for what its agent can do and says where the agent cannot (the table in `vendors::thread_caps`): a method the agent has not got, a start that lists more than its row says, and a session that cannot be gone back to.
mod thread_caps;
// The plan of an ask that is none of a permission's (Cursor Agent's `create_plan`, a plan that Antigravity wrote as a file) is told to the window whole, so that its card is the card of every plan.
mod plan_asks;
// The ways to answer a permission over every captured ask of an agent: the kind of each option, the id it goes back by, and a card that is let go of.
mod permission_ways;
// The levels of effort that a real Codex and a real Claude Code name for their models in the answer to `session/new`, read from their recordings.
mod real_effort_levels;
// A window that comes while an agent that is not signed in goes through its sign-in: the question that asks the way is told again, and so is the sign-in that the agent runs itself.
mod sign_in_late_window;
// A line of a change that is held cut (an ellipsis for its end) is told so, and a change that has one is not put back from its lines.
mod cut_lines_told;
// A call that failed made no change: what it was first told with is not told as lines of its finished row, whether the agent says words of its own with the failure or none.
mod failed_edit_not_counted;
// The PATH of a start by `npx` found in a folder that the process's PATH lacks (b5824).
mod launcher_path;
// A session gone back to that was never spoken to is given the note of the first turn with the first words (b5880).
mod resume_note;
// A patch that moves a file tells the lines of its hunks under the new name, and a file that is only moved is told by it too.
mod patch_move;
// Windows on one Thread under random sequences: a world with windows that come, go, are cut and ask again, against the same world with one window that hears everything.
mod window_set_model;
// A question that the agent still waits for is told to a window that comes late, however much was said after it.
mod ask_kept_past_budget;
// The agent's own sign-in failed and the ways are asked again: a window that asks for the Thread after it is told the question and no sign-in that goes on.
mod sign_in_failed_late_window;
// The line that a person at a shell is told while the agent's program is spawned (b5839).
mod starting_line;
// A Thread of pi on its own protocol is given the address of Cursio's tools, and asks the person with the tool that is there, several questions at once.
mod pi_door;
// A Hermes Agent that is up with no provider answers its first message with its own line about it and then fails the prompt with words that name nothing: the Thread reads a sign-in, with the line behind it.
mod hermes_signed_out;
// An agent that echoes the id of a request as text answers it all the same: the request of that number is the one that the answer is for.
mod text_id;
// A Stop that cancelled a request that waited for the person ends the turn as stopped for an agent that ends it well; one that cancelled nothing leaves its end as it was.
mod stop_cancelled_ask;
// The whole words of a call of the turn before, told again in the next turn, draw no second row; a word that says anything new of the call, and a call that begins, still do.
mod echo_of_earlier_call_text;
// The turns of a Thread when an agent's words come late after a Stop, twice, in pieces, with no ids or from another session: the rows around the odd one and the turn after it are whole.
mod drift_turns;
// A command that the person stopped says the same live and when the session is loaded: stopped, with the words that the agent ended it with.
mod stopped_command_words;
// What a command printed that one event cannot hold is filed whole, and the window is told where.
mod filed_output;
// A file that changed in its line ends alone is told with an entry of its own and not as a file with no lines.
mod ends_only;
// A call that ended with nothing under it and says what it printed in a telling after its end is told to end once more, with the words (Codex and Droid, when a session is told again).
mod ended_then_told;
// A patch of Hermes Agent in a session that is loaded again says the line that went and the line that came, from the two strings that its own database keeps of the call.
mod hermes_loaded_patch;
// What a Thread says, once, of the writes of Hermes Agent that a loaded session tells as a file's name where this computer cannot read the database that holds what they put in.
mod hermes_loaded_record_missing;
// The read of Droid in a session that is loaded again says the lines that were read and never the path of the file.
mod droid_loaded_read;
// The row a window makes of a call after the frames of a turn and the lines it says the call printed, for the tests of a session that is loaded again.
mod command_result_words;
mod unspoken_flag;
// A session that the agent will not open is no end of a Thread that nobody ever spoke in: a new one is begun in its place.
mod unspoken_refused;
// A Thread that goes back to an agent that was in it: the window holds the rows, so the agent goes on from its own session and is told none of it again, and a session it will not open is no end of the Thread.
mod return_trip;
// A helper's first prompt has the note of the briefing before the mark of the agent that sent it: the session is titled by the words after both.
mod title_sender_mark;
// The recorded wires of the agents made bad by machine, from a seed, and what every Thread must keep to whatever the wire was (`chaos/mod.rs` says how to run and replay it).
mod chaos;
// A command of Droid says what it printed and its code, not the line that ends its words for the model (`droid_command_marks`).
mod droid_command_marks;
// The two calls that Hermes Agent makes for its own books: the answer of its search for tools is not a row's output, and the call that writes its list of tasks is no row (`hermes_bookkeeping_rows`).
mod hermes_bookkeeping_rows;
// A call that the agent tells again with the words it began with is the kind that it was read as, and what it gave back is shown as that kind is shown.
mod call_told_twice_kind;
// Devin's reconnect: each try is said once, the next word of the agent takes the words back, and the failure after the last try is told as it was (`engine/reconnect.rs`).
mod devin_reconnect;
// What a window's ring of the context says through the turns of a real run of an agent: the reading holds against the requests that begin with a count of nothing, a window that flips and a cost that is not said (`chat::readout`).
mod ring_holds;
// What is kept of a command at work to be told again to a window that comes late: the last telling of its lines, once, and what it told at its end after its end (`Telling::keep_one`).
mod command_tail_kept;
// What the model, effort and mode chips say while an agent tells a value late, twice, empty or for another session (`engine/change_waits.rs`, `engine/list_holds.rs`).
mod live_chip_sequences;
// What the `/` menu, the plan and the title of a Thread show when an agent lists them empty after a whole one, twice, or in a call that is a helper's (`engine/list_holds.rs`).
mod live_list_sequences;
// A request of an agent to go into a mode is answered for the person only while the switch `Plan without asking` is on and only where the card of the agent names the call and the mode lets the agent do no more than it may now; a request to leave planning is the card whatever the switch says (`mode_switch.rs`, `engine/mode_asks.rs`).
mod mode_switch;
// Claude Code and Codex, each from what its recorded adapter really said: the next line that goes out to the agent after what a person did in the window (`claude_codex/`).
mod claude_codex;
// What the agent is told with its next message after the person took a turn back: which files are back, once, to the session that had the turn and to no other, and no message of the person (`undone_note.rs`, `engine/undone.rs`).
mod undone_note;
// What the Thread of an assistant tells its agent of who it is with the person's first words, once, and what it leaves out of what is shown (`system_paragraph::standing_note`).
mod standing_note;
// `Restart agent` (`chat::Input::RestartAgent`): the order of the steps, and the agent that cannot go back to its conversation says so before anything is lost (`restart_agent.rs`).
mod restart_agent;
// A file that is called a picture and is none goes as a link, and a picture goes as the kind that its bytes say (`file_block`, `dialect::picture_mime`).
mod picture_not_a_picture;
// A message of photos and documents that were picked: each file is one block in the order picked, a picture by its bytes and not by its name, a kind that no agent takes goes as a link, and a file that is gone or has grown since is dealt with where the message is made (`photos_sent.rs`).
mod photos_sent;
// What an extension that the person gave omp says the context is made of, by its status line: told as a fact for the session and the model omp is in, never a note, and nothing when it is late or shut out.
mod omp_context_channel;
// The program that the next Thread of Claude Code is handed is the copy that an update changed, or the one that the row says it left (`agent_update_run::in_place`, `cli::own_program_env`).
#[cfg(unix)] mod update_identity;
// What a Thread may do, as its agent says it, when a session is made again for it (an agent woken or begun again, another account, a Thread opened again): a wider access, or one that is not known to be as narrow, holds what waits for the
// person's word, by the ids and the rows of the card and never by a name (`engine/scope.rs`).
mod access_scope;
// What a Thread tells its window of its agent after the agent is begun again (forks, pictures, the way back to the session): the answer of the program that comes is the only word of it, and a program that cannot go back is given no new session (`restore_new_answer.rs`).
mod restore_new_answer;
// The models that a Thread's agent says are kept for the agent and the account that it runs on, for the Computer that is asked whether work that names a model fits here (`engine/models_kept.rs`).
mod models_kept_for_dispatch;
mod omp_context_producer;
