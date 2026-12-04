//! omp runs the tool calls of one message one after another: it sends the next only when the answer to the one before has come (the text of `agent_prompt`
//! says so). A Manager that starts N helpers with a prompt each is then as slow as the SUM of what its calls wait for, so what a call waits for decides how
//! long it is before the last helper is at work. A client of that kind stands here in front of the real tools and the real tail of `agent start` and
//! `agent prompt` (`control::finish_prompted_start`, `prompt_agent_from`, `wait_rich_from`), with stand-in Threads that are ready only after `UP`, and what
//! the calls take is held: a start with a prompt does not wait for the Thread to come up, which the old way (typed once it is up) did for each helper in turn.
//! The command itself (`control::agent_start`) opens a pane and cannot run in a test; the decision it takes, and all that comes after the pane is there, runs.

use super::*;
use crate::control::{Mark, WaitState, finish_prompted_start, prompt_agent_from, prompt_goes_with_the_start, wait_rich_from};
use crate::os_socket::Stream as UnixStream;
use crate::server::{Line, Server as Panes};
use crate::wire::AgentState;
use std::sync::atomic::AtomicU32;

/// How long a stand-in Thread takes to be ready after its pane is there (a real one takes seconds; the bounds below are in this one's terms).
const UP: Duration = Duration::from_millis(1600);

/// How long a stand-in helper's turn lasts, from the prompt that reaches it.
const TURN: Duration = Duration::from_millis(1000);

/// The control test below needs two Threads that come up one after the other to take longer than the bound of the guard.
const _: () = assert!(UP.as_millis() > 1000);

/// The stand-in helpers of one Manager, which is pane 1, and what carries out the calls of the tools: what `cursio agent start|prompt` and `cursio wait` do
/// after they have a line to the session server.
struct Helpers {
    panes: Arc<Panes>,
    next: AtomicU32,
    /// Whether a first prompt is typed once the Thread is up, which is what a start did before the prompt went with it (the control of the guard).
    typed_once_up: bool,
    /// For each turn that a helper did: its pane, when it began and when it ended.
    turns: Mutex<Vec<(u32, Instant, Instant)>>,
    /// The Manager's pane takes what is written to it (a helper's end wakes it), and the receiver stays so that the writing is not refused.
    _manager: Mutex<mpsc::Receiver<Vec<u8>>>,
}

impl Helpers {
    fn new(typed_once_up: bool) -> Arc<Helpers> {
        let panes = Panes::new_test_server();
        let manager = panes.add_test_pane(1, None, "cursio", Some("omp"));
        Arc::new(Helpers { panes, next: AtomicU32::new(2), typed_once_up, turns: Mutex::new(Vec::new()), _manager: Mutex::new(manager) })
    }

    /// The server of the Manager's tools, whose calls these helpers carry out.
    fn tools(self: &Arc<Helpers>) -> Arc<Server> {
        Arc::new(Server::new(&Options::default(), Box::new(Arc::clone(self))).in_pane(None))
    }

    fn line(&self) -> Line {
        let (client_stream, server_stream) = UnixStream::pair().unwrap();
        let panes = Arc::clone(&self.panes);
        std::thread::spawn(move || panes.serve(server_stream));
        Line::over(client_stream).unwrap()
    }

    /// A helper's pane: a Thread that is ready after `up` and whose every turn lasts `TURN`, from the prompt that is typed to it. `first` is a prompt that
    /// went with its start: it is taken as soon as the Thread is ready, and the pane says it is at work from its start, as a Thread that holds one does.
    fn open_helper(self: &Arc<Helpers>, first: bool, up: Duration) -> u32 {
        let pane = self.next.fetch_add(1, Ordering::SeqCst);
        let typed = self.panes.add_test_pane(pane, Some(1), "cursio", Some("omp"));
        let ready = format!("\x1b[?2004hOmp \u{b7} ~/p\r\n{} \u{b7} Ctrl-D leaves\r\n", crate::control::THREAD_READY);
        if first {
            self.panes.say_test_pane(pane, AgentState::Working, Some("omp"), None);
        } else if up.is_zero() {
            self.panes.say_test_pane(pane, AgentState::Done, Some("omp"), Some("ready"));
        }
        if up.is_zero() {
            self.panes.feed_test_pane(pane, &ready);
        }
        let helpers = Arc::clone(self);
        std::thread::spawn(move || {
            if !up.is_zero() {
                std::thread::sleep(up);
                helpers.panes.feed_test_pane(pane, &ready);
            }
            if first {
                helpers.at_work(pane);
            }
            // A prompt that is typed to a Thread is a paste; the Return after it is not another turn.
            while let Ok(bytes) = typed.recv_timeout(crate::testkit::slack_for(Duration::from_secs(12))) {
                if bytes.starts_with(b"\x1b[200~") {
                    helpers.at_work(pane);
                }
            }
        });
        pane
    }

