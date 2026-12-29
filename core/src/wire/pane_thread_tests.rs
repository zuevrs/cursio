//! The word that says a pane was made to run a Thread (`PaneInfo::thread`, b5050): the command line used to guess that from the name of the program in front of the
//! pane. It is put on the wire only where it is true, so the line of a pane that is no Thread is the line it was; it is read back as it was said; and the line of a
//! server from before the word reads as no Thread, which leaves the guess by name where it was.

use super::*;

fn words_of(pane: &PaneInfo) -> serde_json::Value {
    serde_json::to_value(pane).unwrap()
}

#[test]
fn a_pane_that_is_no_thread_says_nothing_of_it_and_one_made_for_a_thread_says_it() {
    let plain = pane_info_for_test(3);
    assert!(words_of(&plain).get("thread").is_none(), "a pane that is no Thread is told as it was: {}", words_of(&plain));
    let thread = PaneInfo { thread: true, ..pane_info_for_test(4) };
    assert_eq!(words_of(&thread)["thread"], serde_json::json!(true));
}

#[test]
fn the_word_is_read_back_as_said_and_a_line_without_it_reads_as_no_thread() {
    let thread = PaneInfo { thread: true, process: "node".into(), ..pane_info_for_test(4) };
    let again: PaneInfo = serde_json::from_value(words_of(&thread)).unwrap();
    assert_eq!(again, thread);
    assert!(again.thread);
    // A server from before the word: every other word is there and this one is not.
    let mut old = words_of(&thread);
    old.as_object_mut().unwrap().remove("thread");
    let read: PaneInfo = serde_json::from_value(old).unwrap();
    assert!(!read.thread, "a server that does not say it is one whose panes are told by the name of their program");
    assert_eq!(read, PaneInfo { thread: false, ..thread });
}

#[test]
fn a_pane_made_for_a_thread_survives_the_reply_that_lists_it() {
    let panes = vec![PaneInfo { thread: true, process: "node".into(), ..pane_info_for_test(2) }, pane_info_for_test(3)];
    let bytes = control(&Reply::Panes(panes.clone()));
    let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
    assert_eq!(read, Reply::Panes(panes));
}
