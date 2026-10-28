//! The key `keep_awake`: whether the Mac's idle sleep is stopped while an agent works in the window. `off` unless the file says
//! `while_working`; it is written by the choice of Settings, Appearance (`Pick::KeepAwake`) and by nothing else.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn it_is_off_unless_the_file_says_while_working() {
    assert_eq!(Config::default().keep_awake, KeepAwake::Off);
    assert_eq!(Config::parse("").unwrap().keep_awake, KeepAwake::Off);
    assert_eq!(Config::parse("keep_awake = \"off\"").unwrap().keep_awake, KeepAwake::Off);
    assert_eq!(Config::parse("keep_awake = \"while_working\"").unwrap().keep_awake, KeepAwake::WhileWorking);
    assert!(Config::parse("keep_awake = \"always\"").is_err(), "a word that is not one of the two is told, not guessed at");
    assert!(Config::parse("keep_awake = \"while-working\"").is_err(), "the file's word has an underscore");
    assert!(Config::parse("keep_awake = true").is_err(), "it is a choice of two words, not a yes or a no");
}

#[test]
fn each_choice_says_the_word_that_the_file_reads_back() {
    assert_eq!(KeepAwake::Off.word(), "off");
    assert_eq!(KeepAwake::WhileWorking.word(), "while_working");
    for choice in [KeepAwake::Off, KeepAwake::WhileWorking] {
        let read = Config::parse(&format!("keep_awake = \"{}\"", choice.word())).unwrap();
        assert_eq!(read.keep_awake, choice);
    }
    assert!(!KeepAwake::Off.while_working());
    assert!(KeepAwake::WhileWorking.while_working());
}

#[test]
fn the_template_says_the_key_at_its_default_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# keep_awake")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert_eq!(Config::parse(&line).unwrap().keep_awake, KeepAwake::Off);
    assert_eq!(Config::parse(TEMPLATE).unwrap().keep_awake, KeepAwake::Off, "the template's line is a comment: nothing is written until the choice is pressed");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("keep_awake")));
}

#[test]
fn the_choice_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::KeepAwake(KeepAwake::WhileWorking).changes()).unwrap();
        assert_eq!(Config::parse(&on).unwrap().keep_awake, KeepAwake::WhileWorking, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("keep_awake = ")).count(), 1, "{on}");
        assert!(on.contains("keep_awake = \"while_working\""), "{on}");
        let off = apply(&on, &Pick::KeepAwake(KeepAwake::Off).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().keep_awake, KeepAwake::Off, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("keep_awake = ")).count(), 1, "{off}");
    }
}

#[test]
fn the_choice_leaves_the_rest_of_the_file_as_the_person_wrote_it() {
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n";
    let on = apply(start, &Pick::KeepAwake(KeepAwake::WhileWorking).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true"] {
        assert!(on.contains(kept), "{kept} is gone from\n{on}");
    }
    let read = Config::parse(&on).unwrap();
    assert_eq!(read.keep_awake, KeepAwake::WhileWorking);
    assert!(read.notifications.enabled);
}
