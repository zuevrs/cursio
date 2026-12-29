//! What a press of the switch says of the conversation in the timeline of starts (`Record::carried` and `Record::why`, item 3 of `pack_switch_every_agent_1127`): the closed list of causes,
//! the line that an earlier build wrote, and what the file never holds. No test here names a word of the window.

use super::*;
use crate::testkit::scratch::Scratch;

/// A press of `way` that came to its last stage, with what it did with the conversation where it says.
fn pressed(way: Way, carry: Option<(Carried, Why)>) -> Record {
    let mut clock = Clock::press(way, "claude", 1_000_000);
    if let Some((carried, why)) = carry {
        clock.carried(carried, why);
    }
    clock.mark(Stage::last_for(way), 40);
    clock.finish()
}

#[test]
fn the_causes_are_a_closed_list_of_seven_words_and_a_word_of_a_newer_build_is_read_as_other() {
    let words: Vec<&str> = Why::ALL.iter().map(|why| why.word()).collect();
    assert_eq!(words, ["found", "nothing_asked", "no_answer_in_time", "agent_said_none", "rival", "file_missing", "other"], "the list that the file names");
    for why in Why::ALL {
        assert_eq!(serde_json::to_string(&why).unwrap(), format!("\"{}\"", why.word()), "{why:?}");
        assert_eq!(serde_json::from_str::<Why>(&format!("\"{}\"", why.word())).unwrap(), why);
    }
    assert_eq!(serde_json::from_str::<Why>("\"a_word_of_a_newer_build\"").unwrap(), Why::Other, "a cause that this build does not know is the one that has no word");
    let words: Vec<&str> = Carried::ALL.iter().map(|carried| carried.word()).collect();
    assert_eq!(words, ["yes", "no", "none"]);
    for carried in Carried::ALL {
        assert_eq!(serde_json::to_string(&carried).unwrap(), format!("\"{}\"", carried.word()), "{carried:?}");
    }
}

#[test]
fn a_press_keeps_what_it_did_with_the_conversation_and_the_last_word_said_is_the_one_that_stays() {
    for way in [Way::ToThread, Way::ToTerminal] {
        let record = pressed(way, Some((Carried::No, Why::AgentSaidNone)));
        assert_eq!(record.carry(), Some((Carried::No, Why::AgentSaidNone)), "{way:?}");
        let line = serde_json::to_string(&record).unwrap();
        assert!(line.contains("\"carried\":\"no\"") && line.contains("\"why\":\"agent_said_none\""), "{line}");
    }
    // The press says what it knows and the lookup that ends after it says what it found.
    let mut clock = Clock::press(Way::ToThread, "grok", 5_000);
    clock.carried(Carried::No, Why::Other);
    clock.carried(Carried::Yes, Why::Found);
    assert_eq!(clock.finish().carry(), Some((Carried::Yes, Why::Found)));
    // A press that said nothing has neither key.
    assert_eq!(pressed(Way::ToThread, None).carry(), None);
}

#[test]
fn a_new_thread_has_no_conversation_to_carry_and_its_line_has_neither_key() {
    let mut clock = Clock::press(Way::NewThread, "claude", 5_000);
    clock.carried(Carried::Yes, Why::Found);
    let record = clock.finish();
    assert_eq!(record.carry(), None);
    let line = serde_json::to_string(&record).unwrap();
    assert!(!line.contains("carried") && !line.contains("why"), "{line}");
}

#[test]
fn a_line_that_an_earlier_build_wrote_is_read_as_it_is_and_is_kept_between_lines_of_the_new_shape() {
    let old = r#"{"at":1000,"way":"to_thread","agent":"claude","how":"npx","done":true,"marks":[{"stage":"press","ms":0},{"stage":"composer_ready","ms":812}]}"#;
    let record: Record = serde_json::from_str(old).expect("a line of the shape before the keys is read");
    assert_eq!((record.carried, record.why, record.done, record.total()), (None, None, true, 812));
    let again = serde_json::to_string(&record).unwrap();
    assert!(!again.contains("carried") && !again.contains("why"), "it is written back with no key that it never had: {again}");
    let home = Scratch::new("timeline_carry_old_shape");
    let file = home.create().join("switch-timeline.jsonl");
    keep_in(&file, &pressed(Way::ToThread, Some((Carried::Yes, Why::Found)))).unwrap();
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(old);
    text.push('\n');
    std::fs::write(&file, text).unwrap();
    keep_in(&file, &pressed(Way::ToTerminal, Some((Carried::Nothing, Why::NothingAsked)))).unwrap();
    let all = read_in(&file);
    assert_eq!(
        all.iter().map(Record::carry).collect::<Vec<_>>(),
        [Some((Carried::Yes, Why::Found)), None, Some((Carried::Nothing, Why::NothingAsked))],
        "the old line stands between the two new ones, read as it is"
    );
}

#[test]
fn a_word_of_a_later_build_does_not_cost_the_line_it_is_in() {
    let line = r#"{"at":1000,"way":"to_terminal","agent":"codex","how":"","done":true,"marks":[{"stage":"press","ms":0}],"carried":"maybe","why":"a_cause_of_a_later_build"}"#;
    let record: Record = serde_json::from_str(line).expect("a line with words that this build does not know is still a record");
    assert_eq!((record.carried, record.why), (None, Some(Why::Other)), "the word that is unknown is no word, and the cause that is unknown is `other`");
}

#[test]
fn the_file_holds_no_text_of_a_conversation_and_no_path_and_no_key_besides_the_two_that_are_new() {
    for (carried, why) in [(Carried::Yes, Why::Found), (Carried::No, Why::FileMissing), (Carried::Nothing, Why::NothingAsked)] {
        let line = serde_json::to_string(&pressed(Way::ToTerminal, Some((carried, why)))).unwrap();
        assert!(!line.contains('/') && !line.contains('\\'), "a path is in {line}");
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["agent", "at", "carried", "done", "how", "marks", "way", "why"], "no key changes but the two");
    }
}
