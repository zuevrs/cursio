//! dsh over its SDK as real programs: the bridge, the threads that join it to a process (`cli::start_agent_mode`) and the part of the loop that follows a Stop (`cli::resume_after_stop`), with the stand-in
//! for the server run as a program of its own. The program is this test program run again (`THE_SERVER`): it writes each line that it reads to a record and answers as the stand-in of `dsh_sdk::stand_in`
//! does, and says nothing in a plain run of the tests. No dsh is run, nothing is on the network and no script of a shell is in it.
//!
//! What these tests say is what a Stop comes to for the processes, which `dsh_sdk_wired` can only play: the first process ends and is not heard of again, the second is told the session by the same id
//! after the server is open and before the message that was typed meanwhile, and a second Stop while it opens begins no third.

use super::*;
use crate::acp::dsh_sdk::stand_in::{assistant_says, cancel_notice, initialize_request, new_session_request, prompt_request, user_message, Server};
use crate::acp::dsh_sdk::{stopped_of, Stopped};

/// The test that is run again as the stand-in server (`Wire::begin`).
const THE_SERVER: &str = "acp::tests::dsh_sdk_process::the_stand_in_server_answers_what_it_reads_when_it_is_asked_to_and_not_in_a_plain_run";

/// The word that asks the test program to be the server: the word after it names the file that the server writes what it reads to.
const SPEAK: &str = "stand-in-server-speaks";

/// What the stand-in server says of the turn that its first message begins.
const WORKING: &str = "working on it";

/// The stand-in server, when the test program is run as one: each line of the bridge is written to the record with the number of this process, the answer is the one that `Server` gives, the message that
/// begins a turn is read and answered with words, and the turn is left to run (a Stop is what ends it), and `shutdown` ends the process.
#[test]
fn the_stand_in_server_answers_what_it_reads_when_it_is_asked_to_and_not_in_a_plain_run() {
    use std::io::{BufRead, Write};
    let words: Vec<String> = std::env::args().collect();
    let Some(at) = words.iter().position(|word| word == SPEAK) else { return };
    let mut record = std::fs::OpenOptions::new().create(true).append(true).open(&words[at + 1]).expect("the record opens");
    let mut server = Server::new();
    // The harness has printed the name of the test, without a line end, before it runs: what the server says begins on a line of its own.
    println!();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        writeln!(record, "{}\t{line}", std::process::id()).and_then(|()| record.flush()).expect("the record is written");
        let frame: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let method = frame["method"].as_str().unwrap_or_default().to_string();
        for said in server.hears(&line) {
            println!("{said}");
        }
        if method == "session/prompt" {
            let session = frame["params"]["sessionId"].as_str().unwrap_or_default();
            let asked = server.params_of("session/prompt").len();
            let text = frame["params"]["contentBlocks"][0]["text"].as_str().unwrap_or_default();
            println!("{}", user_message(session, &format!("m{asked}"), text));
            if asked == 1 {
                println!("{}", assistant_says(session, "a1", WORKING));
            }
        }
        if method == "shutdown" {
            std::process::exit(0);
        }
    }
}

/// A Thread's agent as the program has it: what the engine says goes to the process as lines of ACP, and what the process says comes back through the bridge as what the engine is told.
struct Wire {
    /// The line that the process is run by, and by which it is run again after a Stop.
    command: Vec<String>,
    folder: PathBuf,
    /// What the stand-in server wrote of each line it read, with the number of the process that read it.
    record: PathBuf,
    tx: mpsc::Sender<Ev>,
    rx: mpsc::Receiver<Ev>,
    backlog: std::sync::Arc<cli::Backlog>,
    agent: Option<cli::Agent>,
    /// What the engine was told, in order.
    told: Vec<Message>,
    /// What the process said that is no message of the bridge's (its own lines and its error output), for a failure to say.
    noise: Vec<String>,
}

impl Wire {
    /// A process of the stand-in server, run as dsh over its SDK is: the card is found by a word of the line that names its program (`vendors::acp_vendor`), and `dsh` is that word, given to the test program
    /// as a name of a test, which it runs none of (the words after `--` are only names for it).
    fn begin(name: &str) -> Wire {
        let folder = crate::testkit::scratch::fresh(name);
        let record = folder.join("record.log");
        let this = std::env::current_exe().expect("the test program");
        let mut command = vec![this.to_string_lossy().into_owned()];
        command.extend(["--exact", THE_SERVER, "--nocapture", "--test-threads=1", SPEAK].map(str::to_string));
        command.push(record.to_string_lossy().into_owned());
        command.extend(["--", "dsh", "--profile", "sdk"].map(str::to_string));
        assert!(crate::acp::dsh_sdk::is_sdk_command(&command), "the line is the one of dsh on its SDK, which the program bridges: {command:?}");
        let (tx, rx) = mpsc::channel();
        let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let agent = cli::start_agent_mode(&command, &folder, &tx, &backlog, false).expect("the stand-in server is run");
        Wire { command, folder, record, tx, rx, backlog, agent: Some(agent), told: Vec::new(), noise: Vec::new() }
    }

