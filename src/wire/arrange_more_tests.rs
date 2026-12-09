//! The arranging verbs that came after the first seven (`Equalize`, `Park`, `Float`, `MoveTab`, `PinTab`, `ReopenTab` and `FocusToward`): each is written and read back as it was said, names the panes it is about and says its verb,
//! the two that only a person may ask for say so, and the two words of the welcome that came with them (and with the news of `cursio events`) stand one after the other in the list. The gate of `Request::Arrange` is pinned
//! with the others in `gate_tests.rs`.

use super::*;

/// One of each, and the ways that a value of it can differ.
fn more() -> Vec<Arrange> {
    vec![
        Arrange::Equalize { pane: 3 },
        Arrange::Park { pane: 3 },
        Arrange::Float { pane: 3, on: None },
        Arrange::Float { pane: 3, on: Some(true) },
        Arrange::Float { pane: 3, on: Some(false) },
        Arrange::MoveTab { pane: 3, edge: Edge::Left },
        Arrange::MoveTab { pane: 3, edge: Edge::Down },
        Arrange::PinTab { pane: 3, on: true },
        Arrange::PinTab { pane: 3, on: false },
        Arrange::ReopenTab,
        Arrange::FocusToward { pane: 3, toward: Toward::Next },
        Arrange::FocusToward { pane: 3, toward: Toward::Previous },
        Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Up) },
    ]
}

fn request_read_back(request: &Request) -> Request {
    let bytes = control(request);
    let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    read
}

#[test]
fn each_new_verb_is_read_back_as_it_was_said_and_none_of_the_first_seven_is_called_new() {
    for what in more() {
        for (from, agent) in [(None, false), (Some(7), true)] {
            let request = Request::Arrange { what: what.clone(), from, agent };
            assert_eq!(request_read_back(&request), request, "{what:?}");
            assert_eq!(request.needs_read(), Some(READS_ARRANGE), "{what:?}: the request waits at the word `arrange`; what is new is in what it carries");
        }
        assert!(what.is_more(), "{what:?}");
    }
    for old in [
        Arrange::Split { pane: 3, edge: Edge::Right, input: None, name: None, cwd: None, share: None },
        Arrange::Focus { pane: 3 },
        Arrange::Zoom { pane: 3, to: ZoomTo::On },
        Arrange::Move { pane: 3, goes: Goes::Alone },
        Arrange::Swap { pane: 3, with: 4 },
        Arrange::Resize { pane: 3, size: Resizing::Step { toward: Edge::Up, steps: 1 } },
        Arrange::RenameTab { pane: 3, name: None },
    ] {
        assert!(!old.is_more(), "{old:?}");
    }
}

#[test]
fn each_new_verb_names_its_panes_and_its_word_and_only_the_two_that_are_a_persons_say_so() {
    // What it is, the panes it is about, its word, and whether only a person may ask for it.
    let table: Vec<(Arrange, Vec<u32>, &str, bool)> = vec![
        (Arrange::Equalize { pane: 3 }, vec![3], "equalize", false),
        (Arrange::Park { pane: 3 }, vec![3], "park", false),
        (Arrange::Float { pane: 3, on: None }, vec![3], "float", false),
        (Arrange::MoveTab { pane: 3, edge: Edge::Left }, vec![3], "tab move", false),
        (Arrange::PinTab { pane: 3, on: true }, vec![3], "tab pin", false),
        (Arrange::PinTab { pane: 3, on: false }, vec![3], "tab unpin", false),
        (Arrange::ReopenTab, Vec::new(), "tab reopen", true),
        (Arrange::FocusToward { pane: 3, toward: Toward::Next }, vec![3], "focus", true),
    ];
    for (what, panes, verb, persons) in table {
        assert_eq!((what.panes(), what.verb(), what.persons_only().is_some()), (panes, verb, persons), "{what:?}");
    }
    // The old verbs are held to an agent's family and no further: none of them is a person's alone.
    for old in [Arrange::Focus { pane: 3 }, Arrange::Swap { pane: 3, with: 4 }, Arrange::RenameTab { pane: 3, name: None }] {
        assert_eq!(old.persons_only(), None, "{old:?}");
    }
    // The words of a refusal follow `refused:`: they say what an agent does instead.
    let why = Arrange::FocusToward { pane: 3, toward: Toward::Next }.persons_only().expect("a person's");
    assert!(why.contains("names the pane") && !why.starts_with("refused"), "{why}");
}

#[test]
fn a_peer_that_leaves_out_what_has_a_default_is_read_and_one_that_says_what_is_no_way_is_not() {
    let float: Arrange = serde_json::from_str(r#"{"float":{"pane":3}}"#).unwrap();
    assert_eq!(float, Arrange::Float { pane: 3, on: None });
    assert_eq!(serde_json::to_string(&float).unwrap(), r#"{"float":{"pane":3}}"#, "nothing is said where nothing is asked");
    assert_eq!(serde_json::from_str::<Arrange>(r#""reopen_tab""#).unwrap(), Arrange::ReopenTab);
    let side: Arrange = serde_json::from_str(r#"{"focus_toward":{"pane":3,"toward":{"side":"down"}}}"#).unwrap();
    assert_eq!(side, Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Down) });
    assert!(serde_json::from_str::<Arrange>(r#"{"focus_toward":{"pane":3,"toward":"sideways"}}"#).is_err(), "a way that is none is no verb");
    assert!(serde_json::from_str::<Arrange>(r#"{"pin_tab":{"pane":3}}"#).is_err(), "a pin that does not say whether it is put on or taken off is no pin");
}

#[test]
fn the_two_words_that_came_with_them_stand_together_in_the_welcome_and_are_spelled_as_they_are_here() {
    // A server that is out says the words as they are spelled here, so they are not taken from the constants; a new word goes at the end of the list.
    assert_eq!((READS_ARRANGE_MORE, READS_EVENTS_MORE), ("arrange_more", "events_more"));
    let words = reads();
    // Mended to the new fact: `queued` came after them (pinned in `queued_tests.rs`), so they are no longer the last two; they stand one after the other, as they were put.
    let at = words.iter().position(|word| word == "arrange_more").expect("the welcome says arrange_more");
    let pair: Vec<&str> = words[at..at + 2].iter().map(String::as_str).collect();
    assert_eq!(pair, ["arrange_more", "events_more"]);
    assert_eq!(words.iter().filter(|word| word.as_str() == "arrange_more").count(), 1, "each word is said once");
}

#[test]
fn a_window_that_carries_out_the_new_verbs_says_so_at_the_word_they_wait_at_and_it_is_not_the_word_of_the_first_seven() {
    let request = Request::ArrangesMore;
    assert_eq!(request_read_back(&request), request);
    assert_eq!(serde_json::to_string(&request).unwrap(), r#""ArrangesMore""#, "a word with no fields, as `Arranges` is");
    assert_eq!(request.needs_read(), Some(READS_ARRANGE_MORE), "a server from before the new verbs never hears it: it would hang up on a word it cannot read");
    assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "a word of the welcome and no flag");
    assert_ne!(request.needs_read(), Request::Arranges.needs_read(), "a window that said only `Arranges` is a window of a build before the new verbs");
}
