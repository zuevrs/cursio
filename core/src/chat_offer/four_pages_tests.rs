//! The saved pages of four agents' own commands, walked word by word (b4757): Antigravity's page of its CLI commands, Devin's slash commands, Gemini CLI's commands and Grok's, as each was
//! saved in November. A word of a page is one of two things in a Thread of that agent: a command that the window answers (its own `Builtin`s and the common list of `TERMINAL_ONLY`), or a
//! name that the agent's card lists (`VendorSpec::screen_only`), which is said where the screen is. A word that is neither goes to the model as a prompt that is billed, and the walk
//! fails on it, as `screen_lists_tests` does for the first six cards. What the agent says it has under a name stays its own (`Talk::has`), which the tests of that file say of every list.

use super::grok_antigravity_screen_tests::{ANTIGRAVITY_ADDED, GROK_ADDED};
use super::screen_lists_tests::{ADVERTISED, thread_of, typed_forms};
use super::*;
use crate::vendors::VendorId;

/// One page walked. Every name of `screen` is what the card lists, in the page's order, and is said where the screen is in each way a person types it; every name of `window` is answered by
/// the window before the card's list is read, so it is no words for the model either, and the card does not list it; and no name stands twice on the page.
pub(super) fn walk_the_page(id: VendorId, screen: &[&'static str], window: &[&'static str]) {
    let card = id.spec();
    let who = card.display_name;
    let talk = thread_of(card, &ADVERTISED);
    for &name in screen {
        for text in typed_forms(name) {
            // Mended to the new fact: Devin's card lists an ask mode (`mode_look`), so its `/ask` is the window's own, and a Thread that has not heard its modes yet (the stand-in has none) says that
            // there is none to switch. The card still lists the name, for the screen where no mode is listed.
            let expected = if name == "ask" && has_ask_mode(&talk) { Said::Cannot(cannot(Builtin::Ask, &talk)) } else { Said::Away(name) };
            assert_eq!(said(&talk, &[], &text), expected, "{who}: {text:?} is a command of its screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only, screen, "{who}: the card lists the names of its page that the window does not answer, in the page's order, and no other");
    for &name in window {
        assert!(!card.screen_only.contains(&name), "{who}: /{name} is answered by the window, so the card does not list it");
        for text in typed_forms(name) {
            assert_ne!(said(&talk, &[], &text), Said::Agent, "{who}: {text:?} is on its page, and no words for its model");
        }
    }
    let page: Vec<&str> = screen.iter().chain(window).copied().collect();
    for (at, name) in page.iter().enumerate() {
        assert!(!page[..at].contains(name), "{who}: /{name} stands twice on its page");
    }
}

/// Antigravity's page (`antigravity_cli_commands`): the names and the aliases of its table, and the ones that its text names beside it.
const ANTIGRAVITY_SCREEN: &[&str] = &[
    "add-dir", "agents", "agy-customizations", "antigravity-guide", "artifact", "boost", "browser", "changelog", "codesearch", "cs", "search", "context", "copy", "credits", "exit",
    "quit", "feedback", "goal", "grill-me", "help", "keybindings", "learn", "open", "plugin", "rename", "remote-control", "switch", "conversation", "rewind", "schedule", "skills",
    "statusline", "swarm", "teamwork", "title", "usage", "quota", "record",
];
const ANTIGRAVITY_WINDOW: &[&str] = &[
    "btw", "clear", "new", "config", "settings", "diff", "effort", "fork", "branch", "hooks", "logout", "mcp", "model", "permissions", "plan", "plugins", "resume", "undo", "tasks", "voice",
];

#[test]
fn every_word_of_antigravitys_page_is_said_where_it_is_or_answered_by_the_window_and_none_goes_to_the_model() {
    // Mended to the new fact: the card lists the four names of `ANTIGRAVITY_ADDED` after the names of the page, so the walk takes both as what the card lists.
    let card_list: Vec<&'static str> = ANTIGRAVITY_SCREEN.iter().chain(&ANTIGRAVITY_ADDED).copied().collect();
    walk_the_page(VendorId::Antigravity, &card_list, ANTIGRAVITY_WINDOW);
}

/// Devin's page (`devin_commands_flags`, the slash commands): `/ask` is on it, and is the window's own where the agent has an ask mode to switch, which Devin's card says it has (`mode_look`).
const DEVIN_SCREEN: &[&str] = &[
    "normal", "code", "accept-edits", "smart", "ask", "bypass", "yolo", "dangerous", "autonomous", "fusion", "continue", "steps", "ls", "list-sessions", "rename", "title", "rename-session",
    "recap", "rm-session", "export", "exit", "quit", "workspace", "workspaces", "add-dir", "undo-add-dir", "remove-dir", "help", "shortcuts", "bug", "upgrade", "login-status", "org", "copy",
    "feedback", "mouse", "context", "usage", "session-stats", "stats", "compact", "confetti", "cloud", "handoff", "repo", "platform", "open", "ssh", "pickup", "archive",
];
const DEVIN_WINDOW: &[&str] =
    &["mode", "plan", "model", "fast", "theme", "clear", "new", "fork", "revert", "resume", "btw", "hooks", "mcp", "config", "update", "login", "logout", "status", "vim"];

#[test]
fn every_word_of_devins_page_is_said_where_it_is_or_answered_by_the_window_and_none_goes_to_the_model() {
    walk_the_page(VendorId::Devin, DEVIN_SCREEN, DEVIN_WINDOW);
}

#[test]
fn ask_is_the_windows_own_where_the_agent_has_an_ask_mode_and_the_agents_words_where_it_has_none() {
    // Mended to the new fact: Devin's card lists an ask mode (`mode_look`), so its `/ask` is the window's own as Cursor Agent's is, and `/ask` is no longer a door to its screen. Where its Thread has
    // heard no modes yet (the stand-in has none) the Thread says that there is none to switch, and where it has heard its own it switches the one that it lists. An agent whose card names none
    // keeps `/ask` as words for its model.
    let ask = "/ask why is the build red";
    for id in [VendorId::Devin, VendorId::Cursor] {
        let early = thread_of(id.spec(), &ADVERTISED);
        assert_eq!(said(&early, &[], ask), Said::Cannot(cannot(Builtin::Ask, &early)), "{}: its card has an ask mode that its Thread has not heard yet", id.spec().display_name);
    }
    let heard = Talk { settings: crate::chat_options::fixtures::learned(&crate::chat_options::fixtures::devin()), ..thread_of(VendorId::Devin.spec(), &ADVERTISED) };
    assert_eq!(said(&heard, &[], ask), Said::Own(Builtin::Ask, "why is the build red".to_string()), "Devin lists an ask mode in its session start");
    assert_eq!(said(&thread_of(VendorId::Claude.spec(), &ADVERTISED), &[], ask), Said::Agent, "Claude Code's card names no ask mode: the words are for its model");
}

/// Gemini CLI's page (`gemini_main_docs_commands`, less `?`, which is a mark and no name that a card can list): its table's names and aliases.
const GEMINI_SCREEN: &[&str] = &[
    "about", "agents", "auth", "bug", "chat", "commands", "compress", "copy", "directory", "dir", "docs", "editor", "help", "ide", "init", "memory", "policies", "privacy", "quit", "exit",
    "restore", "rewind", "shells", "bashes", "setup-github", "skills", "stats", "terminal-setup", "tools", "upgrade",
];
const GEMINI_WINDOW: &[&str] = &["resume", "clear", "extensions", "hooks", "mcp", "model", "permissions", "plan", "settings", "theme", "vim"];

#[test]
fn every_word_of_gemini_clis_page_is_said_where_it_is_or_answered_by_the_window_and_none_goes_to_the_model() {
    walk_the_page(VendorId::Gemini, GEMINI_SCREEN, GEMINI_WINDOW);
}

/// Grok's page (`grok_docs_commands`): its table's names and aliases. `m` and `t` are the short names of `/model` and `/theme` on its screen; the Thread has neither command. `compact` is on the page
/// too and is not here: the program lists it among the commands that it advertises and runs it as a prompt, so the card no longer lists it (`groks_compact_is_the_agents_...` below).
const GROK_SCREEN: &[&str] = &[
    "dashboard", "agents-dashboard", "sessions", "context", "session-info", "info", "rewind", "copy", "export", "quit", "exit", "home", "welcome", "delete", "rename", "title", "m",
    "context-window", "always-approve", "auto", "multiline", "ml", "history", "compact-mode", "vim-mode", "edit-prompt", "minimal", "fullscreen", "full", "view-plan", "show-plan", "plan-view",
    "memory", "mem", "flush", "dream", "remember", "marketplace", "skills", "imagine", "imagine-video", "loop", "goal", "deep-research", "workflow", "workflows", "t", "feedback", "mcps",
    "terminal-setup", "terminal-check", "terminal-info", "release-notes", "changelog", "docs", "howto", "guides", "tutorial", "tour", "onboarding", "import-claude", "config-agents", "agents",
    "personas", "usage", "cost", "privacy", "preferences", "prefs", "timestamps", "find", "jump", "timeline", "expand",
];
const GROK_WINDOW: &[&str] = &["new", "clear", "resume", "status", "fork", "undo", "model", "effort", "plan", "hooks", "plugins", "theme", "btw", "doctor", "login", "logout", "settings", "config"];

#[test]
fn every_word_of_groks_page_is_said_where_it_is_or_answered_by_the_window_and_none_goes_to_the_model() {
    // Mended to the new fact: the card lists the nine names of `GROK_ADDED` after the names of the page, so the walk takes both as what the card lists.
    let card_list: Vec<&'static str> = GROK_SCREEN.iter().chain(&GROK_ADDED).copied().collect();
    walk_the_page(VendorId::Grok, &card_list, GROK_WINDOW);
}

/// Mended to the new fact: Grok's `/compact` is a command of the program over its protocol (its `available_commands_update` has it, with no words after it) and it runs when it is sent as a prompt (the real run of
/// 2026-12-11: 20 seconds and done), so the card does not list it as a command of the screen alone. A typed `/compact` is the agent's whether its list has come or not, and the Thread says the compaction itself
/// (`acp::tests::compaction_own_command`).
#[test]
fn groks_compact_is_the_agents_the_card_does_not_list_it_and_a_typed_one_goes_to_the_program_with_its_list_or_without() {
    let card = VendorId::Grok.spec();
    assert!(!card.screen_only.contains(&"compact"), "the card lists no `/compact`");
    for advertised in [&[][..], &["compact"][..]] {
        let talk = thread_of(card, advertised);
        for text in typed_forms("compact") {
            assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?} with {advertised:?}: it is words for the program, which runs it");
        }
        assert_eq!(said(&talk, &[], "/compact keep the tests"), Said::Agent, "{advertised:?}");
    }
    // The program that says it has it is one that compacts when it is told, and the row of the ring's menu names it.
    assert_eq!(thread_of(card, &["compact"]).compact_word(), Some("compact"));
}