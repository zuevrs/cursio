//! `--help` of the leaves that `help_tests` did not reach (check 1 of the audit): the flags that are commands by themselves, and `cursio machine
//! update`, which only the Skill named. Before the mend `cursio --kill-server --help` ended the session server and every pane it ran, `cursio
//! --list --help` listed them, `cursio --daemon --help` ran a server in the terminal, and `cursio machine --help` said `--help is not an option`.

use crate::{HELP_FROM_USAGE, asks_for_help, help, usage_of, verb_help, verb_of};

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// The flags that are commands: what `main` runs when one of them comes first.
const FLAG_COMMANDS: &[&str] = &["--list", "--kill-server", "--daemon", "--stdio", "--far", "--voice"];

#[test]
fn a_flag_that_is_a_command_answers_help_with_its_lines_and_main_asks_before_it_runs_it() {
    for flag in FLAG_COMMANDS {
        // What `main` does first with `cursio FLAG --help`: the words after the flag ask, and the help of the verb is there to be printed.
        assert!(asks_for_help(&words(&["--help"])), "{flag}");
        assert!(HELP_FROM_USAGE.contains(flag), "`cursio {flag} --help` would run the command: it is not in HELP_FROM_USAGE");
        let said = verb_help(verb_of(flag)).unwrap_or_else(|| panic!("`cursio {flag} --help` says nothing"));
        assert!(said.starts_with(&format!("       cursio {flag}")) || said.starts_with(&format!("cursio {flag}")), "{flag}: {said}");
        // The lines are its own: the next flag's are not in them.
        for other in FLAG_COMMANDS.iter().filter(|other| *other != flag) {
            assert!(!said.contains(&format!("cursio {other} ")), "{flag}: has the lines of {other}: {said}");
        }
    }
}

#[test]
fn the_flags_that_are_commands_are_all_the_ones_that_the_usage_text_lists_in_that_shape() {
    // A new `cursio --something` command in the usage text has to be put in the list above (and so in HELP_FROM_USAGE), or `--help` runs it.
    let all = help();
    let named: Vec<&str> = all
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("cursio --"))
        .filter_map(|rest| rest.split_whitespace().next())
        .collect();
    for name in named {
        // `--safe` opens the window with plugins off (`--help` after it is the global help, and is read before any window opens), `--version`
        // and `--help` themselves answer at once, `--skill`, `--build` and `--wire` print a text, and `--machine` is the one that goes with a command.
        // (build238 item 3: the list is mended to the new fact that `--wire` prints the number of the language and nothing else; it ends at once as `--build` does.)
        if ["safe", "version", "help", "skill", "build", "wire", "machine"].contains(&name) {
            continue;
        }
        let flag = format!("--{name}");
        assert!(FLAG_COMMANDS.contains(&flag.as_str()), "`cursio {flag}` is a command in the usage text and `cursio {flag} --help` would run it");
    }
}

#[test]
fn machine_update_is_in_the_usage_text_with_its_one_flag_and_the_exit_codes_of_its_family() {
    let said = verb_help("machine").expect("`cursio machine --help` says nothing");
    assert!(said.contains("cursio machine update NAME [--json]"), "{said}");
    assert!(said.contains("Exit status: 0 done"), "the family's exit codes are not said: {said}");
    assert!(usage_of("machine").is_some_and(|lines| lines.contains("--json")));
    assert!(help().contains("cursio machine update NAME [--json]"));
}

#[test]
fn a_leaf_help_never_reaches_the_command_it_is_asked_about() {
    // `cursio machine update NAME --help` has more than one word: the help of the verb is what is asked for, as for `cursio tab go --help`.
    for line in [&["machine", "update", "mini", "--help"][..], &["--kill-server", "--help"], &["--list", "-h"]] {
        assert!(asks_for_help(&words(&line[1..])), "{line:?}");
        assert!(verb_help(verb_of(line[0])).is_some(), "{line:?}");
    }
}