    fn at_work(&self, pane: u32) {
        let began = Instant::now();
        self.panes.say_test_pane(pane, AgentState::Working, Some("omp"), None);
        std::thread::sleep(TURN);
        // Written down before it is said, so that whoever waits for the end finds the turn there.
        locked(&self.turns).push((pane, began, Instant::now()));
        self.panes.say_test_pane(pane, AgentState::Done, Some("omp"), Some("done"));
    }

    fn turns(&self) -> Vec<(u32, Instant, Instant)> {
        locked(&self.turns).clone()
    }

    /// `cursio agent start --prompt P -- omp`, from the pane there is when it has opened it: the decision that `agent_start` takes, then its tail.
    fn start(self: &Arc<Helpers>, rest: &[&str]) -> Result<i32, String> {
        let prompt = rest.iter().position(|word| *word == "--prompt").map(|at| rest[at + 1]).expect("a start with a prompt");
        let wait = rest.contains(&"--wait");
        let goes_with_it = !self.typed_once_up && prompt_goes_with_the_start(true, false, wait, prompt, true, true);
        let pane = self.open_helper(goes_with_it, UP);
        finish_prompted_start(&mut self.line(), Some(1), pane, prompt, (wait, None), &pane.to_string(), goes_with_it, Mark::Helper)
    }

    /// `cursio agent prompt [--wait] -- PANE -`, with the prompt on its standard input.
    fn prompt(&self, rest: &[&str], text: &str) -> Result<i32, String> {
        let wait = rest.contains(&"--wait");
        let pane = rest[rest.iter().position(|word| *word == "--").expect("a pane") + 1].parse().expect("a number");
        prompt_agent_from(&mut self.line(), Some(1), pane, text, wait, Some(Duration::from_secs(20)))
    }

    /// `cursio wait -- PANES`: all of them done, or waiting for the person, or ended.
    fn wait(&self, rest: &[&str]) -> Result<i32, String> {
        let targets: Vec<u32> = rest[rest.iter().position(|word| *word == "--").expect("panes") + 1..].iter().map(|word| word.parse().expect("a number")).collect();
        let ready = [WaitState::Idle, WaitState::Blocked, WaitState::Exited, WaitState::Stalled];
        wait_rich_from(&mut self.line(), Some(1), &targets, &ready, false, Some(Duration::from_secs(20)), false)
    }
}

impl Runner for Arc<Helpers> {
    fn run(&self, call: &Call, _: &Cancel) -> Outcome {
        let words: Vec<&str> = call.argv.iter().map(String::as_str).collect();
        let done = match words.as_slice() {
            ["agent", "start", rest @ ..] => self.start(rest),
            ["agent", "prompt", rest @ ..] => self.prompt(rest, call.stdin.as_deref().unwrap_or_default()),
            ["wait", rest @ ..] => self.wait(rest),
            other => panic!("a call that the stand-in does not carry out: {other:?}"),
        };
        match done {
            Ok(code) => outcome(code, "ok\n", ""),
            Err(why) => outcome(1, "", &why),
        }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        Vec::new()
    }
}

/// A client that sends a call only when the answer to the one before has come, as omp does. The answers, and for each call how long after the first was
/// sent its answer came.
fn one_after_the_other(server: &Arc<Server>, calls: &[(&str, Value)]) -> (Vec<Value>, Vec<Duration>) {
    let sink = Sink::default();
    let (send, lines) = mpsc::channel();
    let serving = {
        let (server, sink) = (Arc::clone(server), sink.clone());
        std::thread::spawn(move || {
            let input = std::io::BufReader::new(Arrives { lines, held: Vec::new(), at: 0 });
            serve(&server, input, Box::new(sink), Duration::from_secs(1));
        })
    };
    let started = Instant::now();
    let mut ends = Vec::new();
    for (at, (name, arguments)) in calls.iter().enumerate() {
        let id = at as i64 + 1;
        let asked = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
        send.send(asked.to_string()).unwrap();
        until("the answer to the call", || sink.lines().iter().any(|line| line["id"] == id));
        ends.push(started.elapsed());
    }
    drop(send);
    serving.join().unwrap();
    (sink.lines(), ends)
}

fn no_call_failed(answers: &[Value]) {
    for answer in answers {
        assert!(answer["result"]["isError"] != true, "a call failed: {answer}");
        assert!(answer["error"].is_null(), "a call was refused: {answer}");
    }
}

