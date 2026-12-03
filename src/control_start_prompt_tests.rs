// What `agent start --prompt` waits for before it says the prompt (`wait_until_up_from`, then `prompt_agent_from`). A Thread
// (`cursio acp`) is up when it says it is ready, a line on its screen that the engine prints at `Hello { ready }`; a program in
// its own screen has no such word and is up when its screen has stopped changing. The unit test of the engine side of this, with
// the real engine in the loop, is `acp::tests::start_prompt`. The last tests here are of what `agent prompt` waits for
// (`wait_for_thread_to_be_up`, b90): a Thread that has printed nothing yet, and nothing else.

/// A pane (number 2) whose foreground program is `process`, with `shown` on its screen, and a call of `agent_start_prompt_from`
/// on it that runs on a thread of its own, as the command does. `thread` says whether the server counts the pane a Thread. What
/// the call writes into the pane comes out of the receiver, in the order it was written; the handle is the call's answer.
fn start_with_prompt(
    process: &str,
    thread: bool,
    shown: &str,
    prompt: &'static str,
) -> (std::sync::Arc<crate::server::Server>, std::sync::mpsc::Receiver<Vec<u8>>, std::thread::JoinHandle<Done>) {
    use crate::os_socket::Stream as UnixStream;
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let written = server.add_test_pane(2, Some(1), process, thread.then_some("agent"));
    server.feed_test_pane(2, shown);
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let call = std::thread::spawn(move || {
        let mut line = Line::over(client_stream).unwrap();
        agent_start_prompt_from(&mut line, None, 2, prompt, false, Some(Duration::from_secs(3)))
    });
    (server, written, call)
}

#[test]
fn a_thread_that_has_not_said_it_is_ready_is_not_given_the_prompt_however_still_its_screen_is() {
    // The command the shell was given is on the screen and `cursio` is in front, but the program has printed nothing yet:
    // it is slow to start (a first run of a copy of the binary, a machine that is busy). Its screen is as still as a finished
    // program's, and a prompt said now is typed before the engine reads keys, which drops what it is not ready for.
    let (server, written, call) = start_with_prompt("cursio", true, "% \"$CURSIO_BIN\" acp -- agent\r\n", "do the work");
    std::thread::sleep(SETTLE + POLL + Duration::from_millis(400));
    assert!(
        written.try_recv().is_err(),
        "the prompt was said to a Thread that had printed nothing: the engine drops it while it starts"
    );
    // It starts to print, and it is still not ready.
    server.feed_test_pane(2, "\x1b[?2004hstarting agent\u{2026}\r\n");
    std::thread::sleep(POLL * 2);
    assert!(written.try_recv().is_err(), "the prompt was said to a Thread that is starting");
    // The line the engine prints when it is ready is what lets the prompt through, as a paste (the engine asked for them).
    server.feed_test_pane(2, "Agent \u{b7} ~/p\r\nCtrl-C stops what it is doing \u{b7} Ctrl-D leaves\r\n");
    let said = written.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("the prompt is said when the Thread is ready");
    assert_eq!(said, b"\x1b[200~do the work\x1b[201~");
    assert_eq!(call.join().unwrap(), Ok(0));
}

#[test]
fn a_thread_that_cannot_start_ends_the_call_with_its_own_error_and_no_prompt() {
    let (server, written, call) = start_with_prompt("cursio", true, "% \"$CURSIO_BIN\" acp -- agent\r\n", "do the work");
    std::thread::sleep(POLL * 2);
    server.feed_test_pane(2, "\x1b[?2004hstarting agent\u{2026}\r\n\u{2717} agent is not signed in\r\n");
    let ended = call.join().unwrap();
    assert_eq!(ended, Err("agent is not signed in".to_string()));
    assert!(written.try_recv().is_err(), "a prompt was said to a Thread that failed to start");
}

#[test]
fn a_program_in_its_own_screen_is_given_the_prompt_when_its_screen_has_been_still() {
    // A Terminal pane has no `Hello` and no line that says it is ready: the old rule stays for it.
    let (_server, written, call) = start_with_prompt("codex", false, "OpenAI Codex\r\n> \r\n", "do the work");
    let said = written.recv_timeout(SETTLE * 4).expect("the prompt is said to a program whose screen is still");
    assert_eq!(said, b"do the work");
    assert_eq!(call.join().unwrap(), Ok(0));
}

