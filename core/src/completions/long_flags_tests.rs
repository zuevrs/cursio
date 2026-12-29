//! The flags that a usage line leaves out are offered nowhere: `worktree --cow`, `worktree --no-cow` and `screen --out` were taken by their parsers and said by no usage
//! line, so no shell finished them. Now that the usage names them, each shell's script offers them after their verb, and these tests read the four scripts for it.

use super::*;

/// The flags that the script of `shell` offers after `verb`, in the order the script says them.
fn offered_by(shell: Shell, verb: &str) -> Vec<String> {
    let text = script(shell);
    match shell {
        Shell::Bash | Shell::Zsh => {
            let case = text
                .split(&format!("        {verb})\n"))
                .nth(1)
                .and_then(|rest| rest.split(";;").next())
                .unwrap_or_else(|| panic!("{shell:?}: no case for {verb}"));
            let marker = if shell == Shell::Bash { "compgen -W \"" } else { "compadd -- " };
            let line = case.lines().find(|line| line.contains(marker)).unwrap_or_else(|| panic!("{shell:?}: no line of flags for {verb}"));
            let words = line.split(marker).nth(1).expect("the words follow the marker");
            let words = if shell == Shell::Bash { words.split('"').next().expect("a closing quote") } else { words };
            words.split_whitespace().map(str::to_string).collect()
        }
        Shell::Fish => {
            let start = format!("complete -c cursio -n '__fish_seen_subcommand_from {verb}' -l ");
            text.lines().filter_map(|line| line.strip_prefix(&start)).map(|long| format!("--{long}")).collect()
        }
        Shell::PowerShell => {
            let row_start = format!("'{verb}' = @{{");
            let row = text.lines().find(|line| line.trim_start().starts_with(&row_start)).unwrap_or_else(|| panic!("{shell:?}: no row for {verb}"));
            let flags = row.split("'flags' = @(").nth(1).and_then(|rest| rest.split(')').next()).expect("the row has its flags");
            flags.split(", ").filter(|word| !word.is_empty()).map(|word| word.trim_matches('\'').to_string()).collect()
        }
    }
}

const SHELLS: [Shell; 4] = [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::PowerShell];

#[test]
fn every_shell_offers_the_clone_choice_of_a_new_task_after_worktree() {
    for shell in SHELLS {
        let offered = offered_by(shell, "worktree");
        for flag in ["--cow", "--no-cow", "--setup", "--no-setup"] {
            assert!(offered.iter().any(|word| word == flag), "{shell:?}: `cursio worktree` is not offered {flag}: {offered:?}");
        }
        // The two sit beside the other choice of the same kind, and each once.
        let at = |flag: &str| offered.iter().position(|word| word == flag).expect("offered");
        assert_eq!(at("--no-cow"), at("--cow") + 1, "{shell:?}: {offered:?}");
        assert_eq!(at("--cow"), at("--no-setup") + 1, "{shell:?}: {offered:?}");
        assert_eq!(offered.iter().filter(|word| *word == "--cow").count(), 1, "{shell:?}: {offered:?}");
    }
}

#[test]
fn every_shell_offers_the_long_spelling_of_the_file_of_a_screen_picture() {
    for shell in SHELLS {
        let offered = offered_by(shell, "screen");
        assert!(offered.iter().any(|word| word == "--out"), "{shell:?}: `cursio screen` is not offered --out: {offered:?}");
    }
}

#[test]
fn the_reading_of_a_script_finds_the_flags_it_offers_and_no_other_word() {
    // The reader of the scripts is held to a flag that has always been there, so that a change of the script's shape is found here and not as a quiet pass above.
    for shell in SHELLS {
        let offered = offered_by(shell, "worktree");
        assert!(offered.iter().any(|word| word == "--agent") && offered.iter().all(|word| word.starts_with("--")), "{shell:?}: {offered:?}");
    }
}