// Not on Windows: the first message does not go with the start there (`prompt_goes_with_the_start` is off, and the stand-in's `start` asks it), so each start waits for its Thread to
// come up, one after the other, which is the way that the test below this one counts and that this one says a start does not have. It means something where the message goes with the start.
#[cfg(not(windows))]
#[test]
fn two_starts_with_a_prompt_from_a_client_that_waits_for_each_answer_end_within_one_coming_up_time_and_a_second() {
    let helpers = Helpers::new(false);
    let (answers, ends) = one_after_the_other(
        &helpers.tools(),
        &[
            ("agent_start", json!({ "command": "omp", "prompt": "read the left half" })),
            ("agent_start", json!({ "command": "omp", "prompt": "read the right half" })),
            ("pane_wait", json!({ "panes": ["2", "3"] })),
        ],
    );
    no_call_failed(&answers);
    let margin = crate::testkit::slack_for(Duration::from_secs(1));
    assert!(ends[1] < UP + margin, "the two starts took {:?}: a start waits for its Thread to come up ({UP:?}) and the next one begins after that", ends[1]);
    assert!(ends[2] < UP + TURN + margin, "the start of both and the wait for both took {:?}, more than one coming up and one turn", ends[2]);
    let turns = helpers.turns();
    assert_eq!(turns.len(), 2, "each helper did its turn: {turns:?}");
}

#[test]
fn the_same_two_starts_typed_once_each_thread_is_up_add_the_two_coming_up_times_which_is_what_the_guard_keeps_away() {
    let helpers = Helpers::new(true);
    let (answers, ends) = one_after_the_other(
        &helpers.tools(),
        &[
            ("agent_start", json!({ "command": "omp", "prompt": "read the left half" })),
            ("agent_start", json!({ "command": "omp", "prompt": "read the right half" })),
            ("pane_wait", json!({ "panes": ["2", "3"] })),
        ],
    );
    no_call_failed(&answers);
    assert!(ends[0] >= UP, "the first start came back before its Thread was up: {:?}", ends[0]);
    assert!(ends[1] >= UP * 2, "the second start began before the first was answered: {:?}", ends[1]);
    assert!(ends[2] >= UP * 2 + TURN, "{:?}", ends[2]);
}

#[test]
fn two_prompts_without_wait_and_one_wait_for_both_are_one_turn_and_with_wait_each_holds_the_next_back() {
    // The text of `agent_prompt` tells a Manager to leave `wait` out of each call and to make ONE `pane_wait`, because omp holds the next call back.
    let helpers = Helpers::new(false);
    let (first, second) = (helpers.open_helper(false, Duration::ZERO), helpers.open_helper(false, Duration::ZERO));
    let (answers, _) = one_after_the_other(
        &helpers.tools(),
        &[
            ("agent_prompt", json!({ "pane": first.to_string(), "prompt": "read the left half" })),
            ("agent_prompt", json!({ "pane": second.to_string(), "prompt": "read the right half" })),
            ("pane_wait", json!({ "panes": [first.to_string(), second.to_string()] })),
        ],
    );
    no_call_failed(&answers);
    let turns = helpers.turns();
    assert_eq!(turns.len(), 2, "{turns:?}");
    let (earlier, later) = if turns[0].1 <= turns[1].1 { (turns[0], turns[1]) } else { (turns[1], turns[0]) };
    assert!(later.1 < earlier.2, "the second helper began only after the first had done: the turns were run one after the other, not as one");

    let helpers = Helpers::new(false);
    let (first, second) = (helpers.open_helper(false, Duration::ZERO), helpers.open_helper(false, Duration::ZERO));
    let (answers, ends) = one_after_the_other(
        &helpers.tools(),
        &[
            ("agent_prompt", json!({ "pane": first.to_string(), "prompt": "read the left half", "wait": true })),
            ("agent_prompt", json!({ "pane": second.to_string(), "prompt": "read the right half", "wait": true })),
        ],
    );
    no_call_failed(&answers);
    assert!(ends[1] >= TURN * 2, "the second call was sent before the first was answered: {:?}", ends[1]);
    let turns = helpers.turns();
    assert_eq!(turns.len(), 2, "{turns:?}");
    let (earlier, later) = if turns[0].1 <= turns[1].1 { (turns[0], turns[1]) } else { (turns[1], turns[0]) };
    assert!(later.1 >= earlier.2, "a call with wait holds the next one back: the second helper began at {:?} and the first ended at {:?}", later.1, earlier.2);
}
