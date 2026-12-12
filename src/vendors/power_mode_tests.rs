//! The modes of an agent's Thread and what each of them means for its power (build76, backlog b198; the owner's answer "Да: по текущему режиму,
//! а где он неизвестен, по словам запуска"): the rows of each card's `power.mode_power`, and the one lookup (`mode_level`). Pure: no pane, no
//! process, no server. How a Manager is READ against them is `power_now_tests.rs`, and how the server keeps the mode a Thread is in is
//! `server_power_mode_tests.rs`.
//!
//! The rows are read here the way the owner reads them: as a table, an agent at a time, each row with the agent's own words that it stands on.
//! No agent is started to learn an id: the ids and the words are the fixtures of `chat_options.rs` (the adapters' own frames, with the source
//! file named over each) and, for omp, its own `acp-agent.ts`. The four rows of Antigravity are the one exception: no frame of its Thread has been looked at, so each stands on the
//! saved page of its CLI commands that its `why` names (read on 2026-11-18), and the ids that a signed-in session lists are an owed comparison.

use super::power::*;
use super::*;
use crate::chat_options::fixtures;

/// The table as it is read from the cards: for each agent, the mode ids it names and what each means, in the order of the card. A fact about one
/// more mode is a row in its card and a line here, over the line. `Unknown` is a mode that is NAMED and says nothing of how much the agent may
/// do without asking, so that the start words decide.
const TABLE: &[(&str, &[(&str, Level)])] = &[
    (
        "claude",
        &[
            ("default", Level::Safe),
            ("acceptEdits", Level::Edits),
            ("plan", Level::Safe),
            // fix130, g1: the adapter 0.99.0 offers `auto` (a classifier decides, and it can refuse), and `dontAsk` stays for the older adapters.
            ("auto", Level::Edits),
            ("dontAsk", Level::Safe),
            ("bypassPermissions", Level::Full),
        ],
    ),
    (
        "codex",
        &[
            ("read-only", Level::Safe),
            ("auto", Level::Edits),
            ("full-access", Level::Full),
            ("workspace-write", Level::Edits),
            ("agent", Level::Edits),
            ("agent-full-access", Level::Full),
        ],
    ),
    ("omp", &[("default", Level::Unknown), ("plan", Level::Safe)]),
    // pi says no mode that is not a thinking level, and is Full whatever it is in; Grok's real `session/new` (1.0.89, SEEN on 2026-11-21) lists none, and its card names none.
    ("pi", &[]),
    ("cursor", &[("agent", Level::Unknown), ("plan", Level::Safe), ("ask", Level::Safe)]),
    ("opencode", &[("build", Level::Unknown), ("plan", Level::Safe)]),
    ("gemini", &[("default", Level::Safe), ("autoEdit", Level::Edits), ("yolo", Level::Full), ("plan", Level::Safe)]),
    ("grok", &[]),
    ("dsh", &[("agent", Level::Unknown), ("plan", Level::Safe)]),
    // Mended to the new fact (the card of Droid): a row for each of its five modes. Its recorded `session/new` of 2026-12-10 has the agent's own line for each, and `auto-medium` is the higher step
    // for the reason that `--auto medium` is (the ladder has none between files and everything). It was empty while only the ids of the modes were seen.
    ("droid", &[("normal", Level::Safe), ("spec", Level::Safe), ("auto-low", Level::Edits), ("auto-medium", Level::Full), ("auto-high", Level::Full)]),
    // Hermes Agent: no frame of it was looked at that says what a mode lets it do, so no mode is named (mended to the new fact, the real look of 2026-11-21, item 5: its card has the one word `--yolo`
    // and still no row for a mode), and only that word decides for it.
    ("hermes", &[]),
    // Antigravity names four modes in its pages (`default`, `accept-edits`, `auto`, `plan`: the settings table of its CLI commands page, read on 2026-11-18), and no frame of its
    // Thread has been looked at. Mended to the NEW fact (the Antigravity pack, item 5): the card has these four rows, standing on that named page and not on a fixture, which the
    // rule of this file (below, in `a_row_is_a_word_of_the_agent...`) now allows for a page that is named. The ids over ACP are not known to be those words: a mode that the
    // session lists and the card does not name is read from the start words, as for every agent, and the first session of a signed-in `agy acp` is an owed row to be compared.
    ("antigravity", &[("default", Level::Safe), ("accept-edits", Level::Edits), ("auto", Level::Edits), ("plan", Level::Safe)]),
    // Mended to the NEW fact (the real look of Devin's card): the real program was run and the `session/new` of an ACP turn offered five modes, `accept-edits`, `smart`, `ask`, `plan` and
    // `bypass`; each row stands on its CLI commands page (the copy that the program carries, read on 2026-11-21) for what the mode lets it do and on that run for the id and the name (`devin_modes_tests` has a test of each). The words
    // `normal`, `dangerous` and `autonomous` of `--permission-mode` were not among the ids, so they stay start words.
    ("devin", &[("accept-edits", Level::Edits), ("smart", Level::Edits), ("ask", Level::Safe), ("plan", Level::Safe), ("bypass", Level::Full)]),
];

