//! The cap on a helper's power, card by card (fix120, d2, backlog b191; `server_power.rs`). `server_power_tests.rs` tries the cap whole with a
//! Claude, a Codex and a Gemini; this file takes the WIDEST start word of every card that has one, and the words that d2 added, and asks the
//! one question of the rule for each: a Manager started with the word may start a helper with the same word, and a Manager that has less is
//! refused it, with the words that the cap gives.
//!
//! Only `Server::check_power` is asked, with the very requests that `handle` is given (`Request::Launch`, which `agent start`, `spawn --run`
//! and `worktree new --agent` send). It reads a request as `handle` does and makes no pane, so nothing here can open a terminal, and no real
//! agent can start. The panes are the server's test panes and what the Manager was started with is said by `set_test_words`, as in the other file.

use super::power_cap::set_test_words;
use super::*;

/// The Manager's pane. The number is unusual: a pane's number is the key of stores that every test of the binary shares (the other files of this
/// cap use 3010 and 3030 to 3033).
const MANAGER: u32 = 3050;

/// A server with the Manager's pane, started with `words`.
fn server_with(words: &[&str]) -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    set_test_words(MANAGER, words);
    server
}

/// What `agent start` sends from a Manager's pane: a line and the Return that runs it, naming a pane that is there, so that it ends at the name
/// if the cap lets it through.
fn start(line: &str, parent: Option<u32>) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: parent, idem: None })
}

fn refusal(asked: &str) -> String {
    format!("refused: a worker does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; ask the user to start it")
}

const FULL: &str = "for full access";
const EDITS: &str = "to change files without asking";

/// The widest start word of each card that names one: the program and the word that the card says is Full. pi has no word (it is Full by what it
/// is), and dsh says nothing, so it is the other test. Grok has its row since its card has the words of its real help (`--always-approve` is Full: the pins of the card are
/// `vendors::grok_real_card_tests`, and the lines in `a_persons_own_start_with_any_of_these_words_is_never_capped_and_a_card_that_says_nothing_is_never_refused` below read it too).
const WIDEST: &[(&str, &[&str])] = &[
    ("claude", &["claude", "--dangerously-skip-permissions"]),
    ("codex", &["codex", "--dangerously-bypass-approvals-and-sandbox"]),
    ("cursor", &["cursor-agent", "--force"]),
    ("omp", &["omp", "--auto-approve"]),
    ("opencode", &["opencode", "--auto"]),
    ("gemini", &["gemini", "--yolo"]),
    // Mended to the NEW fact (the Antigravity pack, item 5): the twelfth card has a word at Full (`--dangerously-skip-permissions`, the flags table of its CLI commands page). It has no row
    // in the table of steps below: its plain start already asks for what its `auto` lets it do (`Edits`), so no start of the card is a step between a plain start and the widest word.
    ("antigravity", &["agy", "--dangerously-skip-permissions"]),
    // Devin CLI (its card): `dangerous` is the value of `--permission-mode` that its page words as no asking at all (`yolo` and `bypass` are two more names of it).
    ("devin", &["devin", "--permission-mode", "dangerous"]),
    // Droid (its card): `--skip-permissions-unsafe` is the word of `droid exec` that asks for no prompt at all, which Factory's page words as unsafe; `--auto high` is as wide, a row of the card's own table.
    ("droid", &["droid", "--skip-permissions-unsafe"]),
    // Grok (its card, 1.0.89): `--always-approve` is the word of its help that auto-approves every tool execution. Mended to the NEW fact (the stack of the six agents: the card of Grok
    // had no word at Full when the table was written, and has three now), so the table has a row for every card that has a word at Full, as the test below says.
    ("grok", &["grok", "--always-approve"]),
    // Hermes Agent (its card): `--yolo` is the word of its own help that bypasses every dangerous command's approval prompt (`vendors::hermes` says where it was read). Mended to the NEW fact (c07fe90fe
    // named the word in the card's table, and the table of this test had no row for a card with a word at Full, as the test below says), never loosened.
    ("hermes", &["hermes", "--yolo"]),
];

