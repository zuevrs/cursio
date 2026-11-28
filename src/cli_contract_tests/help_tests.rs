//! `--help` for every verb (check 1 of the audit). `docs/REFERENCE.md` says "each one has `--help`"; before the mend `cursio ps --help`,
//! `read`, `send`, `spawn` and twelve more answered `--help is not an option of this command` with the code 2, and `cursio hooks --help`
//! gave a line of another command on the error stream. Whether a real binary prints it is `e2e/cli_contract_gui.sh`.

use crate::{HELP_FROM_USAGE, asks_for_help, completions, help, usage_of, verb_help};
use std::collections::BTreeSet;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The verbs whose module answers `--help` as its first word with words of its own (what each of them says is read by the audit's
/// matrix on a real binary, one `--help` for each leaf). A new verb has to be put in this list or in `HELP_FROM_USAGE`.
const OWN_HELP: &[&str] = &[
    "open", "-e", "completions", "uninstall", "doctor", "report", "import", "adapters", "acp", "browser", "mcp", "screen", "git", "project", "checkpoint",
    "schedule", "library", "worktree", "sessions", "account", "rail", "plugin", "omp-config",
];

#[test]
fn the_words_that_ask_for_the_usage_are_found_before_a_double_dash_and_not_after_it() {
    for asks in [&["--help"][..], &["-h"], &["1", "--help"], &["--json", "--help"], &["status", "--help", "--json"]] {
        assert!(asks_for_help(&words(asks)), "{asks:?}");
    }
    for does_not in [&[][..], &["1"], &["--", "--help"], &["1", "--", "-h"], &["x", "-h"], &["--helpful"], &["help"], &["-n", "5"]] {
        assert!(!asks_for_help(&words(does_not)), "{does_not:?}");
    }
}

#[test]
fn a_verb_that_has_no_help_of_its_own_says_its_lines_of_the_usage() {
    for verb in HELP_FROM_USAGE {
        let said = verb_help(verb).unwrap_or_else(|| panic!("`cursio {verb} --help` says nothing"));
        let named = match *verb {
            "list" => "ps",
            "kill" => "close",
            other => other,
        };
        assert!(said.contains(&format!("cursio {named}")), "{verb}: {said}");
        assert!(said.ends_with('\n'), "{verb}: a line is not ended");
    }
}

#[test]
fn the_help_of_the_control_family_says_what_its_exit_codes_are_and_the_others_do_not_borrow_them() {
    for verb in ["ps", "whoami", "spawn", "read", "send", "keys", "answer", "wait", "name", "close", "kill", "restart", "tab", "agent"] {
        let said = verb_help(verb).unwrap();
        assert!(said.contains("Exit status: 0 done"), "{verb}: its help does not say its exit codes");
        assert!(said.contains("5 refused"), "{verb}");
    }
    for verb in ["status", "statusline", "hooks"] {
        let said = verb_help(verb).unwrap();
        assert!(!said.contains("Exit status:"), "{verb}: the notes of the panes' commands are not its own");
    }
}

#[test]
fn the_lines_of_one_verb_are_not_the_lines_of_the_next() {
    let ps = usage_of("ps").unwrap();
    assert!(ps.contains("cursio ps [--json]") && !ps.contains("cursio whoami"), "{ps}");
    // A verb with several lines has them all (and the aliases are the verbs that they stand for).
    let tab = usage_of("tab").unwrap();
    for line in ["cursio tab new", "cursio tab go", "cursio tab ls", "cursio tab close"] {
        assert!(tab.contains(line), "{tab}");
    }
    assert!(!tab.contains("cursio agent"), "{tab}");
    assert_eq!(usage_of("list"), usage_of("ps"));
    assert_eq!(usage_of("kill"), usage_of("close"));
    // A word that is no verb has no lines.
    assert_eq!(usage_of("nonesuch"), None);
    assert_eq!(usage_of(""), None);
}

#[test]
fn every_verb_of_the_completions_has_help_of_its_own_or_the_usage_for_it() {
    let own: BTreeSet<&str> = OWN_HELP.iter().copied().collect();
    let from_usage: BTreeSet<&str> = HELP_FROM_USAGE.iter().copied().collect();
    assert!(own.is_disjoint(&from_usage), "a verb is in both lists: {:?}", own.intersection(&from_usage).collect::<Vec<_>>());
    for verb in completions::VERBS.iter().filter(|verb| !verb.name.starts_with("--")) {
        assert!(
            own.contains(verb.name) || from_usage.contains(verb.name),
            "`cursio {} --help`: a verb that is in neither list says nothing, or an error (put it in OWN_HELP or in HELP_FROM_USAGE)",
            verb.name
        );
        assert!(usage_of(verb.name).is_some(), "the usage text has no lines for `{}`", verb.name);
    }
}

#[test]
fn the_help_of_a_verb_names_each_flag_that_the_completions_know_for_it() {
    let tokens = |text: &str| -> BTreeSet<String> {
        text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).filter(|token| !token.is_empty()).map(str::to_string).collect()
    };
    let mut missing = Vec::new();
    for verb in completions::VERBS.iter().filter(|verb| HELP_FROM_USAGE.contains(&verb.name)) {
        let said = tokens(&verb_help(verb.name).unwrap());
        for flag in verb.flags.iter().filter(|flag| **flag != "--machine" && **flag != "--help") {
            if !said.contains(*flag) {
                missing.push(format!("{} {flag}", verb.name));
            }
        }
    }
    assert!(missing.is_empty(), "the lines of these verbs in `cursio --help` do not name a flag the verb takes: {missing:?}");
}

#[test]
fn the_global_help_still_names_every_verb_and_is_the_text_that_the_verbs_were_cut_from() {
    let all = help();
    for verb in HELP_FROM_USAGE {
        let lines = usage_of(verb).unwrap();
        for line in lines.lines() {
            assert!(all.contains(line), "`cursio {verb} --help` says a line that `cursio --help` does not: {line}");
        }
    }
}
