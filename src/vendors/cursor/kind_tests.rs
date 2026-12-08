//! The two kinds of the program that `cursor-agent` can be (`kind`): the reader of its version line, the words that each kind has and what is built from them, the table of power with the
//! words of both, and the one reading of the line that the two cards share. Logic only: no program is started and no file of Cursio's own is read (`forced` says what a test's computer has).

use super::*;
use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use crate::vendors::power::{Level, asked_by, verdict};

/// What `cursor-agent --version` printed on 2026-12-04 after the updater of Grok Build ran: the unified program.
const UNIFIED_LINE: &str = "grok 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]";

/// What it printed before: Cursor's own program, a build named by its day and the start of its commit.
const LEGACY_LINE: &str = "2026.12.02-5c6ebdc";

/// What the program of the Grok card printed before the two were one (Grok 1.0.89, `acp/tests/grok_real_wire.rs`).
const OLD_GROK_LINE: &str = "grok 1.0.89 (28be5bb1bf65) [stable]";

const SESSION: &str = "ses_kind_1";

const KINDS: [ProgramKind; 3] = [ProgramKind::Legacy, ProgramKind::Unified, ProgramKind::Unknown];

fn mode(current: &str) -> Vec<Setting> {
    let choices = ["agent", "plan", "ask"].iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
    vec![Setting { id: "mode".into(), name: "mode".into(), category: "mode".into(), current: current.into(), choices, note: String::new() }]
}

/// The screen of Cursor Agent that a Thread in `current` mode opens, as the window builds it.
fn screen(current: &str) -> String {
    Product::Cursor.terminal_with(Some(SESSION), &mode(current)).expect("a screen")
}

#[test]
fn the_two_lines_that_were_seen_are_told_apart() {
    assert_eq!(ProgramKind::of_line(LEGACY_LINE), ProgramKind::Legacy);
    assert_eq!(ProgramKind::of_line(UNIFIED_LINE), ProgramKind::Unified);
    // What the program printed is a line, with the end of it that a pipe leaves.
    assert_eq!(ProgramKind::of_line(&format!("{UNIFIED_LINE}\n")), ProgramKind::Unified);
    assert_eq!(ProgramKind::of_line(&format!("  {LEGACY_LINE}\r\n")), ProgramKind::Legacy);
}

#[test]
fn a_line_that_is_neither_is_unknown_and_is_never_taken_for_the_unified_program() {
    for line in [
        "",
        "   \r\n",
        // A mark with no program in front of it is not the unified program, and neither is a program that says it is something else.
        "[unified]",
        "cursor 2.0.9 (a43f92cc35ed, public 1.0.100) [unified]",
        "agent 2.0.9 [unified]",
        "grok[unified]",
        // The Grok of before, which the Grok card was written for, is not the unified one.
        OLD_GROK_LINE,
        "grok 2.0.9 (a43f92cc35ed, public 1.0.100)",
        "grok 2.0.9 [unified] extra",
        "GROK 2.0.9 [UNIFIED]",
        // A day with no commit, a commit with no day, a word of Cursor's own that has more in it.
        "2026.12.02",
        "5c6ebdc",
        "2026.12.02-5c6ebdc (a build)",
        "unknown option '--version'",
        "\u{0}",
        "\u{1b}[31mgrok 2.0.9 [unified]\u{1b}[0m",
    ] {
        assert_eq!(ProgramKind::of_line(line), ProgramKind::Unknown, "{line:?}");
    }
    // A line that is long and made of the marks only is a line, and is no more the unified program's than a short one.
    assert_eq!(ProgramKind::of_line(&"[unified]".repeat(5000)), ProgramKind::Unknown);
    assert_eq!(ProgramKind::of_line(&"x".repeat(100_000)), ProgramKind::Unknown);
}