#[test]
fn a_thread_is_known_by_the_name_cursio_and_by_the_name_of_a_build_that_starts_with_it() {
    // A Mac, and a Cursio that is on a Computer's PATH, run a Thread as `cursio`. A Computer that Cursio updated runs the build that
    // its link `current` points at (`remote_update::file_of`), and a program is named by the last part of its path: `cursio-<build>`.
    // Linux's name of a process is cut at 15 characters, and is the name when the arguments of the program cannot be read.
    for name in ["cursio", "cursio-9d8b40f12", "cursio-9d8b40f12+0f0f0f0", "cursio-9d8b40f1"] {
        assert!(is_thread_program(name), "{name}");
    }
    // b104: the name is the one rule of every place that asks (`remote_update::is_cursio_program`): `cursio`, or the file of a BUILD, which
    // is `cursio-` and an id that `build.rs` writes, and not any name that starts with `cursio-` (b88 took those: a program of a person's
    // own called `cursio-notes` was waited for as a Thread until the ceiling, and so would cargo's test binary, `cursio-<16 digits>`).
    // `cursio-linux-x86_64`, which b88 took, is the program that `bundle.sh` makes for a Computer: it is sent and kept as `cursio-<build>`,
    // and nothing runs under its own name, so it is no Thread's any more.
    for name in [
        "cursiox", "my-cursio", "xcursio-9d8b40f12", "cursi", "zsh", "claude", "codex", "node",
        "cursio-notes", "cursio-585a734bdabb9712", "cursio-linux-x86_64",
    ] {
        assert!(!is_thread_program(name), "{name}");
    }
}

#[test]
fn a_thread_that_a_mac_computer_runs_through_its_link_is_a_thread_for_the_wait_and_a_program_called_current_is_not() {
    // The `process` of a pane is what `procinfo::friendly_name` says of the arguments of its program: the last part of the first, which
    // for a Cursio that a Mac Computer was run through is `current`, the link (`current_exe` says the link there, and the server gives its panes
    // `CURSIO_BIN` as that path). `is_thread_program` has only that name, so the name has to say Cursio where the path still could (b129).
    let words = |program: &str| -> Vec<String> { [program, "acp", "--name", "omp", "--", "omp", "acp"].map(String::from).to_vec() };
    for program in ["/Users/me/.cursio/bin/current", "/home/me/.cursio/bin/current"] {
        let process = crate::procinfo::friendly_name(&words(program), "cursio-9d8b40f1");
        assert!(is_thread_program(&process), "{program}: {process}");
    }
    // A program that is only called `current` is no Thread, and nothing but the name is known of it once the path is cut.
    for program in ["current", "./current", "/usr/local/bin/current", "/Users/me/.cursio/current"] {
        let process = crate::procinfo::friendly_name(&words(program), "current");
        assert!(!is_thread_program(&process), "{program}: {process}");
    }
    assert!(!is_thread_program("current"));
}

#[test]
fn a_program_that_only_has_the_word_cursio_in_its_name_is_given_the_prompt_as_a_program_in_its_own_screen_is() {
    // All are started at once, and none is a Thread: each is given the prompt, as plain keys, once its screen has been still. (b104:
    // `cursio-notes` is one of them. It was waited for as a Thread, whose ready line it never prints, until the ceiling.)
    let names = ["cursiox", "my-cursio", "cursio-notes"];
    let started = names.map(|name| start_with_prompt(name, false, "tool v1\r\n> \r\n", "do the work"));
    for (name, (_server, written, call)) in names.into_iter().zip(started) {
        let said = written.recv_timeout(SETTLE * 4).unwrap_or_else(|_| panic!("the prompt is said to {name}, a program whose screen is still"));
        assert_eq!(said, b"do the work");
        assert_eq!(call.join().unwrap(), Ok(0));
    }
}

