//! The key `agent_update_return` (`build139_agent_update_follows`, t3): whether `Update` on the row of an agent presses Return after the line it types. It is off
//! unless the file says `true`, is never written out as a default, is written by the switch of Settings, About (`Pick::AgentUpdateReturn`) and by nothing else,
//! and a word that is not a yes or a no is an error and never a quiet default. Pure: the window that reads it is `workspace/agent_update.rs`.
use super::*;
use crate::config_edit::{Pick, apply};
use crate::update_check::follow;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn return_is_not_pressed_unless_the_file_says_true_and_a_default_is_not_written_out() {
    assert!(!Config::default().agent_update_return());
    assert_eq!(Config::default().agent_update_return, None, "a default is not written out");
    assert!(!Config::parse("").unwrap().agent_update_return());
    assert!(Config::parse("agent_update_return = true").unwrap().agent_update_return());
    assert!(!Config::parse("agent_update_return = false").unwrap().agent_update_return());
    assert!(Config::parse("agent_update_return = \"yes\"").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("agent_update_return = 1").is_err());
}

#[test]
fn the_key_is_its_own_and_moves_no_other_update_key() {
    let config = Config::parse("agent_update_return = true").unwrap();
    assert!(config.agent_update_return() && config.check_updates() && config.download_updates(), "the look and the download stand as they were");
    let off = Config::parse("check_updates = false").unwrap();
    assert!(!off.agent_update_return(), "turning the look off does not turn Return on");
    let both = Config::parse("check_updates = false\nagent_update_return = true").unwrap();
    assert!(both.agent_update_return() && !both.check_updates(), "the word of the file is kept where the look is off: it is the person's own");
}

#[test]
fn the_template_says_the_key_in_one_line_that_is_a_comment_and_writes_nothing() {
    let said: String = TEMPLATE.lines().filter(|text| text.starts_with("# agent_update_return")).map(|text| format!("{}\n", &text[2..])).collect();
    assert_eq!(said, "agent_update_return = false\n", "one line, a comment in the template");
    assert!(Config::parse(&said).is_ok(), "the template's line is a line of the file");
    assert!(!TEMPLATE.lines().any(|text| text.starts_with("agent_update_return")), "nothing is written until the person picks");
    let at = |key: &str| TEMPLATE.find(key).unwrap_or_else(|| panic!("{key} is in the template"));
    assert!(at("# download_updates") < at("# agent_update_return") && at("# agent_update_return") < at("# update_channel"), "it stands with the update keys");
    assert!(!Config::parse(TEMPLATE).unwrap().agent_update_return(), "the template's lines are comments: the default stands");
}

#[test]
fn the_pick_of_the_settings_writes_its_key_once_and_it_is_read_back() {
    for start in [TEMPLATE, ""] {
        for on in [true, false] {
            let text = apply(start, &Pick::AgentUpdateReturn(on).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().agent_update_return(), on, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("agent_update_return = ")).count(), 1, "{text}");
            let again = apply(&text, &Pick::AgentUpdateReturn(!on).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().agent_update_return(), !on, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("agent_update_return = ")).count(), 1, "{again}");
        }
        // It does not touch the look's own keys.
        let text = apply(start, &Pick::AgentUpdateReturn(true).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert!(config.check_updates() && config.download_updates() && config.update_channel() == UpdateChannel::Stable, "{text}");
    }
}

#[test]
fn the_reference_has_a_row_of_its_own_for_the_key_with_its_default_and_the_words_the_row_of_an_update_says() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `agent_update_return` |")).expect("the key has a row of its own in the top table of the reference");
    assert!(row.starts_with("| `agent_update_return` | `false` |"), "the default is false and is written so: {row}");
    // The sentences that the row of an update says are the code's own words, so a change of one is seen here and the page is mended to it.
    let said = [
        follow::UPDATING.to_string(),
        follow::CLOSED.to_string(),
        follow::now_on("2.1.9"),
        follow::still_on("2.1.3"),
        follow::NOT_ENDED.to_string(),
        "The version could not be read".to_string(),
    ];
    for sentence in said {
        assert!(row.contains(&format!("`{sentence}`")), "the row does not say `{sentence}`: {row}");
    }
    for word in ["Return", "ten minutes", "plain words", "brought to the front", "this Mac", "Press Return for me when I update an agent", "no update line"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