#[test]
fn what_is_not_known_is_read_as_cursors_own_so_that_nothing_that_works_breaks() {
    assert_eq!(ProgramKind::Unknown.words(), ProgramKind::Legacy.words());
    assert_eq!(ProgramKind::Legacy.words(), &LEGACY);
    assert_eq!(ProgramKind::Unified.words(), &UNIFIED);
    assert!(ProgramKind::Unified.is_unified());
    assert!(!ProgramKind::Legacy.is_unified() && !ProgramKind::Unknown.is_unified());
    // A test's computer has no program of its own: what is asked with nothing forced is the unknown one.
    assert_eq!(here(), ProgramKind::Unknown);
    {
        let _unified = forced(ProgramKind::Unified);
        assert_eq!(here(), ProgramKind::Unified);
    }
    assert_eq!(here(), ProgramKind::Unknown, "what a test forced is gone with its guard");
}

#[test]
fn both_cards_read_one_version_from_the_one_line_that_the_program_prints() {
    // The two cards name the one program by two names and both stay; on an updated computer each runs it for its `--version` and reads what it says.
    let said = crate::update_check::agents::installed_in(UNIFIED_LINE);
    assert_eq!(said.as_deref(), Some("2.0.9"), "the version of the program, not its public line or its commit");
    assert!(SPEC.version_args.is_some() && crate::vendors::grok::SPEC.version_args.is_some());
    // The kind is read from the same line wherever the card that asked is.
    for card in [&SPEC, &crate::vendors::grok::SPEC] {
        assert_eq!(ProgramKind::of_line(UNIFIED_LINE), ProgramKind::Unified, "{}", card.key);
    }
    // The program of a person who has not been updated says what Cursor's own always said, and Grok's own word for its version is not that line either.
    assert_eq!(ProgramKind::of_line(LEGACY_LINE), ProgramKind::Legacy);
    assert_eq!(ProgramKind::of_line(OLD_GROK_LINE), ProgramKind::Unknown);
}

#[test]
fn the_unified_program_has_no_flag_that_it_does_not_have_and_no_mode_that_is_not_its_own() {
    // Cursor's own: `--mode` with its two words.
    assert_eq!(LEGACY.mode.flag, "--mode");
    assert_eq!(LEGACY.mode.words, [("plan", "plan"), ("ask", "ask")]);
    // The unified program (`--help` 2.0.9): `--permission-mode`, of whose values only `plan` is a mode of a Thread that goes on a line; `ask` is not a value of it.
    assert_eq!(UNIFIED.mode, ModeFlag { flag: "--permission-mode", words: &[("plan", "plan")], any_word: false });
    // No word of the unified kind raises what the program does without asking (a mode that does is never put on the line of a screen).
    for (_, word) in UNIFIED.mode.words {
        assert_eq!(asked_by(&format!("cursor-agent --permission-mode {word}")), Level::Safe, "{word}");
    }
    // The static card says Cursor's own (a card is a fact that does not depend on the computer), and `here` says the other one.
    assert_eq!(SPEC.session_picks.mode, Some(LEGACY.mode));
    assert_eq!(SPEC.model_list, LEGACY.model_list);
}

#[test]
fn the_screen_of_a_thread_in_plan_mode_is_started_with_the_flag_that_the_program_has() {
    // Cursor's own program, and a computer where the program was not read yet.
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert_eq!(screen("plan"), format!("cursor-agent --mode plan --resume {SESSION}"), "{kind:?}");
        assert_eq!(screen("ask"), format!("cursor-agent --mode ask --resume {SESSION}"), "{kind:?}");
        assert_eq!(screen("agent"), format!("cursor-agent --resume {SESSION}"), "{kind:?}: the program's own mode is no flag");
    }
    // The unified program has no `--mode`: a line with it would be refused by the program, so the line is made with its own flag, and `ask`, which it has no word for, is no flag at all.
    let _is = forced(ProgramKind::Unified);
    assert_eq!(screen("plan"), format!("cursor-agent --permission-mode plan --resume {SESSION}"));
    assert_eq!(screen("ask"), format!("cursor-agent --resume {SESSION}"));
    assert_eq!(screen("agent"), format!("cursor-agent --resume {SESSION}"));
    // Nothing a Thread was in that the program does not take is built into a line, whatever the id is spelled like.
    for risky in ["bypassPermissions", "dontAsk", "acceptEdits", "auto", "--mode", "plan; ls"] {
        assert_eq!(screen(risky), format!("cursor-agent --resume {SESSION}"), "{risky}");
    }
}

