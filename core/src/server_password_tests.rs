//! The word that a pane waits for a password (`pty::waits_for_a_password`, found by `watch_panes`, kept in `PaneInner::password`) in what the
//! windows are told of the pane's program (`Reply::Info::password`), and that an old window and a new server, or a new window and an old
//! server, still talk: the field is the last of the message, `#[serde(default)]`, and is not said at all while it is false.

use super::*;

/// What the pane tells a window of its program now, as the bytes of the wire.
fn told(server: &Server, id: u32) -> String {
    let pane = server.pane(id).expect("the pane");
    let reply = pane.info_reply(&lock(&pane.inner));
    String::from_utf8_lossy(&wire::control(&reply)).into_owned()
}

#[test]
fn a_pane_says_it_waits_for_a_password_only_while_it_does() {
    let server = Server::new_test_server();
    let _input = server.add_test_pane(1, None, "zsh", None);
    let at_rest = told(&server, 1);
    assert!(!at_rest.contains("password"), "a pane that waits for nothing says nothing of it, as before: {at_rest}");
    lock(&server.pane(1).unwrap().inner).password = true;
    let waiting = told(&server, 1);
    assert!(waiting.contains(r#""password":true"#), "{waiting}");
    let pane = server.pane(1).unwrap();
    let Reply::Info { password, .. } = pane.info_reply(&lock(&pane.inner)) else { panic!("not an info") };
    assert!(password, "and the reply as data says so");
    lock(&pane.inner).password = false;
    assert_eq!(told(&server, 1), at_rest, "the line was read: the very bytes of the build before again");
}

#[test]
fn a_window_of_the_build_before_reads_the_word_and_a_server_of_the_build_before_says_none() {
    // The new message, read as a window of the build before reads a pane: it knows the fields up to `closed` and nothing of `password`.
    #[derive(serde::Deserialize, Debug)]
    enum Before {
        Info {
            pane: u32,
            process: String,
            parent: Option<u32>,
            quiet: Option<u64>,
            #[serde(default)]
            closed: Vec<wire::Closed>,
        },
    }
    let said = wire::control(&Reply::Info {
        pane: 4,
        process: "sudo".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: None,
        same_file: None,
        closed: Vec::new(),
        password: true,
        wake_mode: None,
        front: None,
    });
    let text = String::from_utf8_lossy(&said).into_owned();
    assert!(text.contains(r#""password":true"#), "{text}");
    let json = serde_json::to_value(Reply::Info {
        pane: 4,
        process: "sudo".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: None,
        same_file: None,
        closed: Vec::new(),
        password: true,
        wake_mode: None,
        front: None,
    })
    .unwrap();
    let Before::Info { pane, process, parent, quiet, closed } = serde_json::from_value(json).expect("a window of the build before still reads the pane");
    assert_eq!((pane, process.as_str(), parent, quiet, closed.len()), (4, "sudo", Some(1), None, 0));
    // A new window reading a server of the build before: no field, no password prompt, and the rest as it was.
    let old = br#"{"Info":{"pane":4,"process":"zsh","cwd":null,"parent":1,"quiet":15}}"#;
    let Reply::Info { password, quiet, .. } = serde_json::from_slice(old).unwrap() else { panic!("not an info") };
    assert_eq!((password, quiet), (false, Some(15)), "a server of the build before never says it: nothing is made up");
}
