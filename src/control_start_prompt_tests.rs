// What `agent start --prompt` waits for before it says the prompt (`wait_until_up_from`, then `prompt_agent_from`). A Thread
// (`cursio acp`) is up when it says it is ready, a line on its screen that the engine prints at `Hello { ready }`; a program in
// its own screen has no such word and is up when its screen has stopped changing. The unit test of the engine side of this, with
// the real engine in the loop, is `acp::tests::start_prompt`.

/// A pane (number 2) whose foreground program is `process`, with `shown` on its screen, and a call of `agent_start_prompt_from`
/// on it that runs on a thread of its own, as the command does. `thread` says whether the server counts the pane a Thread. What
/// the call writes into the pane comes out of the receiver, in the order it was written; the handle is the call's answer.
fn start_with_prompt(
    process: &str,
    thread: bool,
    shown: &str,
    prompt: &'static str,
) -> (std::sync::Arc<crate::server::Server>, std::sync::mpsc::Receiver<Vec<u8>>, std::thread::JoinHandle<Done>) {
    use std::os::unix::net::UnixStream;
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
    let said = written.recv_timeout(Duration::from_secs(3)).expect("the prompt is said when the Thread is ready");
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
    for name in ["cursio", "cursio-9d8b40f12", "cursio-9d8b40f1", "cursio-linux-x86_64"] {
        assert!(is_thread_program(name), "{name}");
    }
    // The name must START with `cursio-`, dash included: a program that only has the word in it is not a Thread's. (No program of this
    // repository is run as `cursio-<word>` and is not a Thread: `Cargo.toml` has one binary. A person's own `cursio-notes` would be
    // taken for one, and waited for as one until the ceiling.)
    for name in ["cursiox", "my-cursio", "xcursio-9d8b40f12", "cursi", "zsh", "claude", "codex", "node"] {
        assert!(!is_thread_program(name), "{name}");
    }
}

#[test]
fn a_program_that_only_has_the_word_cursio_in_its_name_is_given_the_prompt_as_a_program_in_its_own_screen_is() {
    // Both are started at once, and neither is a Thread: each is given the prompt, as plain keys, once its screen has been still.
    let started = ["cursiox", "my-cursio"].map(|name| start_with_prompt(name, false, "tool v1\r\n> \r\n", "do the work"));
    for (_server, written, call) in started {
        let said = written.recv_timeout(SETTLE * 4).expect("the prompt is said to a program whose screen is still");
        assert_eq!(said, b"do the work");
        assert_eq!(call.join().unwrap(), Ok(0));
    }
}
