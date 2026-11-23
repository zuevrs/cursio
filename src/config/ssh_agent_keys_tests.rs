//! `ssh_agent` and `ssh_agent_path` (his A1065, b3513): which agent ssh asks for keys when Cursio opens a connection to a computer. The choice is one of three words and the system's unless the file says another; a word that is
//! none of them is a mistake of the file with its line, and the rest of it is kept (the choice is then the system's, as it was); Settings writes one flat key at the top of the file and changes the same key in place; the
//! template names both keys among the keys of the top; the reference says what each does and what it does not reach.

use super::*;
use crate::config_edit::{Pick, apply};
use crate::ssh_agent::Choice;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn the_choice_is_the_systems_unless_the_file_says_another_word_and_the_path_is_empty_unless_it_names_one() {
    let none = Config::default();
    assert_eq!((none.ssh_agent, none.ssh_agent_path.as_str()), (Choice::System, ""), "a config that was never written");
    assert_eq!(Config::parse("").unwrap().ssh_agent, Choice::System, "and an empty file");
    for (word, choice) in [("system", Choice::System), ("mac", Choice::Mac), ("custom", Choice::Custom)] {
        let config = Config::parse(&format!("ssh_agent = \"{word}\"\nssh_agent_path = \"~/a.sock\"\n")).unwrap();
        assert_eq!((config.ssh_agent, config.ssh_agent_path.as_str()), (choice, "~/a.sock"), "{word}");
    }
    assert_eq!(Config::parse("ssh_agent_path = \"/run/a.sock\"\n").unwrap().ssh_agent, Choice::System, "a path alone does not choose the custom agent");
}

#[test]
fn a_word_that_is_none_of_the_three_is_a_mistake_of_the_file_and_the_choice_stays_the_systems() {
    for value in ["\"keychain\"", "\"Mac\"", "\"\"", "true", "1", "[\"mac\"]"] {
        assert!(Config::parse(&format!("ssh_agent = {value}\n")).is_err(), "ssh_agent = {value}");
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\nssh_agent = \"1password\"\ndensity = \"compact\"\n").unwrap();
    assert_eq!((config.tabs, config.density, config.ssh_agent), (TabsLayout::Vertical, Density::Compact, Choice::System), "the rest of the file is kept");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("ssh_agent"), "{left_out:?}");
}

#[test]
fn settings_writes_the_choice_as_one_flat_key_at_the_top_and_changes_it_in_place() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::SshAgent(Choice::Mac).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.ssh_agent, Choice::Mac, "written");
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(lines_of(&text, "ssh_agent"), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("ssh_agent = \"mac\""), "the word of the choice in the file:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("ssh_agent")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::SshAgent(Choice::System).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().ssh_agent, Choice::System, "and the system's again");
        assert_eq!(lines_of(&back, "ssh_agent"), 1, "the same key is changed in place:\n{back}");
    }
}

#[test]
fn the_template_names_both_keys_among_the_keys_at_the_top_each_at_its_default() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    let choice = "# ssh_agent = \"system\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == choice).count(), 1, "{choice}");
    assert_eq!(Config::parse(&choice[2..]).unwrap().ssh_agent, Choice::System, "the template's own line says what the default is");
    // Mended to the new fact: the line of the path says its default, an empty path, as the reference does (`docs_tests::claims_tests` holds the two to each other); the example of a path is in the sentence over it.
    let path = "# ssh_agent_path = \"\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == path).count(), 1, "{path}");
    assert_eq!(Config::parse(&path[2..]).unwrap().ssh_agent_path, "", "the template's own line says what the default is: no path");
    for key in ["# ssh_agent = ", "# ssh_agent_path = "] {
        assert!(at(key) < at("# [font]"), "{key}: a key of the top, not of a table");
        assert!(at("# computers_only_online") < at(key), "{key}: it stands after the keys that were there");
    }
}

#[test]
fn the_reference_says_what_each_does_and_what_it_does_not_reach() {
    let row = |key: &str| REFERENCE.lines().find(|line| line.starts_with(&format!("| `{key}` |"))).unwrap_or_else(|| panic!("the table has a row for {key}")).to_string();
    for word in ["`\"system\"`", "`system`", "`mac`", "`custom`", "`SSH_AUTH_SOCK`", "`ssh_agent_path`", "forwards", "no ssh that you type in a pane", "`SSH agent`"] {
        assert!(row("ssh_agent").contains(word), "the row of ssh_agent in REFERENCE.md does not say {word}");
    }
    for word in ["`\"\"`", "`ssh_agent = \"custom\"`", "`~/`"] {
        assert!(row("ssh_agent_path").contains(word), "the row of ssh_agent_path in REFERENCE.md does not say {word}");
    }
}

#[test]
fn settings_writes_the_path_trimmed_as_a_flat_key_at_the_top_and_a_blank_path_takes_the_key_out() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::SshAgentPath("  ~/.ssh/agent.sock ".to_string()).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.ssh_agent_path, "~/.ssh/agent.sock", "written without the spaces round it");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "the rest of the file is not what it writes");
        assert_eq!(lines_of(&text, "ssh_agent_path"), 1, "one key is written, never two:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("ssh_agent_path")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::SshAgentPath("   ".to_string()).changes()).unwrap();
        assert_eq!(lines_of(&back, "ssh_agent_path"), 0, "a blank path takes the key out:\n{back}");
        assert_eq!(Config::parse(&back).unwrap().ssh_agent_path, "");
    }
}

#[test]
fn writing_the_path_does_not_choose_the_agent_and_choosing_the_agent_does_not_write_the_path() {
    let only_path = Config::parse(&apply("", &Pick::SshAgentPath("/run/a.sock".to_string()).changes()).unwrap()).unwrap();
    assert_eq!((only_path.ssh_agent, only_path.ssh_agent_path.as_str()), (Choice::System, "/run/a.sock"));
    let only_choice = Config::parse(&apply("", &Pick::SshAgent(Choice::Custom).changes()).unwrap()).unwrap();
    assert_eq!((only_choice.ssh_agent, only_choice.ssh_agent_path.as_str()), (Choice::Custom, ""));
    let both = apply(&apply("", &Pick::SshAgent(Choice::Custom).changes()).unwrap(), &Pick::SshAgentPath("/run/a.sock".to_string()).changes()).unwrap();
    let config = Config::parse(&both).unwrap();
    assert_eq!((config.ssh_agent, config.ssh_agent_path.as_str()), (Choice::Custom, "/run/a.sock"), "{both}");
}
