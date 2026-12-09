//! Why a start that did not finish did not (`Record::stopped`): the closed list of causes, the row that an earlier build wrote, what a start that did finish never carries, and what the
//! table of the doctor says of it. No test here names a word of the window.

use super::*;

/// A start of `way` that ended: it had the field at 54 ms, came to `last` where it did, and the window said `stopped` where it said one.
fn ended(way: Way, last: Option<Stage>, stopped: Option<Stopped>) -> Record {
    let mut clock = Clock::press(way, "claude", 1_000_000);
    clock.mark(Stage::FieldReady, 54);
    if let Some(last) = last {
        clock.mark(last, 900);
    }
    if let Some(stopped) = stopped {
        clock.stopped_by(stopped);
    }
    clock.finish()
}

#[test]
fn the_causes_are_a_closed_list_of_six_words_and_a_word_of_a_newer_build_is_read_as_other() {
    let words: Vec<&str> = Stopped::ALL.iter().map(|stopped| stopped.word()).collect();
    assert_eq!(words, ["pane_closed", "agent_ended", "sign_in", "silent", "gave_up", "other"], "the list that the file names");
    for stopped in Stopped::ALL {
        assert_eq!(serde_json::to_string(&stopped).unwrap(), format!("\"{}\"", stopped.word()), "{stopped:?}");
        assert_eq!(serde_json::from_str::<Stopped>(&format!("\"{}\"", stopped.word())).unwrap(), stopped);
        assert_eq!(Stopped::from_word(stopped.word()), stopped);
        assert!(!stopped.label().is_empty() && !stopped.label().contains("  "), "{stopped:?} has words for the table");
    }
    assert_eq!(serde_json::from_str::<Stopped>("\"a_word_of_a_newer_build\"").unwrap(), Stopped::Other, "a cause that this build does not know is the one that has no word");
    assert_eq!(Stopped::from_word("a_word_of_a_newer_build"), Stopped::Other);
}

#[test]
fn a_start_that_did_not_finish_keeps_the_cause_the_window_gave_and_one_that_finished_keeps_none() {
    for way in [Way::NewThread, Way::ToThread, Way::ToTerminal] {
        for stopped in Stopped::ALL {
            let open = ended(way, None, Some(stopped));
            assert!(!open.done && open.stopped == Some(stopped), "{way:?} {stopped:?}");
            let line = serde_json::to_string(&open).unwrap();
            assert!(line.contains(&format!("\"stopped\":\"{}\"", stopped.word())), "{line}");
            assert_eq!(serde_json::from_str::<Record>(&line).unwrap(), open, "the row reads back as it was written");

            let done = ended(way, Some(Stage::last_for(way)), Some(stopped));
            assert!(done.done && done.stopped.is_none(), "{way:?}: a start that came to its end has no cause, whatever the window said");
            assert!(!serde_json::to_string(&done).unwrap().contains("stopped"), "and the row has no key for it");
        }
    }
    assert!(ended(Way::NewThread, None, None).stopped.is_none(), "a start that was given no cause has none");
}

#[test]
fn a_row_of_an_earlier_build_reads_with_no_cause_and_a_value_that_is_no_word_is_no_cause() {
    let old = r#"{"at":1,"way":"new_thread","agent":"claude","how":"","done":false,"marks":[{"stage":"press","ms":0}]}"#;
    assert_eq!(serde_json::from_str::<Record>(old).unwrap().stopped, None, "a row that an earlier build wrote is still a row");
    let odd = r#"{"at":1,"way":"new_thread","agent":"claude","how":"","done":false,"marks":[],"stopped":7}"#;
    assert_eq!(serde_json::from_str::<Record>(odd).unwrap().stopped, None);
    let newer = r#"{"at":1,"way":"new_thread","agent":"claude","how":"","done":false,"marks":[],"stopped":"a_word_of_a_newer_build"}"#;
    assert_eq!(serde_json::from_str::<Record>(newer).unwrap().stopped, Some(Stopped::Other), "a row of a later build is still a row");
}

#[test]
fn the_doctors_table_says_why_a_start_did_not_finish_when_the_row_says_it() {
    let said = table(&[ended(Way::NewThread, None, Some(Stopped::Silent))]);
    assert!(said.starts_with("new Thread, claude: 54 ms, not finished: no program of the pane said anything\n"), "{said}");
    for stopped in Stopped::ALL {
        let text = table(&[ended(Way::ToThread, None, Some(stopped))]);
        assert!(text.lines().next().unwrap().ends_with(&format!("not finished: {}", stopped.label())), "{text}");
    }
    let unsaid = table(&[ended(Way::NewThread, None, None)]);
    assert!(unsaid.starts_with("new Thread, claude: 54 ms, not finished\n"), "a row with no cause says what it always said: {unsaid}");
    assert!(!table(&[ended(Way::NewThread, Some(Stage::ComposerReady), None)]).contains("not finished"), "a start that finished says nothing of it");
}
