//! The table of what a new Thread of each agent starts with (`[agent_start.NAME]`, `config/agent_start.rs`): how a file is read, how the window writes one word of it and takes it out, the line of a
//! plain start that carries the words (`profiles::line_with_starts`) and the line of today where there are none, the mode read through `vendors::power` as any mode is, and the level of Cursio's tools
//! that an agent is given (`View::tools_for`): the agent's own wins over the general one, the rule of a project still caps it and the master switch turns it off.

use super::*;
use crate::atomic_file::kit;
use crate::catalogue::{self, Entry, Kind};
use crate::config_edit::{Pick, apply};
use crate::vendors::{self, VendorId, power};
use std::path::{Path, PathBuf};

/// A folder of the test's own, spelled as the disk has it (the temp folder of a Mac is behind a link: `/var` is `/private/var`).
fn place(name: &str) -> PathBuf {
    crate::os_fs::canonical(kit::folder(name)).unwrap()
}

/// The word of a folder in the text of a file, between double quotes.
fn written(folder: &Path) -> String {
    crate::testkit::in_toml(folder)
}

fn entry_of(config: &Config, key: &str) -> Entry {
    let card = vendors::by_key(key).expect("a card of that key");
    catalogue::merged(config)
        .entries
        .into_iter()
        .find(|entry| !entry.own && entry.kind == Kind::Acp && vendors::by_name(&entry.name) == Some(card))
        .unwrap_or_else(|| panic!("the catalogue has a Thread of {key}"))
}

/// The words between Cursio's `acp` and the ` -- ` that begins the agent's own: where the model, the effort and the mode go.
fn own_words(line: &str) -> &str {
    let at = line.find(" -- ").expect("a Thread's line has the agent after a ` -- `");
    &line[..at]
}

const TABLE: &str = "[agent_start.claude]\nmodel = \"opus\"\neffort = \"high\"\nmode = \"plan\"\ntools = \"read\"\n\n[agent_start.codex]\nmodel = \"gpt-5\"\n";

#[test]
fn a_file_with_no_table_says_nothing_for_any_agent() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse(TEMPLATE).unwrap()] {
        assert!(config.agent_start.is_empty());
        for card in vendors::all() {
            assert_eq!(config.agent_start_of(*card), None, "{card:?}");
        }
    }
}

#[test]
fn the_table_is_read_by_the_key_of_the_card() {
    let config = Config::parse(TABLE).unwrap();
    let claude = config.agent_start_of(VendorId::Claude).expect("a table for Claude Code");
    assert_eq!(
        (claude.model.as_deref(), claude.effort.as_deref(), claude.mode.as_deref(), claude.tools),
        (Some("opus"), Some("high"), Some("plan"), Some(ChatTools::Read))
    );
    let codex = config.agent_start_of(VendorId::Codex).expect("a table for Codex");
    assert_eq!((codex.model.as_deref(), codex.effort.as_deref(), codex.mode.as_deref(), codex.tools), (Some("gpt-5"), None, None, None));
    assert_eq!(config.agent_start_of(VendorId::Omp), None, "an agent that is not in the file has none");
    assert!(claude.has_words() && !claude.is_empty());
}

#[test]
fn a_card_that_is_called_by_its_name_is_the_same_card() {
    let config = Config::parse("[agent_start.\"Claude Code\"]\nmodel = \"sonnet\"\n").unwrap();
    assert!(config.agent_start.contains_key("claude"), "{:?}", config.agent_start.keys().collect::<Vec<_>>());
    assert_eq!(config.agent_start_of(VendorId::Claude).and_then(|start| start.model.as_deref()), Some("sonnet"));
}

