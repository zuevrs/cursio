//! What a server tells of a pane that runs a Thread, and what it writes for the build that takes its place, is the pane and what it runs, and never the words that were typed to begin it: a token, a path to a
//! program's files, a prompt file, any shell word. A window that did not type the line is told none, so it does not begin the Thread again by the name of its agent (`Workspace::resume_thread_here`), and it is
//! not handed the line to begin it by. The pane is the server's test pane (no program), seated from a start that a person asked for; a marker that the test makes up, in the adapter of an agent that Cursio
//! does not know and in its words, stands for what must not be told.

use super::*;
use crate::testkit::scratch;

/// What must not be told or written anywhere: it is in the path of the adapter, in its words and in a prompt file of the line.
const MARKER: &str = "synthetic-marker-7f3a91c2";

/// The line that begins a Thread of an agent that Cursio does not know: Cursio's own words (a name, the tools, a prompt file) and then an adapter that the test makes up, with a token and a socket of its own.
fn line() -> String {
    format!("\"$CURSIO_BIN\" acp --name \"Unknown Agent\" --tools attended --prompt-file /tmp/{MARKER}/prompt -- /tmp/{MARKER}/adapter --token {MARKER} -U /tmp/{MARKER}/socket\r")
}

fn spawn_of(input: String) -> Spawn {
    Spawn {
        pane: 4351,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        cwd: Some("/tmp".into()),
        input: Some(input),
        scrollback: 100,
        history_at_once: true,
        shell_integration: true,
        tsp: false,
        revive: None,
        parent_pane: None,
        program: None,
    }
}

#[test]
fn the_news_of_a_thread_and_the_file_of_a_hand_over_tell_nothing_of_the_line_that_began_it() {
    let dir = scratch::fresh("swap-private-line");
    let server = Server::new_test_server();
    server.remember_in(&dir);
    let (pane, _) = super::super::tests::seated_without_pty(&server, &spawn_of(line()));
    let told: PaneInfo = pane.info();
    assert!(told.thread, "the pane runs a Thread, so this is a pane that has a line to tell");
    let mut inner = lock(&pane.inner);
    let (state, _screen) = pane.state_of(&mut inner, None, None);
    drop(inner);
    let _ = std::fs::remove_dir_all(&dir);
    for (what, written) in [
        ("the pane as a window is told it", serde_json::to_string(&told)),
        ("the list of panes", serde_json::to_string(&Reply::Panes(vec![told.clone()]))),
        ("the news of a pane that appeared", serde_json::to_string(&Reply::Appeared(told.clone()))),
        ("the file of a hand-over", serde_json::to_string(&state)),
    ] {
        let written = written.expect("it is written");
        assert!(!written.contains(MARKER), "{what} tells words of the line that began the Thread: {written}");
        assert!(!written.contains("--token") && !written.contains("--prompt-file"), "{what} tells an option of the line that began the Thread: {written}");
    }
}
