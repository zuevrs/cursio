//! The words that arrange panes (`Request::Arrange`, `Request::Arranges`, `Request::ArrangeDone`, `Reply::Arrange`, `Reply::Arranged`): every verb is written and read back as it was said, each waits at the
//! word `arrange` of the welcome and at no flag, a side has the words of the command line both ways, and a peer that leaves out what has a default is still read. The gate is pinned with the others in
//! `gate_tests.rs`.

use super::*;

fn verbs() -> Vec<Arrange> {
    vec![
        Arrange::Split { pane: 3, edge: Edge::Right, input: Some("cargo test\r".into()), name: Some("tests".into()), cwd: Some("/work".into()), share: Some(30) },
        Arrange::Split { pane: 3, edge: Edge::Down, input: None, name: None, cwd: None, share: None },
        Arrange::Focus { pane: 4 },
        Arrange::Zoom { pane: 4, to: ZoomTo::On },
        Arrange::Zoom { pane: 4, to: ZoomTo::Off },
        Arrange::Zoom { pane: 4, to: ZoomTo::Toggle },
        Arrange::Move { pane: 5, goes: Goes::Beside { pane: 3, edge: Edge::Left } },
        Arrange::Move { pane: 5, goes: Goes::Alone },
        Arrange::Swap { pane: 5, with: 3 },
        Arrange::Resize { pane: 5, size: Resizing::Step { toward: Edge::Up, steps: 2 } },
        Arrange::Resize { pane: 5, size: Resizing::Share { wide: true, percent: 40 } },
        Arrange::RenameTab { pane: 5, name: Some("fleet".into()) },
        Arrange::RenameTab { pane: 5, name: None },
    ]
}

fn request_read_back(request: &Request) -> Request {
    let bytes = control(request);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

fn reply_read_back(reply: &Reply) -> Reply {
    let bytes = control(reply);
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    read
}

#[test]
fn every_verb_of_an_arrange_request_is_read_back_as_it_was_said_and_waits_at_the_word_arrange() {
    for what in verbs() {
        for (from, agent) in [(None, false), (Some(7), false), (Some(7), true), (None, true)] {
            let request = Request::Arrange { what: what.clone(), from, agent };
            assert_eq!(request_read_back(&request), request);
            assert_eq!(request.needs_read(), Some(READS_ARRANGE), "{request:?}");
            assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "{request:?}: a word of the welcome and no flag");
        }
    }
    for request in [
        Request::Arranges,
        Request::ArrangeDone { ticket: 4, outcome: Outcome::Done { said: None } },
        Request::ArrangeDone { ticket: 5, outcome: Outcome::Done { said: Some("pane 9 is zoomed".into()) } },
        Request::ArrangeDone { ticket: 6, outcome: Outcome::Refused { why: "refused: pane 9 is not in a tab".into() } },
        Request::ArrangeDone { ticket: 7, outcome: Outcome::Absent },
    ] {
        assert_eq!(request_read_back(&request), request);
        assert_eq!(request.needs_read(), Some(READS_ARRANGE), "{request:?}");
    }
    // A server that is out says the word as it is spelled here, so it is not taken from the constant.
    assert_eq!(READS_ARRANGE, "arrange");
    // Mended to the NEW fact: the word is no longer the last of a server of this build, `keep` came after it. A new word goes at the end of the list, so this one stays where it was put: after `events`, before `keep`.
    let said = reads();
    let place = |word: &str| said.iter().position(|each| each == word).unwrap_or_else(|| panic!("the greeting has no `{word}`"));
    assert!(place("events") < place("arrange") && place("arrange") < place("keep"), "a new word is put at the end of the list: {said:?}");
}

#[test]
fn the_work_that_a_window_is_offered_and_the_answer_that_the_caller_is_told_are_read_back_as_they_were() {
    let new = PaneInfo { pid: 9, cols: 100, rows: 30, name: Some("tests".into()), ..pane_info_for_test(1 << 20) };
    for what in verbs() {
        for new in [None, Some(new.clone())] {
            let reply = Reply::Arrange { ticket: 12, what: what.clone(), new };
            assert_eq!(reply_read_back(&reply), reply);
        }
    }
    for reply in [
        Reply::Arranged { windows: 0, pane: None, said: None },
        Reply::Arranged { windows: 1, pane: Some(9), said: Some("pane 9 is right of pane 3".into()) },
        Reply::Arranged { windows: 2, pane: None, said: None },
    ] {
        assert_eq!(reply_read_back(&reply), reply);
    }
}

