//! What `cursio hooks install` and `status` say when the line that they write for an agent is for panes only (a mark of a shell in the place of this program or of the server's socket,
//! `hooks::silent_places`): the settings are written all the same, and the line that says `added` or `installed` says that too. The places are given, so that this is read the same on every system.

use super::*;

const SAYS: &str = "for panes only: a character of the path cannot be written in the line";

fn places() -> Vec<String> {
    vec![r"C:\Users\R&D Team\AppData\Local\cursio\server.json".to_string()]
}

fn told(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

#[test]
fn the_line_that_says_added_or_installed_says_that_the_hooks_are_for_panes_only_where_the_line_is() {
    let with = |verb: &str, lines: &[&str]| with_pane_note(verb, false, told(lines), &places());
    assert_eq!(
        with("install", &["added Cursio's hooks to ~/.claude/settings.json (a new file)"]),
        told(&[&format!("added Cursio's hooks to ~/.claude/settings.json (a new file); {SAYS}")]),
        "the line that was written"
    );
    assert_eq!(with("install", &["~/.claude/settings.json already has Cursio's hooks"]), told(&[&format!("~/.claude/settings.json already has Cursio's hooks; {SAYS}")]), "a second install");
    assert_eq!(with("status", &["installed in ~/.claude/settings.json"]), told(&[&format!("installed in ~/.claude/settings.json; {SAYS}")]), "the status");
    // Codex says a second line of its own, the trust, and it is the line of the hooks that says it.
    assert_eq!(
        with("install", &["added Cursio's hooks to ~/.codex/hooks.json (a new file)", "recorded that Codex trusts Cursio's hooks in ~/.codex/config.toml"]),
        told(&[&format!("added Cursio's hooks to ~/.codex/hooks.json (a new file); {SAYS}"), "recorded that Codex trusts Cursio's hooks in ~/.codex/config.toml"]),
    );
}

#[test]
fn nothing_is_added_where_the_line_is_whole_or_the_line_is_not_what_was_asked_for() {
    let plain: Vec<String> = Vec::new();
    let added = told(&["added Cursio's hooks to ~/.claude/settings.json (a new file)"]);
    assert_eq!(with_pane_note("install", false, added.clone(), &plain), added, "no mark in a place: the line is whole");
    assert_eq!(with_pane_note("install", true, told(&["would change ~/.claude/settings.json: 3 lines become 12 (nothing was written)"]), &places()), told(&["would change ~/.claude/settings.json: 3 lines become 12 (nothing was written)"]), "a dry run");
    assert_eq!(with_pane_note("uninstall", false, told(&["took Cursio's hooks out of ~/.claude/settings.json"]), &places()), told(&["took Cursio's hooks out of ~/.claude/settings.json"]), "the line is gone");
    for line in ["no hooks in ~/.claude/settings.json", "only some hooks in ~/.claude/settings.json (Stop); `cursio hooks install claude` adds the rest", "added Cursio's plugin to ~/.dsh/cordis.patch.yml (a new file)", "claude: not found (~/.claude does not exist)"] {
        assert_eq!(with_pane_note("status", false, told(&[line]), &places()), told(&[line]), "{line}");
    }
}

#[test]
fn an_agent_that_does_not_run_its_hook_line_in_a_shell_is_given_no_note_about_one() {
    // Hermes splits the line into words and runs the program with no shell (`hermes_hooks.rs`): no mark of a shell in a path can spoil it.
    for key in ["pi", "opencode", "dsh", "hermes"] {
        assert!(!writes_the_hook_line(key), "{key}");
    }
    for key in ["claude", "codex", "cursor"] {
        assert!(writes_the_hook_line(key), "{key}");
    }
}