/// What a Thread that has said nothing shows: the command that was typed into its shell.
const SILENT: &str = "% \"$CURSIO_BIN\" acp -- agent\r\n";
/// What a Thread shows when it asks for pastes and says it is starting, and then what it prints when it is ready.
const STARTING: &str = "\x1b[?2004hstarting agent\u{2026}\r\n";
const READY: &str = "Agent \u{b7} ~/p\r\nCtrl-C stops what it is doing \u{b7} Ctrl-D leaves\r\n";
/// What the pane shows while a Thread has handed its terminal to an agent's sign-in: the pastes are off, and the Thread's own screen is
/// not drawn again until the sign-in is done.
const SIGNING_IN: &str = "% \"$CURSIO_BIN\" acp -- agent\r\n\x1b[?2004hstarting agent\u{2026}\r\n\x1b[?2004lSign in to Agent: open the link\r\n";

/// What is written into a pane comes out of one of these, in the order it was written.
type Written = std::sync::mpsc::Receiver<Vec<u8>>;
/// The server, what is written into the Manager's pane (1) and into the Thread's pane (2), and a connection to the server.
type ThreadPane = (std::sync::Arc<crate::server::Server>, Written, Written, Line);

/// A pane (number 2, under the Manager) that is run as `process`, with `shown` on its screen and, when `at_work`, a state that it has
/// told. The server counts it a Thread (`Pane::chat`) whatever its name, and says so on the wire (`PaneInfo::thread`, b5050): the wait of
/// `agent prompt` reads that word first and the name of the program only where the server says nothing.
fn thread_pane(process: &str, shown: &str, at_work: bool) -> ThreadPane {
    pane_run_as(process, shown, at_work, true)
}

/// The same pane, which the server made for a Thread (`thread`) or did not make for one: a program in its own screen has no key of a Thread,
/// says nothing of one, and is told from a Thread by its name alone.
fn pane_run_as(process: &str, shown: &str, at_work: bool, thread: bool) -> ThreadPane {
    use crate::os_socket::Stream as UnixStream;
    let server = crate::server::Server::new_test_server();
    let manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let written = server.add_test_pane(2, Some(1), process, thread.then_some("agent"));
    server.feed_test_pane(2, shown);
    if at_work {
        server.say_test_pane(2, AgentState::Working, Some("agent"), None);
    }
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    (server, manager, written, Line::over(client_stream).unwrap())
}

/// What `wait_for_thread_to_be_up` says of a pane, and how long it took to.
fn waited(line: &mut Line, pane: u32, within: Duration) -> (Result<(), String>, Duration) {
    let began = Instant::now();
    let said = wait_for_thread_to_be_up(line, pane, within);
    (said, began.elapsed())
}

#[test]
fn agent_prompt_types_at_once_into_a_pane_that_is_up_or_is_not_a_thread() {
    // What each is: the program, its screen, whether it has told its state, and whether the server made its pane for a Thread.
    let panes = [
        // A Thread that shows the line it prints when it is ready.
        ("cursio", READY, false, true),
        // A Thread that has told its state was up, whatever its screen shows now: the ready line may have scrolled away.
        ("cursio", SILENT, true, true),
        // A program in its own screen has no such line, and is not waited for here. Mended to the new fact (b5050): this stand-in was a Thread's pane
        // too and was typed into at once only for its name; the server says which panes it made for a Thread, and this one it did not.
        ("codex", "% codex\r\n", false, false),
    ];
    for (process, shown, at_work, thread) in panes {
        let (_server, _manager, written, mut line) = pane_run_as(process, shown, at_work, thread);
        // With a ceiling of 30 s, a wait that held would end only there.
        let (said, took) = waited(&mut line, 2, Duration::from_secs(30));
        assert_eq!(said, Ok(()), "{process} {shown:?} at work: {at_work}");
        assert!(took < Duration::from_secs(5), "{process} {shown:?} at work: {at_work}: it waited {took:?}");
        assert!(written.try_recv().is_err(), "the wait types nothing");
    }
    // A pane that is not there is not waited for either: what `say` makes of it is its own word.
    let (_server, _manager, _written, mut line) = thread_pane("cursio", SILENT, false);
    assert_eq!(waited(&mut line, 9, Duration::from_secs(30)).0, Ok(()));
}

