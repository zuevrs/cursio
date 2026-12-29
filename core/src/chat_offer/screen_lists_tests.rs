//! The commands that only an agent's own screen has, as its card lists them (`VendorSpec::screen_only`), typed in a Thread of that agent. The agent's program draws a screen for
//! each of them and a Thread has none, so a line that begins with one is no words for the model: the Thread says where the screen is, and the line leaves the field as a sent
//! one does (omp's keeps its words there, since nothing was done with them). What the agent says it has under a name, and a skill of that name, stay the agent's.

use super::*;
use crate::vendors::{VendorId, VendorSpec};

/// What a stand-in agent says it has: none of it is a name on any card's list (a test that needs an advertised name of a list says so). Mended to the new fact: the names were
/// `review` and `pr-comments`, which Claude Code's card lists since its documented table was held to the lists (`documented_lists_tests`), so a stand-in that advertised them was the agent's.
pub(super) const ADVERTISED: [&str; 2] = ["stand-in-one", "stand-in-two"];

/// A Thread of the agent of `card`, ready, with one message that the agent has taken and `advertised` as the commands it says it has. The screen is there wherever the
/// machine is, which is the stand-in's fact (the tests of the menu say it the same way), so that no test reads the home of whoever runs it.
pub(super) fn thread_of(card: &VendorSpec, advertised: &[&str]) -> Talk {
    Talk {
        who: card.display_name.into(),
        ready: true,
        settings: Vec::new(),
        commands: advertised.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect(),
        last_user: Some(1),
        working: false,
        screen: true,
        git: false,
        side: false,
    }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

fn cards() -> Vec<&'static VendorSpec> {
    crate::vendors::all().iter().map(|id| id.spec()).collect()
}

/// The cards that list commands of their agent's own screen.
fn cards_with_a_list() -> Vec<&'static VendorSpec> {
    cards().into_iter().filter(|card| !card.screen_only.is_empty()).collect()
}

/// A name as a person types it in a Thread: alone, with words after it, and in capitals.
pub(super) fn typed_forms(name: &str) -> [String; 3] {
    [format!("/{name}"), format!("/{name} what is this"), format!("/{}", name.to_uppercase())]
}

/// What a name of the card's list is when it is typed: omp keeps the words in the field, every other agent's is said where it is.
fn answer(card: &VendorSpec, name: &'static str) -> Said {
    if card.id == VendorId::Omp { Said::Held(name) } else { Said::Away(name) }
}

#[test]
fn no_name_that_a_card_lists_is_said_to_its_agent_as_words() {
    let cards = cards_with_a_list();
    assert!(!cards.is_empty(), "omp's card lists its screen's commands at the least");
    for card in cards {
        let talk = thread_of(card, &ADVERTISED);
        for name in card.screen_only {
            for text in typed_forms(name) {
                // Mended to the new fact: Devin's card lists an ask mode (`mode_look`), so its `/ask` is the window's own, and a Thread that has not heard its modes yet (the stand-in has none)
                // says that there is none to switch. The name stays on the card's list, for the screen where no mode is listed.
                let expected = if *name == "ask" && has_ask_mode(&talk) { Said::Cannot(cannot(Builtin::Ask, &talk)) } else { answer(card, name) };
                assert_eq!(said(&talk, &[], &text), expected, "{}: {text:?} is a command of its screen, and the Thread has none of it", card.display_name);
            }
        }
    }
}

#[test]
fn a_card_lists_a_name_once_and_never_one_that_is_answered_before_its_list_is_read() {
    for card in cards() {
        // A list that no Thread reads is a fault: the Thread reads the list of an agent that Cursio knows as a product. A card with no list (only the extra card of a test build has none now)
        // has nothing for a Thread to read.
        assert!(card.screen_only.is_empty() || Product::named(card.display_name).is_some(), "{}: a list that no Thread reads", card.display_name);
        for (at, name) in card.screen_only.iter().enumerate() {
            let who = card.display_name;
            // One colon at most, between two words: Claude Code's `/ship:review` and `/ship:steward` are the names that its table gives to two aliases.
            // Mended to the new fact: Antigravity's screen has a `/generative_ui`, with the underscore, so a word may hold one beside the lower case, the digits and the hyphen.
            let spelled = |word: &str| !word.is_empty() && word.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_');
            assert!(name.split(':').count() <= 2 && name.split(':').all(spelled), "{who}: /{name} is spelled as a screen spells it: lower case, no slash");
            assert!(!card.screen_only[..at].contains(name), "{who}: /{name} is listed twice");
            assert!(!TERMINAL_ONLY.contains(name), "{who}: /{name} is on the common list already, which every agent has");
            // The window's own command of the name is answered first (`said`), so a name that the window runs would never be read from the list: only `/compact`, which the
            // window leaves to the agent, is looked up on the card.
            // Mended to the new fact (b3392): `/shell` is the window's own and gives way to a card that lists the name (`said` and `offers` look the card up first), as Cursor Agent's does.
            // Mended to the new fact (b4757): `/ask` is the window's own only where the Thread has an ask mode to switch (`has_ask_mode`), so Devin's card, which names none, lists it as its screen's.
            assert!(Builtin::named(name).is_none_or(|own| own.is_said() || own == Builtin::Shell || own == Builtin::Ask), "{who}: /{name} is a command of the window's own");
        }
    }
}