#[test]
fn a_value_of_the_wrong_kind_is_left_out_with_its_line_and_the_rest_is_kept() {
    let text = "theme = \"dark\"\n\n[agent_start.claude]\nmodel = 3\neffort = \"high\"\n\n[agent_start.codex]\nmodel = \"gpt-5\"\ntools = \"everything\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!(left_out.len(), 2, "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("agent_start") && left.line == 4), "{left_out:?}");
    assert!(left_out.iter().any(|left| left.key.contains("agent_start") && left.line == 9), "{left_out:?}");
    assert_eq!(config.agent_start_of(VendorId::Claude).and_then(|start| start.effort.as_deref()), Some("high"), "the key that is good stays");
    assert_eq!(config.agent_start_of(VendorId::Claude).and_then(|start| start.model.as_deref()), None);
    let codex = config.agent_start_of(VendorId::Codex).expect("the table of Codex stays");
    assert_eq!((codex.model.as_deref(), codex.tools), (Some("gpt-5"), None), "a level that is none of the four is left out and nothing else with it");
}

#[test]
fn a_hand_made_file_is_held_to_what_a_word_can_be() {
    let long = "x".repeat(300);
    let text = format!(
        "[agent_start.claude]\nmodel = \"  opus  \"\neffort = \"\"\nmode = \"two\\nlines\"\n\n[agent_start.codex]\nmodel = \"{long}\"\n\n[agent_start.nobody]\nmodel = \"x\"\n\n[agent_start.omp]\neffort = \"  \"\n"
    );
    let config = Config::parse(&text).unwrap();
    let claude = config.agent_start_of(VendorId::Claude).expect("what is left of Claude's table");
    assert_eq!(
        (claude.model.as_deref(), claude.effort.as_deref(), claude.mode.as_deref()),
        (Some("opus"), None, Some("two lines")),
        "trimmed; an empty word is none; a word on two lines is made one line, as the word of a profile is, and the line is then quoted as one word"
    );
    let codex = config.agent_start_of(VendorId::Codex).and_then(|start| start.model.as_deref()).expect("what is left of Codex's table");
    assert_eq!(codex.chars().count(), profile::MOST_PROFILE_WORD, "a model's word that is too long is cut where a profile's word is cut, and the table keeps what is left");
    assert!(!config.agent_start.contains_key("nobody"), "a table that no card has is dropped");
    assert!(!config.agent_start.contains_key("omp"), "and so is one with nothing left in it");
}

