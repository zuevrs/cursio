//! dsh over its SDK, the whole way that a Thread goes: the engine of a Thread, the bridge and a stand-in for the server joined as the program's two threads join them (`cli::start_agent_logged`), and the loop
//! that ends the process after a Stop and begins another (`cli::resume_after_stop`, which `dsh_sdk_process` runs with real programs). What one says goes to the next until nothing is said. No real dsh is run and nothing is on the network: the server is a script
//! of frames (`dsh_sdk::stand_in`), the words of its answers those of the pages of the package, which is what the stand-in is as sure of as the pages are.
//!
//! The program's own loop ignores a request to begin the process again that comes from a bridge that is not the newest (`dsh_sdk::is_latest`); where tests run side by side no test can say which bridge is the
//! newest, so this one always follows the request. The rule is tried by its own test, where one bridge is made after another.

use super::dialect_helpers::ready;
use super::*;
use crate::acp::dsh_sdk::stand_in::{Reply, Server, assistant_says, event as sdk_event, server_notice, server_request, turn_end, user_message};
use crate::acp::dsh_sdk::{DshSdkBridge, Stopped, stopped_of};
use std::collections::VecDeque;

// The modes and the commands that dsh has over its SDK, from the Mode control and the menu to the server and back.
mod commands;
// What a helper of dsh says and does in its own session, as the rows and steps of its card.
mod helper_card;
// The plan that dsh writes: the card that the Thread shows for it, and what the person's choice tells the server.
mod plan_card;
// The permission presets and the buttons of the goal's line: the control that the engine builds, and what a pick or a press asks of dsh.
mod permissions_and_goal;
// A command whose effect dsh tells as an event, before its answer or after it: the Thread says that dsh answered nothing only where nothing came.
mod late_state;
// The same across turns that follow one another: a goal after its turn, a silent command after a silent one, the agents of helpers, a Stop just before the answer, and an ordinary reply beside all of that.
mod late_turns;
// What woke the agent (a helper that settled, a job that ended), and the words of the calls about helpers.
mod signals;
// The second start after a Stop: said when it begins, and said again when the new server does not open within what a first start is given.
mod second_start;
// A helper that goes on after its turn: at work and apart from it, kept by no turn, ended by the server's word, and ended with the process by a Stop.
mod helpers_apart;
// A decision that waits when the person presses Stop, and the message that waited behind it.
mod interrupted;

/// The engine of a Thread of dsh on its SDK, the bridge, and the server that the bridge speaks to.
struct DshWired {
    talk: Talk,
    bridge: DshSdkBridge,
    server: Server,
    /// The servers of the processes that ended, in the order they ended (a Stop ends one).
    ended: Vec<Server>,
    /// The servers that the processes that are begun next have, in the order they are begun; a plain one where there is none.
    next: VecDeque<Server>,
    /// How many of the lines that the engine wrote have gone through the bridge.
    fed: usize,
}

fn dsh_options() -> Options {
    Options { command: ["dsh", "--profile", "sdk"].map(String::from).to_vec(), name: Some("dsh".into()), prompt: Some("go".into()), ..chatty() }
}

impl DshWired {
    /// A Thread of dsh on its SDK that was begun and said `go`.
    fn start(server: Server) -> DshWired {
        let mut wired = DshWired { talk: Talk::new(dsh_options()), bridge: DshSdkBridge::new(), server, ended: Vec::new(), next: VecDeque::new(), fed: 0 };
        wired.talk.ev(Ev::Start);
        wired.run();
        wired
    }

    /// The server that the process begun after the next Stop has.
    fn then(mut self, server: Server) -> DshWired {
        self.next.push_back(server);
        self
    }

    /// What the engine said and was not yet carried goes through the bridge to the server, and what the server answers comes back through it, until nothing moves.
    fn run(&mut self) {
        while self.fed < self.talk.sent.len() {
            let line = self.talk.sent[self.fed].to_string();
            self.fed += 1;
            let (to_server, told) = self.bridge.hear_engine(&line);
            self.tell(told);
            self.write(to_server);
        }
    }

