//! What the agents' own documents name as commands, held against the lists that decide what a Thread does with a typed `/name`: the names that the agent's adapter advertises, the
//! window's own (the `Builtin`s and the common list `TERMINAL_ONLY`), the entries that the card's quirks add to the menu (Codex's `/recap`), and the card's `screen_only`. A documented name that none of them has is sent to the model as words, which is billed
//! and is not what a person means by typing a command of the program they use.
//!
//! The documents are recorded here as they read on 2026-12-05: the table of Claude Code's commands with the other names that its rows give a command, and the pages of Codex's slash
//! commands (its CLI and the composer of its desktop app and extension). A newer reading replaces the record, and a name that it adds fails here until the card lists it or the adapter
//! advertises it. omp is not recorded here: its commands are its windows and the list of its card (`omp_screen_tests`).

use super::screen_lists_tests::thread_of;
use super::*;
use crate::vendors::VendorSpec;

/// The names in Claude Code's table of commands, as a person types them after the slash: each row's own, then the other names that a row gives it (`/bg`, `/share`, `/ship:steward`).
const CLAUDE_DOCUMENTED: [&str; 146] = [
    "access", "add-dir", "advisor", "agents", "artifact-capabilities", "artifact-diagramming", "artifacts", "auto-mode-setup", "autocompact",
    "autofix-pr", "background", "batch", "branch", "btw", "bug", "cd", "chrome", "claude-api", "claude-approvals", "claude-in-chrome", "clear",
    "code-review", "color", "compact", "config", "context", "copy", "cost", "dataviz", "debug", "deep-research", "design", "design-login",
    "design-sync", "desktop", "diff", "doctor", "effort", "exit", "export", "fast", "feedback", "fewer-permission-prompts", "focus", "fork", "goal",
    "heapdump", "help", "hooks", "ide", "import", "init", "insights", "install-github-app", "install-slack-app", "keybindings", "list-agents",
    "login", "logout", "loop", "mcp", "memory", "mobile", "model", "motion", "output-style", "passes", "permissions", "plan", "plugin",
    "plugin-authoring", "powerup", "pr-comments", "privacy-settings", "radio", "rate-limit-options", "recap", "release-notes", "reload-plugins",
    "reload-skills", "remote-control", "remote-env", "rename", "restart", "resume", "review", "rewind", "run", "run-skill-generator", "sandbox",
    "schedule", "scroll-speed", "security-review", "setup-bedrock", "setup-vertex", "ship", "ship:review", "simplify", "skill-doctor", "skills",
    "slides", "stats", "status", "statusline", "steward", "stickers", "stop", "subtask", "tasks", "team-onboarding", "teleport", "terminal-setup",
    "theme", "tui", "ultraplan", "ultrareview", "update-config", "upgrade", "usage", "usage-credits", "verify", "vim", "voice", "web-setup",
    "whiteboard", "workflow-authoring", "workflows", "bg", "share", "reset", "new", "settings", "app", "checkup", "quit", "proactive", "ios",
    "android", "allowed-tools", "rc", "update", "continue", "checkpoint", "undo", "routines", "ship:steward",
];

/// The names in the pages of Codex's slash commands: its CLI's and the desktop composer's, with the aliases that the text names (`/cwd`, `/pet`, `/clean`).
const CODEX_DOCUMENTED: [&str; 70] = [
    "agents", "app", "approve", "apps", "archive", "cd", "clean", "clear", "cloud", "cloud-environment", "compact", "config", "copy", "cwd", "daemon",
    "daybreak", "debug-config", "delete", "diff", "exit", "experimental", "export", "fast", "feedback", "fork", "goal", "hooks", "ide", "ide-context",
    "import", "init", "keymap", "local", "logout", "mcp", "memories", "mention", "model", "new", "permissions", "pet", "pets", "plan", "plugins",
    "presets", "project", "ps", "pwd", "quit", "raw", "reasoning", "recap", "rename", "resume", "review", "setup-default-sandbox", "side", "skills",
    "status", "statusline", "stop", "subagents", "theme", "title", "tui", "usage", "vim", "voice", "warnings", "worktree",
];

/// What Codex's adapter says it has: the names of its own command table (the 2.6.0 source of the adapter), beside the commands that it makes of the skills a person has, which no
/// document names.
const CODEX_ADVERTISED: [&str; 11] = ["plan", "mcp", "skills", "status", "review", "review-branch", "review-commit", "compact", "goal", "rename", "logout"];