fn rows_of(key: &str) -> Vec<(&'static str, Level)> {
    VendorId::ALL
        .iter()
        .find(|vendor| vendor.spec().key == key)
        .unwrap_or_else(|| panic!("{key} is an agent"))
        .spec()
        .power
        .mode_power
        .iter()
        .map(|row| (row.id, row.level))
        .collect()
}

#[test]
fn the_modes_of_each_card_and_what_they_mean_are_the_table_that_the_card_cites() {
    for (key, rows) in TABLE {
        assert_eq!(rows_of(key), rows.to_vec(), "{key}");
    }
    // Every agent has a line of the table, so that a new agent cannot get rows that nobody has read.
    let keys: Vec<&str> = VendorId::ALL.iter().map(|vendor| vendor.spec().key).collect();
    let tabled: Vec<&str> = TABLE.iter().map(|(key, _)| *key).collect();
    for key in &keys {
        assert!(tabled.contains(key), "{key} has no line in the table of modes");
    }
    assert_eq!(tabled.len(), keys.len());
}

/// The `mode` setting of a frame, as a window would hear it: the ids it offers.
fn offered(frame: &serde_json::Value) -> Vec<String> {
    let settings = fixtures::learned(frame);
    settings
        .iter()
        .find(|setting| setting.id == "mode" || setting.category == "mode")
        .map(|setting| setting.choices.iter().map(|choice| choice.value.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn every_mode_that_an_agents_frame_offers_is_named_by_its_card() {
    // The frames of `chat_options.rs`, each with the agent whose adapter said it. A mode that the card does not name is `unknown` and is read by the
    // start words, which is what the owner said for a mode that is not known; but a mode that the AGENT says and the card passes over is a row that was
    // forgotten, so each one is named, with `Unknown` where it says nothing of power.
    let frames: [(VendorId, &str, serde_json::Value); 11] = [
        (VendorId::Claude, "claude_code", fixtures::claude_code()),
        (VendorId::Codex, "codex", fixtures::codex()),
        (VendorId::Codex, "codex_new", fixtures::codex_new()),
        (VendorId::Cursor, "cursor_select", fixtures::cursor_select()),
        (VendorId::Cursor, "cursor_boolean", fixtures::cursor_boolean()),
        (VendorId::OpenCode, "opencode", fixtures::opencode()),
        (VendorId::Omp, "omp_non_reasoning", fixtures::omp_non_reasoning()),
        (VendorId::Omp, "omp_reasoning", fixtures::omp_reasoning()),
        (VendorId::Gemini, "gemini", fixtures::gemini()),
        (VendorId::Dsh, "dsh", fixtures::dsh()),
        (VendorId::Pi, "pi", fixtures::pi()),
    ];
    for (vendor, name, frame) in frames {
        let card = vendor.spec();
        let ids = offered(&frame);
        if vendor == VendorId::Pi {
            // pi's `modes` repeat its thinking levels, and a Thread drops them (`modes_repeat_thinking`): there is no mode to read.
            assert!(ids.is_empty(), "{name}: {ids:?}");
            continue;
        }
        assert!(!ids.is_empty(), "{name}: the frame offers a mode");
        for id in ids {
            assert!(mode_row(card, &id).is_some(), "{name}: the card of {} does not name the mode {id:?}", card.key);
        }
    }
}

#[test]
fn a_row_is_a_word_of_the_agent_with_where_it_is_said_and_no_mode_is_named_twice() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let mut seen: Vec<&str> = Vec::new();
        for row in card.power.mode_power {
            let key = card.key;
            assert!(!row.id.is_empty() && row.id.len() <= 24 && row.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'), "{key}: {row:?}");
            assert!(!seen.contains(&row.id), "{key}: {} is named twice", row.id);
            seen.push(row.id);
            // What a refusal says of it: lower case, plain, no `mode` of its own (the refusal says the word), no id spelled as a program writes it.
            assert!(
                !row.name.is_empty()
                    && row.name.len() <= 24
                    && row.name.chars().all(|ch| ch.is_ascii_lowercase() || ch == ' ' || ch == '\'')
                    && !row.name.ends_with("mode"),
                "{key}: {row:?}"
            );
            // Where it is said: the fixture of the frame that carries it, the agent's own source, or (mended to the NEW fact, the Antigravity pack, item 5: no frame of a Thread
            // of that agent exists yet) a saved page of the agent that is named with the day it was read, or (mended again, Droid: its own line for each mode is in the `session/new` that
            // was recorded) the agent's own answer, named with its day.
            assert!(
                row.why.len() > 30
                    && (row.why.contains("fixture `")
                        || row.why.contains("acp-agent.ts")
                        || row.why.contains("CLI commands page (read on ")
                        || row.why.contains("its recorded `session/new` (")),
                "{key}: say where it is said: {row:?}"
            );
            match row.level {
                Level::Unknown => assert!(row.why.starts_with("no statement: "), "{key}: a mode that says nothing says so, and why: {row:?}"),
                _ => assert!(!row.why.starts_with("no statement"), "{key}: {row:?}"),
            }
        }
    }
}

#[test]
fn a_mode_that_only_the_agents_own_screen_takes_is_a_row_of_its_card_and_is_named_once() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let mut seen: Vec<&str> = Vec::new();
        for &id in card.power.terminal_only {
            assert!(mode_row(card, id).is_some(), "{}: `{id}` is no row of the card, so no start line could carry it", card.key);
            assert!(!seen.contains(&id), "{}: `{id}` is said twice", card.key);
            seen.push(id);
            assert!(card.power.is_terminal_only(id), "{}: {id}", card.key);
        }
        // Every row that the card does not say so of is a mode that its Thread takes; the lookup compares the id whole and by its case, as each id of the card is.
        for row in card.power.mode_power.iter().filter(|row| !seen.contains(&row.id)) {
            assert!(!card.power.is_terminal_only(row.id), "{}: {}", card.key, row.id);
        }
        let others = seen.iter().map(|id| id.to_uppercase()).filter(|id| !seen.contains(&id.as_str())).chain(["".to_string(), "not-a-mode".to_string()]);
        for id in others {
            assert!(!card.power.is_terminal_only(&id), "{}: {id:?}", card.key);
        }
    }
    assert!(!NO_POWER.is_terminal_only("auto"), "a card that says nothing says no mode is for the terminal");
}