#[test]
fn agent_prompt_says_the_prompt_at_once_to_a_thread_that_is_up_and_to_a_program_that_is_not_a_thread() {
    // Mended to the new fact (b5050) as the test above is: the pane of `codex` is one that the server did not make for a Thread.
    for (process, shown, thread) in [("cursio", READY, true), ("codex", "% codex\r\n", false)] {
        let (_server, _manager, written, mut line) = pane_run_as(process, shown, false, thread);
        let began = Instant::now();
        let said = prompt_agent_once_up((&mut line, None), 2, "do the work", false, None, false, false, false);
        assert_eq!(said, Ok(0), "{process}");
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), crate::control::COMING_UP), "{process}: it waited {:?}", began.elapsed());
        let typed = written.recv_timeout(SETTLE * 4).expect("the prompt is said to a pane that is up");
        assert_eq!(typed, b"do the work", "{process}");
    }
}

#[test]
fn agent_prompt_refuses_the_pane_that_the_caller_runs_in_before_it_waits_for_it() {
    // A Manager's own pane is a Thread, and a Thread that has told nothing is waited for: the refusal comes first, and not after COMING_UP.
    let (_server, _manager, written, mut line) = thread_pane("cursio", SILENT, false);
    let began = Instant::now();
    let refused = prompt_agent_once_up((&mut line, Some(2)), 2, "do the work", false, None, false, false, false).unwrap_err();
    assert!(refused.contains("is the pane you are running in"), "{refused}");
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), crate::control::COMING_UP), "it waited {:?} before it refused", began.elapsed());
    assert!(written.try_recv().is_err(), "something was typed into the caller's own pane");
}

#[test]
fn agent_prompt_waits_for_a_thread_that_has_printed_nothing_until_it_says_it_is_ready() {
    let (server, _manager, written, mut line) = thread_pane("cursio", SILENT, false);
    let call = std::thread::spawn(move || waited(&mut line, 2, Duration::from_secs(20)));
    // Nothing comes of it while the Thread is silent (it is slow to start), nor while it is only starting.
    std::thread::sleep(SETTLE + POLL);
    assert!(!call.is_finished(), "the wait ended while the Thread had printed nothing");
    server.feed_test_pane(2, STARTING);
    std::thread::sleep(POLL * 3);
    assert!(!call.is_finished(), "the wait ended while the Thread was starting");
    server.feed_test_pane(2, READY);
    let (said, took) = call.join().unwrap();
    assert_eq!(said, Ok(()));
    assert!(took >= SETTLE, "it ended after {took:?}, before the ready line");
    assert!(written.try_recv().is_err(), "the wait types nothing");
}

#[test]
fn agent_prompt_waits_for_a_pane_that_the_server_made_for_a_thread_whatever_its_program_is_called() {
    // The name of the program is a guess (`is_thread_program`): a Cursio that a Computer runs under a name of its own, or a copy that a person
    // renamed, is no `cursio` to the command line. The server made the pane for a Thread, and it says so (`PaneInfo::thread`, b5050).
    for process in ["node", "current", "my-thread"] {
        let (server, _manager, written, mut line) = thread_pane(process, SILENT, false);
        let (said, _) = waited(&mut line, 2, Duration::from_millis(600));
        assert_eq!(said, Err("the program did not come up (is it installed?)".to_string()), "{process}: a Thread that has printed nothing is waited for");
        // It says that it is ready, and the wait is over at once.
        server.feed_test_pane(2, READY);
        let (said, took) = waited(&mut line, 2, Duration::from_secs(30));
        assert_eq!(said, Ok(()), "{process}");
        assert!(took < Duration::from_secs(5), "{process}: it waited {took:?} for a Thread that was ready");
        assert!(written.try_recv().is_err(), "the wait types nothing");
    }
    // A shell in front is no Thread's program, whatever the pane was made for (the typed line has not started it, or it has ended): not waited for, as before.
    let (_server, _manager, _written, mut line) = thread_pane("zsh", SILENT, false);
    let (said, took) = waited(&mut line, 2, Duration::from_secs(30));
    assert_eq!(said, Ok(()));
    assert!(took < Duration::from_secs(5), "it waited {took:?} for a shell");
}