    /// What the bridge said to the engine. The request to end the process and begin another (`Stopped`) is the loop's, and is not told to the engine.
    fn tell(&mut self, told: Vec<Message>) {
        for message in told {
            match stopped_of(&message) {
                Some(stopped) => self.again(stopped),
                None => self.talk.ev(Ev::Agent(message)),
            }
        }
    }

    /// Lines for the server are written to it; what it answers is read, and what the reader has to say back goes through the writer, until the server has nothing more to say.
    fn write(&mut self, lines: Vec<String>) {
        let mut queue: VecDeque<String> = lines.into();
        while let Some(line) = queue.pop_front() {
            for said in self.server.hears(&line) {
                self.read(&said, &mut queue);
            }
        }
    }

    fn read(&mut self, line: &str, queue: &mut VecDeque<String>) {
        let (carried, told) = self.bridge.hear_server(line);
        self.tell(told);
        for line in carried {
            let (to_server, told) = self.bridge.hear_engine(&line);
            self.tell(told);
            queue.extend(to_server);
        }
    }

    /// The server says a line that nobody asked for (an event of the turn, a request of its own).
    fn server_says(&mut self, line: &str) {
        let mut queue = VecDeque::new();
        self.read(line, &mut queue);
        self.write(queue.into());
        self.run();
    }

    /// What the loop does after a Stop (`cli`): the engine is given the answer of the prompt that was cut off, so that the Thread shows `Stopped`; the process is ended and another is begun, with the line that
    /// says what the old bridge knew as the first thing its bridge is told; what the engine said meanwhile is said to it after that, and the answers that were left come last.
    fn again(&mut self, stopped: Stopped) {
        let mut answers = stopped.answers.into_iter();
        if let Some(first) = answers.next() {
            self.talk.ev(Ev::Agent(first));
        }
        let fresh = self.next.pop_front().unwrap_or_default();
        self.ended.push(std::mem::replace(&mut self.server, fresh));
        self.bridge = DshSdkBridge::new();
        let (to_server, told) = self.bridge.hear_engine(&stopped.resume);
        self.tell(told);
        self.write(to_server);
        self.run();
        for answer in answers {
            self.talk.ev(Ev::Agent(answer));
        }
        self.run();
    }

    /// What a window says, as it reaches the program.
    fn says(&mut self, input: chat::Input) {
        self.talk.says(input);
        self.run();
    }

    fn say(&mut self, text: &str) {
        self.says(chat::Input::Say { text: text.into(), files: Vec::new() });
    }

    fn heard(&mut self) -> Vec<chat::Event> {
        self.talk.heard()
    }

    /// The id of the session, as the engine had it from the bridge.
    fn session(&self) -> String {
        self.talk.sent.iter().find(|line| line["method"] == "session/prompt").and_then(|line| line["params"]["sessionId"].as_str()).expect("a prompt was sent").to_string()
    }

    /// The words of the messages that reached the server (of the process that runs), in order.
    fn prompts_at_server(&self) -> Vec<String> {
        self.server.params_of("session/prompt").iter().map(|params| params["contentBlocks"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
    }
}

/// A call of the model's tool, as the server tells it.
fn calls(session: &str, id: &str, name: &str, arguments: Value) -> String {
    sdk_event(session, "tool/call", json!({"callId": id, "name": name, "arguments": arguments}))
}

fn said_notes(told: &[chat::Event]) -> Vec<String> {
    notes(told).into_iter().map(|(text, _)| text).collect()
}

#[test]
fn a_thread_of_dsh_over_its_sdk_goes_the_whole_way_with_the_six_things_that_it_needs() {
    let mut wired = DshWired::start(Server::new());
    let told = wired.heard();
    assert!(ready(&told), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: true })), "the Thread is told that dsh takes a message into the turn: {told:?}");
    assert_eq!(wired.talk.sent_methods(), ["initialize", "session/new", "session/prompt"]);
    assert_eq!(wired.server.methods(), ["initialize", "session/prompt"], "the server is begun when a session is asked for, and `go` is its first message");
    assert_eq!(wired.prompts_at_server(), ["go"]);
    let session = wired.session();

    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&sdk_event(&session, "request/context", json!({"contextWindow": 128000})));
    // The words of the agent and its thoughts, and what the step used of the context.
    wired.server_says(&sdk_event(&session, "assistant/message", json!({"message": {"id": "a1", "content": [{"type": "reasoning", "text": "the tests first"}, {"type": "text", "text": "I will run the tests."}]}, "usage": {"totalTokens": 1200}})));
    // A call with its result and its kind.
    wired.server_says(&calls(&session, "c1", "bash", json!({"command": "cargo test"})));
    wired.server_says(&sdk_event(&session, "tool/result", json!({"message": {"toolCallId": "c1", "isError": false, "content": [{"type": "text", "text": "12 passed"}]}})));
    // The list of its own tasks.
    wired.server_says(&sdk_event(&session, "todo/write", json!({"todos": [{"content": "run the tests", "status": "completed"}, {"content": "mend what fails", "status": "pending"}]})));
    wired.server_says(&turn_end(&session, "completed"));

    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "I will run the tests.")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Thought { text } if text == "the tests first")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, kind, .. } if id == "c1" && kind == "execute")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "c1")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Plan { steps } if steps.len() == 2)), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Usage { used: 1200, size: 128000, cost: None })), "no cost is on the wire, and none is made up: {told:?}");
    let ended = dones(&told);
    assert_eq!(ended.len(), 1, "one turn, ended once: {told:?}");
    assert_eq!(ended[0].0, chat::How::Fine);
}