#[test]
fn a_mode_that_no_row_names_is_unknown_and_never_guessed() {
    let claude = VendorId::Claude.spec();
    // `auto` was in this list until fix130 (g1): the adapter 0.99.0 offers it and the card has a row for it now (`claudes_auto_...` below). `manual` is
    // Claude Code's word for `default` and no id of the adapter, so it stays a name that no row has.
    for id in ["", "Plan", "PLAN", "plan ", " plan", "plan\n", "plan-mode", "pla", "plans", "Auto", "AUTO", "auto ", "manual", "accept_edits", "acceptedits", "bypass", "default2", "yolo"] {
        assert_eq!(mode_level(claude, id), Level::Unknown, "{id:?}");
        assert!(mode_row(claude, id).is_none(), "{id:?}");
    }
    // A hostile id is only compared, never read: a long one, a quoted one, a line of text, and one that is not ASCII.
    let long = "plan".repeat(100_000);
    for id in [long.as_str(), "\"plan\"", "plan; claude --dangerously-skip-permissions", "plan\u{0}", "\u{1b}]7700;x\u{7}", "плaн", "bypassPermissions\u{200b}"] {
        assert_eq!(mode_level(claude, id), Level::Unknown, "{:?}", id.chars().take(24).collect::<String>());
    }
    // The ids are the agent's own, and a name from another agent's table is not a row here: `yolo` is Gemini's, `ask` is Cursor Agent's.
    assert_eq!(mode_level(VendorId::Gemini.spec(), "yolo"), Level::Full);
    assert_eq!(mode_level(VendorId::Cursor.spec(), "yolo"), Level::Unknown);
    assert_eq!(mode_level(VendorId::Cursor.spec(), "ask"), Level::Safe);
    assert_eq!(mode_level(VendorId::Gemini.spec(), "ask"), Level::Unknown);
}

