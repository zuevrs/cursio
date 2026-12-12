//! The panes that a pane took the place of (`PaneInfo::replaced`): a window that is opened again to a layout written before a pane was replaced finds the pane that is
//! there now by it. It is put on the wire only where there are some, so the line of a pane that replaced none is the line it was; it is read back as it was said; and
//! the line of a server from before the word reads as none, which leaves the new pane a stray, as it was.

use super::*;

fn words_of(pane: &PaneInfo) -> serde_json::Value {
    serde_json::to_value(pane).unwrap()
}

#[test]
fn a_pane_that_replaced_none_says_nothing_of_it_and_one_that_took_a_place_says_whose() {
    let plain = pane_info_for_test(3);
    assert!(words_of(&plain).get("replaced").is_none(), "a pane that replaced none is told as it was: {}", words_of(&plain));
    let taken = PaneInfo { replaced: vec![2, 3], ..pane_info_for_test(4) };
    assert_eq!(words_of(&taken)["replaced"], serde_json::json!([2, 3]));
}

#[test]
fn the_word_is_read_back_as_said_and_a_line_without_it_reads_as_none() {
    let taken = PaneInfo { replaced: vec![2], process: "node".into(), ..pane_info_for_test(4) };
    let again: PaneInfo = serde_json::from_value(words_of(&taken)).unwrap();
    assert_eq!(again, taken);
    // A server from before the word: every other word is there and this one is not.
    let mut old = words_of(&taken);
    old.as_object_mut().unwrap().remove("replaced");
    let read: PaneInfo = serde_json::from_value(old).unwrap();
    assert!(read.replaced.is_empty(), "a server that does not say it has no panes that took a place");
    assert_eq!(read, PaneInfo { replaced: Vec::new(), ..taken });
}

#[test]
fn a_pane_that_took_a_place_survives_the_reply_that_lists_it() {
    let panes = vec![PaneInfo { replaced: vec![5, 8], process: "node".into(), ..pane_info_for_test(9) }, pane_info_for_test(3)];
    let bytes = control(&Reply::Panes(panes.clone()));
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    assert_eq!(read, Reply::Panes(panes));
}