fn lines_of(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn a_word_is_written_in_its_agents_table_and_the_last_one_taken_out_takes_the_table_with_it() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let one = apply(start, &Pick::AgentStart("claude", StartWord::Model, Some("opus".to_string())).changes()).unwrap();
        assert_eq!(Config::parse(&one).unwrap().agent_start_of(VendorId::Claude).and_then(|start| start.model.clone()), Some("opus".to_string()), "{one}");
        assert!(one.contains("[agent_start.claude]"), "the agent's table has a header of its own:\n{one}");
        let two = apply(&one, &Pick::AgentStart("claude", StartWord::Effort, Some("high".to_string())).changes()).unwrap();
        let both = Config::parse(&two).unwrap();
        let claude = both.agent_start_of(VendorId::Claude).unwrap();
        assert_eq!((claude.model.as_deref(), claude.effort.as_deref()), (Some("opus"), Some("high")), "{two}");
        assert_eq!(lines_of(&two, "[agent_start.claude]"), 1, "the same table is written in:\n{two}");
        let changed = apply(&two, &Pick::AgentStart("claude", StartWord::Model, Some("sonnet".to_string())).changes()).unwrap();
        assert_eq!(lines_of(&changed, "model"), 1, "the same key is changed in place:\n{changed}");
        let other = apply(&changed, &Pick::AgentStart("codex", StartWord::Model, Some("gpt-5".to_string())).changes()).unwrap();
        let held = Config::parse(&other).unwrap();
        assert_eq!(held.agent_start.len(), 2, "an agent's words are its own:\n{other}");
        let tools = apply(&other, &Pick::AgentStart("codex", StartWord::Tools, Some("read".to_string())).changes()).unwrap();
        assert_eq!(Config::parse(&tools).unwrap().agent_start_of(VendorId::Codex).and_then(|start| start.tools), Some(ChatTools::Read), "{tools}");
        let gone = apply(&tools, &Pick::AgentStart("claude", StartWord::Model, None).changes()).unwrap();
        let rest = Config::parse(&gone).unwrap();
        assert_eq!(rest.agent_start_of(VendorId::Claude).and_then(|start| start.model.as_deref()), None, "{gone}");
        assert_eq!(rest.agent_start_of(VendorId::Claude).and_then(|start| start.effort.as_deref()), Some("high"), "the other word of the agent is not touched");
        assert!(rest.agent_start_of(VendorId::Codex).is_some(), "nor is the other agent");
        let none = apply(&apply(&gone, &Pick::AgentStart("claude", StartWord::Effort, None).changes()).unwrap(), &Pick::AgentStart("codex", StartWord::Model, Some("  ".to_string())).changes()).unwrap();
        let none = apply(&none, &Pick::AgentStart("codex", StartWord::Tools, None).changes()).unwrap();
        assert!(Config::parse(&none).unwrap().agent_start.is_empty(), "{none}");
        assert_eq!(lines_of(&none, "[agent_start"), 0, "the tables that are left with nothing go:\n{none}");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn a_word_that_is_not_there_is_taken_out_with_no_change_to_the_file() {
    for start in ["", "theme = \"dark\"\n", "# a comment\n\n[agent_start.codex]\nmodel = \"gpt-5\"\n"] {
        let same = apply(start, &Pick::AgentStart("claude", StartWord::Mode, None).changes()).unwrap();
        assert_eq!(Config::parse(&same).unwrap().agent_start, Config::parse(start).unwrap().agent_start, "{same:?}");
        // The same tables, and the same file: a word that is not there makes no table of its own, not even one with nothing in it.
        assert_eq!(same, start, "the text is as it was");
    }
}

#[test]
fn a_comment_by_a_word_stays_when_the_word_is_changed() {
    let start = "[agent_start.claude]\nmodel = \"opus\" # the big one\neffort = \"high\"\n";
    let changed = apply(start, &Pick::AgentStart("claude", StartWord::Model, Some("sonnet".to_string())).changes()).unwrap();
    assert!(changed.contains("model = \"sonnet\" # the big one"), "{changed}");
}

#[test]
fn a_start_with_values_carries_the_three_words_on_its_line() {
    let config = Config::parse("[agent_start.claude]\nmodel = \"opus\"\neffort = \"high\"\nmode = \"plan\"\n").unwrap();
    let entry = entry_of(&config, "claude");
    let (plain, line) = (entry.start_line(), entry.start_line_with_starts(&config));
    let words = own_words(&line);
    for word in ["--model opus", "--effort high", "--mode plan"] {
        assert!(words.contains(word), "`{word}` is among Cursio's own words: {line}");
    }
    assert_eq!(crate::agents::acp_command_of(&line), crate::agents::acp_command_of(&plain), "the agent that is run is the same");
    assert!(line.starts_with(own_words(&plain)), "everything the plain line said is still there: {line}");
}

#[test]
fn a_word_that_is_one_of_three_alone_is_carried_alone() {
    for (table, flag, absent) in [
        ("model = \"opus\"", "--model opus", ["--effort", "--mode"]),
        ("effort = \"low\"", "--effort low", ["--model", "--mode"]),
        ("mode = \"acceptEdits\"", "--mode acceptEdits", ["--model", "--effort"]),
    ] {
        let config = Config::parse(&format!("[agent_start.claude]\n{table}\n")).unwrap();
        let line = entry_of(&config, "claude").start_line_with_starts(&config);
        assert!(own_words(&line).contains(flag), "{line}");
        // Whole words: `--mode` is a substring of `--model`, which is not the same flag.
        for other in absent {
            assert!(!own_words(&line).split_whitespace().any(|word| word == other), "{other} is not in {line}");
        }
    }
}

#[test]
fn a_start_without_values_is_the_line_of_today() {
    // No table at all, a table with only the level of tools (which is no word of the line), a table of another agent, and the table of an agent that is none of the cards.
    let tools_only = Config::parse("[agent_start.claude]\ntools = \"all\"\n").unwrap();
    let other_agent = Config::parse("[agent_start.codex]\nmodel = \"gpt-5\"\neffort = \"low\"\n").unwrap();
    for config in [Config::default(), tools_only, other_agent.clone()] {
        let claude = entry_of(&config, "claude");
        assert_eq!(claude.start_line_with_starts(&config), claude.start_line(), "{:?}", config.agent_start);
    }
    for entry in catalogue::merged(&Config::default()).entries.iter().filter(|entry| entry.kind == Kind::Acp) {
        assert_eq!(entry.start_line_with_starts(&Config::default()), entry.start_line(), "{}", entry.name);
    }
    let codex = entry_of(&other_agent, "codex");
    assert_ne!(codex.start_line_with_starts(&other_agent), codex.start_line(), "the table of Codex is Codex's");
}

#[test]
fn an_agent_of_the_persons_own_and_an_agent_that_opens_in_a_terminal_start_as_they_did() {
    let config = Config::parse("[agent_start.claude]\nmodel = \"opus\"\neffort = \"high\"\nmode = \"plan\"\n").unwrap();
    // A start that is not a Thread has nowhere to put an effort or a mode: the words that are left in the table never refuse a start.
    let card = VendorId::Claude;
    let screen = crate::agents::StartLine::AsGiven("claude --resume abc".to_string());
    assert_eq!(crate::profiles::line_with_starts(screen, card, config.agent_start_of(card)), "claude --resume abc");
    for entry in catalogue::merged(&config).entries.iter().filter(|entry| entry.kind != Kind::Acp || entry.own) {
        assert_eq!(entry.start_line_with_starts(&config), entry.start_line(), "{}", entry.name);
    }
}

#[test]
fn a_mode_is_carried_as_the_card_writes_its_id_and_read_through_power_as_any_mode_is() {
    let level = |mode: &str| {
        let config = Config::parse(&format!("[agent_start.claude]\nmode = \"{mode}\"\n")).unwrap();
        let line = entry_of(&config, "claude").start_line_with_starts(&config);
        (own_words(&line).to_string(), power::asked_by(&line))
    };
    let plain = entry_of(&Config::default(), "claude").start_line();
    assert_eq!(power::asked_by(&plain), power::Level::Edits, "a plain start of Claude Code begins in auto, which edits");
    let (words, asked) = level("plan");
    assert!(words.contains("--mode plan"), "{words}");
    assert_eq!(asked, power::Level::Safe, "plan only reads");
    let (words, asked) = level("Accept Edits");
    assert!(words.contains("--mode acceptEdits"), "the name of a mode is carried as its id: {words}");
    assert_eq!(asked, power::Level::Edits);
    let (_, asked) = level("bypassPermissions");
    assert_eq!(asked, power::Level::Full, "a mode that skips every ask is read as the most");
}

#[test]
fn a_helper_with_a_mode_from_the_table_is_held_to_its_manager_like_any_other_start() {
    let manager: Vec<String> = ["claude", "--permission-mode", "plan"].map(String::from).to_vec();
    let line = |mode: &str| {
        let config = Config::parse(&format!("[agent_start.claude]\nmode = \"{mode}\"\n")).unwrap();
        entry_of(&config, "claude").start_line_with_starts(&config)
    };
    let refused = power::verdict_in(power::asked_by(&line("bypassPermissions")), "Claude Code", Some(&manager), None).expect_err("a Manager that only reads starts nothing that skips every ask");
    assert!(refused.starts_with("refused:"), "{refused}");
    assert!(power::verdict_in(power::asked_by(&line("plan")), "Claude Code", Some(&manager), None).is_ok(), "a helper that only reads is let through");
}

#[test]
fn the_card_of_a_start_line_is_the_card_of_its_agent() {
    for entry in catalogue::merged(&Config::default()).entries.iter().filter(|entry| !entry.own && entry.kind == Kind::Acp) {
        assert_eq!(card_of_line(&entry.start_line()), vendors::by_name(&entry.name), "{}", entry.name);
    }
    assert_eq!(card_of_line("claude"), None, "a line that starts no Thread has no agent to read");
    assert_eq!(card_of_line(""), None);
}

#[test]
fn the_level_of_an_agent_wins_over_the_general_one_and_an_agent_with_none_follows_it() {
    let config = Config::parse("chat_tools = \"panes\"\n\n[agent_start.claude]\ntools = \"read\"\n\n[agent_start.codex]\ntools = \"all\"\n").unwrap();
    let view = config.general_view();
    assert_eq!(view.tools_for(&config, Some(VendorId::Claude)), ChatTools::Read, "lower than the general level");
    assert_eq!(view.tools_for(&config, Some(VendorId::Codex)), ChatTools::All, "and higher");
    assert_eq!(view.tools_for(&config, Some(VendorId::Omp)), ChatTools::Panes, "an agent with none is the general level");
    assert_eq!(view.tools_for(&config, None), ChatTools::Panes, "and so is a Thread whose agent is not known");
    let none = Config::parse("chat_tools = \"panes\"\n\n[agent_start.claude]\ntools = \"none\"\n").unwrap();
    assert_eq!(none.general_view().tools_for(&none, Some(VendorId::Claude)), ChatTools::None, "No tools is a level of its own and wins as well");
}

#[test]
fn the_rule_of_a_project_still_caps_the_level_of_an_agent_but_never_raises_it() {
    let (mine, elsewhere) = (place("agent-tools-cap-a"), place("agent-tools-cap-b"));
    let text = format!(
        "chat_tools = \"all\"\n\n[agent_start.claude]\ntools = \"all\"\n\n[agent_start.codex]\ntools = \"read\"\n\n[projects.\"{}\"]\nchat_tools = \"panes\"\n",
        written(&mine)
    );
    let config = Config::parse(&text).unwrap();
    let view = config.for_folder(&mine);
    assert!(view.is_set(project::Key::ChatTools), "the project says its own level");
    assert_eq!(view.tools_for(&config, Some(VendorId::Claude)), ChatTools::Panes, "an agent set to all is held to what the project says");
    assert_eq!(view.tools_for(&config, Some(VendorId::Codex)), ChatTools::Read, "an agent set below the project stays below it");
    assert_eq!(view.tools_for(&config, Some(VendorId::Omp)), ChatTools::Panes, "an agent with none is the project's level, as it was");
    assert_eq!(view.tools_for(&config, None), ChatTools::Panes);
    // A folder that is in no project's table caps nothing.
    assert_eq!(config.for_folder(&elsewhere).tools_for(&config, Some(VendorId::Claude)), ChatTools::All);
}

#[test]
fn a_rule_of_a_project_above_the_general_level_is_no_rule_and_caps_nothing() {
    let mine = place("agent-tools-above");
    let text = format!("chat_tools = \"read\"\n\n[agent_start.claude]\ntools = \"panes\"\n\n[projects.\"{}\"]\nchat_tools = \"all\"\n", written(&mine));
    let config = Config::parse(&text).unwrap();
    let view = config.for_folder(&mine);
    assert!(!view.is_set(project::Key::ChatTools), "a project that asks for more than the general level is not heard");
    assert_eq!(view.tools_for(&config, Some(VendorId::Claude)), ChatTools::Panes, "so it does not cap the agent's own level either");
}

#[test]
fn the_master_switch_turns_every_level_off() {
    let mine = place("agent-tools-master");
    let text = format!(
        "remote_control = false\nchat_tools = \"panes\"\n\n[agent_start.claude]\ntools = \"all\"\n\n[projects.\"{}\"]\nchat_tools = \"read\"\n",
        written(&mine)
    );
    let config = Config::parse(&text).unwrap();
    for view in [config.general_view(), config.for_folder(&mine)] {
        assert_eq!(view.tools_for(&config, Some(VendorId::Claude)), ChatTools::None, "an agent's own level is no way round the switch");
        assert_eq!(view.tools_for(&config, Some(VendorId::Codex)), ChatTools::None);
    }
}
