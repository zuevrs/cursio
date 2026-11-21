//! The flag that starts an agent in a worktree of its own, named in the cards that have it (Claude Code `-w, --worktree [name]`, Codex `--worktree`, Cursor
//! Agent `-w, --worktree [name]`, and since 2026-11-21 Gemini CLI `-w, --worktree`) and in no other card: a start that has it is read as it is read without it, since the session is moved to another checkout
//! and asks for no more than its other words say, so the word is NAMED and raises nothing. Each card's line is the line of the agent's own `--help` (read
//! on 2026-10-28, and Gemini CLI's on 2026-11-21), as a literal, and the test reads the flags out of that line, so a card that names a flag its help does not, or leaves out one it does,
//! is seen. Pure, like the files beside it: no pane, no process, no agent started.

use super::power::*;
use super::*;

/// The lines of each `--help` that name the flag, as the help prints them, with the lines that go on under them.
const CLAUDE_HELP: &str = "  -w, --worktree [name]                 Create a new git worktree for this\n                                        session (optionally specify a name)";
const CODEX_HELP: &str = "      --worktree\n          Run the session in a new managed Git worktree";
const CURSOR_HELP: &str = "  -w, --worktree [name]        Start in an isolated git worktree at\n                               ~/.cursor/worktrees/<reponame>/<name>. If\n                               omitted, a name is generated.";
/// Gemini CLI 0.68.0, read on 2026-11-21: the option as its `--help` printed it, on one line.
const GEMINI_HELP: &str = "  -w, --worktree                  Start Gemini in a new git worktree. If no name is provided, one is generated automatically.  [string]";
/// What omp's help says of the word: a command that works on worktrees, not an option of a start.
const OMP_HELP: &str = "  worktree       Add, list, or clear git worktrees (clone-first when enabled)";

/// The options that a help line gives for the one option it begins with: `-w, --worktree [name]` is `-w` and `--worktree`.
fn flags_of(help: &str) -> Vec<String> {
    help.lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .take_while(|word| word.starts_with('-'))
        .map(|word| word.trim_end_matches(',').to_string())
        .collect()
}

fn rows(card: &VendorSpec) -> Vec<&'static PowerWord> {
    card.power.words.iter().filter(|word| word.flags.iter().any(|flag| flag.contains("worktree") || *flag == "-w")).collect()
}

fn asks(line: &str) -> Level {
    asked_by(line)
}

#[test]
fn the_cards_that_have_the_flag_name_exactly_the_options_their_help_line_gives() {
    // Mended to the new fact: Gemini CLI's help was read on 2026-11-21, so the day is each card's own.
    for (vendor, help, day) in [
        (VendorId::Claude, CLAUDE_HELP, "2026-10-28"),
        (VendorId::Codex, CODEX_HELP, "2026-10-28"),
        (VendorId::Cursor, CURSOR_HELP, "2026-10-28"),
        (VendorId::Gemini, GEMINI_HELP, "2026-11-21"),
    ] {
        let named = rows(vendor.spec());
        assert_eq!(named.len(), 1, "{vendor:?}: one row for the flag");
        let mut flags: Vec<String> = named[0].flags.iter().map(|flag| flag.to_string()).collect();
        let mut wanted = flags_of(help);
        flags.sort();
        wanted.sort();
        assert_eq!(flags, wanted, "{vendor:?}: the spellings of the help line");
        assert_eq!(named[0].value, None, "{vendor:?}: the name after it is the flag's own and says nothing of power");
        assert_eq!(named[0].level, Level::Safe, "{vendor:?}");
        assert!(named[0].why.starts_with("not raised:") && named[0].why.contains("--help") && named[0].why.contains(day), "{vendor:?}: {}", named[0].why);
    }
}

#[test]
fn no_other_card_names_a_worktree_word_and_omps_is_a_command_and_no_option_of_a_start() {
    for vendor in VendorId::ALL {
        // Mended to the new fact: Gemini CLI's real help has `-w, --worktree`, so its card names it too.
        if !matches!(vendor, VendorId::Claude | VendorId::Codex | VendorId::Cursor | VendorId::Gemini) {
            assert!(rows(vendor.spec()).is_empty(), "{vendor:?}");
        }
    }
    // omp's help names `worktree` among its COMMANDS (`omp worktree add|list|clear`): it starts no session in one, and a row for the bare word would
    // match a prompt of that one word.
    assert!(flags_of(OMP_HELP).is_empty());
    assert_eq!(asks("omp worktree list"), asks("omp"));
}

#[test]
fn a_start_with_the_flag_asks_for_what_it_asks_for_without_it_and_a_word_beside_it_still_raises() {
    for (plain, with) in [
        ("claude", "claude -w"),
        ("claude", "claude --worktree feature-x"),
        ("claude", "claude -w feature-x 'fix the build'"),
        ("codex", "codex --worktree"),
        ("codex", "codex --worktree 'fix the build'"),
        ("cursor-agent", "cursor-agent -w"),
        ("cursor-agent", "cursor-agent --worktree=feature-x"),
        ("cursor-agent", "cursor-agent -w feature-x"),
        ("gemini", "gemini -w"),
        ("gemini", "gemini --worktree feature-x"),
        ("gemini", "gemini -w feature-x 'fix the build'"),
        ("sh -c 'cd src && claude -w'", "sh -c 'cd src && claude -w x'"),
    ] {
        assert_eq!(asks(with), asks(plain), "{with}");
    }
    assert_eq!(asks("claude -w --permission-mode plan"), Level::Safe);
    assert_eq!(asks("claude --worktree x --permission-mode bypassPermissions"), Level::Full);
    assert_eq!(asks("codex --worktree -s danger-full-access"), Level::Full);
    assert_eq!(asks("codex --worktree --add-dir ../x"), Level::Safe);
    assert_eq!(asks("cursor-agent -w --force"), Level::Full);
    assert_eq!(asks("gemini -w --approval-mode plan"), Level::Safe);
    assert_eq!(asks("gemini --worktree x --yolo"), Level::Full);
    // As a Manager is read: what it was started with is what it is, flag or no flag.
    let argv = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    assert_eq!(level_of(&argv(&["codex", "--worktree"])), Some(Level::Safe));
    assert_eq!(level_of(&argv(&["cursor-agent", "-w", "x"])), Some(Level::Safe));
    assert_eq!(level_of(&argv(&["claude", "-w", "x"])), level_of(&argv(&["claude"])));
}

#[test]
fn a_word_of_one_agent_is_no_word_of_another() {
    // `-w` is the worktree flag of Claude Code, Cursor Agent and (since 2026-11-21) Gemini CLI, and nobody else's: the line of any other agent that carries it asks for what that agent's words say.
    for line in ["codex -w", "omp -w", "pi -w", "opencode -w", "dsh -w"] {
        let plain = line.trim_end_matches(" -w");
        assert_eq!(asks(line), asks(plain), "{line}");
    }
    // A word that only looks like the flag is no flag of any card.
    for line in ["claude --worktrees", "claude -work", "codex --worktree-base main", "cursor-agent --worktree-base main"] {
        assert_eq!(asks(line), asks(line.split_whitespace().next().unwrap()), "{line}");
    }
}