#[test]
fn no_start_line_has_a_flag_of_the_other_kind() {
    for kind in KINDS {
        let _is = forced(kind);
        for current in ["agent", "plan", "ask", "default", "acceptEdits", "bypassPermissions", ""] {
            let line = screen(current);
            let unified = kind.is_unified();
            assert_eq!(line.contains("--permission-mode"), unified && current == "plan", "{kind:?} {current:?}: {line}");
            assert_eq!(line.contains("--mode"), !unified && matches!(current, "plan" | "ask"), "{kind:?} {current:?}: {line}");
        }
    }
}

#[test]
fn another_agent_and_a_changed_card_are_not_asked_of_the_kind() {
    let _is = forced(ProgramKind::Unified);
    // Every other card says its own flag whatever program Cursor Agent is.
    for vendor in VendorId::ALL {
        if vendor == VendorId::Cursor {
            continue;
        }
        let card = vendor.spec();
        assert_eq!(card.mode_words_here(&mode("plan")), card.session_picks.mode_words(&mode("plan")), "{}", card.key);
        assert_eq!(card.model_list_here(), card.model_list, "{}", card.key);
        assert_eq!(card.signs_in_at_terminal("grok.com"), card.sign_in_route.at_terminal("grok.com"), "{}", card.key);
    }
    // A card of Cursor Agent's that says another flag than Cursor's own (a copy that a test changed) is left as it says.
    let mut card = *VendorId::Cursor.spec();
    card.session_picks.mode = Some(ModeFlag { flag: "--stand-in", words: &[("plan", "p")], any_word: false });
    assert_eq!(card.mode_words_here(&mode("plan")), ["--stand-in", "p"]);
    card.model_list = ModelList::OneShot;
    assert_eq!(card.model_list_here(), ModelList::OneShot);
}

#[test]
fn the_models_of_the_unified_program_are_not_asked_of_a_command_it_does_not_have() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert_eq!(SPEC.model_list_here(), ModelList::Command { argv: &["--list-models"], parse: Parse::IdDashName }, "{kind:?}");
        assert_eq!(SPEC.menu_notes().list_command, None, "{kind:?}: a tab that lists the models has no command to name");
    }
    let _is = forced(ProgramKind::Unified);
    assert!(matches!(SPEC.model_list_here(), ModelList::None { .. }));
    // The command that its own help names is told to the person where no list is read, and never run.
    assert_eq!(SPEC.menu_notes().list_command, Some("cursor-agent models"));
}

#[cfg(feature = "gui")]
#[test]
fn where_the_list_cannot_be_read_the_models_are_those_that_a_thread_says() {
    use crate::models_probe::{Plan, plan};
    let start: Vec<String> = ["cursor-agent", "acp"].iter().map(|word| word.to_string()).collect();
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        assert!(matches!(plan(&SPEC, &start), Plan::Command { program: "cursor-agent", argv: ["--list-models"], .. }), "{kind:?}");
    }
    let _is = forced(ProgramKind::Unified);
    // No program is run and no session is made for a list: the plan says nothing and why, and the first menu's tab shows what a Thread of the agent said of its models, as it does for an agent
    // that has no command for them.
    match plan(&SPEC, &start) {
        Plan::Nothing { why } => assert!(why.contains("`models`") && why.contains("session/new"), "{why}"),
        other => panic!("a program that is not asked: {other:?}"),
    }
    // The models that a Thread's `session/new` said are what the tab lists, as kept for the agent.
    let said = vec![("auto".to_string(), "Auto".to_string()), ("grok-4".to_string(), "Grok 4".to_string())];
    crate::small_jobs::seen("cursor-kind-test", said.clone());
    assert_eq!(crate::small_jobs::listed("cursor-kind-test"), said);
    crate::small_jobs::forget("cursor-kind-test");
}

// ---- the sign-in -------------------------------------------------------------------------------------

