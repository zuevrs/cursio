//! How a Manager's power is read NOW (build76, backlog b198; the owner's answer "Да: по текущему режиму, а где он неизвестен, по словам запуска"): by
//! the mode its Thread is in where its card has a row for that mode, else by the words it was started with, else `Safe` where it cannot be read at all.
//! Pure: the Manager is a line of words and a mode id, as the server holds them. The table of modes is `power_mode_tests.rs`; the server's keeping of the
//! mode a Thread says is `server_power_mode_tests.rs`; the words of a refusal are `power_mode_words_tests.rs`.

use super::power::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// What a Manager that was started with `line` and is in `mode` is read as, and the id of the row that decided it (none where the words did).
fn read(line: &str, mode: Option<&str>) -> Option<(Level, Option<&'static str>)> {
    reading_of(&words(line), mode).map(|reading| (reading.level, reading.by_mode.map(|row| row.id)))
}

/// A Thread's own words, as the server reads them from a pane's process tree: `cursio acp`, its own words, and the agent behind the `--`.
fn thread(approve: &str) -> String {
    format!("/Users/me/cursio acp --approve {approve} -- npx -y @agentclientprotocol/claude-agent-acp")
}

#[test]
fn a_manager_in_a_mode_that_its_card_names_is_what_the_mode_allows_and_not_what_it_was_started_with() {
    // (the words it was started with, the mode it is in now, what it is read as)
    let table: &[(&str, &str, Level)] = &[
        // Started wide and put in a mode that allows less: the mode takes the place of the words, it is never the higher of the two.
        ("claude --dangerously-skip-permissions", "plan", Level::Safe),
        ("claude --dangerously-skip-permissions", "default", Level::Safe),
        ("claude --dangerously-skip-permissions", "acceptEdits", Level::Edits),
        // fix130, g1: `auto` is a row (Edits) since the adapter 0.99.0 offers it: it takes the place of the words, as every named mode does.
        ("claude --dangerously-skip-permissions", "auto", Level::Edits),
        ("codex --dangerously-bypass-approvals-and-sandbox", "read-only", Level::Safe),
        ("codex --full-auto", "read-only", Level::Safe),
        ("gemini --yolo", "plan", Level::Safe),
        ("gemini --yolo", "autoEdit", Level::Edits),
        ("cursor-agent --force", "plan", Level::Safe),
        ("cursor-agent --force", "ask", Level::Safe),
        ("opencode --auto", "plan", Level::Safe),
        ("omp --auto-approve", "plan", Level::Safe),
        // A card that says nothing of its start words still knows its read-only mode.
        ("dsh", "plan", Level::Safe),
        // Started plain and put in a wider mode: a helper that starts later may have up to that.
        ("claude", "bypassPermissions", Level::Full),
        ("claude", "acceptEdits", Level::Edits),
        ("claude", "auto", Level::Edits),
        ("codex", "full-access", Level::Full),
        ("codex", "agent-full-access", Level::Full),
        ("codex", "auto", Level::Edits),
        ("codex --full-auto", "full-access", Level::Full),
        ("gemini", "yolo", Level::Full),
        ("gemini", "autoEdit", Level::Edits),
    ];
    for (line, mode, wanted) in table {
        assert_eq!(read(line, Some(mode)), Some((*wanted, Some(*mode))), "{line} in {mode}");
    }
}

#[test]
fn a_manager_in_auto_may_start_a_helper_that_edits_and_not_one_that_bypasses_whatever_it_was_started_with() {
    // fix130, g1: Claude Code's `auto` (claude-agent-acp 0.99.0 offers it) is `Edits`: the mode that the person put the Thread in decides, and a helper that
    // starts now may have up to that and not past it. The ONE helper that is refused is the one that asks for the bypass.
    let edits = words("claude --permission-mode acceptEdits");
    let bypass = words("claude --dangerously-skip-permissions");
    let in_auto = words("claude --permission-mode auto");
    let claude = crate::vendors::VendorId::Claude.spec();
    assert_eq!(power_of(&edits, claude), Level::Edits);
    assert_eq!(power_of(&bypass, claude), Level::Full);
    assert_eq!(power_of(&in_auto, claude), Level::Edits);
    for started in ["claude", "claude --permission-mode plan", "claude --dangerously-skip-permissions"] {
        let manager = words(started);
        // What the helper asks for is what its own line says.
        assert_eq!(verdict_in(power_of(&edits, claude), "lead", Some(&manager), Some("auto")), Ok(()), "a helper that edits, under a Manager started `{started}`");
        assert_eq!(verdict_in(power_of(&in_auto, claude), "lead", Some(&manager), Some("auto")), Ok(()), "a helper in auto itself, under `{started}`");
        assert_eq!(verdict_in(Level::Safe, "lead", Some(&manager), Some("auto")), Ok(()), "a helper that asks for nothing");
        let said = verdict_in(power_of(&bypass, claude), "lead", Some(&manager), Some("auto")).expect_err("the bypass is more than auto allows");
        assert!(said.contains("is in auto mode, which has less") && said.contains("for full access"), "{said}");
    }
    // Without the mode, the words decide as they always did: a Manager started with the bypass is Full, and one started plain may not start it.
    assert_eq!(verdict_in(Level::Full, "lead", Some(&bypass), None), Ok(()));
    assert!(verdict_in(Level::Full, "lead", Some(&words("claude")), None).is_err());
}