#[test]
fn a_peer_that_leaves_out_what_has_a_default_is_read_with_the_default() {
    let request: Request = serde_json::from_str(r#"{"Arrange":{"what":{"focus":{"pane":3}}}}"#).unwrap();
    assert_eq!(request, Request::Arrange { what: Arrange::Focus { pane: 3 }, from: None, agent: false });
    let split: Request = serde_json::from_str(r#"{"Arrange":{"what":{"split":{"pane":3,"edge":"down"}},"from":2}}"#).unwrap();
    assert_eq!(
        split,
        Request::Arrange { what: Arrange::Split { pane: 3, edge: Edge::Down, input: None, name: None, cwd: None, share: None }, from: Some(2), agent: false }
    );
    let rename: Request = serde_json::from_str(r#"{"Arrange":{"what":{"rename_tab":{"pane":3}}}}"#).unwrap();
    assert_eq!(rename, Request::Arrange { what: Arrange::RenameTab { pane: 3, name: None }, from: None, agent: false });
    let done: Request = serde_json::from_str(r#"{"ArrangeDone":{"ticket":2,"outcome":{"done":{}}}}"#).unwrap();
    assert_eq!(done, Request::ArrangeDone { ticket: 2, outcome: Outcome::Done { said: None } });
    let told: Reply = serde_json::from_str(r#"{"Arranged":{}}"#).unwrap();
    assert_eq!(told, Reply::Arranged { windows: 0, pane: None, said: None });
    // What is left out is left out of what is written, so that a peer of the build before this one is not sent a word it does not know.
    let written = String::from_utf8_lossy(&control(&Request::Arrange { what: Arrange::Focus { pane: 3 }, from: None, agent: false })).to_string();
    assert!(!written.contains("from") && !written.contains("agent"), "{written}");
}

#[test]
fn a_side_has_the_words_of_the_command_line_both_ways() {
    for edge in [Edge::Left, Edge::Right, Edge::Up, Edge::Down] {
        assert_eq!(Edge::parse(edge.word()), Some(edge));
        assert_eq!(Edge::parse(&format!("  {} ", edge.word().to_uppercase())), Some(edge), "a side is said in any case and with spaces round it");
    }
    assert_eq!(Edge::parse("above"), Some(Edge::Up));
    assert_eq!(Edge::parse("below"), Some(Edge::Down));
    for word in ["", "sideways", "top", "l"] {
        assert_eq!(Edge::parse(word), None, "{word:?}");
    }
}

#[test]
fn an_arrangement_lists_the_panes_it_is_about_with_the_one_it_is_done_to_first() {
    let lists: Vec<(Arrange, Vec<u32>)> = vec![
        (Arrange::Split { pane: 3, edge: Edge::Left, input: None, name: None, cwd: None, share: None }, vec![3]),
        (Arrange::Focus { pane: 4 }, vec![4]),
        (Arrange::Zoom { pane: 4, to: ZoomTo::Toggle }, vec![4]),
        (Arrange::Move { pane: 5, goes: Goes::Beside { pane: 3, edge: Edge::Left } }, vec![5, 3]),
        (Arrange::Move { pane: 5, goes: Goes::Alone }, vec![5]),
        (Arrange::Swap { pane: 5, with: 3 }, vec![5, 3]),
        (Arrange::Resize { pane: 5, size: Resizing::Share { wide: false, percent: 50 } }, vec![5]),
        (Arrange::RenameTab { pane: 6, name: None }, vec![6]),
    ];
    for (what, panes) in lists {
        assert_eq!(what.panes(), panes, "{what:?}");
    }
    // Each verb has its own word, which the refusals and the answers use.
    let mut words: Vec<&str> = verbs().iter().map(Arrange::verb).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words, ["focus", "move", "rename", "resize", "split", "swap", "zoom"]);
}
