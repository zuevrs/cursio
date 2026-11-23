//! The two commands of a Worktree (`worktree_made_command`, `worktree_removed_command`): none unless the file says one, tidied as the file is read, written by one pick at the top of the
//! file, and told in the template and the reference. What they do when a Worktree is made or taken away is `worktree::own_command_tests`; the rows in Settings are
//! `settings_ui::window_tests::worktree_commands`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn parsed(text: &str) -> Config {
    Config::parse(text).expect("the text is a config")
}

#[test]
fn no_command_runs_unless_the_file_says_one_and_what_it_says_is_trimmed() {
    // Today's behaviour is the default: a Worktree is made and taken away with nothing of the person's run.
    for config in [Config::default(), parsed(""), parsed(TEMPLATE)] {
        assert_eq!((config.worktree_made_command, config.worktree_removed_command), (None, None));
    }
    let config = parsed("worktree_made_command = \"  npm install  \"\nworktree_removed_command = \"\\tdocker compose down\\n\"\n");
    assert_eq!(config.worktree_made_command.as_deref(), Some("npm install"));
    assert_eq!(config.worktree_removed_command.as_deref(), Some("docker compose down"));
    // One does not bring the other: each is its own key.
    let one = parsed("worktree_removed_command = \"stop-it\"\n");
    assert_eq!((one.worktree_made_command.as_deref(), one.worktree_removed_command.as_deref()), (None, Some("stop-it")));
}

#[test]
fn a_text_that_cannot_be_a_command_is_left_out_and_a_script_of_two_lines_is_kept() {
    let (longest, too_long) = ("x".repeat(MOST_HOOK_BYTES), "x".repeat(MOST_HOOK_BYTES + 1));
    let config = parsed(&format!("worktree_made_command = \"   \"\nworktree_removed_command = \"{too_long}\"\n"));
    assert_eq!((config.worktree_made_command, config.worktree_removed_command), (None, None), "only blanks, and more than a project's setup may be");
    let config = parsed(&format!("worktree_made_command = \"{longest}\"\nworktree_removed_command = \"a\\u0000b\"\n"));
    assert_eq!(config.worktree_made_command.as_deref(), Some(longest.as_str()), "the longest that is allowed");
    assert_eq!(config.worktree_removed_command, None, "no shell is given a NUL");
    // Two lines are a script, which a shell takes as it takes a setup of two lines.
    let config = parsed("worktree_made_command = \"npm install\\nnpm run build\"\n");
    assert_eq!(config.worktree_made_command.as_deref(), Some("npm install\nnpm run build"));
}

#[test]
fn the_template_and_the_reference_tell_both_keys() {
    for key in ["worktree_made_command", "worktree_removed_command"] {
        assert!(TEMPLATE.contains(&format!("\n# {key} = \"")), "the template shows {key} commented out");
        assert!(REFERENCE.contains(&format!("| `{key}` | not set |")), "the reference has a row for {key}");
    }
}

#[test]
fn a_pick_writes_the_key_at_the_top_of_the_file_and_nothing_typed_takes_it_out() {
    for start in [TEMPLATE, "theme = \"dark\"\n"] {
        let written = apply(start, &Pick::WorktreeMadeCommand("  npm install ".to_string()).changes()).unwrap();
        assert_eq!(parsed(&written).worktree_made_command.as_deref(), Some("npm install"), "trimmed:\n{written}");
        assert!(!written.contains("\n[worktree_made_command]"), "a key of the top, and no table of its own:\n{written}");
        let both = apply(&written, &Pick::WorktreeRemovedCommand("docker compose down".to_string()).changes()).unwrap();
        let config = parsed(&both);
        assert_eq!((config.worktree_made_command.as_deref(), config.worktree_removed_command.as_deref()), (Some("npm install"), Some("docker compose down")), "each its own");
        // The other settings of the file stay where they are.
        assert_eq!(parsed(&both).theme, parsed(start).theme);
        // Nothing typed is no command: the key is taken out, and the other stays.
        let taken = apply(&both, &Pick::WorktreeMadeCommand("   ".to_string()).changes()).unwrap();
        let config = parsed(&taken);
        assert_eq!((config.worktree_made_command, config.worktree_removed_command.as_deref()), (None, Some("docker compose down")), "{taken}");
        assert!(!taken.lines().any(|line| line.starts_with("worktree_made_command")), "the key is gone and not left empty:\n{taken}");
    }
}