#[test]
fn what_an_agent_advertises_under_a_name_of_its_card_is_still_the_agents() {
    for card in cards_with_a_list() {
        let names = card.screen_only;
        let advertising = thread_of(card, names);
        let plain = thread_of(card, &[]);
        for name in names {
            let text = format!("/{name} now");
            assert_eq!(said(&advertising, &[], &text), Said::Agent, "{}: the agent says it has /{name}", card.display_name);
            assert_eq!(said(&plain, &[skill(name)], &text), Said::Agent, "{}: a skill of the name /{name} is the person's own", card.display_name);
            let rows = offers(&advertising, &[], name, usize::MAX);
            assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == *name)), "{}: no second row for /{name}: {rows:?}", card.display_name);
        }
    }
}

#[test]
fn a_name_of_a_card_is_a_door_to_its_screen_once_something_is_typed_and_never_in_a_bare_slash() {
    for card in cards_with_a_list() {
        let talk = thread_of(card, &ADVERTISED);
        assert!(offers(&talk, &[], "", usize::MAX).iter().all(|row| !matches!(row, Offer::TerminalOnly(_))), "{}: a bare slash lists none of them", card.display_name);
        for name in card.screen_only {
            let rows = offers(&talk, &[], name, usize::MAX);
            let door = door_of(&talk);
            assert!(
                rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == *name && away.terminal && away.door == door)),
                "{}: /{name} is a row that goes to its screen: {rows:?}",
                card.display_name
            );
        }
    }
}

#[test]
fn a_name_on_one_agents_card_is_no_other_agents_screen_command() {
    for card in cards_with_a_list() {
        for other in cards().into_iter().filter(|other| other.id != card.id) {
            let talk = thread_of(other, &ADVERTISED);
            // A name that the other agent's own card lists, the common list has, or omp's own windows answer is answered there; the rest is words for its model.
            // (Mended to the new fact, b3392: `/shell` is the window's own wherever the card of the agent does not list it, so it is no words for the model of the others.)
            // (Mended to the new fact, b4757: `/ask` is the window's own wherever the agent of the Thread has an ask mode, as Cursor Agent has.)
            let theirs = card.screen_only.iter().filter(|name| {
                !other.screen_only.contains(name)
                    && !TERMINAL_ONLY.contains(name)
                    && Sheet::named(&talk, name).is_none()
                    && Builtin::named(name) != Some(Builtin::Shell)
                    && Builtin::named(name) != Some(Builtin::Ask)
            });
            for name in theirs {
                assert_eq!(said(&talk, &[], &format!("/{name} x")), Said::Agent, "{}: /{name} is on the card of {}, not on this one", other.display_name, card.display_name);
            }
        }
    }
}