    fn pid(&self) -> i32 {
        self.agent.as_ref().expect("a process runs").pid
    }

    /// What the engine says, as a line to the agent.
    fn say(&self, line: String) {
        self.agent.as_ref().expect("a process runs").to.send(line).expect("the line is handed to the process");
    }

    /// Hears what the agent says, until `done` holds of what has come. A process that ends is a failure, and so is no end of the wait: it says what was heard.
    fn hear(&mut self, what: &str, done: impl Fn(&Wire) -> bool) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !done(self) {
            assert!(Instant::now() < until, "no {what} in time; the engine was told {:?}, the process said {:?} and its record is {:?}", self.told, self.noise, self.lines());
            match self.rx.recv_timeout(crate::testkit::slack_for(Duration::from_millis(20))) {
                Ok(ev) => {
                    self.backlog.taken(&ev);
                    match ev {
                        Ev::Agent(message) => self.told.push(message),
                        Ev::Noise(line) | Ev::Log(line) => self.noise.push(line),
                        Ev::Gone(code) => panic!("the process ended ({code:?}) before {what}; the engine was told {:?}, the process said {:?}", self.told, self.noise),
                        _ => {}
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => panic!("nothing is heard of the process any more, before {what}"),
            }
        }
    }

    /// What the stand-in servers read, each line with the number of the process that read it, in the order they wrote it.
    fn lines(&self) -> Vec<(i32, Value)> {
        std::fs::read_to_string(&self.record)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(pid, frame)| Some((pid.parse().ok()?, serde_json::from_str(frame).ok()?)))
            .collect()
    }

    /// What one process of the server read, in order.
    fn read_by(&self, pid: i32) -> Vec<Value> {
        self.lines().into_iter().filter(|(who, _)| *who == pid).map(|(_, frame)| frame).collect()
    }

    /// A Thread's first steps: the handshake and a session; its id is what the engine is given.
    fn open_session(&mut self) -> String {
        self.say(initialize_request(1));
        self.hear("the answer to initialize", |wire| response_to(&wire.told, 1).is_some());
        self.say(new_session_request(2, &self.folder.to_string_lossy()));
        self.hear("the session", |wire| response_to(&wire.told, 2).is_some());
        response_to(&self.told, 2).and_then(Result::ok).and_then(|result| result["sessionId"].as_str().map(str::to_string)).expect("a session with an id is made")
    }

    /// A first message, and the turn that the server says it began with its first words.
    fn begin_turn(&mut self, session: &str) {
        self.say(prompt_request(3, session, "go"));
        self.hear("the words of the turn", |wire| said_words(&wire.told).iter().any(|words| words == WORKING));
    }

    /// A Stop at the Thread, and what it asks of the loop: the process is to be ended and begun again.
    fn stop(&mut self, session: &str) -> Stopped {
        self.say(cancel_notice(session));
        self.hear("the request to begin the process again", |wire| wire.told.iter().any(|message| stopped_of(message).is_some()));
        self.told.iter().find_map(stopped_of).expect("a Stop at a turn that runs asks for it")
    }

    /// The loop's part after the engine has said `Stopped`: the first answer is the one that the engine has heard already (the Thread shows `Stopped` on it), `then` is what the engine said in answer to it,
    /// and the rest of the answers are heard by the engine once the new process is run.
    fn go_on(&mut self, stopped: Stopped, then: Vec<String>) {
        let mut answers = stopped.answers.into_iter();
        let _heard_already = answers.next();
        let again = cli::Again { resume: stopped.resume, lines: then, rest: answers.collect() };
        cli::resume_after_stop(again, &mut self.agent, &self.command, &self.folder, &self.tx, &self.rx, &self.backlog).expect("the new process is run");
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        if let Some(agent) = self.agent.take() {
            agent.retire();
        }
    }
}

/// The answer to the request of this id, where the engine was given one.
fn response_to(told: &[Message], id: u64) -> Option<Result<Value, String>> {
    told.iter().find_map(|message| match message {
        Message::Response { id: said, result } if said.as_u64() == Some(id) => Some(result.clone().map_err(|failure| failure.message)),
        _ => None,
    })
}

/// The words of the agent that the engine was told, in order.
fn said_words(told: &[Message]) -> Vec<String> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { method, params } if method == "session/update" && params["update"]["sessionUpdate"] == json!("agent_message_chunk") => params["update"]["content"]["text"].as_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

/// The methods in what a process read, in order (an answer has none).
fn methods(frames: &[Value]) -> Vec<String> {
    frames.iter().filter_map(|frame| frame["method"].as_str()).map(str::to_string).collect()
}

