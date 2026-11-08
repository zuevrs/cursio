//! A Thread whose agent's program cannot be run says why on its own screen, and not only to the window (b89). `cursio acp` writes the four
//! events of that failure as frames, which a screen does not show, and since b89 the technical line (`cursio: acp: cannot run X: ...`) after
//! them, as a pane with no key has always had it. `agent start` waits on the screen of the pane it typed into, and ends at that line in its
//! words; with none it waited out `COMING_UP` (40 s) and said "did not come up (is it installed?)".

use super::start_studies::screen_of;
use super::*;
use crate::control::{shell_start_error, wait_until_up_from};
use crate::server::{Line, Server};
use crate::os_socket::Stream as UnixStream;

/// What `cursio acp` puts out when `program` is not there, for a pane with the key `key` (none: where a person typed it by hand), as the
/// technical line and the bytes of stdout and of stderr.
fn failed(key: Option<&chat::Token>, program: &str) -> (String, Vec<u8>, Vec<u8>) {
    let error = std::io::Error::from(std::io::ErrorKind::NotFound);
    let (_, technical, events) = cli::spawn_failure_events(&chatty(), program, &error);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    cli::say_failed_start(&mut out, &mut err, key, &events, &technical);
    (technical, out, err)
}

#[test]
fn a_pane_with_a_key_gets_the_frames_and_then_the_line_and_one_with_none_gets_the_line_alone() {
    let (technical, out, err) = failed(Some(&key()), "/opt/fake/agent");
    assert!(technical.starts_with("cursio: acp: cannot run /opt/fake/agent: "), "{technical}");
    // The window's way is as it was: the four events, as frames, on stdout.
    let error = std::io::Error::from(std::io::ErrorKind::NotFound);
    let (_, _, events) = cli::spawn_failure_events(&chatty(), "/opt/fake/agent", &error);
    let frames: String = events.iter().map(|event| chat::event_command(&key(), event)).collect();
    assert_eq!(String::from_utf8(out).unwrap(), frames);
    // And the line that every pane has is on stderr, once, whole.
    assert_eq!(String::from_utf8(err).unwrap(), format!("{technical}\n"));
    // A pane that has no key (a person typed `cursio acp` by hand) is told no conversation, and has the line as it had.
    let (same, out, err) = failed(None, "/opt/fake/agent");
    assert_eq!(same, technical);
    assert!(out.is_empty(), "{out:?}");
    assert_eq!(String::from_utf8(err).unwrap(), format!("{technical}\n"));
}

#[test]
fn the_wait_of_agent_start_ends_at_the_line_of_a_thread_that_could_not_run_its_agent() {
    let (technical, out, err) = failed(Some(&key()), "/opt/fake/agent");
    // What the pane shows: the shell, the line that was typed into it, the frames of the Thread (which draw nothing) and then the line
    // that `cursio acp` printed as it ended, with the shell back in front of the pane. A terminal ends a line with CR LF.
    let server = Server::new_test_server();
    let _pane = server.add_test_pane(2, None, "zsh", None);
    server.feed_test_pane(2, "% \"$CURSIO_BIN\" acp --name agent -- /opt/fake/agent\r\n");
    server.feed_test_pane(2, &String::from_utf8(out).unwrap());
    server.feed_test_pane(2, &String::from_utf8(err).unwrap().replace('\n', "\r\n"));
    let screen = screen_of(&server, 2);
    // The wait reads this line and no other: it is checked before the wait so that a screen with no line fails here, at once, and not
    // after the 40 s that the wait would be given.
    assert_eq!(shell_start_error(&screen), Some(technical.clone()), "{screen:?}");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    let began = Instant::now();
    assert_eq!(wait_until_up_from(&mut line, None, 2), Err(technical));
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(40)), "the wait ended at the line, not at its limit: {:?}", began.elapsed());
}
