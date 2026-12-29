//! The kinds of event that came after the first seven (`EventKind::MORE`) and the keys that came with them (`manager`, `tab`, `lost`): their words and their order, which kinds a listener that names none is told, the gap mark,
//! and a peer of an older build that leaves the new keys out.

use super::*;

#[test]
fn the_news_has_the_words_that_the_command_takes_and_is_found_by_them_after_the_first_seven() {
    let words: Vec<&str> = EventKind::MORE.iter().map(|kind| kind.word()).collect();
    assert_eq!(words, ["named", "parent", "manager", "tab", "gap"], "the kinds, in the order that a person is told them");
    for kind in EventKind::MORE {
        assert_eq!(EventKind::parse(kind.word()), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), serde_json::Value::String(kind.word().into()), "a kind goes over the wire as its word");
        assert!(!kind.is_first(), "{kind:?} came after the first seven");
        assert!(!EventKind::ALL.contains(&kind), "{kind:?} is in one list only");
    }
    for kind in EventKind::ALL {
        assert!(kind.is_first(), "{kind:?}");
    }
    // A word that is near a kind, or two of them, is none.
    for word in ["name", "named,tab", "managers", "gaps", "parent pane", ""] {
        assert_eq!(EventKind::parse(word), None, "{word:?} is no kind");
    }
    assert_eq!(EventKind::parse(" GAP "), Some(EventKind::Gap), "in any case, and with spaces round it, as the first seven are");
}

#[test]
fn an_event_of_the_news_is_read_back_as_told_and_the_gap_mark_says_how_many_were_lost_and_is_about_no_pane() {
    let named = PaneEvent {
        kind: EventKind::Named,
        pane: 7,
        name: Some("builder".into()),
        program: "claude".into(),
        folder: None,
        title: None,
        state: None,
        message: None,
        exited: None,
        parent: Some(1),
        manager: true,
        tab: Some(4),
        lost: None,
    };
    for told in [named.clone(), PaneEvent::gap(12), PaneEvent { tab: None, manager: false, ..named }] {
        let reply = Reply::Event(told);
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
        assert_eq!(read, reply);
    }
    let gap = PaneEvent::gap(12);
    assert_eq!((gap.kind, gap.pane, gap.lost, gap.tab, gap.manager), (EventKind::Gap, 0, Some(12), None, false));
    let text = serde_json::to_string(&gap).unwrap();
    assert!(text.contains(r#""lost":12"#) && !text.contains(r#""tab""#), "what is not there is left out of the frame: {text}");
}

#[test]
fn a_peer_of_an_older_build_that_leaves_the_new_keys_out_is_read_and_one_that_has_keys_of_a_later_build_is_too() {
    let older: Reply = serde_json::from_str(r#"{"Event":{"kind":"gone","pane":4}}"#).unwrap();
    let Reply::Event(told) = older else { panic!("not an event") };
    assert_eq!((told.manager, told.tab, told.lost), (false, None, None));
    let later: Reply = serde_json::from_str(r#"{"Event":{"kind":"gap","pane":0,"lost":3,"something_later":true}}"#).unwrap();
    let Reply::Event(told) = later else { panic!("not an event") };
    assert_eq!((told.kind, told.lost), (EventKind::Gap, Some(3)));
}