#[test]
fn the_reason_that_a_turn_ended_for_is_the_one_the_thread_shows() {
    for (kind, how) in [("completed", chat::How::Fine), ("aborted", chat::How::Stopped), ("blocked", chat::How::Failed), ("max-tokens", chat::How::Stopped)] {
        let mut wired = DshWired::start(Server::new());
        let session = wired.session();
        wired.heard();
        wired.server_says(&user_message(&session, "m1", "go"));
        wired.server_says(&turn_end(&session, kind));
        let ended = dones(&wired.heard());
        assert_eq!(ended.len(), 1, "{kind}");
        assert_eq!(ended[0].0, how, "{kind}");
    }
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.heard();
    wired.server_says(&sdk_event(&session, "turn/end", json!({"reason": {"kind": "error", "error": {"message": "the model could not be reached"}}})));
    let told = wired.heard();
    assert_eq!(dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Failed], "{told:?}");
    assert!(format!("{told:?}").contains("it failed: the model could not be reached"), "the reason is the server's own words: {told:?}");
}

#[test]
fn a_message_sent_now_goes_into_the_turn_that_runs_stops_nothing_and_is_read_in_order_and_once() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.heard();
    wired.say("also check Cargo.toml");
    wired.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    assert_eq!(cancels(&wired.talk), 0, "{:?}", wired.talk.sent_methods());
    assert_eq!(wired.prompts_at_server(), ["go", "also check Cargo.toml"], "at once, and as a message of its own, the way dsh's server takes one into a turn");
    assert!(wired.talk.engine.waiting().is_empty(), "it left the strip");
    // The turn reads the first message, and at its next step the second: the Thread says so, once.
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&user_message(&session, "m2", "also check Cargo.toml"));
    let told = wired.heard();
    assert_eq!(said_notes(&told), ["dsh took your message into the turn that was running"], "{told:?}");
    wired.server_says(&turn_end(&session, "completed"));
    let told = wired.heard();
    let ended = dones(&told);
    assert_eq!(ended.len(), 1, "one turn, ended once, with both answers: {told:?}");
    assert_eq!(ended[0].0, chat::How::Fine);
    assert_eq!(wired.prompts_at_server(), ["go", "also check Cargo.toml"], "nothing is sent twice");
    assert!(wired.talk.engine.waiting().is_empty());
}

#[test]
fn a_message_that_the_turn_ended_before_reading_waits_at_the_server_and_the_thread_says_so() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.heard();
    wired.say("a late thought");
    wired.says(chat::Input::SendNow { at: 0, text: "a late thought".into() });
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&turn_end(&session, "completed"));
    let mut told = wired.heard();
    assert!(said_notes(&told).iter().any(|note| note.contains("keeps your message for its next turn")), "{told:?}");
    // The server runs it as the turn that comes next; its end is the message's answer.
    wired.server_says(&user_message(&session, "m2", "a late thought"));
    wired.server_says(&turn_end(&session, "completed"));
    told.extend(wired.heard());
    let ended = dones(&told);
    assert!(!ended.is_empty() && ended.iter().all(|(how, _)| *how == chat::How::Fine), "{told:?}");
    assert_eq!(wired.prompts_at_server(), ["go", "a late thought"], "once");
}