/// A start of each card that has a step between a plain start and the widest: it asks to change files without asking.
const MIDDLE: &[(&str, &[&str])] = &[
    ("claude", &["claude", "--permission-mode", "acceptEdits"]),
    ("codex", &["codex", "--full-auto"]),
    ("cursor", &["cursor-agent", "--auto-review"]),
    ("omp", &["omp", "--approval-mode", "write"]),
    ("gemini", &["gemini", "--approval-mode", "auto_edit"]),
    ("devin", &["devin", "--permission-mode", "accept-edits"]),
    // Droid: `--auto low` is the step that its page words as low-risk project file creation and edits; `medium` and `high` are read as Full (the card's table says why).
    ("droid", &["droid", "--auto", "low"]),
];

#[test]
fn the_table_of_widest_words_has_a_row_for_every_card_that_has_a_full_word_and_none_for_one_that_has_not() {
    for vendor in crate::vendors::VendorId::ALL {
        let card = vendor.spec();
        let has_full = card.power.words.iter().any(|word| word.level == crate::vendors::power::Level::Full);
        let row = WIDEST.iter().find(|(key, _)| *key == card.key);
        assert_eq!(row.is_some(), has_full, "{}: a card with a word at Full has its widest start in this table, and one without has not", card.key);
        if let Some((_, words)) = row {
            assert!(card.binaries.contains(&words[0]), "{}: {words:?}", card.key);
            assert_eq!(crate::vendors::power::level_of(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()), Some(crate::vendors::power::Level::Full), "{}", card.key);
        }
    }
    for (key, words) in MIDDLE {
        let level = crate::vendors::power::level_of(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
        assert_eq!(level, Some(crate::vendors::power::Level::Edits), "{key}: {words:?}");
    }
}

#[test]
fn a_manager_with_the_widest_word_of_a_card_may_start_a_helper_with_the_same_word_and_a_manager_with_less_is_refused_it() {
    let server = server_with(&["claude"]);
    for (key, words) in WIDEST {
        let line = words.join(" ");
        // The Manager has the very word: the helper may have it, and any other card's widest word too, which is as wide.
        set_test_words(MANAGER, words);
        assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Ok(()), "{key}: a Manager started with `{line}` may start a helper with it");
        for (other, other_words) in WIDEST {
            assert_eq!(server.check_power(&start(&other_words.join(" "), Some(MANAGER))), Ok(()), "{key} Manager, {other} helper");
        }
        // The same agent started plain is the narrower Manager: the same helper is refused, in the cap's own words.
        set_test_words(MANAGER, &words[..1]);
        assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Err(refusal(FULL)), "{key}: a plain Manager is refused a helper with `{line}`");
        // And so is the agent's own step between the two, where it has one, which asks to change files and no more.
        if let Some((_, middle)) = MIDDLE.iter().find(|(middle_key, _)| middle_key == key) {
            set_test_words(MANAGER, middle);
            assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Err(refusal(FULL)), "{key}: a Manager of `{}` is refused `{line}`", middle.join(" "));
            assert_eq!(server.check_power(&start(&middle.join(" "), Some(MANAGER))), Ok(()), "{key}: and may start its own step");
        }
    }
}

