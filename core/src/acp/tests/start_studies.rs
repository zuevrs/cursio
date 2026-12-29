//! Two studies of how a Thread's pane starts (fix53: b75 and b74). Each test here pins a FACT that a study found and that the report of
//! fix53 leans on, so that a change that moves one is seen here and not in the field. A test whose name begins `today_` pins what that
//! report recommends to mend: whoever mends it flips that one assertion and keeps the rest.
//!
//! b75: how a waiter knows that a pane is a Thread. `wire::PaneInfo` does not say it (the server does: `Pane::chat`), so
//! `control::wait_until_up_from` guesses it from the name of the program in front of the pane.
//! b74: what a Thread prints, in what order, at its start, and what reads that order.

use super::*;
use crate::control::{agent_start_prompt_from, prompt_agent_from};
use crate::server::{Line, Server};
use crate::wire::{PaneInfo, Reply, Request};
use crate::os_socket::Stream as UnixStream;
#[cfg(unix)]
use std::sync::atomic::AtomicBool;

/// What the oldest server says of a pane: the nine words that every build has said from the first, and nothing more. `more` is
/// added to the line as it stands, so that a test can say what a later build may add.
fn oldest_line(more: &str) -> String {
    format!(
        r#"{{"id":2,"pid":9,"cols":80,"rows":24,"scrollback":1000,"process":"cursio","cwd":null,"title":null,"exited":null{more}}}"#
    )
}