#[test]
fn a_stop_shows_stopped_at_once_ends_the_process_and_begins_another_that_takes_the_session_back() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&assistant_says(&session, "a1", "working on it"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert!(dones(&told).iter().any(|(how, _)| *how == chat::How::Stopped), "the Thread shows Stopped at once: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "the Thread is not over: the process begins again behind it: {told:?}");
    assert_eq!(wired.ended.len(), 1, "one process ended");
    assert!(!wired.ended[0].methods().contains(&"session/cancel".to_string()), "the server has no cancel: {:?}", wired.ended[0].methods());
    assert_eq!(wired.server.methods(), ["initialize", "session/resume"], "the new process is opened, and the session is taken back before anything else");
    assert_eq!(wired.server.params_of("session/resume"), [json!({"sessionId": session})], "by the id that the Thread has always had, which is how its history survives");
    // The Thread goes on in the same session, in the new process.
    wired.say("go on");
    assert_eq!(wired.prompts_at_server(), ["go on"]);
    assert_eq!(wired.server.params_of("session/prompt")[0]["sessionId"], json!(session));
    wired.server_says(&user_message(&session, "m1", "go on"));
    wired.server_says(&turn_end(&session, "completed"));
    assert_eq!(dones(&wired.heard()).len(), 1);
}

#[test]
fn what_the_person_does_while_the_new_process_opens_waits_for_it_and_a_second_stop_begins_no_second_process() {
    let mut wired = DshWired::start(Server::new()).then(Server::new().answer("initialize", Reply::Silence));
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    assert_eq!(wired.ended.len(), 1);
    assert_eq!(wired.server.methods(), ["initialize"], "the new process has been asked to begin and has not answered");
    // A message typed now waits for it; a Stop of that turn finds nothing at the server, and ends nothing.
    wired.say("typed meanwhile");
    assert_eq!(wired.prompts_at_server(), Vec::<String>::new(), "it waits for the server to open");
    wired.says(chat::Input::Cancel);
    assert_eq!(wired.ended.len(), 1, "no second process was ended or begun");
    let told = wired.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
    // The server answers at last: the session is taken back, and the message that was cut off is not sent.
    wired.server_says(&json!({"jsonrpc": "2.0", "id": 1, "result": {}}).to_string());
    assert_eq!(wired.server.methods(), ["initialize", "session/resume"]);
    assert_eq!(wired.prompts_at_server(), Vec::<String>::new());
}

#[test]
fn a_session_that_another_dsh_holds_is_told_in_plain_words_and_the_next_message_tries_again() {
    let held = Server::new().answer("session/resume", Reply::Failure(-32000, "session \"s\" is already owned by an active write handle"));
    let mut wired = DshWired::start(Server::new()).then(held);
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    let words = crate::io_words::with_next("This session is open in another dsh", "Close it there, or wait for it to end, and send your message again");
    assert!(notes(&told).contains(&(words.clone(), true)), "told as a failure, in plain words: {told:?}");
    assert!(!format!("{told:?}").contains("write handle"), "the wire's words are not the person's: {told:?}");
    wired.say("once more");
    assert_eq!(wired.server.methods(), ["initialize", "session/resume", "session/resume", "session/prompt"]);
}

#[test]
fn the_helpers_are_the_roster_that_the_chip_reads_with_their_name_what_they_were_asked_and_their_end() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders\nand list them"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    let told = wired.heard();
    let roster: Vec<_> = told.iter().filter_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).collect();
    let items = roster.last().unwrap_or_else(|| panic!("the roster is told: {told:?}"));
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].id, "child-1");
    assert_eq!(items[0].description, "scout", "its name");
    assert_eq!(items[0].agent, "find the loaders", "what it was asked, as the chip says it");
    assert_eq!(items[0].status, crate::acp::plan::AgentStatus::Running);
    assert!(said_notes(&told).iter().any(|note| note.contains("inside its own process")), "the list says whose helpers they are: {told:?}");
    wired.server_says(&server_notice("subagent.finished", json!({"parentSessionId": session, "childSessionId": "child-1", "status": "ok", "stopReason": "end_turn"})));
    let told = wired.heard();
    let roster: Vec<_> = told.iter().filter_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).collect();
    assert_eq!(roster.last().map(|items| items[0].status), Some(crate::acp::plan::AgentStatus::Completed), "{told:?}");
}