#[test]
fn a_card_with_no_rows_names_no_mode_whatever_it_is_given() {
    // pi has no mode to read (and is `Full` whatever it is in), and Grok's `session/new` lists no mode (SEEN on 1.0.89): nothing is guessed for them from
    // the ids that other agents use.
    for vendor in [VendorId::Pi, VendorId::Grok] {
        for id in ["plan", "default", "yolo", "bypassPermissions", "read-only", "agent", "build", "ask"] {
            assert_eq!(mode_level(vendor.spec(), id), Level::Unknown, "{vendor:?} {id}");
        }
        assert!(vendor.spec().power.mode_power.is_empty());
    }
    assert!(NO_POWER.mode_power.is_empty(), "the card that says nothing has no mode either");
}

#[test]
fn the_levels_of_the_rows_are_the_same_facts_as_the_words_of_the_same_card() {
    // A mode and a start word that mean the same are the same level: the card says one fact in two places and the two never disagree.
    let power = |line: &str, vendor: VendorId| power_of(&line.split_whitespace().map(str::to_string).collect::<Vec<_>>(), vendor.spec());
    let claude = VendorId::Claude.spec();
    assert_eq!(mode_level(claude, "bypassPermissions"), power("claude --permission-mode bypassPermissions", VendorId::Claude));
    assert_eq!(mode_level(claude, "acceptEdits"), power("claude --permission-mode acceptEdits", VendorId::Claude));
    assert_eq!(mode_level(claude, "plan"), power("claude --permission-mode plan", VendorId::Claude));
    // Mended to the NEW fact (build224): a plain `claude` is not the mode `default` any more. A start that names no mode begins in `auto` (the adapter 0.101.0), so the
    // plain start says what the row `auto` says, and `default` is said by the word that names it.
    assert_eq!(mode_level(claude, "default"), power("claude --permission-mode default", VendorId::Claude));
    assert_eq!(mode_level(claude, "auto"), power("claude", VendorId::Claude));
    // Mended to the NEW fact (fix130, g1): `auto` was no row and its start word was `Safe`; both say `Edits` now, the one fact in two places.
    assert_eq!(mode_level(claude, "auto"), power("claude --permission-mode auto", VendorId::Claude));
    assert_eq!(mode_level(claude, "dontAsk"), power("claude --permission-mode dontAsk", VendorId::Claude));
    let codex = VendorId::Codex.spec();
    assert_eq!(mode_level(codex, "auto"), power("codex --full-auto", VendorId::Codex));
    assert_eq!(mode_level(codex, "workspace-write"), power("codex -s workspace-write", VendorId::Codex));
    assert_eq!(mode_level(codex, "agent"), power("codex --approve-for-me", VendorId::Codex));
    assert_eq!(mode_level(codex, "agent-full-access"), power("codex -s danger-full-access", VendorId::Codex));
    assert_eq!(mode_level(codex, "read-only"), power("codex -s read-only", VendorId::Codex));
    let gemini = VendorId::Gemini.spec();
    assert_eq!(mode_level(gemini, "yolo"), power("gemini --yolo", VendorId::Gemini));
    assert_eq!(mode_level(gemini, "default"), power("gemini", VendorId::Gemini));
}