#[test]
fn a_mode_that_says_nothing_or_that_no_row_names_leaves_the_words_to_decide() {
    for (line, mode, wanted) in [
        // The row says nothing of power (the mode is NAMED, and `Unknown`): the words are read as they always were.
        ("cursor-agent --force", "agent", Level::Full),
        ("cursor-agent", "agent", Level::Safe),
        ("opencode --auto", "build", Level::Full),
        ("opencode", "build", Level::Safe),
        ("omp --auto-approve", "default", Level::Full),
        ("omp", "default", Level::Safe),
        ("dsh", "agent", Level::Unknown),
        // No row names it: not guessed, whatever it sounds like (`manual` is the word of `claude --help` for `default`, and the adapter does not offer it;
        // `auto` was in this table until fix130, g1, and is a row now: see `a_manager_in_auto_...` below).
        ("claude --dangerously-skip-permissions", "manual", Level::Full),
        ("claude --dangerously-skip-permissions", "Auto", Level::Full),
        // Mended to the NEW fact (build224): a plain `claude` was `Safe` here, read by the words; it names no mode, so it begins in `auto` and the words say
        // `Edits` (`PowerTable::bare`). The mode that no row names is still not guessed at: the words decide.
        ("claude", "yolo", Level::Edits),
        ("claude", "", Level::Edits),
        ("claude", "Plan", Level::Edits),
        ("claude", "plan ", Level::Edits),
        ("claude --permission-mode plan", "yolo", Level::Safe),
        ("codex --full-auto", "plan", Level::Edits),
        ("gemini", "auto_edit", Level::Safe),
    ] {
        assert_eq!(read(line, Some(mode)), Some((wanted, None)), "{line} in {mode:?}");
    }
    // No mode heard at all is the words, as it always was.
    for (line, wanted) in [
        // (Mended to the NEW fact, build224: a plain `claude` began in `auto`, so its words say `Edits`.)
        ("claude", Level::Edits),
        ("claude --permission-mode plan", Level::Safe),
        ("claude --dangerously-skip-permissions", Level::Full),
        ("codex --full-auto", Level::Edits),
        ("pi", Level::Full),
        // Mended to the NEW fact (pack_grok_real_look_card_m): Grok has a table, and a plain start of it is its floor.
        ("grok", Level::Safe),
        ("dsh", Level::Unknown),
    ] {
        assert_eq!(read(line, None), Some((wanted, None)), "{line}");
    }
}

#[test]
fn cursio_approving_everything_keeps_a_manager_full_whatever_mode_it_is_in() {
    // `--approve all` answers every ask of the agent, and leaving plan mode is one of them: no mode holds this Manager back.
    for mode in ["plan", "default", "acceptEdits", "auto", "dontAsk", "bypassPermissions", "no-such-mode"] {
        assert_eq!(read(&thread("all"), Some(mode)), Some((Level::Full, None)), "{mode}");
    }
    // Any other way of approving is the mode's, and the words'.
    assert_eq!(read(&thread("ask"), Some("plan")), Some((Level::Safe, Some("plan"))));
    assert_eq!(read(&thread("read"), Some("bypassPermissions")), Some((Level::Full, Some("bypassPermissions"))));
    // Mended to the NEW fact (build224): a Thread that was told no mode begins in `auto`, so with no mode heard it is `Edits` by its words and no more `Safe`.
    assert_eq!(read(&thread("ask"), None), Some((Level::Edits, None)));
    assert_eq!(read(&thread("all"), None), Some((Level::Full, None)));
}

#[cfg(unix)]
#[test]
fn a_manager_that_cannot_be_read_has_no_reading_and_no_mode_makes_it_one() {
    for line in ["zsh", "sh -c ls", "vim notes.txt", "/Users/me/cursio acp -- some-other-agent", ""] {
        assert_eq!(read(line, Some("bypassPermissions")), None, "{line:?}");
        assert_eq!(read(line, None), None, "{line:?}");
    }
    // The verdict counts such a Manager `Safe`, as it always did, and a mode that it is said to be in cannot raise it.
    assert!(verdict_in(Level::Full, "lead", None, Some("bypassPermissions")).is_err());
    assert!(verdict_in(Level::Edits, "lead", Some(&words("zsh")), Some("bypassPermissions")).is_err());
    assert!(verdict_in(Level::Safe, "lead", None, Some("plan")).is_ok());
}