#[test]
fn a_helper_that_is_at_work_when_the_thread_is_stopped_is_told_before_it_ends_and_is_never_left_at_work() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    wired.heard();
    wired.says(chat::Input::Cancel);
    let told = wired.heard();
    assert!(said_notes(&told).iter().any(|note| note.contains("its subagents end with it: scout")), "{told:?}");
    let roster: Vec<_> = told.iter().filter_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).collect();
    assert_eq!(roster.last().map(|items| items[0].status), Some(crate::acp::plan::AgentStatus::Aborted), "no row of the roster stays at work: {told:?}");
}

#[test]
fn a_decision_that_the_server_asks_is_a_card_whose_answer_is_what_the_server_is_told() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    // A card that is closed with no choice is a refusal, as it is for every agent (the engine answers with the offer that rejects); `cancelled` is what a turn that is stopped answers (`asks.rs` of the bridge's tests).
    for (server_id, choice, outcome) in [(31, Some(0), "allowed-once"), (32, Some(1), "rejected"), (33, None, "rejected")] {
        wired.server_says(&server_request(json!(server_id), "approval/request", json!({"toolName": "bash", "callId": format!("c{server_id}"), "reason": "run the build"})));
        let (ask, _, title, offers) = ask_of(&wired.heard());
        assert_eq!(offers, ["Allow once", "Reject"], "{title}");
        wired.says(chat::Input::Answer { ask, choice });
        let answered = wired.server.answers_heard().last().cloned().expect("the server was answered");
        assert_eq!(answered, json!({"jsonrpc": "2.0", "id": server_id, "result": {"outcome": outcome}}));
    }
}

#[test]
fn a_question_that_the_server_asks_is_answered_by_the_label_of_the_choice_and_one_it_withdraws_is_taken_back() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    let question = json!({"requestId": "r1", "questions": [{"id": "q-db", "question": "Which database?", "options": [{"label": "Postgres"}, {"label": "SQLite"}]}]});
    wired.server_says(&server_request(json!(51), "user-question/ask", question.clone()));
    let (ask, _, _, offers) = ask_of(&wired.heard());
    assert!(offers.iter().any(|offer| offer == "SQLite"), "{offers:?}");
    let at = offers.iter().position(|offer| offer == "SQLite").unwrap();
    wired.says(chat::Input::Answer { ask, choice: Some(at) });
    let answered = wired.server.answers_heard().last().cloned().expect("the server was answered");
    assert_eq!(answered, json!({"jsonrpc": "2.0", "id": 51, "result": {"answers": [{"id": "q-db", "selected": ["SQLite"]}]}}));
    // A question that the server stops waiting for has its card taken back, and nothing is sent for it.
    wired.server_says(&server_request(json!(52), "user-question/ask", json!({"requestId": "r2", "questions": [{"id": "q-x", "question": "Anything else?"}]})));
    let (open, ..) = ask_of(&wired.heard());
    let sent = wired.server.answers_heard().len();
    wired.server_says(&server_notice("user-question.cancelled", json!({"requestId": "r2"})));
    let told = wired.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, .. } if *id == open)), "the card is taken back: {told:?}");
    wired.says(chat::Input::Answer { ask: open, choice: None });
    assert_eq!(wired.server.answers_heard().len(), sent, "a late answer to a question that was withdrawn is dropped");
}

#[test]
fn a_server_that_will_not_start_leaves_the_thread_with_words_that_say_how_to_go_on_the_usual_way() {
    let mut wired = DshWired::start(Server::new().answer("initialize", Reply::Failure(-32000, "unknown profile `sdk`")));
    let told = wired.heard();
    let failures: Vec<String> = notes(&told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
    assert!(failures.iter().any(|text| text.contains("dsh could not start over its SDK") && text.contains("[agent_route]")), "{told:?}");
    assert_eq!(wired.server.methods(), ["initialize"], "nothing more is asked of a server that would not start");
}
