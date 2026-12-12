//! The key `check_updates`: whether Cursio asks GitHub and the places of the installed agents, once a day at its start, which versions are
//! the newest. On unless the file says `false`, written by the choice `Update automatically` of Settings, Updates (`Pick::UpdateAutomation`) and by nothing else, and a
//! default is never written out.

use super::*;
use crate::config_edit::{Pick, apply};

#[test]
fn the_check_is_on_unless_the_file_says_it_is_not() {
    assert!(Config::default().check_updates());
    assert_eq!(Config::default().check_updates, None, "a default is not written out");
    assert!(Config::parse("").unwrap().check_updates());
    assert!(Config::parse("check_updates = true").unwrap().check_updates());
    assert!(!Config::parse("check_updates = false").unwrap().check_updates());
    assert!(Config::parse("check_updates = \"no\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("check_updates = 3").is_err());
}

#[test]
fn the_template_says_the_key_at_its_default_in_a_line_that_is_read_apart_from_the_tables_before_it() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# check_updates")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(Config::parse(&line).unwrap().check_updates());
    assert!(Config::parse(TEMPLATE).unwrap().check_updates(), "the template's line is a comment: nothing is written until the switch is pressed");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("check_updates")));
}

// MENDED to the new fact (his b6167): the switch is gone with the two others, and the pick of the choice `Update automatically` writes the look; a download and an install that the pick leaves as none are not written.
#[test]
fn the_pick_of_the_choice_writes_the_look_once_and_it_is_read_back() {
    let pick = |check| Pick::UpdateAutomation { check, download: None, install: None };
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let off = apply(start, &pick(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().check_updates(), "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("check_updates = ")).count(), 1, "{off}");
        let on = apply(&off, &pick(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().check_updates(), "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("check_updates = ")).count(), 1, "{on}");
    }
}