#[test]
fn the_ways_of_the_unified_program_that_end_in_a_code_are_run_at_the_terminal_and_the_others_stay_the_agents() {
    // The page of the unified program ends in a code that a Thread has no place for: its row runs the card's own line at the terminal. Its key has no page.
    assert!(SPEC.signs_in_at_terminal("grok.com"));
    assert!(!SPEC.signs_in_at_terminal("xai.api_key"));
    // Cursor's own way is the agent's, as it always was, and so is a way that nobody named.
    assert!(!SPEC.signs_in_at_terminal("cursor_login"));
    assert!(!SPEC.signs_in_at_terminal(""));
    assert!(!SPEC.signs_in_at_terminal("GROK.COM"), "the id is the agent's word, said exactly");
    // The card's route itself is not changed by this: where it says nothing is at the terminal, the screens that count the agents that sign in there stay as they were.
    assert!(!SPEC.sign_in_route.any_at_terminal());
}

#[test]
fn the_card_says_the_program_it_signs_in_by_in_one_place() {
    assert_eq!(SPEC.sign_in, "cursor-agent login");
    assert_eq!(SPEC.tui_binary, "cursor-agent");
}

// ---- the power ---------------------------------------------------------------------------------------

#[test]
fn the_table_reads_the_words_of_both_kinds_whichever_one_is_on_the_computer() {
    for (line, level) in [
        // Cursor's own, as they were.
        ("cursor-agent --force", Level::Full),
        ("cursor-agent -f", Level::Full),
        ("cursor-agent --yolo", Level::Full),
        ("cursor-agent --approve-mcps", Level::Edits),
        ("cursor-agent --auto-review", Level::Edits),
        ("cursor-agent --mode plan", Level::Safe),
        ("cursor-agent --plan", Level::Safe),
        ("cursor-agent --sandbox disabled", Level::Full),
        ("cursor-agent -p hello", Level::Safe),
        // The unified program's: each word that lifts what it asks before it acts, at the level that its help says it does.
        ("cursor-agent --always-approve", Level::Full),
        // The Claude Code name that its page of flags says it accepts for the same thing (read on 2026-12-08): alone, and beside words that raise nothing.
        ("cursor-agent --dangerously-skip-permissions", Level::Full),
        ("cursor-agent --resume abc --dangerously-skip-permissions --model auto", Level::Full),
        ("cursor-agent --permission-mode bypassPermissions", Level::Full),
        ("cursor-agent --permission-mode=bypassPermissions", Level::Full),
        ("cursor-agent --permission-mode acceptEdits", Level::Edits),
        ("cursor-agent --permission-mode auto", Level::Edits),
        ("cursor-agent --permission-mode plan", Level::Safe),
        ("cursor-agent --permission-mode default", Level::Safe),
        ("cursor-agent --no-plan", Level::Full),
        ("cursor-agent --allow Bash(git)", Level::Safe),
        ("cursor-agent --deny Bash(rm)", Level::Safe),
        ("cursor-agent --single hello --output-format json", Level::Safe),
        ("cursor-agent --resume abc --model auto --add-dir /tmp -w feature --sandbox workspace", Level::Safe),
        // The highest word wins, and a word of the one kind beside a word of the other raises as it would alone.
        ("cursor-agent --permission-mode plan --always-approve", Level::Full),
        ("cursor-agent --mode plan --permission-mode acceptEdits", Level::Edits),
    ] {
        for kind in KINDS {
            let _is = forced(kind);
            assert_eq!(asked_by(line), level, "{kind:?}: {line}");
        }
    }
}

#[test]
fn a_word_that_the_table_does_not_know_asks_for_nothing_and_a_word_that_is_not_understood_is_held_at_full() {
    // What the table does today with a word it does not name: it is not read, so the start is at the floor of the card (`Safe`), and nothing is refused for what is not understood.
    assert_eq!(asked_by("cursor-agent --some-flag-that-is-not-in-any-help"), Level::Safe);
    assert_eq!(asked_by("cursor-agent --permission-mode somethingNew"), Level::Safe, "an id of a mode that the help does not list is not read");
    assert_eq!(asked_by("cursor-agent --dangerously-skip-permission"), Level::Safe, "a name is read whole: one letter short of the alias is no flag that the program has");
    // The words whose help names them and does not say what they lift are held at the safe reading, which is full power, so a helper is never started with one that its Manager does not have.
    assert_eq!(asked_by("cursor-agent --permission-mode dontAsk"), Level::Full);
    assert_eq!(asked_by("cursor-agent --no-plan"), Level::Full);
}