/// Claude Code's own screen, as it spells its commands (backlog b2386): the common list has `plugins` and `memories` where its screen has `plugin` and `memory`, which were
/// said to the model as words. The 48 names that no list of the window had, less `btw`, which is a command of the window's own and is answered before a list is read (b2426,
/// `side_door_tests`).
const CLAUDE_SCREEN: [&str; 95] = [
    "artifacts", "autofix-pr", "background", "brief", "bug", "cd", "cloud-plugins", "color", "copy", "daemon", "design-login", "desktop",
    "exit", "export", "feedback", "focus", "help", "ide", "install", "install-github-app", "loops", "memory", "mobile", "passes", "plugin", "powerup",
    "privacy-settings", "pro-trial-expired", "rate-limit-options", "reload-plugins", "remote-env", "scroll-speed", "session", "setup-bedrock",
    "setup-vertex", "skills", "subtask", "teleport", "terminal-setup", "tui", "ultraplan", "upgrade", "use-case", "web-setup", "wellbeing",
    "workflows", "keybindings-help",
    // The 48 that its documented table names and the adapter does not advertise (`documented_lists_tests`): commands, a name with a colon, bundled skills, other names of a command. Not `restart`, which is the window's own
    // since the Thread has `Restart agent` (`Builtin::Restart`, mended to the new fact: the card no longer lists it).
    "access", "add-dir", "advisor", "chrome", "cost", "design", "import", "install-slack-app", "keybindings", "pr-comments", "radio", "release-notes", "review",
    "rewind", "sandbox", "schedule", "ship", "skill-doctor", "stats", "statusline", "stickers", "stop", "ultrareview", "usage-credits", "ship:review",
    "artifact-capabilities", "artifact-diagramming", "claude-approvals", "claude-in-chrome", "design-sync", "motion", "slides", "steward", "whiteboard",
    "share", "reset", "app", "checkup", "quit", "proactive", "ios", "android", "allowed-tools", "rc", "continue", "checkpoint", "routines", "ship:steward",
];

#[test]
fn every_command_of_claude_codes_screen_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Claude.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in CLAUDE_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of Claude Code's screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only.len(), CLAUDE_SCREEN.len(), "the card lists these names and no other");
}

#[test]
fn a_name_that_claude_code_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    // The handshakes that were recorded of the older adapters of Claude Code (0.99.0, and 0.113.0 of the real one) list `color`, `focus` and `reload-plugins` among its commands, and its
    // screen has them too; the adapter 0.115.1 does not list them, and the test after the next says what the menu does then.
    let talk = thread_of(Product::Claude.spec(), &["color", "focus", "reload-plugins"]);
    for name in ["color", "focus", "reload-plugins"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/mobile"), Said::Away("mobile"), "a neighbour that it does not say it has is its screen's");
}

#[test]
fn the_menu_of_a_claude_thread_has_a_row_for_plugin_where_the_adapter_advertises_it_and_none_where_it_does_not() {
    // `plugin` is on the card's list of the screen's names, and the adapter advertises it since 0.113.0: an advertised name is a row of the menu all the same, and it is the
    // adapter's, with no door to the screen beside it. Where the adapter does not advertise it the name is no row of a bare slash and no row of the agent's once it is typed.
    let card = Product::Claude.spec();
    assert!(card.screen_only.contains(&"plugin"), "the card lists /plugin as a command of the screen");
    let the_row = |row: &Offer| matches!(row, Offer::Command(command) if command.name == "plugin");
    let the_door = |row: &Offer| matches!(row, Offer::TerminalOnly(away) if away.name == "plugin");

    let advertised = thread_of(card, &["plugin"]);
    let bare = offers(&advertised, &[], "", usize::MAX);
    assert!(bare.iter().any(the_row), "a bare slash lists the advertised /plugin: {bare:?}");
    let typed = offers(&advertised, &[], "plugin", usize::MAX);
    assert!(typed.iter().any(the_row) && !typed.iter().any(the_door), "typed, it is the adapter's row and not a door to the screen: {typed:?}");

    let plain = thread_of(card, &ADVERTISED);
    let bare = offers(&plain, &[], "", usize::MAX);
    assert!(!bare.iter().any(the_row) && !bare.iter().any(the_door), "a bare slash lists none of it where the adapter does not advertise it: {bare:?}");
    let typed = offers(&plain, &[], "plugin", usize::MAX);
    assert!(!typed.iter().any(the_row) && typed.iter().any(the_door), "typed, it is a door to the screen and no row of the agent's: {typed:?}");
}

/// The ten names that the adapter 0.113.0 advertised and 0.115.1 does not (both read from the real adapter, on 2026-11-29 and 2026-12-08): four that Claude Code's own screen hides
/// and the card leaves out of the menu (`__remote-workflow`, `agents`, `heapdump`, `workflow-launch-exec`), four that its screen has and that are doors to it (`color`, `doctor`,
/// `focus`, `reload-plugins`), `fast`, which the window switches by the session's own option, and `auto-mode-setup`, which no list names.
const LEFT_THE_MENU: [&str; 10] = ["__remote-workflow", "agents", "auto-mode-setup", "color", "doctor", "fast", "focus", "heapdump", "reload-plugins", "workflow-launch-exec"];