#[test]
fn a_card_that_names_no_mode_is_read_by_its_words_whatever_mode_is_said() {
    for mode in ["plan", "yolo", "bypassPermissions", "read-only"] {
        // Mended to the NEW fact (pack_grok_real_look_card_m): Grok names no mode (SEEN), so its words decide, and a plain `grok` is Safe.
        assert_eq!(read("grok", Some(mode)), Some((Level::Safe, None)), "{mode}");
        assert_eq!(read("pi", Some(mode)), Some((Level::Full, None)), "{mode}");
    }
}

#[test]
fn the_old_reading_and_the_old_verdict_are_the_new_ones_with_no_mode() {
    let lines = [
        "claude",
        "claude --dangerously-skip-permissions",
        "codex --full-auto",
        "gemini --yolo",
        "cursor-agent --force",
        "pi",
        "grok",
        "dsh",
        "zsh",
        "",
    ];
    let asked = [Level::Unknown, Level::Safe, Level::Edits, Level::Full];
    let threads = [thread("all"), thread("ask")];
    for line in lines.iter().copied().chain(threads.iter().map(String::as_str)) {
        let argv = words(line);
        assert_eq!(level_of(&argv), reading_of(&argv, None).map(|reading| reading.level), "{line}");
        for ask in asked {
            assert_eq!(verdict(ask, "lead", Some(&argv)), verdict_in(ask, "lead", Some(&argv), None), "{line} asked {ask:?}");
        }
    }
    for ask in asked {
        assert_eq!(verdict(ask, "lead", None), verdict_in(ask, "lead", None, None), "no words, asked {ask:?}");
    }
}

#[test]
fn a_helper_is_refused_or_let_through_by_the_mode_its_manager_is_in() {
    // Started wide and put in plan: nothing above `Safe` goes, and what asks for nothing goes.
    let wide = words("claude --dangerously-skip-permissions");
    assert!(verdict_in(Level::Full, "lead", Some(&wide), Some("plan")).is_err());
    assert!(verdict_in(Level::Edits, "lead", Some(&wide), Some("plan")).is_err());
    assert!(verdict_in(Level::Safe, "lead", Some(&wide), Some("plan")).is_ok());
    assert!(verdict_in(Level::Unknown, "lead", Some(&wide), Some("plan")).is_ok());
    // The same Manager before the person switched it, and in a mode as wide as its words: let through, as before.
    assert!(verdict_in(Level::Full, "lead", Some(&wide), None).is_ok());
    assert!(verdict_in(Level::Full, "lead", Some(&wide), Some("bypassPermissions")).is_ok());
    // Started plain and switched up: up to that mode, not past it.
    let plain = words("claude");
    assert!(verdict_in(Level::Full, "lead", Some(&plain), None).is_err());
    assert!(verdict_in(Level::Full, "lead", Some(&plain), Some("default")).is_err());
    assert!(verdict_in(Level::Full, "lead", Some(&plain), Some("bypassPermissions")).is_ok());
    assert!(verdict_in(Level::Edits, "lead", Some(&plain), Some("acceptEdits")).is_ok());
    assert!(verdict_in(Level::Full, "lead", Some(&plain), Some("acceptEdits")).is_err());
    // A Manager of a card that says nothing is never refused, in no mode and in a mode that says nothing; its read-only mode is the one it knows.
    let dsh = words("dsh");
    for mode in [None, Some("agent"), Some("something")] {
        assert!(verdict_in(Level::Full, "lead", Some(&dsh), mode).is_ok(), "{mode:?}");
    }
    assert!(verdict_in(Level::Full, "lead", Some(&dsh), Some("plan")).is_err());
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok is a card with words now, and a plain Grok is Safe whatever mode is said (it names none), so a Full helper under it is refused.
    assert!(verdict_in(Level::Full, "lead", Some(&words("grok")), Some("plan")).is_err());
    // A helper whose own level is not known asks for nothing that is known: never refused.
    assert!(verdict_in(Level::Unknown, "lead", Some(&plain), Some("plan")).is_ok());
}

#[test]
fn a_hostile_mode_is_only_compared_and_never_read() {
    let argv = words("claude --dangerously-skip-permissions");
    let long = "plan".repeat(100_000);
    for mode in [long.as_str(), "plan\u{0}", "\u{1b}]7700;x\u{7}", "plan; claude --dangerously-skip-permissions", "bypassPermissions\u{200b}"] {
        let reading = reading_of(&argv, Some(mode)).expect("the words name an agent");
        assert_eq!((reading.level, reading.by_mode), (Level::Full, None), "{:?}", mode.chars().take(24).collect::<String>());
    }
}
