//! What the command line says of `cursio restart` (`build81`, f6): the number it prints, the usage line that says what it does and what it refuses,
//! and that a server which did not say `restart` in its welcome is known for one that cannot be sent the request (`Line::serves`, which `restart`
//! asks before it sends). The server's own side, the refusals and the real shell are `server_restart_tests.rs`.

use super::*;
use crate::wire::{VERSION, control, read_raw};
use std::io::Write as _;
use crate::os_socket::Stream as UnixStream;

#[test]
fn the_json_has_the_new_number_as_pane_and_the_old_one_beside_it() {
    assert_eq!(restarted_json(4, 9), json!({ "pane": 9, "restarted": 4 }));
}

#[test]
fn the_usage_says_what_restart_does_and_what_it_refuses_and_it_is_a_command_of_the_line() {
    let said: String = USAGE.lines().skip_while(|line| !line.contains("cursio restart")).take(4).collect::<Vec<_>>().join(" ");
    assert!(said.contains("[--json] PANE"), "{said}");
    assert!(said.contains("fresh one in the same folder, place and name"), "{said}");
    assert!(said.contains("which is not the old one"), "the number changes, and the line says so: {said}");
    assert!(said.contains("A pane where an agent runs, or a Thread, is refused"), "{said}");
    assert!(run_known("restart"), "the binary hands the word to this module");
    assert!(!said.contains("tab new"), "the entry ends before the next command's: {said}");
}

#[test]
fn the_words_for_an_older_server_name_the_request_and_the_way_out() {
    assert!(OLDER_SERVER_FOR_RESTART.contains("`restart`"), "{OLDER_SERVER_FOR_RESTART}");
    assert!(OLDER_SERVER_FOR_RESTART.contains("Quit and End All Panes"), "{OLDER_SERVER_FOR_RESTART}");
}

/// A line to a stand-in server that greets with these `reads` and then says nothing, as the server of an older build does.
fn line_greeted_with(reads: &[&str]) -> Line {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let reads: Vec<String> = reads.iter().map(|word| word.to_string()).collect();
    std::thread::spawn(move || {
        let mut stream = server_stream;
        let mut hello = std::io::BufReader::new(stream.try_clone().unwrap());
        let _ = read_raw(&mut hello);
        let welcome = Reply::Welcome {
            version: VERSION,
            server_id: 7,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: true,
            wake: None,
            park: true,
            reads,
            build: None,
        };
        let _ = stream.write_all(&control(&welcome));
        // The stream stays open until the line is dropped.
        let mut rest = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stream, &mut rest);
    });
    Line::over(client_stream).unwrap()
}

#[test]
fn a_line_knows_from_the_welcome_whether_the_server_reads_restart() {
    let before_the_floats = line_greeted_with(&[]);
    assert!(!before_the_floats.serves(crate::wire::READS_RESTART), "a server that says nothing is old: it would hang up on the request");
    let before_restart = line_greeted_with(&["float"]);
    assert!(before_restart.serves(crate::wire::READS_FLOAT) && !before_restart.serves(crate::wire::READS_RESTART), "the build before this one");
    let this = line_greeted_with(&["float", "restart"]);
    assert!(this.serves(crate::wire::READS_RESTART) && this.serves(crate::wire::READS_FLOAT));
}

#[test]
fn a_line_to_a_server_of_this_build_serves_restart_and_the_refusals_come_back_in_words() {
    let server = crate::server::Server::new_test_server();
    let _agent = server.add_test_pane(2, None, "claude", None);
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    assert!(line.serves(crate::wire::READS_RESTART), "the real server says it in its welcome");
    match line.call(&Request::Restart { pane: 2 }).unwrap() {
        Reply::Error { pane: Some(2), message } => assert!(message.contains("not a shell"), "{message}"),
        other => panic!("an agent is not restarted: {other:?}"),
    }
    match line.call(&Request::Restart { pane: 77 }).unwrap() {
        Reply::Error { message, .. } => assert_eq!(message, "no such pane"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(line.call(&Request::List).unwrap(), Reply::Panes(_)), "and the line goes on after a refusal");
}