#[test]
fn a_helper_never_starts_with_more_power_than_its_manager_on_the_unified_words_too() {
    const MANAGER: &str = "the Manager (pane 7)";
    let refused = |asked: &str, manager: &[&str]| {
        let argv: Vec<String> = manager.iter().map(|word| word.to_string()).collect();
        verdict(asked_by(asked), MANAGER, Some(&argv))
    };
    let refusal = |what: &str| format!("refused: a worker does not get more power than its Manager: it asked {what} and {MANAGER} has less; ask the user to start it");
    let safe: &[&str] = &["cursor-agent", "--permission-mode", "plan"];
    let plain: &[&str] = &["cursor-agent"];
    let edits: &[&str] = &["cursor-agent", "--permission-mode", "acceptEdits"];
    let full: &[&str] = &["cursor-agent", "--always-approve"];
    for kind in KINDS {
        let _is = forced(kind);
        for manager in [safe, plain] {
            for (helper, what) in [
                ("cursor-agent --always-approve", "for full access"),
                ("cursor-agent --dangerously-skip-permissions", "for full access"),
                ("cursor-agent --permission-mode bypassPermissions", "for full access"),
                ("cursor-agent --permission-mode dontAsk", "for full access"),
                ("cursor-agent --no-plan", "for full access"),
                ("cursor-agent --permission-mode acceptEdits", "to change files without asking"),
                ("cursor-agent --permission-mode auto", "to change files without asking"),
            ] {
                assert_eq!(refused(helper, manager), Err(refusal(what)), "{kind:?}: {helper} under {manager:?}");
            }
            // What asks for nothing is not refused to a Manager that has nothing.
            for helper in ["cursor-agent --permission-mode plan", "cursor-agent --permission-mode default", "cursor-agent --allow Bash(git)", "cursor-agent --single hi"] {
                assert_eq!(refused(helper, manager), Ok(()), "{kind:?}: {helper} under {manager:?}");
            }
        }
        // A Manager that may change files is not refused the same, and is refused full access.
        assert_eq!(refused("cursor-agent --permission-mode acceptEdits", edits), Ok(()), "{kind:?}");
        assert_eq!(refused("cursor-agent --always-approve", edits), Err(refusal("for full access")), "{kind:?}");
        // A Manager with full access may give any of it.
        for helper in [
            "cursor-agent --always-approve",
            "cursor-agent --dangerously-skip-permissions",
            "cursor-agent --permission-mode bypassPermissions",
            "cursor-agent --permission-mode dontAsk",
            "cursor-agent --no-plan",
        ] {
            assert_eq!(refused(helper, full), Ok(()), "{kind:?}: {helper}");
        }
        // The words of Cursor's own program are held the same way as before.
        assert_eq!(refused("cursor-agent --force", safe), Err(refusal("for full access")), "{kind:?}");
    }
}

#[test]
fn a_mode_of_the_unified_program_that_no_row_holds_leaves_the_power_of_its_manager_to_the_words_of_its_start() {
    // The ids that a Thread of the unified program lists its modes under were not read, so the card has no row for them: a Manager in such a mode is read by the words that it was started with,
    // which is never more than they say. A plain start is at the floor, so a helper that asks for more is refused; one started with the word for full power may give it.
    let said = |asked: Level, manager: &[&str], mode: &str| {
        let argv: Vec<String> = manager.iter().map(|word| word.to_string()).collect();
        crate::vendors::power::verdict_in(asked, "the Manager", Some(&argv), Some(mode))
    };
    for mode in ["bypassPermissions", "acceptEdits", "dontAsk", "auto"] {
        assert!(said(Level::Full, &["cursor-agent"], mode).is_err(), "{mode}");
        assert!(said(Level::Edits, &["cursor-agent"], mode).is_err(), "{mode}");
        assert_eq!(said(Level::Full, &["cursor-agent", "--always-approve"], mode), Ok(()), "{mode}");
    }
    // A mode that the card does hold still decides, as it did: `plan` is read only.
    assert!(said(Level::Edits, &["cursor-agent", "--always-approve"], "plan").is_err());
}

