//! The key `switch_carries` (`build126_menus_and_cards_plain`, t4): what goes along when a Thread goes on with another agent from the list of agents and
//! nothing was chosen at the hand-off door for that Thread. The list of agents has no switch of the level any more (its block said what the door says), so
//! the level a person wants for every switch is a setting: `everything` (what a hand-off always carried), `summary` or `plan`. A person who says nothing has
//! `everything`, the choice of Settings writes the key once, a word that is none of the three is told and not guessed at, and the reference has the row.

use super::*;
use crate::config_edit::{Pick, apply};
use crate::handoff::HandoffMode;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_switch_carries_all_of_the_thread_unless_the_file_says_a_smaller_level() {
    assert_eq!(Config::default().switch_carries, None, "not said is not a choice");
    assert_eq!(Config::parse("").unwrap().switch_carries, None);
    assert_eq!(Config::default().switch_carries(), SwitchCarries::Everything);
    assert_eq!(Config::default().switch_carries().mode(), HandoffMode::Full);
    for (word, level, mode) in [
        ("everything", SwitchCarries::Everything, HandoffMode::Full),
        ("summary", SwitchCarries::Summary, HandoffMode::SummaryAndDiff),
        ("plan", SwitchCarries::Plan, HandoffMode::PlanOnly),
    ] {
        let config = Config::parse(&format!("switch_carries = \"{word}\"")).unwrap();
        assert_eq!(config.switch_carries, Some(level), "{word}");
        assert_eq!(config.switch_carries(), level, "{word}: what the file says is what is read");
        assert_eq!(level.mode(), mode, "{word}: the level of a hand-off that it stands for");
        assert_eq!(level.word(), word, "{word}: the file's own word is what Settings write");
    }
}

#[test]
fn a_word_that_names_none_of_the_three_is_an_error_of_the_file_as_for_the_other_choices() {
    for word in ["", "all", "Summary", "PLAN", " plan", "full", "summary and diff", "plan only", "everything ", "\u{1f9f5}", "plan\nsummary"] {
        let text = format!("switch_carries = {word:?}");
        assert!(Config::parse(&text).is_err(), "{word:?} names none of the three");
    }
    assert!(Config::parse("switch_carries = 1").is_err(), "a number is not a word");
    assert!(Config::parse("switch_carries = true").is_err(), "nor a yes or a no");
}

#[test]
fn the_template_names_the_key_at_its_default_after_the_sleep_of_a_thread_and_it_parses() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# switch_carries = \"everything\"").count(), 1);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# thread_sleep") < at("# switch_carries"), "it stands after the key of the sleep, which is the row before it in Settings");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# switch_carries = ")).map(|line| format!("{}\n", &line[2..])).unwrap();
    assert_eq!(Config::parse(&line).unwrap().switch_carries, Some(SwitchCarries::Everything), "the line says what is already so");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("switch_carries ")), "nothing is written until the person chooses");
}

#[test]
fn the_choice_of_settings_writes_the_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        for carries in [SwitchCarries::Everything, SwitchCarries::Summary, SwitchCarries::Plan] {
            let text = apply(start, &Pick::SwitchCarries(carries).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().switch_carries, Some(carries), "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("switch_carries = ")).count(), 1, "{text}");
        }
    }
}

#[test]
fn the_reference_says_what_each_word_does_and_what_the_default_is() {
    let start = "| `switch_carries` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for switch_carries");
    for word in ["| `\"everything\"` |", "`everything`", "`summary`", "`plan`", "hand-off", "line at its foot"] {
        assert!(row.contains(word), "the row of switch_carries does not say {word}: {row}");
    }
}
