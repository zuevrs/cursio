//! The flags of a command against its words (checks 1 and 7 of the audit): what a usage line names is what the parser takes, read from the
//! code of the parser itself, and a command that reads its words by hand says an option it has not got instead of dropping it.

use crate::control::{check_options, unknown_option};
use crate::usage_of;
use std::collections::{BTreeMap, BTreeSet};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The source of `control.rs` without its tests.
fn control_source() -> &'static str {
    let source = include_str!("../control.rs");
    &source[..source.find("#[cfg(test)]\nmod tests {").expect("control.rs has its tests at the end")]
}

/// The flags that each command of the control family takes, from the `Args::read(...)` that reads them: the function that holds the call
/// names the verb (`tab_new` is `tab`, `agent_start` is `agent`), and every string in the call that begins with a dash is a flag.
fn parsed_flags() -> BTreeMap<String, BTreeSet<String>> {
    let source = control_source();
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut at = 0;
    while let Some(start) = source[at..].find("Args::read(").map(|found| found + at) {
        let end = source[start..].find(")?;").or_else(|| source[start..].find(").map_err")).map(|found| found + start).expect("the call ends");
        let head = &source[..start];
        let function = head.rfind("\nfn ").map(|at| &head[at + 4..]).expect("a call is inside a function");
        let function = function.split('(').next().unwrap();
        let verb = function.split('_').next().unwrap();
        for piece in source[start..end].split('"').skip(1).step_by(2) {
            if piece.starts_with('-') {
                found.entry(verb.to_string()).or_default().insert(piece.to_string());
            }
        }
        at = end;
    }
    found
}