#[test]
fn a_name_that_claude_codes_adapter_no_longer_advertises_is_no_row_and_the_same_name_advertised_is() {
    let card = Product::Claude.spec();
    let rows_named = |rows: &[Offer], name: &str| rows.iter().filter(|row| matches!(row, Offer::Command(command) if command.name == name)).count();
    let door_named = |rows: &[Offer], name: &str| rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name));
    let older = thread_of(card, &LEFT_THE_MENU);
    let newer = thread_of(card, &ADVERTISED);
    let (bare_older, bare_newer) = (offers(&older, &[], "", usize::MAX), offers(&newer, &[], "", usize::MAX));
    for name in LEFT_THE_MENU {
        let hidden = card.acp_quirks.hidden_commands().contains(&name);
        assert_eq!(rows_named(&bare_older, name), usize::from(!hidden), "/{name}: a row where the adapter advertises it, unless the card leaves it out of the menu");
        assert_eq!(rows_named(&bare_newer, name), 0, "/{name}: no row where the adapter does not advertise it");
        // Typed, it is a door to the screen where a list of the screen has it, and is never a row of the agent's: nothing offers a name that the adapter does not say it has.
        let typed = offers(&newer, &[], name, usize::MAX);
        let on_a_list = card.screen_only.contains(&name) || TERMINAL_ONLY.contains(&name);
        assert_eq!(rows_named(&typed, name), 0, "/{name}: typed, no row of the agent's where it is not advertised: {typed:?}");
        assert_eq!(door_named(&typed, name), on_a_list, "/{name}: a door to the screen where a list has it, and none where no list does: {typed:?}");
        // Where it is advertised the name is the agent's, so the door is not drawn beside it.
        assert!(!door_named(&offers(&older, &[], name, usize::MAX), name), "/{name}: advertised, it is the adapter's and no door");
    }
    // Fast mode does not wait for the name: the session's own `fast` option is what the window's `/fast` switches, with the adapter saying nothing of the name, and with no such option
    // (a model without Fast mode) there is no row of it at all.
    let option = |value: &str, name: &str| crate::chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    let fast = Setting { id: "fast".into(), name: "Fast mode".into(), category: "speed".into(), current: "false".into(), choices: vec![option("true", "On"), option("false", "Off")], note: String::new() };
    let with_the_option = Talk { settings: vec![fast], ..thread_of(card, &ADVERTISED) };
    assert!(fast_switch(&with_the_option.footer()).is_some(), "the session's `fast` option is Fast mode to the window");
    let rows = offers(&with_the_option, &[], "fast", usize::MAX);
    assert!(rows.iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Fast)), "/fast is the window's where the session has the option: {rows:?}");
    assert_eq!(rows_named(&rows, "fast"), 0, "and it is not the agent's row, which the adapter does not advertise");
    assert!(!offers(&newer, &[], "fast", usize::MAX).iter().any(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Fast)), "no option, no row");
}

/// Codex's own screen (backlog b2388): the 49 entries of its `SlashCommand` enum less the 11 that its adapter answers, as the screen spells them, and less `side` and `btw`, which are
/// commands of the window's own and are answered before a list is read (b2426, `side_door_tests`). None is on the common list. Mended to the new fact: `recap` left the list, since the
/// Thread offers it and asks the model for it in words (`codex_recap`), and the nine names that its documented pages say were added (`documented_lists_tests`), so 44 names stand here
/// and none of them is said to the model.
const CODEX_SCREEN: [&str; 44] = [
    "presets", "daybreak", "ide", "keymap", "setup-default-sandbox", "experimental", "approve", "import", "archive", "delete", "worktree", "app",
    "init", "agents", "copy", "export", "raw", "tui", "mention", "daemon", "warnings", "cd", "pwd", "usage", "debug-config",
    "title", "statusline", "pets", "apps", "quit", "exit", "feedback", "ps", "stop", "subagents",
    // The nine that its documented pages name and the adapter does not advertise (`documented_lists_tests`).
    "reasoning", "cloud", "cloud-environment", "ide-context", "local", "project", "clean", "cwd", "pet",
];

#[test]
fn every_command_of_codexs_screen_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Codex.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in CODEX_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of Codex's screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only.len(), CODEX_SCREEN.len(), "the card lists these names and no other");
}

