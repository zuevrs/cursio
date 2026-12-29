//! `cursio actions` (`build105`, t7): the one list of verbs and tools. What it lists is read out of tables that were there before it, so these tests
//! hold it to everything that names a verb: the text of `cursio --help` (both ways), the dispatcher's own tables (`FAR_VERBS`, `HELP_FROM_USAGE`,
//! `control::PANE_VERBS`), each verb's `--machine` and `--json` against the usage that says them, and the shape of what is printed. The tools are held
//! to the server's own `tools/list` in `mcp/listing_tests.rs`.

use crate::action_list::*;
use serde_json::Value;
use std::collections::BTreeSet;

/// The verbs that `cursio --help` names: the word after `cursio` at the start of an entry (seven blanks, or none where a text that goes on after a
/// `\` lost its indent). The entry `cursio ... --machine NAME` is about all of them and names none.
fn verbs_of_the_help() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in crate::help().lines() {
        let Some(named) = line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")) else { continue };
        let word = named.split_whitespace().next().unwrap_or_default();
        if word.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '-') {
            names.insert(word.to_string());
        }
    }
    names
}

/// The verb that a word of the dispatcher's tables stands for in `cursio --help`: `list` and `kill` are aliases of `ps` and `close`, and `skill` is
/// the Skill that `--skill` prints.
fn stands_for(word: &str) -> &str {
    match word {
        "list" => "ps",
        "kill" => "close",
        "skill" => "--skill",
        other => other,
    }
}

fn verb_named(name: &str) -> Verb {
    verbs().into_iter().find(|verb| verb.name == name).unwrap_or_else(|| panic!("cursio actions has no verb `{name}`"))
}

#[test]
fn the_list_has_every_verb_of_the_help_and_no_other_and_each_once() {
    super::register_verbs();
    let listed: Vec<&str> = verbs().iter().map(|verb| verb.name).collect();
    let once: BTreeSet<&str> = listed.iter().copied().collect();
    assert_eq!(once.len(), listed.len(), "a verb is listed twice: {listed:?}");
    let helped = verbs_of_the_help();
    assert!(helped.len() >= 40, "the scan of the help found only {helped:?}");
    let missing: Vec<&String> = helped.iter().filter(|name| !once.contains(name.as_str())).collect();
    let extra: Vec<&&str> = listed.iter().filter(|name| !helped.contains(**name)).collect();
    assert!(missing.is_empty(), "in `cursio --help` and not in `cursio actions`: {missing:?}");
    assert!(extra.is_empty(), "in `cursio actions` and not in `cursio --help`: {extra:?}");
    assert!(once.contains("actions"), "the verb is in its own list");
}

#[test]
fn every_verb_the_dispatcher_knows_by_its_own_tables_is_in_the_list() {
    super::register_verbs();
    let listed: BTreeSet<&str> = verbs().iter().map(|verb| verb.name).collect();
    let tables: [(&str, Vec<&str>); 3] = [
        ("FAR_VERBS", crate::FAR_VERBS.iter().map(|(verb, _)| *verb).collect()),
        ("HELP_FROM_USAGE", crate::HELP_FROM_USAGE.to_vec()),
        ("PANE_VERBS", crate::control::PANE_VERBS.to_vec()),
    ];
    for (table, words) in tables {
        for word in words {
            assert!(listed.contains(stands_for(word)), "`{word}` is in {table}, and `cursio actions` has no verb `{}`", stands_for(word));
        }
    }
}

#[test]
fn a_verb_takes_a_computer_when_its_usage_says_so_or_the_dispatcher_hands_it_over_or_it_works_panes() {
    super::register_verbs();
    for verb in verbs() {
        let says = verb.help.split(|c: char| c.is_whitespace() || "[]|(),;".contains(c)).any(|word| word == "--machine");
        assert!(!says || verb.machine, "`{}`: its usage names --machine and the list says it takes none", verb.name);
        assert!(crate::far_verb(verb.name).is_none() || verb.machine, "`{}` is handed to another computer and the list says no", verb.name);
    }
    for name in ["ps", "whoami", "spawn", "read", "send", "keys", "answer", "wait", "name", "close", "restart", "tab", "agent", "open", "hooks", "git", "sessions"] {
        assert!(verb_named(name).machine, "{name}");
    }
    // What is about this computer only (or about no pane at all) is not offered a computer by being listed.
    for name in ["--list", "--version", "--daemon", "--skill", "completions", "mcp", "actions", "status", "statusline", "report"] {
        assert!(!verb_named(name).machine, "{name}");
    }
}