#[test]
fn a_manager_with_the_step_between_is_refused_the_widest_and_a_plain_one_is_refused_the_step() {
    let server = server_with(&["claude"]);
    for (key, middle) in MIDDLE {
        let line = middle.join(" ");
        if *key == "claude" {
            // Mended to the NEW fact (build224): a plain `claude` is not the narrower Manager any more. It begins in `auto` (the adapter 0.101.0), which is the very step
            // this line asks for, so it may start it; the Manager that only asks is the one that was started in `plan`.
            set_test_words(MANAGER, &middle[..1]);
            assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Ok(()), "{key}: a plain Manager began in auto, which is `{line}`");
            set_test_words(MANAGER, &["claude", "--permission-mode", "plan"]);
        } else {
            set_test_words(MANAGER, &middle[..1]);
        }
        assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Err(refusal(EDITS)), "{key}: a Manager that has less is refused `{line}`");
        set_test_words(MANAGER, middle);
        assert_eq!(server.check_power(&start(&line, Some(MANAGER))), Ok(()), "{key}: the same word is allowed");
    }
}

#[test]
fn the_words_that_fix120_added_are_refused_to_a_helper_under_a_narrower_manager_and_allowed_under_one_that_has_them() {
    let server = server_with(&["claude"]);
    // (the argv a Manager is started with after the shell has taken the quotes off, the line of a helper with the same word, what the helper asks)
    let rows: &[(&[&str], &str, &str)] = &[
        (&["codex", "-c", "sandbox_mode=danger-full-access"], "codex -c sandbox_mode=danger-full-access", FULL),
        (&["codex", "-c", "sandbox_mode=\"danger-full-access\""], "codex -c 'sandbox_mode=\"danger-full-access\"'", FULL),
        (&["codex", "--config=sandbox_mode=danger-full-access"], "codex --config=sandbox_mode=danger-full-access", FULL),
        (&["codex", "-c", "sandbox_mode=workspace-write"], "codex -c sandbox_mode=workspace-write", EDITS),
        (&["codex", "-c", "approval_policy=never"], "codex -c approval_policy=never", EDITS),
        (&["codex", "-c", "approval_policy=\"never\""], "codex -c 'approval_policy=\"never\"'", EDITS),
        (&["cursor-agent", "--auto-review"], "cursor-agent --auto-review", EDITS),
    ];
    for (manager, helper, asked) in rows {
        // The Manager that has less: a plain start of its own agent, and a Manager of another agent that asks for nothing. (Mended to the NEW fact, build224: the
        // other agent was a plain `claude`, which begins in `auto` and is `Edits` now; the one that asks for nothing is the one that was started in `plan`.)
        for plain in [&manager[..1], &["claude", "--permission-mode", "plan"][..]] {
            set_test_words(MANAGER, plain);
            assert_eq!(server.check_power(&start(helper, Some(MANAGER))), Err(refusal(asked)), "{helper} under {plain:?}");
        }
        // The Manager that has the word: allowed.
        set_test_words(MANAGER, manager);
        assert_eq!(server.check_power(&start(helper, Some(MANAGER))), Ok(()), "{helper} under {manager:?}");
    }
    // The pair: `approval_policy=never` is a step and `sandbox_mode=danger-full-access` is the top, as `-a never` and `-s danger-full-access` are.
    set_test_words(MANAGER, &["codex", "-c", "approval_policy=never"]);
    assert_eq!(server.check_power(&start("codex -c approval_policy=never", Some(MANAGER))), Ok(()));
    assert_eq!(server.check_power(&start("codex -c sandbox_mode=danger-full-access", Some(MANAGER))), Err(refusal(FULL)));
    assert_eq!(server.check_power(&start("codex -a never", Some(MANAGER))), Ok(()), "the flag and the override are one word, said twice");
    set_test_words(MANAGER, &["cursor-agent", "--auto-review"]);
    assert_eq!(server.check_power(&start("cursor-agent --force", Some(MANAGER))), Err(refusal(FULL)));
    // A flag that is only NAMED asks nothing, whatever the Manager is. (Mended to the NEW fact, build224: the Manager that only asks is the one started in `plan`, and
    // the line of Claude names the mode too: a plain `claude` asks for `Edits` since it begins in `auto`, which no flag here changes.)
    set_test_words(MANAGER, &["claude", "--permission-mode", "plan"]);
    for line in [
        "codex --add-dir /x --search",
        "cursor-agent -p 'fix it' --add-dir /x",
        "omp --approval-mode always-ask-cached --allow-home --add-dir /x",
        "claude --allowed-tools Edit --add-dir /x --permission-mode plan",
    ] {
        assert_eq!(server.check_power(&start(line, Some(MANAGER))), Ok(()), "{line}");
    }
}