#[test]
fn a_name_that_codex_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    // An adapter that answers `/copy` and `/init` as well: what the agent says it has is the agent's, and a neighbour that it does not say is its screen's.
    let talk = thread_of(Product::Codex.spec(), &["review", "copy", "init"]);
    for name in ["review", "copy", "init"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/export"), Said::Away("export"), "a neighbour that it does not say it has is its screen's");
}

/// Cursor Agent's own screen (backlog b2389) less `ask` and `btw`, which are commands of the window's own and are answered before a list is read (b2396, `ask_mode_tests`; b2426,
/// `side_door_tests`): it advertises one command, `copy-request-id`, so these 42 names of its screen went to the model as words; and `compact`, the name that its screen takes for
/// `summarize` (it looks a typed name up by a command's id or by the other names the command answers to, and `summarize` answers to `compress` and `compact`).
/// Mended to the new fact: the list had no `compact`, so that `/compact` still went to the model.
const CURSOR_SCREEN: [&str; 42] = [
    "add-dir", "save-workspace", "load-workspace", "goal", "detach", "run-everything", "auto-review", "debug", "logs", "max-mode", "rename",
    "summarize", "rewind", "zen-mode", "line-numbers", "show-thinking", "status-indicators", "shell", "about", "setup-terminal", "help", "feedback",
    "open", "cursor", "open-in-prompt-quality", "team", "quit", "exit", "plugin", "copy", "sandbox", "bedrock", "pq", "rule", "command", "skills",
    "static-indicator", "full-conversation", "sync-theme", "context", "usage", "compact",
];

#[test]
fn every_command_of_cursor_agents_screen_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Cursor.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in CURSOR_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of Cursor Agent's screen, and the Thread has none of it");
        }
    }
    // Mended to the new fact: the card also lists the names of the unified program's tables and of its page of plan mode, after the aliases (`cursor_unified_screen_tests`).
    let unified = super::cursor_unified_screen_tests::UNIFIED_SCREEN.len();
    assert_eq!(card.screen_only.len(), CURSOR_SCREEN.len() + CURSOR_ALIASES.len() + unified, "the card lists these names, the aliases that follow and the unified program's, and no other");
}

#[test]
fn a_name_that_cursor_agent_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    // The one command that it says it has, and a name of its screen that a newer Cursor Agent says too.
    let talk = thread_of(Product::Cursor.spec(), &["copy-request-id", "rename"]);
    for name in ["copy-request-id", "rename"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/summarize"), Said::Away("summarize"), "a neighbour that it does not say it has is its screen's");
}

/// The other names that Cursor Agent's screen answers to (b2598): each of its commands has `boostedAlts`, and its registry finds a command by the id or by any of them, so `/whoami`
/// and `/compress` are commands there, and the window sent them to the model as words. The list is of the build of 2026.11.17 (`3086.index.js`: seventeen commands have
/// them), less the names that are answered before a card's list is read (`new`, `undo`, `compact` and `thinking` are the window's own, `settings` and `branch` are on the common
/// list) and `cursor`, which the card lists: 27 names, in the order of the commands that they are for. The backlog row counted 21: the six more are the aliases of `rename`, `line-numbers`
/// and `show-thinking`.
const CURSOR_ALIASES: [&str; 27] = [
    "whoami", "account", "smart-auto", "new-chat", "newchat", "commands", "preferences", "cli-config", "clipboard", "paste", "duplicate", "clone", "continue", "recent", "history",
    "restore", "auto-run", "sh", "run", "compress", "zen", "name", "title", "lines", "numbers", "thoughts", "thinking-blocks",
];

