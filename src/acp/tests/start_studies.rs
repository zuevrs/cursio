//! Two studies of how a Thread's pane starts (fix53: b75 and b74). Each test here pins a FACT that a study found and that its report
//! leans on (`.par/runs/fix53_start_studies/report.md`), so that a change that moves one is seen here and not in the field. A test
//! whose name begins `today_` pins what the report recommends to mend: whoever mends it flips that one assertion and keeps the rest.
//!
//! b75: how a waiter knows that a pane is a Thread. `wire::PaneInfo` does not say it (the server does: `Pane::chat`), so
//! `control::wait_until_up_from` guesses it from the name of the program in front of the pane.
//! b74: what a Thread prints, in what order, at its start, and what reads that order.

use super::*;
use crate::control::agent_start_prompt_from;
use crate::server::{Line, Server};
use crate::wire::{PaneInfo, Reply};
use std::os::unix::net::UnixStream;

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
    // A build to come may say a word of its own, such as a flag that the pane is a Thread. This reader has never refused a word it did
    // not know (no type of the wire is `deny_unknown_fields`), so the line reads as it did, in `PaneInfo` and in each reply that carries
    // a pane. That is what lets a flag be added with no new version of the wire (`wire::VERSION` is checked for equality at `Hello`).
    let later = oldest_line(r#","thread":true,"another":{"a":[1,2,3]}"#);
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
    // that the pane runs there is `cursio-<build>`, and `is_thread_program` (`process == "cursio"`) does not know it.
    assert!(crate::remote::remote_command(None).contains(crate::remote_update::CURRENT));
    let file = crate::remote_update::file_of("9d8b40f12").unwrap();
    assert_eq!(file, "cursio-9d8b40f12");
    let run: Vec<String> = ["/home/me/.cursio/bin/cursio-9d8b40f12", "acp", "--", "claude"].map(String::from).to_vec();
    assert_eq!(crate::procinfo::friendly_name(&run, "?"), file);
    // On the Mac where the window is, and in a Cursio that was put on the PATH, the name is the plain one.
    let local: Vec<String> = ["/Applications/Cursio.app/Contents/MacOS/cursio", "acp", "--", "claude"].map(String::from).to_vec();
    assert_eq!(crate::procinfo::friendly_name(&local, "?"), "cursio");
}

/// A Thread's pane (number 2, a child of the Manager, number 1) that is run as `process` and has printed only the command line that was
/// typed into its shell: it is slow to start. `agent start --prompt` is called on it from a thread of its own. What it writes into
/// the pane comes out of the receiver, in the order it was written.
fn start_a_silent_thread(
    process: &str,
) -> (std::sync::Arc<Server>, std::sync::mpsc::Receiver<Vec<u8>>, std::thread::JoinHandle<Result<i32, String>>) {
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
fn today_a_thread_that_is_named_by_its_build_is_waited_for_by_its_screen_and_its_prompt_is_typed_into_the_silence() {
    // THE HOLE of b75. The pane is a Thread for the server (`Pane::chat`), and the screen shows nothing of it yet. Under the name
    // `cursio` the wait holds the prompt back until the Thread says it is ready (`start_prompt`, and the control tests of fix47). Under
    // the name of a build it takes the Thread for a program in a screen of its own, which is up when the screen has stood still for
    // `SETTLE`: the prompt is said at once after that, typed as plain keys, since the pane has not asked for pastes, and the
    // engine drops plain keys until it is ready (`what_is_typed_before_a_thread_is_up_is_lost_as_keys_and_kept_as_a_paste`).
    // When the Thread is known (by the name of a build, or by a flag in `PaneInfo`), this becomes: nothing for two seconds, and the
    // prompt as a paste after the ready line. Flip this assertion and keep the rest.
    let (_server, typed, call) = start_a_silent_thread("cursio-9d8b40f12");
    let said = typed.recv_timeout(Duration::from_secs(8)).expect("the wait gave up on the Thread and said the prompt");
    assert_eq!(said, b"do the work", "the prompt is typed as keys into a Thread that has printed nothing");
    assert_eq!(call.join().unwrap(), Ok(0));
}