#[test]
fn a_persons_own_start_with_any_of_these_words_is_never_capped_and_a_card_that_says_nothing_is_never_refused() {
    let server = server_with(&["claude"]);
    // No parent: nobody set `CURSIO_PANE`, which is a person's own `cursio agent start`; the palette, the Board and a schedule have none either.
    for (_, words) in WIDEST.iter().chain(MIDDLE) {
        assert_eq!(server.check_power(&start(&words.join(" "), None)), Ok(()), "{words:?}");
    }
    for line in ["codex -c sandbox_mode=danger-full-access", "cursor-agent --auto-review", "codex -c 'approval_policy=\"never\"'"] {
        assert_eq!(server.check_power(&start(line, None)), Ok(()), "{line}");
    }
    // A helper of a card that says nothing is not known to ask for more, and a Manager of one is not known to have less.
    // Mended to the NEW fact (pack_grok_real_look_card_m): `grok --yolo ...` and a plain `grok` Manager were in these two lists, for a card that said nothing. Grok's card has the words of its real help now
    // (`--yolo` is Full), so the Manager moved to the lines below.
    // Mended to the NEW fact (Grok's CLI reference lists Claude Code's `--dangerously-skip-permissions` among the flag names that it accepts as aliases): the helper line of Grok that carried it was here as a flag
    // that Grok does not have; it is Full now, and the Manager that is a plain `claude` (`Edits`) has less.
    for line in ["dsh --profile web --patch x --yolo", "aider --yes-always"] {
        assert_eq!(server.check_power(&start(line, Some(MANAGER))), Ok(()), "{line}");
    }
    assert_eq!(server.check_power(&start("grok --dangerously-skip-permissions", Some(MANAGER))), Err(refusal(FULL)), "a helper of Grok with the Claude Code name of its widest word");
    for manager in [&["dsh", "--profile", "web"][..]] {
        set_test_words(MANAGER, manager);
        for (_, words) in WIDEST {
            assert_eq!(server.check_power(&start(&words.join(" "), Some(MANAGER))), Ok(()), "{manager:?} Manager, {words:?}");
        }
    }
    // A plain Grok is Safe (the floor of its table), so the widest word of every other card is refused under it; started with `--always-approve` it is Full and nothing is refused.
    set_test_words(MANAGER, &["grok"]);
    for (_, words) in WIDEST {
        assert_eq!(server.check_power(&start(&words.join(" "), Some(MANAGER))), Err(refusal(FULL)), "plain grok Manager, {words:?}");
    }
    set_test_words(MANAGER, &["grok", "--always-approve"]);
    for (_, words) in WIDEST {
        assert_eq!(server.check_power(&start(&words.join(" "), Some(MANAGER))), Ok(()), "grok --always-approve Manager, {words:?}");
    }
    set_test_words(MANAGER, &["claude", "--permission-mode", "plan"]);
    assert_eq!(server.check_power(&start("grok --always-approve", Some(MANAGER))), Err(refusal(FULL)), "a helper of Grok with its widest word under a Manager that only asks");
    // pi has no approval step: as a Manager it is Full, and as a helper it asks for nothing, so it is never refused, under any Manager.
    set_test_words(MANAGER, &["pi"]);
    for (_, words) in WIDEST {
        assert_eq!(server.check_power(&start(&words.join(" "), Some(MANAGER))), Ok(()), "pi Manager, {words:?}");
    }
    set_test_words(MANAGER, &["claude"]);
    assert_eq!(server.check_power(&start("pi --tools read,grep -p 'review'", Some(MANAGER))), Ok(()));
}