#[test]
fn every_alias_of_cursor_agents_screen_commands_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Cursor.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in CURSOR_ALIASES {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a name of a command of Cursor Agent's screen, and the Thread has none of it");
        }
    }
    // What an agent says it has, and a skill, under such a name stay the agent's: the same rule as for the names of the list.
    let advertising = thread_of(card, &CURSOR_ALIASES);
    for name in CURSOR_ALIASES {
        assert_eq!(said(&advertising, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
}

/// OpenCode's own screen (backlog b2390) less `thinking`, which is a command of the window's own and is answered before a list is read (`thinking_is_not_denied_...`). OpenCode's
/// ACP ends the turn with no prompt and no answer for a `/name` that it does not advertise, so a line typed with one of these showed as sent and nothing came back.
/// Mended to the new fact: `highlights` is one more of its screen's commands, so the list has 22 (`small_screen_doors_tests`).
// Mended to the new fact again (b5524): `stats` and `usage` are commands of OpenCode 2.4.x's screen (`/stats`, "Usage statistics"; `/usage`, "View usage") that its ACP does not advertise, so a line
// typed with one of them showed as sent and nothing came back. The card lists them now, and the list is 24 names.
const OPENCODE_SCREEN: [&str; 24] = [
    "agents", "connect", "copy", "debug", "editor", "exit", "export", "help", "highlights", "mcps", "move", "org", "redo", "rename", "sessions", "skills", "stats",
    "themes", "timeline", "timestamps", "usage", "variants", "warp", "workspaces",
];

#[test]
fn every_command_of_opencodes_screen_is_said_where_it_is_and_none_is_left_to_end_the_turn_with_no_answer() {
    let card = Product::OpenCode.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in OPENCODE_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of OpenCode's screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only.len(), OPENCODE_SCREEN.len(), "the card lists these names and no other");
}

#[test]
fn a_name_that_opencode_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    let talk = thread_of(Product::OpenCode.spec(), &["redo", "export"]);
    for name in ["redo", "export"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/themes"), Said::Away("themes"), "a neighbour that it does not say it has is its screen's");
}

#[test]
fn thinking_is_denied_as_before_where_no_screen_has_it() {
    // The words for OpenCode, whose screen has a `/thinking`, are not pinned here: they name its `/variants` since b4770 (the pin of the old words is DELETED, and `thinking_door_tests` reads the
    // new ones for the name of a door).
    // An agent whose screen has no such command keeps the words that were always said.
    assert_eq!(said(&thread_of(Product::Codex.spec(), &ADVERTISED), &[], "/thinking"), Said::Cannot("Codex has no thinking level to set.".into()));
}

/// dsh's own screen (backlog b2391) less `plan`, which is a command of the window's own and is answered before a list is read (`dsh_has_a_plan_mode_...`). `compact` is one of
/// the five, though the window leaves `/compact` to an agent that compacts: dsh's Thread ends the turn with no answer for it.
const DSH_SCREEN: [&str; 5] = [
    "compact", "feedback", "goal", "permission", "export",
];

#[test]
fn every_command_of_dsh_screen_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Dsh.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in DSH_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of dsh's screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only.len(), DSH_SCREEN.len(), "the card lists these names and no other");
}

#[test]
fn a_name_that_dsh_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    let talk = thread_of(Product::Dsh.spec(), &["export", "compact"]);
    for name in ["export", "compact"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/feedback"), Said::Away("feedback"), "a neighbour that it does not say it has is its screen's");
}

#[test]
fn compact_is_the_agents_where_it_compacts_and_the_screens_where_dsh_does_not() {
    assert_eq!(said(&thread_of(Product::Dsh.spec(), &ADVERTISED), &[], "/compact keep the tests"), Said::Away("compact"));
    assert_eq!(said(&thread_of(Product::Claude.spec(), &ADVERTISED), &[], "/compact keep the tests"), Said::Agent, "the agent that compacts is told it as it was typed");
}

#[test]
fn cursors_compact_is_a_command_of_its_screen_and_is_no_words_for_its_model() {
    // Cursor Agent's Thread has no compaction to ask for (its protocol runs custom commands only, and it advertises none of the name), and its screen has `/compact` as the name
    // that `summarize` answers to: the line is said where the screen is, as dsh's is, and not sent to the model as words.
    let cursor = thread_of(Product::Cursor.spec(), &ADVERTISED);
    for text in typed_forms("compact") {
        assert_eq!(said(&cursor, &[], &text), Said::Away("compact"), "{text:?} is a command of Cursor Agent's screen, and the Thread has none of it");
    }
    assert_eq!(said(&cursor, &[], "/compact keep the tests"), Said::Away("compact"), "with words after it too");
    // What the agent says it has under the name, and a skill of that name, stay the agent's.
    assert_eq!(said(&thread_of(Product::Cursor.spec(), &["compact"]), &[], "/compact now"), Said::Agent, "a command of the name that the agent says it has is its own");
    assert_eq!(said(&cursor, &[skill("compact")], "/compact now"), Said::Agent, "a skill of the name is the person's own");
    // The agents that compact when they are told are still told it as it was typed.
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::OpenCode] {
        assert_eq!(said(&thread_of(product.spec(), &ADVERTISED), &[], "/compact keep the tests"), Said::Agent, "{}: the agent that compacts is told it as it was typed", product.spec().display_name);
    }
}

