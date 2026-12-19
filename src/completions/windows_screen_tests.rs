//! What the scripts of the shells offer on Windows. `cursio screen`, `cursio rail` and `cursio --voice` are refused there before they run (`main` leaves with 3, `win_help::runs`), so no script offers
//! them, and none says what they take. Every other verb is as it was, with the flags that it has (`--machine` of the ones that a computer answers for another), and every other system gets every verb. The
//! scripts are read as text for the system that a test says (`script_for`), since a test is never run as Windows (`win_help::here`).

use super::*;
use crate::win_help;

const SHELLS: [Shell; 4] = [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell];

/// The verbs that Windows refuses, as `cursio doctor` lists them (`doctor::windows::NOT_YET`).
fn refused() -> Vec<&'static str> {
    crate::doctor::windows::NOT_YET.iter().filter_map(|row| row.verb).collect()
}

/// The verbs that the script of `shell` lists first, in its order, as each is typed (`--voice`, `-e`).
fn listed(shell: Shell, windows: bool) -> Vec<String> {
    let text = script_for(shell, windows);
    match shell {
        Shell::Bash => {
            let list = text.split("compgen -W \"").nth(1).and_then(|rest| rest.split('"').next()).expect("bash lists the verbs first");
            list.split_whitespace().map(str::to_string).collect()
        }
        Shell::Zsh => {
            let block = text.split("verbs=(\n").nth(1).and_then(|rest| rest.split("        )\n").next()).expect("zsh lists the verbs");
            block.lines().map(|line| line.trim().trim_matches('\'').split(':').next().unwrap_or_default().to_string()).collect()
        }
        Shell::Fish => text
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("complete -c cursio -n '__fish_use_subcommand' -")?;
                let (kind, rest) = rest.split_at(1);
                let name = rest.trim_start().split(' ').next()?;
                Some(match kind {
                    "l" => format!("--{name}"),
                    "s" => format!("-{name}"),
                    _ => name.to_string(),
                })
            })
            .collect(),
        Shell::PowerShell => text
            .lines()
            .filter_map(|line| line.strip_prefix("        ,@('"))
            .map(|rest| rest.split('\'').next().unwrap_or_default().to_string())
            .collect(),
    }
}

/// What the script of `shell` says of the words that follow `verb`: the arm of a case for bash and zsh, the lines that name the verb for fish, the row of the table for PowerShell. Empty where it says nothing.
fn said_of(shell: Shell, windows: bool, verb: &str) -> Vec<String> {
    let text = script_for(shell, windows);
    match shell {
        Shell::Bash | Shell::Zsh => text
            .split(&format!("        {verb})\n"))
            .nth(1)
            .and_then(|rest| rest.split(";;").next())
            .map(|arm| arm.lines().map(str::to_string).collect::<Vec<String>>())
            .unwrap_or_default(),
        Shell::Fish => text.lines().filter(|line| line.contains(&format!("__fish_seen_subcommand_from {verb}"))).map(str::to_string).collect(),
        Shell::PowerShell => text.lines().filter(|line| line.trim_start().starts_with(&format!("'{verb}' = @{{"))).map(str::to_string).collect(),
    }
}

fn row_of(name: &str) -> &'static Verb {
    VERBS.iter().find(|verb| verb.name == name).unwrap_or_else(|| panic!("no verb {name}"))
}

#[test]
fn the_verbs_that_windows_refuses_are_the_three_it_says_it_lacks_and_each_is_a_row_of_the_completions() {
    let refused = refused();
    for verb in ["screen", "rail", "--voice"] {
        assert!(refused.contains(&verb), "`cursio {verb}` is not refused on Windows any more: {refused:?}");
        row_of(verb);
        assert!(!win_help::runs(verb, true) && win_help::runs(verb, false), "{verb}");
    }
    for verb in VERBS.iter().filter(|verb| !refused.contains(&verb.name)) {
        assert!(win_help::runs(verb.name, true) && win_help::runs(verb.name, false), "{} runs on both", verb.name);
    }
}

#[test]
fn a_script_of_windows_lists_every_verb_but_the_refused_ones_in_the_order_of_the_table() {
    let refused = refused();
    let every: Vec<String> = VERBS.iter().map(|verb| verb.name.to_string()).collect();
    let kept: Vec<String> = VERBS.iter().filter(|verb| !refused.contains(&verb.name)).map(|verb| verb.name.to_string()).collect();
    assert!(kept.len() + 3 <= every.len(), "the table lost the verbs that Windows refuses: {kept:?}");
    for shell in SHELLS {
        assert_eq!(listed(shell, true), kept, "{shell:?} on Windows");
        assert_eq!(listed(shell, false), every, "{shell:?} elsewhere");
    }
}

#[test]
fn no_script_of_windows_says_what_a_refused_verb_does_or_takes() {
    for name in refused() {
        let verb = row_of(name);
        // What a verb does is said between quotes, and each shell writes a quote in its own way, so the words are read up to the first one.
        let said = verb.about.split('\'').next().unwrap_or_default();
        assert!(said.len() > 10, "`{name}`: the words of what it does are too short to be found: {said:?}");
        for shell in SHELLS {
            // Bash has no line of words for a verb: its one list (`listed`) and its arms are what it can say.
            if shell != Shell::Bash {
                assert!(script_for(shell, false).contains(said), "{shell:?}: the script of the other systems has no line for `{name}`");
                assert!(!script_for(shell, true).contains(said), "{shell:?}: the script of Windows says what `{name}` does");
            }
            if !verb.flags.is_empty() || !verb.then.is_empty() {
                assert!(!said_of(shell, false, name).is_empty(), "{shell:?}: the other systems say nothing after `{name}`");
            }
            assert!(said_of(shell, true, name).is_empty(), "{shell:?}: Windows says what follows `{name}`: {:?}", said_of(shell, true, name));
        }
    }
}

#[test]
fn the_verbs_that_stay_say_the_same_on_windows_and_elsewhere_and_keep_their_machine_flag() {
    for name in ["mcp", "git", "hooks", "worktree", "browser", "doctor", "sessions", "project"] {
        for shell in SHELLS {
            let (windows, elsewhere) = (said_of(shell, true, name), said_of(shell, false, name));
            assert!(!elsewhere.is_empty(), "{shell:?}: no words for `{name}`");
            assert_eq!(windows, elsewhere, "{shell:?}: `{name}` is not what it was on Windows");
        }
    }
    // A verb that a computer answers for another keeps the flag that names the computer, in every script (fish says a long flag as `-l machine`).
    for name in ["git", "hooks", "doctor", "worktree"] {
        assert!(row_of(name).flags.contains(&"--machine"), "`{name}` takes --machine");
        for shell in SHELLS {
            let fragment = if shell == Shell::Fish { "-l machine" } else { "--machine" };
            assert!(said_of(shell, true, name).iter().any(|line| line.contains(fragment)), "{shell:?}: Windows does not offer --machine after `{name}`");
        }
    }
}

#[test]
fn the_script_that_a_system_writes_is_the_one_of_that_system_and_a_test_is_run_as_a_mac_is() {
    for shell in SHELLS {
        assert_eq!(script(shell), script_for(shell, win_help::here()), "{shell:?}");
        assert_eq!(listed(shell, win_help::here()).len(), VERBS.len(), "{shell:?}: a test is not run as Windows, and gets every verb");
    }
    assert_eq!(offered(false).len(), VERBS.len());
    let on_windows = offered(true);
    assert_eq!(on_windows.len(), VERBS.len() - refused().len());
    assert!(on_windows.iter().all(|verb| !refused().contains(&verb.name)));
}