/// The words of each message that a process of the server was given, in order.
fn messages(frames: &[Value]) -> Vec<String> {
    frames.iter().filter(|frame| frame["method"] == json!("session/prompt")).map(|frame| frame["params"]["contentBlocks"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn a_message_into_the_turn_that_runs_reaches_the_process_of_the_server_in_order_and_once() {
    let mut wire = Wire::begin("dsh-sdk-process-steer");
    let session = wire.open_session();
    wire.begin_turn(&session);
    wire.say(prompt_request(4, &session, "and mind the tests"));
    let server = wire.pid();
    wire.hear("both messages at the server", |wire| messages(&wire.read_by(server)).len() == 2);
    let read = wire.read_by(server);
    assert_eq!(methods(&read), ["initialize", "session/prompt", "session/prompt"], "the server is opened when the first message comes, and a message into the turn goes straight to it");
    assert_eq!(messages(&read), ["go", "and mind the tests"], "in the order that the person said them, each once");
    assert!(
        wire.told.iter().all(|message| stopped_of(message).is_none()),
        "a message into a turn that runs is no Stop, and the process goes on: {:?}",
        wire.told
    );
}

#[test]
fn a_stop_ends_the_first_process_and_the_second_takes_the_same_session_back_before_the_message_typed_meanwhile() {
    let mut wire = Wire::begin("dsh-sdk-process-stop");
    let session = wire.open_session();
    wire.begin_turn(&session);
    // A message into the turn that runs, which the turn has not read when the Stop comes: it is cut off with the turn.
    wire.say(prompt_request(4, &session, "and mind the tests"));
    let first = wire.pid();
    wire.hear("both messages at the server", |wire| messages(&wire.read_by(first)).len() == 2);
    let stopped = wire.stop(&session);
    let cancelled = |id: u64| Message::Response { id: json!(id), result: Ok(json!({"stopReason": "cancelled"})) };
    assert_eq!(stopped.answers, [cancelled(3), cancelled(4)], "the engine is answered for each message that was cut off, the first of them at once: the Thread shows Stopped on it");
    assert!(stopped.resume.contains(&session), "what the new bridge is told first names the session");

    // The loop ends the process and begins another; what the person typed meanwhile is said to the new one after it takes the session back.
    wire.go_on(stopped, vec![prompt_request(5, &session, "after the stop")]);
    let second = wire.pid();
    assert_ne!(first, second, "another process was run, and the first is not the one that goes on");
    wire.hear("the end of the first process", |_| !crate::os_process::is_group_alive(first));
    wire.hear("the message typed after the Stop at the new server", |wire| messages(&wire.read_by(second)).len() == 1);
    wire.hear("the answer that was left", |wire| response_to(&wire.told, 4).is_some());
    assert_eq!(response_to(&wire.told, 4), Some(Ok(json!({"stopReason": "cancelled"}))), "the engine hears the answer of the second message once the new process is run");
    assert_eq!(wire.told.iter().filter(|message| matches!(message, Message::Response { id, .. } if id.as_u64() == Some(4))).count(), 1, "and only once");

    let read = wire.read_by(second);
    assert_eq!(methods(&read), ["initialize", "session/resume", "session/prompt"], "the server is open, and then the session is taken back, and then the message: the order that keeps the history");
    let resume = read.iter().find(|frame| frame["method"] == json!("session/resume")).expect("the session is taken back");
    assert_eq!(resume["params"]["sessionId"], json!(session), "the id that the log of the session is under, which the Thread has kept from the start");
    assert_eq!(messages(&read), ["after the stop"]);
    assert_eq!(methods(&wire.read_by(first)), ["initialize", "session/prompt", "session/prompt"], "the first process was given nothing that cancels (the server has none) and nothing after the Stop");
}

#[test]
fn a_second_stop_while_the_new_process_opens_begins_no_third() {
    let mut wire = Wire::begin("dsh-sdk-process-twice");
    let session = wire.open_session();
    wire.begin_turn(&session);
    let first = wire.pid();
    let stopped = wire.stop(&session);
    wire.go_on(stopped, Vec::new());
    let second = wire.pid();

    // The second Stop comes before the new process has said anything; the message after it is what shows that the Stop was read first (one writer says the lines in the order they were given).
    wire.say(cancel_notice(&session));
    wire.say(prompt_request(7, &session, "next"));
    wire.hear("the message that follows the second Stop at the new server", |wire| messages(&wire.read_by(second)) == ["next"]);

    let asked = wire.told.iter().filter(|message| stopped_of(message).is_some()).count();
    assert_eq!(asked, 1, "the first Stop asked for the process to be begun again and the second asked for nothing: {:?}", wire.told);
    assert_eq!(methods(&wire.read_by(second)), ["initialize", "session/resume", "session/prompt"], "the new process was opened once, and is the one that goes on");
    let mut who: Vec<i32> = wire.lines().into_iter().map(|(pid, _)| pid).collect();
    who.sort_unstable();
    who.dedup();
    let mut both = vec![first, second];
    both.sort_unstable();
    assert_eq!(who, both, "two processes were run in all, and no third");
    wire.hear("the end of the first process", |_| !crate::os_process::is_group_alive(first));
}