// ---- the kept line ------------------------------------------------------------------------------------

#[test]
fn the_line_that_the_program_said_is_kept_for_the_file_it_said_it_for_and_looked_at_without_a_start() {
    let dir = std::env::temp_dir().join(format!("cursio-kind-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let kept = dir.join("kept.json");
    let program = dir.join("cursor-agent");
    std::fs::write(&program, "stand-in program file").expect("a file");
    let started = std::cell::Cell::new(0);
    let says = |line: &'static str| {
        let started = &started;
        move || {
            started.set(started.get() + 1);
            Some(line.to_string())
        }
    };
    // Nothing is kept for a file that was never asked: looked at, it says none and starts nothing.
    assert_eq!(kept_with(&kept, &program, || None), None);
    assert_eq!(started.get(), 0);
    // Asked, it is started once and what it said is the kind.
    assert_eq!(kept_with(&kept, &program, says(UNIFIED_LINE)), Some(ProgramKind::Unified));
    assert_eq!(started.get(), 1);
    // Looked at again, the kept line is read and nothing is started, though the program would say another thing.
    assert_eq!(kept_with(&kept, &program, says(LEGACY_LINE)), Some(ProgramKind::Unified));
    assert_eq!(kept_with(&kept, &program, || None), Some(ProgramKind::Unified));
    assert_eq!(started.get(), 1, "a program that is the file it was is not started again");
    // The file changed (the program was updated): the line that was kept is not trusted for it.
    std::fs::write(&program, "an updated program file that has another size").expect("a file");
    assert_eq!(kept_with(&kept, &program, || None), None);
    assert_eq!(kept_with(&kept, &program, says(LEGACY_LINE)), Some(ProgramKind::Legacy));
    assert_eq!(started.get(), 2);
    // A program that said nothing leaves nothing behind, and one that said what is no kind is `Unknown`, which is read as Cursor's own.
    assert_eq!(kept_with(&dir.join("kept_other.json"), &program, || None), None);
    assert_eq!(kept_with(&dir.join("kept_odd.json"), &program, || Some("what is this".to_string())), Some(ProgramKind::Unknown));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- the update ----------------------------------------------------------------------------------------

/// The script that the card's feed reads names Cursor's own program by its day, `2026.12.04-3564be9`; the unified program says `2.0.9` under the same name. They are the versions of two programs and
/// have no order, but the numbers of a core put 2 before 2026, so a computer with the unified program was shown a newer Cursor Agent for ever. Nothing here starts a program or asks a page.
#[test]
fn the_unified_programs_version_is_not_behind_the_day_that_cursors_own_script_names() {
    use crate::update_check::agents::{Look, installed_in, learn, newer};
    const NEWEST: &str = "2026.12.04-3564be9";
    let unified = installed_in(UNIFIED_LINE).expect("the unified line says a version");
    let legacy = installed_in(LEGACY_LINE).expect("the legacy line says a version");
    assert_eq!((unified.as_str(), legacy.as_str()), ("2.0.9", LEGACY_LINE));
    let rows = |installed: &str| {
        let told = Look::Told { installed: installed.to_string(), newest: NEWEST.to_string() };
        newer(&learn(crate::update_check::Record::default(), &[(VendorId::Cursor, told)], 1_800_000_000))
    };
    // Cursor's own program, as it was: two days behind is a row, and the newest build itself has none.
    assert_eq!(rows(legacy.as_str()).len(), 1);
    assert!(rows(NEWEST).is_empty());
    // The unified program has no row against that day, whatever its version is.
    for version in [unified.as_str(), "2.0.13", "3000.16.16"] {
        assert!(rows(version).is_empty(), "{version}");
    }
}