#[test]
fn a_verb_whose_usage_names_json_takes_it() {
    super::register_verbs();
    for verb in verbs() {
        let named = verb.help.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).any(|word| word == "--json");
        assert!(!named || verb.json, "`{}`: its usage names --json and the list says it takes none", verb.name);
        assert_eq!(verb.json, verb.flags.contains(&"--json"));
    }
    for name in ["ps", "whoami", "wait", "tab", "agent", "git", "doctor", "library", "actions"] {
        assert!(verb_named(name).json, "{name}");
    }
    assert!(!verb_named("send").json && !verb_named("--list").json);
}

#[test]
fn every_verb_has_one_line_about_it_and_the_lines_of_its_help() {
    super::register_verbs();
    for verb in verbs() {
        assert!(!verb.about.trim().is_empty() && !verb.about.contains('\n'), "`{}`: about is {:?}", verb.name, verb.about);
        assert!(verb.help.contains(&format!("cursio {}", verb.name)), "`{}`: its help is {:?}", verb.name, verb.help);
        assert!(verb.help.ends_with('\n'), "`{}`: a line of its help is not ended", verb.name);
        assert!(verb.flags.iter().all(|flag| flag.starts_with('-')), "`{}`: {:?}", verb.name, verb.flags);
    }
    // The words after a verb are what the completions offer after it.
    assert_eq!(verb_named("hooks").then, &["install", "uninstall", "status", "look"]);
    assert!(verb_named("ps").then.is_empty());
}

#[test]
fn the_json_is_one_object_with_the_verbs_and_the_tools_and_each_name_once() {
    super::register_verbs();
    let list = list_json();
    assert_eq!(list["version"], env!("CARGO_PKG_VERSION"));
    for key in ["verbs", "tools"] {
        let names: Vec<&str> = list[key].as_array().expect("an array").iter().map(|item| item["name"].as_str().expect("a name")).collect();
        let once: BTreeSet<&str> = names.iter().copied().collect();
        assert!(names.len() >= 15, "{key}: {names:?}");
        assert_eq!(once.len(), names.len(), "{key}: a name is twice: {names:?}");
    }
    let ps = list["verbs"].as_array().expect("verbs").iter().find(|verb| verb["name"] == "ps").expect("ps");
    assert_eq!((ps["json"].as_bool(), ps["machine"].as_bool()), (Some(true), Some(true)));
    assert!(ps["flags"].as_array().expect("flags").iter().any(|flag| flag == "--json"));
    assert!(ps["help"].as_str().expect("help").contains("cursio ps [--json]"));
    let send = list["tools"].as_array().expect("tools").iter().find(|tool| tool["name"] == "pane_send").expect("pane_send");
    assert_eq!(send["effect"], "does");
    assert!(send["args"].as_array().expect("args").iter().any(|arg| arg["name"] == "pane" && arg["required"] == true), "{send}");
    assert!(!send["about"].as_str().expect("about").is_empty());
    // A program that reads it as text and as JSON again gets what was said.
    assert_eq!(serde_json::from_str::<Value>(&list.to_string()).expect("json"), list);
}

#[test]
fn the_text_names_every_verb_and_every_tool_on_a_line_of_its_own() {
    super::register_verbs();
    let text = list_text();
    let lines: Vec<&str> = text.lines().map(str::trim_start).collect();
    for verb in verbs() {
        assert!(lines.iter().any(|line| line.starts_with(&format!("{} ", verb.name)) && line.ends_with(verb.about)), "{}", verb.name);
    }
    // Compare the command with the tools served on this system, as the command now does.
    for tool in crate::mcp::listing_on(crate::win_help::here()) {
        assert!(lines.iter().any(|line| line.starts_with(&format!("{} ", tool.name))), "{}", tool.name);
    }
}

#[test]
fn an_argument_that_is_not_known_is_refused_with_2_and_nothing_is_listed() {
    super::register_verbs();
    for words in [&["--yaml"][..], &["ps"], &["--json", "x"], &["-j"], &[""]] {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        assert_eq!(command(&words), 2, "{words:?}");
    }
    assert_eq!(command(&[]), 0);
    assert_eq!(command(&["--json".to_string(), "--json".to_string()]), 0);
}

#[test]
fn the_docs_and_the_built_in_skill_say_that_the_list_exists() {
    super::register_verbs();
    let docs = crate::testkit::tree::read("docs/agents.md");
    assert!(docs.contains("cursio actions --json"), "docs/agents.md does not say that `cursio actions --json` lists what an agent can run");
    let skill = crate::library::builtin_cursio_skill_md();
    assert!(skill.contains("cursio actions"), "the built-in skill does not say that `cursio actions` lists every verb and tool");
    // The skill stays thin: a line more, not a page (`BUILTIN_CURSIO_SKILL_COMMANDS` is the part that is written by hand, and `library::name_tabs_tests` holds the
    // skill with the line that asks for names as well to 25 lines with its front matter).
    assert!(skill.lines().count() <= 24, "{} lines", skill.lines().count());
}