/// The commands that the recorded Claude Code adapter advertised in its `available_commands_update` (`acp/tests/wires`).
fn claude_advertised() -> Vec<String> {
    let wire = include_str!("../acp/tests/wires/claude-0.99.0-handshake.jsonl");
    for record in wire.lines().filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok()) {
        let Some(message) = record.get("line").and_then(|line| line.as_str()).and_then(|line| serde_json::from_str::<serde_json::Value>(line).ok()) else { continue };
        if let Some(commands) = message.pointer("/params/update/availableCommands").and_then(|commands| commands.as_array()) {
            return commands.iter().filter_map(|command| command.get("name").and_then(|name| name.as_str()).map(str::to_string)).collect();
        }
    }
    panic!("the recorded handshake of Claude Code has no list of commands");
}

/// The names in the menu of a Thread of `card` whose agent says it has `advertised`: those, and the entries that the card's own quirks add to the menu of its agent (Codex's `/recap`,
/// which the Thread offers and asks the model for in words, `codex_recap`). Mended to the new fact (2026-12-06): `recap` left the list of Codex's card when the Thread began to offer it,
/// so a documented name is held to what a person is offered, and not to the adapter's own list alone.
fn menu_of(card: &VendorSpec, advertised: &[&str]) -> Vec<String> {
    let mut menu: Vec<Command> = advertised.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    crate::vendors::VendorAcpQuirks::learn_vendor_commands(card.acp_quirks, &mut menu);
    menu.into_iter().map(|command| command.name).collect()
}

/// Whether a Thread of `card`, whose agent says it has `advertised`, does something with `/name` typed with words after it that is not sending it to the model as words: the agent has
/// the command, or the Thread offers it, or the window runs it, or says where its screen is.
fn is_held(card: &VendorSpec, advertised: &[&str], name: &str) -> bool {
    let menu = menu_of(card, advertised);
    let menu: Vec<&str> = menu.iter().map(String::as_str).collect();
    let talk = thread_of(card, &menu);
    menu.iter().any(|own| own.eq_ignore_ascii_case(name)) || said(&talk, &[], &format!("/{name} what is this")) != Said::Agent
}

fn holes(card: &VendorSpec, advertised: &[&str], documented: &[&str]) -> Vec<String> {
    documented.iter().filter(|name| !is_held(card, advertised, name)).map(|name| name.to_string()).collect()
}

#[test]
fn every_command_that_claude_codes_table_names_is_advertised_or_held_by_a_list_of_the_window() {
    let advertised = claude_advertised();
    let advertised: Vec<&str> = advertised.iter().map(String::as_str).collect();
    assert!(advertised.contains(&"code-review"), "the record of the adapter is the one with its commands: {advertised:?}");
    let holes = holes(Product::Claude.spec(), &advertised, &CLAUDE_DOCUMENTED);
    assert!(holes.is_empty(), "named by Claude Code's table, said to its model as words, and on no list: {holes:?}");
}

#[test]
fn every_command_that_codexs_pages_name_is_advertised_or_held_by_a_list_of_the_window() {
    let holes = holes(Product::Codex.spec(), &CODEX_ADVERTISED, &CODEX_DOCUMENTED);
    assert!(holes.is_empty(), "named by Codex's pages, said to its model as words, and on no list: {holes:?}");
}

#[test]
fn the_record_is_a_list_of_names_spelled_as_a_person_types_them_and_each_stands_once() {
    for (who, record) in [("Claude Code", &CLAUDE_DOCUMENTED[..]), ("Codex", &CODEX_DOCUMENTED[..])] {
        for (at, name) in record.iter().enumerate() {
            assert!(!name.is_empty() && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == ':'), "{who}: /{name} is a name as a table spells it");
            assert!(!record[..at].contains(name), "{who}: /{name} stands twice in the record");
        }
    }
}

#[test]
fn the_check_reads_the_lists_and_finds_a_name_that_none_has() {
    // A Thread of no agent that Cursio has a card for has no list of its screen: the documented names that are on no other list are words for its model, which is what the check finds.
    let card = Product::Claude.spec();
    let nobody = Talk { who: String::new(), ..thread_of(card, &[]) };
    for name in ["stats", "cost", "ship", "review"] {
        assert_eq!(said(&nobody, &[], &format!("/{name} what is this")), Said::Agent, "/{name} is on no list of a Thread with no card");
        assert!(is_held(card, &[], name), "/{name} is on the card of Claude Code");
    }
    // And a name that the table does not know and no list has is a hole of the same kind.
    assert!(!is_held(card, &[], "not-a-command-of-claude"));
}