#[test]
fn dsh_has_a_plan_mode_on_its_screen_and_the_thread_says_so_instead_of_denying_it() {
    let talk = thread_of(Product::Dsh.spec(), &ADVERTISED);
    assert_eq!(said(&talk, &[], "/plan"), Said::Away("plan"), "dsh's `/plan` is on its screen, and the Thread has no switch for it");
    assert_eq!(away_words_by(&talk.who, "plan", true, ScreenWay::Button), "dsh's Plan mode is in its own screen: Show Terminal opens it.");
    assert_eq!(away_words_by(&talk.who, "plan", false, ScreenWay::Button), "/plan is not available in a Thread with dsh.", "where its screen is not on this computer");
    // Before the Thread is ready it is not known whether it has the switch: the common note, as for every command of the window's own.
    let early = Talk { ready: false, ..thread_of(Product::Dsh.spec(), &[]) };
    assert_eq!(said(&early, &[], "/plan"), Said::Cannot("The Thread is not ready yet.".into()));
    // An agent whose screen has no plan mode keeps the words that were always said.
    assert_eq!(said(&thread_of(Product::Claude.spec(), &[]), &[], "/plan"), Said::Cannot("Claude Code has no plan mode to switch.".into()));
}

/// pi's own screen (backlog b2392): the commands of its `slash-commands.js` that pi-acp does not answer and the common list does not name already.
/// Mended to the new fact: `debug` and `llama` are two more of its screen's commands, so the list has 10 (`small_screen_doors_tests`).
const PI_SCREEN: [&str; 10] = [
    "scoped-models", "import", "share", "bug", "copy", "clone", "trust", "quit", "debug", "llama",
];

#[test]
fn every_command_of_pis_screen_is_said_where_it_is_and_none_is_said_to_the_model() {
    let card = Product::Pi.spec();
    let talk = thread_of(card, &ADVERTISED);
    for name in PI_SCREEN {
        for text in typed_forms(name) {
            assert_eq!(said(&talk, &[], &text), Said::Away(name), "{text:?} is a command of pi's screen, and the Thread has none of it");
        }
    }
    assert_eq!(card.screen_only.len(), PI_SCREEN.len(), "the card lists these names and no other");
}

#[test]
fn a_name_that_pi_advertises_stays_its_own_though_its_screen_has_it_as_well() {
    let talk = thread_of(Product::Pi.spec(), &["copy", "clone"]);
    for name in ["copy", "clone"] {
        assert_eq!(said(&talk, &[], &format!("/{name} now")), Said::Agent, "/{name} is what the agent says it has");
    }
    assert_eq!(said(&talk, &[], "/trust"), Said::Away("trust"), "a neighbour that it does not say it has is its screen's");
}

/// The heads of the parts of the `/` menu and the note of a row whose agent has no screen to go to are written through `tr!` (b2593): they were bare English, and a window in Russian drew them
/// beside its Russian words. `Agent`, `In terminal`, `Commits`, `Branches` and the note have a row of the table, and `Thread` and `Threads` have theirs since the glossary was approved.
#[test]
fn the_heads_of_the_menu_and_the_note_of_a_screen_row_are_asked_for_through_the_language_of_the_window() {
    let _russian = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (section, english) in [(Section::Agent, "Agent"), (Section::Terminal, "In terminal"), (Section::Commits, "Commits"), (Section::Branches, "Branches")] {
        assert_ne!(section.words(), english, "the head `{english}` of the menu is said in English in a Russian window");
    }
    // Mended to the new fact: the glossary is approved and `Thread` and `Threads` have their rows (`Тред`, `Треды`).
    assert_eq!(Section::Thread.words(), "Тред");
    assert_eq!(Section::Threads.words(), "Треды");
    let shut = Offer::TerminalOnly(Away { name: "review", terminal: false, door: "Open in Terminal" });
    assert_ne!(shut.note(), "Not available in a Thread", "the note of a row with no screen to go to is said in English in a Russian window");
    let open = Offer::TerminalOnly(Away { name: "review", terminal: true, door: "Open in Terminal" });
    assert_eq!(open.note(), "", "a row that has its screen needs no note");
}