/// The words of a usage text that are options: `--json`, `-n`.
fn options_named(usage: &str) -> BTreeSet<String> {
    usage
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-'))
        .filter(|word| word.starts_with('-') && word.len() > 1 && word.trim_start_matches('-').chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
        .map(str::to_string)
        .collect()
}

#[test]
fn the_flags_that_the_parsers_of_the_control_family_take_are_all_in_the_usage_of_their_verb() {
    let parsed = parsed_flags();
    assert!(parsed.len() >= 12, "the scan found only {:?}: the code of the parsers moved", parsed.keys().collect::<Vec<_>>());
    let mut missing = Vec::new();
    for (verb, flags) in &parsed {
        // A verb that has a parser and no lines in `cursio --help` was `cursio machine update`, which only the Skill named.
        let Some(usage) = usage_of(verb) else {
            missing.push(format!("cursio {verb} has a parser and no lines in the usage text"));
            continue;
        };
        let named = options_named(&usage);
        for flag in flags {
            if !named.contains(flag) {
                missing.push(format!("cursio {verb} takes {flag}, and its usage does not name it"));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn the_usage_of_a_verb_of_the_control_family_names_no_flag_that_its_parser_has_not() {
    let parsed = parsed_flags();
    let mut extra = Vec::new();
    for (verb, flags) in &parsed {
        let Some(usage) = usage_of(verb) else { continue };
        for named in options_named(&usage) {
            // `--machine` is read before the verb is, and `--help` before the parser.
            if !flags.contains(&named) && !["--machine", "--help"].contains(&named.as_str()) {
                extra.push(format!("the usage of cursio {verb} names {named}, and its parser does not take it"));
            }
        }
    }
    assert!(extra.is_empty(), "{extra:#?}");
}

#[test]
fn an_option_that_a_command_has_not_got_is_found_up_to_a_double_dash_and_not_after_it() {
    assert_eq!(unknown_option(&words(&["list", "--claude"]), &["--json"]), Some("--claude"));
    assert_eq!(unknown_option(&words(&["list", "--json"]), &["--json"]), None);
    assert_eq!(unknown_option(&words(&["install", "-x", "--json"]), &["--json"]), Some("-x"));
    // After `--` a word is the program's own; a lone dash is a name (standard input); a number's minus is no option's.
    assert_eq!(unknown_option(&words(&["--", "--claude"]), &[]), None);
    assert_eq!(unknown_option(&words(&["claude", "-"]), &[]), None);
    assert_eq!(unknown_option(&words(&[]), &[]), None);
}

#[test]
fn the_words_for_an_option_that_is_not_one_say_the_command_and_the_option() {
    let said = check_options("cursio mcp status", &words(&["--all"]), &[]).unwrap_err();
    assert_eq!(said, "cursio mcp status: --all is not an option of this command (`cursio mcp status --help` says which are)");
    assert_eq!(check_options("cursio mcp status", &words(&[]), &[]), Ok(()));
}

#[test]
fn adapters_say_an_option_they_have_not_got_and_do_nothing_for_it() {
    // `cursio adapters install` with no name installs every adapter, so `install --claude` is not to be read as that.
    for line in [&["install", "--claude"][..], &["list", "--jsno"], &["--all"], &["update", "-x"]] {
        assert!(crate::adapters::options_ok(&words(line)).is_err(), "{line:?}");
        assert_eq!(crate::adapters::command(&words(line)), 2, "{line:?}");
    }
    for line in [&["list", "--json"][..], &["install"], &["path", "claude"]] {
        assert_eq!(crate::adapters::options_ok(&words(line)), Ok(()), "{line:?}");
    }
}

#[test]
fn hooks_look_says_an_option_it_has_not_got_and_reads_nothing_for_it() {
    assert_eq!(crate::hooks::hooks_command(&words(&["look", "--claude"])), 2);
    assert_eq!(crate::hooks::look_options_ok(&words(&["claude", "--usage"])), Ok(()));
    assert!(crate::hooks::look_options_ok(&words(&["claude", "--use"])).is_err());
}

#[test]
fn mcp_status_takes_no_option() {
    assert_eq!(crate::mcp_setup::status_options_ok(&words(&[])), Ok(()));
    assert!(crate::mcp_setup::status_options_ok(&words(&["--json"])).is_err());
    assert_eq!(crate::mcp::command(&words(&["status", "--json"])), 2);
}

#[test]
fn the_options_that_cursio_mcp_parses_are_all_in_its_usage_text_and_only_the_two_old_aliases_are_not() {
    let source = include_str!("../mcp.rs");
    let from = source.find("pub fn parse(args").expect("mcp.rs has `Options::parse`");
    let parse = &source[from..from + source[from..].find("pub fn from_scope").expect("and `from_scope` after it")];
    let named = options_named(crate::mcp::USAGE);
    // `--read` and `--git` are the old words of `--read-only` and `--project`; the usage says the new ones.
    let aliases = ["--read", "--git"];
    let mut missing = Vec::new();
    for piece in parse.split('"').skip(1).step_by(2) {
        let is_option = piece.starts_with("--") && piece.len() > 2 && piece.chars().all(|ch| ch == '-' || ch.is_ascii_lowercase());
        if is_option && !aliases.contains(&piece) && !named.contains(piece) {
            missing.push(piece.to_string());
        }
    }
    assert!(missing.is_empty(), "`cursio mcp` takes {missing:?} and its usage does not name them");
}

// `gitops::answer` is the window build's (the headless server has no window to ask it), so the test that reads the usage through it is too.
#[cfg(feature = "gui")]
#[test]
fn the_flags_that_cursio_git_reads_are_all_in_its_usage_text() {
    // The parser reads each flag by asking for it (`line.flag("--yes")`, `line.value("-F")`, `line.values("-m")`), so the asks are the list.
    let source = include_str!("../gitops/cli.rs");
    let source = &source[..source.find("#[cfg(test)]").unwrap_or(source.len())];
    let (code, usage, _) = crate::gitops::answer(&["--help".to_string()]);
    assert_eq!(code, 0, "{usage}");
    let named = options_named(&usage);
    let mut read = BTreeSet::new();
    for ask in ["line.flag(\"", "line.value(\"", "line.values(\""] {
        for (at, _) in source.match_indices(ask) {
            let flag: String = source[at + ask.len()..].chars().take_while(|letter| *letter != '"').collect();
            read.insert(flag);
        }
    }
    assert!(read.len() >= 25, "the scan found only {read:?}: the parser of `cursio git` moved");
    let missing: Vec<&String> = read.iter().filter(|flag| !named.contains(*flag)).collect();
    assert!(missing.is_empty(), "`cursio git` reads {missing:?} and its usage does not name them");
}

