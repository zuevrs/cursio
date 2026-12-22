//! The number of the program in front of a pane in what the windows are told of it (`Reply::Info::front`, kept by `server_front` and found by `watch_panes`), and that an old window and a new server, or a new
//! window and an old server, still talk: the field is the last of the message, `#[serde(default)]`, and is not said at all before the server has looked.

use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so this is an unusual one.
const PANE: u32 = 5301;

/// What the pane tells a window of its program now, as the bytes of the wire.
fn told(server: &Server, id: u32) -> String {
    let pane = server.pane(id).expect("the pane");
    let reply = pane.info_reply(&lock(&pane.inner));
    String::from_utf8_lossy(&wire::control(&reply)).into_owned()
}

/// A look of `watch_panes` at what is in front of the pane: whether it made the number that the windows are told another.
fn looks(server: &Server, id: u32, seen: front::Seen) -> bool {
    lock(&server.pane(id).expect("the pane").inner).front.look(seen)
}

#[test]
fn a_pane_says_which_program_is_in_front_only_once_it_was_looked_at_and_another_number_for_each_that_takes_the_front() {
    let server = Server::new_test_server();
    let _input = server.add_test_pane(PANE, None, "zsh", None);
    let before = told(&server, PANE);
    assert!(!before.contains("front"), "a pane that was not looked at says nothing of it, as before: {before}");
    assert!(looks(&server, PANE, front::Seen::new(200, Some(7))), "the first look gives the first number");
    assert!(told(&server, PANE).contains(r#""front":1"#), "{}", told(&server, PANE));
    assert!(!looks(&server, PANE, front::Seen::new(200, Some(7))), "the same program in front tells nothing new");
    assert!(told(&server, PANE).contains(r#""front":1"#));
    // The same command begun again at once leads a group of its own: another number, whatever its name is and though no shell was seen between.
    assert!(looks(&server, PANE, front::Seen::new(231, Some(9))));
    let after = told(&server, PANE);
    assert!(after.contains(r#""front":2"#), "{after}");
    let pane = server.pane(PANE).expect("the pane");
    let Reply::Info { front, process, .. } = pane.info_reply(&lock(&pane.inner)) else { panic!("not an info") };
    assert_eq!((front, process.as_str()), (Some(2), "zsh"), "the reply as data says so, and the name is what it was");
}

#[test]
fn a_window_of_the_build_before_reads_the_pane_and_a_server_of_the_build_before_says_no_number() {
    // The new message, read as a window of the build before reads a pane: it knows the fields up to `closed` and nothing of `front`.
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
    let info = || Reply::Info {
        pane: 4,
        process: "make".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: None,
        same_file: None,
        closed: Vec::new(),
        password: false,
        wake_mode: None,
        front: Some(5),
    };
    let text = String::from_utf8_lossy(&wire::control(&info())).into_owned();
    assert!(text.contains(r#""front":5"#), "{text}");
    let Before::Info { pane, process, parent, quiet, closed } = serde_json::from_value(serde_json::to_value(info()).unwrap()).expect("a window of the build before still reads the pane");
    assert_eq!((pane, process.as_str(), parent, quiet, closed.len()), (4, "make", Some(1), None, 0));
    // A new window reading a server of the build before: no field, no number, and the rest as it was.
    let old = br#"{"Info":{"pane":4,"process":"zsh","cwd":null,"parent":1,"quiet":15}}"#;
    let Reply::Info { front, quiet, .. } = serde_json::from_slice(old).unwrap() else { panic!("not an info") };
    assert_eq!((front, quiet), (None, Some(15)), "a server of the build before never says it: nothing is made up");
}