#[test]
fn a_pane_line_with_a_word_the_reader_does_not_know_reads_as_the_line_without_it() {
    // A line of the oldest build: everything that a later build added to `PaneInfo` reads as not said.
    let before: PaneInfo = serde_json::from_str(&oldest_line("")).unwrap();
    assert!(before.status.is_none() && before.name.is_none() && before.ports.is_empty() && before.children.is_empty());
    assert_eq!((before.parent, before.manager, before.tab), (None, false, None));
    // A build to come may say a word of its own, such as a flag of the pane (the flag that the pane is a Thread was one: `PaneInfo::thread`, b5050; a reader
    // from before it read the line as it did). This reader has never refused a word it did not know (no type of the wire is `deny_unknown_fields`), so the
    // line reads as it did, in `PaneInfo` and in each reply that carries a pane. That is what lets a flag be added with no new version of the wire
    // (`wire::VERSION` is checked for equality at `Hello`). Mended to the new fact (b5050): the word `thread` is a field of `PaneInfo` now, so the word that stands
    // for one to come is `a_flag_to_come`.
    let later = oldest_line(r#","a_flag_to_come":true,"another":{"a":[1,2,3]}"#);
    assert_eq!(serde_json::from_str::<PaneInfo>(&later).unwrap(), before);
    let reply = |text: String| -> Reply { serde_json::from_str(&text).unwrap() };
    assert_eq!(reply(format!(r#"{{"Panes":[{later}]}}"#)), Reply::Panes(vec![before.clone()]));
    assert_eq!(reply(format!(r#"{{"Appeared":{later}}}"#)), Reply::Appeared(before.clone()));
    assert_eq!(
        reply(format!(r#"{{"TabOpened":{{"tab":2,"panes":[{later}]}}}}"#)),
        Reply::TabOpened { tab: 2, name: None, panes: vec![before], layout: None, ratio: None, focus: false }
    );
}

#[test]
fn what_a_computer_that_was_brought_up_to_date_runs_a_thread_under_is_the_name_of_a_build() {
    // A Computer is started with the symlink `current`, which an update points at `cursio-<build>` (`remote::remote_script`,
    // `remote_update`), and the server there makes `CURSIO_BIN` of what it was run as (`current_exe`, which Linux resolves to the file the
    // link points at: no test on this kernel can show that step). A program's name is the last part of its path, so the Thread
    // that the pane runs there is `cursio-<build>`, which `is_thread_program` takes for a Thread since b88 (it knew only `cursio`).
    assert!(crate::remote::remote_command(None).contains(crate::remote_update::CURRENT));
    let file = crate::remote_update::file_of("9d8b40f12").unwrap();
    assert_eq!(file, "cursio-9d8b40f12");
    let run: Vec<String> = ["/home/me/.cursio/bin/cursio-9d8b40f12", "acp", "--", "claude"].map(String::from).to_vec();
    assert_eq!(crate::procinfo::friendly_name(&run, "?"), file);
    // On the Mac where the window is, and in a Cursio that was put on the PATH, the name is the plain one.
    let local: Vec<String> = ["/Applications/Cursio.app/Contents/MacOS/cursio", "acp", "--", "claude"].map(String::from).to_vec();
    assert_eq!(crate::procinfo::friendly_name(&local, "?"), "cursio");
}

/// What a call of `agent start --prompt` on its own thread answers.
type Call = std::thread::JoinHandle<Result<i32, String>>;

/// A Thread's pane (number 2, a child of the Manager, number 1) that is run as `process` and has printed only the command line that was
/// typed into its shell: it is slow to start. `agent start --prompt` is called on it from a thread of its own. What it writes into
/// the pane comes out of the receiver, in the order it was written.
fn start_a_silent_thread(process: &str) -> (std::sync::Arc<Server>, std::sync::mpsc::Receiver<Vec<u8>>, Call) {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let typed = server.add_test_pane(2, Some(1), process, Some("agent"));
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp -- agent\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let call = std::thread::spawn(move || {
        let mut line = Line::over(client_stream).unwrap();
        agent_start_prompt_from(&mut line, None, 2, "do the work", false, Some(Duration::from_secs(3)))
    });
    (server, typed, call)
}

#[test]
fn a_thread_that_is_named_by_its_build_is_waited_for_until_it_says_it_is_ready_and_its_prompt_is_pasted() {
    // THE HOLE of b75, mended by b88 (`control::is_thread_program` takes `cursio-<build>`). This test was
    // `today_a_thread_that_is_named_by_its_build_is_waited_for_by_its_screen_and_its_prompt_is_typed_into_the_silence`: the wait
    // took the Thread for a program in a screen of its own, which is up when the screen has stood still for `SETTLE`, so about
    // 1.7 s after the start it said the prompt as plain keys (the pane had not asked for pastes), and the engine drops plain keys
    // until it is ready (`what_is_typed_before_a_thread_is_up_is_lost_as_keys_and_kept_as_a_paste`). Now the pane is a Thread for
    // the wait as well, as it is under the name `cursio` (`start_prompt`, and the control tests of fix47): nothing is said for as
    // long as the screen is silent, and the prompt follows the ready line as a paste.
    let (server, typed, call) = start_a_silent_thread("cursio-9d8b40f12");
    assert!(
        typed.recv_timeout(Duration::from_millis(2500)).is_err(),
        "the prompt was said to a Thread that had printed nothing, because its name is the name of a build"
    );
    // The Thread starts (it asks for pastes and says it is starting), and then says that it is ready.
    server.feed_test_pane(2, "\x1b[?2004hstarting agent\u{2026}\r\n");
    server.feed_test_pane(2, "Agent \u{b7} ~/p\r\nCtrl-C stops what it is doing \u{b7} Ctrl-D leaves\r\n");
    let said = typed.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("the prompt is said when the Thread is ready");
    assert_eq!(said, b"\x1b[200~do the work\x1b[201~");
    assert_eq!(call.join().unwrap(), Ok(0));
}

// ---- b74: what a Thread's pane prints at its start, in what order, and what reads that order

/// The line that the wait of `agent start` looks for (`control::THREAD_READY`) and that the engine prints once its session is there.
const READY_WORDS: &str = "Ctrl-C stops what it is doing";

fn initialized(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
}

fn sessioned(talk: &mut Talk) {
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
}

fn told_ready(talk: &Talk) -> bool {
    talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. }))
}

#[test]
fn a_thread_says_it_is_starting_before_it_says_anything_and_says_it_is_ready_only_with_its_session() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    // What `Engine::start` does, in this order: the window is told that the Thread is there and not ready, the agent is asked to
    // initialize, and the one line on the screen is `starting <program>...`. Nothing says ready yet: a line that did would be a lie, and
    // it is the line that `agent start --prompt` takes for leave to say the prompt.
    assert!(matches!(talk.chat.as_slice(), [chat::Event::Hello { ready: false, .. }]), "{:?}", talk.chat);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    assert_eq!(talk.plain().trim(), "starting agent\u{2026}");
    // The agent is initialized: the session is asked for, and the Thread is still not ready.
    initialized(&mut talk);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert!(!told_ready(&talk) && !talk.plain().contains(READY_WORDS), "{:?} {:?}", talk.chat, talk.plain());
    // The session is there: now, and not before, it says so in the window's word and in the line that the wait reads. The engine reads
    // keys from here on as an engine that is idle (a prompt queued while it started is said first: `restore_queue`).
    sessioned(&mut talk);
    assert!(told_ready(&talk));
    assert!(talk.plain().contains(READY_WORDS), "{:?}", talk.plain());
}

#[test]
fn the_line_a_thread_prints_when_its_agent_ends_before_it_is_up_is_the_line_the_wait_reads() {
    // The writer is `Engine::fatal` (a cross mark and the words), the reader is `control::acp_start_error`. The wait of fix47 was tested with
    // a line typed by hand; here the line is the engine's own, put into the pane as a program's output is.
    let (server, typed, call) = start_a_silent_thread("cursio");
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.ev(Ev::Gone(Some(1)));
    assert!(talk.exit.is_some(), "the engine ends after a failure before its session");
    std::thread::sleep(Duration::from_millis(300));
    server.feed_test_pane(2, &talk.screen.replace('\n', "\r\n").replace("\r\r\n", "\r\n"));
    assert_eq!(call.join().unwrap(), Err("the agent ended (exit code 1)".to_string()));
    assert!(typed.try_recv().is_err(), "a prompt was said to a Thread that failed to start");
}

#[test]
fn today_a_prompt_for_a_thread_that_has_printed_nothing_is_typed_as_keys_and_one_that_has_asked_for_pastes_is_pasted() {
    // `Server::say` chooses between keys and a paste by what the pane's own screen has asked for (the emulator's bracketed-paste mode), and
    // not by `Pane::chat`, which the server also knows. A Thread asks for pastes in its first write (`PASTE_ON`, before `starting`...),
    // which comes after the agent was started: until then a prompt for a pane that is a Thread is keys, and the engine drops keys while it
    // starts. A change that has the server paste into a Thread it knows (or that has the Thread ask earlier) flips the first assertion.
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let silent = server.add_test_pane(2, Some(1), "cursio", Some("agent"));
    let asked = server.add_test_pane(3, Some(1), "cursio", Some("agent"));
    server.feed_test_pane(3, "\x1b[?2004h");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    prompt_agent_from(&mut line, None, 2, "do the work", false, Some(Duration::from_secs(3))).unwrap();
    prompt_agent_from(&mut line, None, 3, "do the work", false, Some(Duration::from_secs(3))).unwrap();
    assert_eq!(silent.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).unwrap(), b"do the work");
    assert_eq!(asked.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).unwrap(), b"\x1b[200~do the work\x1b[201~");
}

/// What a pane shows, as `cursio read` does.
pub(super) fn screen_of(server: &std::sync::Arc<Server>, pane: u32) -> String {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    match line.call(&Request::Read { pane, lines: 0, marked: false }).unwrap() {
        Reply::Text { text, .. } => text,
        other => panic!("not the text of a pane: {other:?}"),
    }
}

// b89 MENDED THIS PIN TO THE NEW FACT. It said that a Thread, which has a key, left only frames on its screen and no line that the wait can
// read, so that the wait of a Thread whose agent is not there ended at `COMING_UP` (40 s) with "did not come up". The key branch of
// `cli::run` prints the technical line after the frames now, as the branch with no key always did (`cli::say_failed_start`), and the screen
// holds it. `failed_start_screen` pins the wait itself.
#[test]
fn a_thread_that_cannot_run_its_agent_leaves_frames_and_the_technical_line_on_its_screen_and_the_wait_reads_the_line() {
    let error = std::io::Error::from(std::io::ErrorKind::NotFound);
    let (code, technical, events) = cli::spawn_failure_events(&chatty(), "/opt/fake/agent", &error);
    assert_eq!(code, 127);
    // The pane of a Thread has a key, so `run` writes the four events as frames, which are commands of the terminal that the window reads and
    // the screen does not show, and then the technical line on stderr. A terminal ends a line with CR LF.
    let (mut out, mut err) = (Vec::new(), Vec::new());
    cli::say_failed_start(&mut out, &mut err, Some(&key()), &events, &technical);
    let server = Server::new_test_server();
    let _pane = server.add_test_pane(2, None, "zsh", None);
    server.feed_test_pane(2, &String::from_utf8(out).unwrap());
    server.feed_test_pane(2, &String::from_utf8(err).unwrap().replace('\n', "\r\n"));
    let screen = screen_of(&server, 2);
    assert_eq!(screen.trim(), technical, "{screen:?}");
    // It is not a `✗` line (`Engine::fatal` writes those, and the engine never ran): the line that the wait reads in a pane that is back at its
    // shell is the one of `shell_start_error` (`cursio:` and `cannot run`).
    assert_eq!(crate::control::acp_start_error(&screen), None);
    assert_eq!(crate::control::shell_start_error(&screen), Some(technical.clone()));
    assert!(technical.starts_with("cursio: acp: cannot run /opt/fake/agent: "), "{technical}");
}

/// The times that `start_agent_mode` takes to start a stand-in program that waits for input, one at a time, sorted. Each is ended before the
/// next is started, with a pause between, so that the starts are not a burst.
#[cfg(unix)]
fn start_times(times: usize) -> Vec<Duration> {
    let command = vec!["/bin/cat".to_string()];
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let cwd = std::env::temp_dir();
    let mut took = Vec::new();
    for _ in 0..times {
        let began = Instant::now();
        let agent = cli::start_agent_mode(&command, &cwd, &tx, &backlog, false).expect("the stand-in starts");
        took.push(began.elapsed());
        cli::end_group(agent.pid, &rx);
        std::thread::sleep(Duration::from_millis(50));
    }
    took.sort();
    took
}

#[cfg(unix)]
fn load_averages() -> String {
    let mut load = [0.0_f64; 3];
    // SAFETY: fills the three numbers that it is given room for.
    let count = unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
    format!("{:?}", &load[..count.max(0) as usize])
}

#[cfg(unix)]
#[test]
#[ignore = "measures for the report of fix53 (b74): starts 24 stand-in programs, one at a time, and prints the times; run it by hand with --nocapture"]
fn how_long_a_thread_is_silent_in_its_own_process_before_its_first_byte() {
    // What `cursio acp` does between the start of `run` and its first write is `start_agent_mode` (the agent's environment, a look at the
    // accounts and at the tools, the start of the agent and its four threads), three more threads, and the start of the engine. The
    // first is measured here with a stand-in that only waits for input, and the last is a handful of microseconds. What goes by BEFORE
    // `run` (the exec of `cursio`, the loading of its libraries, the reading of its arguments) needs the binary, which this Mac does not
    // run (`tools/safebin`), so it is not here: it is owed to a machine that may start it.
    let summary = |times: &[Duration]| {
        format!("n={} min={:?} median={:?} max={:?}", times.len(), times[0], times[times.len() / 2], times[times.len() - 1])
    };
    let before = load_averages();
    let idle = start_times(12);
    let stop = AtomicBool::new(false);
    let loaded = std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            });
        }
        std::thread::sleep(Duration::from_millis(300));
        let took = start_times(12);
        stop.store(true, Ordering::Relaxed);
        took
    });
    let after = load_averages();
    let began = Instant::now();
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    let engine = began.elapsed();
    eprintln!("start_agent_mode, as the machine was: {}", summary(&idle));
    eprintln!("start_agent_mode, beside 8 busy threads: {}", summary(&loaded));
    eprintln!("Engine::new and Ev::Start: {engine:?}; load averages before {before}, after {after}");
}