#[test]
fn agent_start_with_a_prompt_does_not_say_it_to_a_thread_that_is_not_ready_whatever_its_program_is_called() {
    // The same fact for `wait_until_up_from`: a screen that has stopped changing is the sign of a program in its own screen, and a Thread under a name that is
    // not `cursio` has a screen that is as still while it starts. What it is given waits for the line that it prints when it is ready, as it does for one called `cursio`.
    let (server, written, call) = start_with_prompt("node", true, SILENT, "do the work");
    std::thread::sleep(SETTLE + POLL + Duration::from_millis(400));
    assert!(written.try_recv().is_err(), "the prompt was said to a Thread that had printed nothing: its program is not called cursio");
    server.feed_test_pane(2, STARTING);
    std::thread::sleep(POLL * 2);
    assert!(written.try_recv().is_err(), "the prompt was said to a Thread that is starting");
    server.feed_test_pane(2, READY);
    let said = written.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("the prompt is said when the Thread is ready");
    assert_eq!(said, b"\x1b[200~do the work\x1b[201~");
    assert_eq!(call.join().unwrap(), Ok(0));
}

#[test]
fn agent_prompt_does_not_wait_for_a_thread_that_failed_to_start_and_says_why() {
    let (server, _manager, written, mut line) = thread_pane("cursio", SILENT, false);
    server.feed_test_pane(2, STARTING);
    server.feed_test_pane(2, "\u{2717} agent is not signed in\r\n");
    let (said, took) = waited(&mut line, 2, Duration::from_secs(30));
    assert_eq!(said, Err("agent is not signed in".to_string()));
    assert!(took < Duration::from_secs(5), "it waited {took:?}");
    assert!(written.try_recv().is_err(), "a prompt was said to a Thread that failed to start");
}

#[test]
fn agent_prompt_gives_up_on_a_thread_that_never_says_it_is_ready_and_does_not_close_its_pane() {
    // A Thread in sign-in, before it has told the server anything: it said it was starting, took the pastes off for the sign-in
    // (`PASTE_OFF`), and is ready when the sign-in is done. The wait must end, and in the words that `agent start` has for a program that
    // did not come up; the pane is a person's to sign in in, so it is left open (`wait_until_up_from` closes the pane it gives up on),
    // and nothing is typed into the sign-in.
    let (_server, _manager, written, mut line) = thread_pane("cursio", SIGNING_IN, false);
    let (said, took) = waited(&mut line, 2, Duration::from_millis(900));
    assert_eq!(said, Err("the program did not come up (is it installed?)".to_string()));
    assert!(took >= Duration::from_millis(900), "it gave up after {took:?}");
    assert!(panes_of(&mut line).unwrap().iter().any(|pane| pane.id == 2), "the pane was closed");
    assert!(written.try_recv().is_err(), "something was typed into the sign-in");
}

#[test]
fn agent_prompt_does_not_hold_a_thread_that_waits_for_a_sign_in_and_has_said_so() {
    // What the engine does when an agent wants a sign-in is to tell `Waiting` ("Sign in: ...", `acp/engine/session.rs`) and then to hand
    // the terminal over. A Thread that has told its state is not waited for, so the wait does not hang on a sign-in, and a prompt is said
    // as it was before b90: into the sign-in, where the engine drops it. A person signs in first; the wait above is for the moment
    // before that is told.
    let (server, _manager, written, mut line) = thread_pane("cursio", SIGNING_IN, false);
    server.say_test_pane(2, AgentState::Waiting, Some("agent"), Some("Sign in: Agent"));
    let (said, took) = waited(&mut line, 2, Duration::from_secs(30));
    assert_eq!(said, Ok(()));
    assert!(took < Duration::from_secs(5), "it waited {took:?} for a sign-in");
    assert!(written.try_recv().is_err(), "the wait types nothing");
}