#[test]
fn claudes_auto_is_edits_by_the_mode_and_by_both_start_words_and_dontask_is_kept_for_the_older_adapters() {
    // fix130, g1. claude-agent-acp 0.99.0 (the canary, 2026-10-29) offers default, acceptEdits, plan, auto and bypassPermissions; `auto` is worded "Claude
    // handles permission decisions". A classifier decides each call and it can refuse (`claude --help`: `auto-mode`, "Inspect or reset auto mode
    // classifier configuration"; Claude Code's hooks page: `PermissionDenied`, "When auto mode denies a tool call"), so it is `Edits`, as `acceptEdits`
    // is, and not `Full`, which only `bypassPermissions` is. Before this the card had no row for it, a Manager in `auto` was read by the words it was
    // started with, and it was held under what its mode allows.
    let claude = VendorId::Claude.spec();
    assert_eq!(mode_level(claude, "auto"), Level::Edits);
    let row = mode_row(claude, "auto").expect("a row for `auto`");
    assert_eq!((row.id, row.name), ("auto", "auto"));
    assert!(row.why.contains("fixture `claude`") && row.why.contains("CAN refuse"), "{row:?}");
    let power = |line: &str| power_of(&line.split_whitespace().map(str::to_string).collect::<Vec<_>>(), claude);
    // The start word and both doors of it (`--settings` carries the key that holds the mode) say the same.
    assert_eq!(power("claude --permission-mode auto"), Level::Edits);
    assert_eq!(power("claude --permission-mode=auto"), Level::Edits);
    assert_eq!(power(r#"claude --settings {"permissions":{"defaultMode":"auto"}}"#), Level::Edits);
    // Nothing of it is wider than the bypass, which stays the only `Full`.
    assert_eq!(power("claude --permission-mode auto --dangerously-skip-permissions"), Level::Full);
    assert_eq!(power("claude --permission-mode bypassPermissions"), Level::Full);
    // Every mode that the adapter 0.99.0 offers has a row; `dontAsk`, which it does not offer, is kept for the older ones, and says what it is.
    for id in ["default", "acceptEdits", "plan", "auto", "bypassPermissions"] {
        assert!(mode_row(claude, id).is_some(), "{id}");
    }
    let kept = mode_row(claude, "dontAsk").expect("the older adapters' `dontAsk` is not forgotten");
    assert_eq!((kept.level, kept.name), (Level::Safe, "don't ask"));
}

#[test]
fn no_mode_is_below_what_its_agent_is_at_least() {
    // A mode takes the place of the start words, so a row under the floor would let a Manager read lower than the agent can be. None is: the rows
    // that are known are `Safe` at least, and an agent that is `Full` whatever it is in has none.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        for row in card.power.mode_power {
            if row.level != Level::Unknown {
                assert!(!card.power.floor.above(row.level), "{}: {row:?} is under the floor {:?}", card.key, card.power.floor);
            }
        }
    }
}
