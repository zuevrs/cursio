//! A start line is read as it is run (b4538). `cursio acp` takes its options by their arity (a flag that takes a value takes whatever word follows it, a `--` too) and the first word
//! that is no option begins the agent; the reading of a helper's start line cut the words after `cursio acp` at the first word that EQUALS `--`, so `cursio acp devin --permission-mode yolo`
//! read as a line that names no agent (`Unknown`, which no cap refuses and no Worktree is made for) and `cursio acp --name -- --approve all -- claude` read the `--approve all` that
//! `cursio acp` obeys as the agent's own. Both now take their cut from one walker (`acp::walk_options`). Pure: no pane, no process.

use super::VendorId;
use super::power::*;
use crate::acp::{Approve, parse_args, walk_options};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// What `cursio acp` does with the words after it: the agent that it runs, and what it is told to approve without asking.
fn runs(after_acp: &str) -> (String, Approve) {
    let options = parse_args(&words(after_acp), false, false, 80).unwrap_or_else(|error| panic!("`cursio acp {after_acp}` is refused: {error}"));
    (options.command.join(" "), options.approve)
}

#[test]
fn a_start_with_no_dashes_is_read_as_the_start_that_has_them() {
    // The first word that is no option begins the agent, and `cursio acp` runs it so: the bare form is a start of Devin with its own `--permission-mode yolo`.
    assert_eq!(runs("devin --permission-mode yolo"), ("devin --permission-mode yolo".to_string(), Approve::Ask));
    let bare = "cursio acp devin --permission-mode yolo";
    let dashed = "cursio acp -- devin --permission-mode yolo";
    assert_eq!(asked_by(dashed), Level::Full, "the line with its dashes is read as `yolo` is");
    assert_eq!(asked_by(bare), asked_by(dashed), "{bare}");
    assert_eq!(level_by(bare), level_by(dashed), "{bare}: what a helper of it may do decides its Worktree");
    assert_eq!(level_of(&words(bare)), level_of(&words(dashed)), "{bare}: the level of a Manager that was started so");
    assert_eq!(agent_of(&words(bare)), Some(VendorId::Devin));
    // With options of Cursio's own in front, each with the word it takes.
    for line in [
        "cursio acp --name Dev devin --permission-mode yolo",
        "cursio acp --thoughts --name Dev --cwd /work devin --permission-mode yolo",
        "\"$CURSIO_BIN\" acp --name Dev devin --permission-mode yolo",
    ] {
        assert_eq!(asked_by(line), Level::Full, "{line}");
        assert_eq!(level_by(line), Level::Full, "{line}");
    }
    // What stands after the agent's own program is the agent's, with no dashes as with them: `cursio acp` does not read an `--approve` that follows the agent's name.
    assert_eq!(runs("codex --approve all"), ("codex --approve all".to_string(), Approve::Ask));
    assert_eq!(asked_by("cursio acp codex --approve all"), asked_by("cursio acp -- codex --approve all"));
    assert_eq!(asked_by("cursio acp codex --approve all"), Level::Safe);
}

#[test]
fn a_dashes_that_an_option_takes_for_its_value_does_not_end_the_options() {
    for after_acp in [
        "--name -- --approve all -- claude",
        "--cwd -- --approve all -- claude",
        "--prompt -- --approve all -- claude",
        "--model -- --approve all -- claude",
        "--auth -- --approve all -- claude",
        "--thoughts --name -- --approve all -- claude",
    ] {
        // `--approve all` is Cursio's own, and answers every ask of the agent, whatever the agent is.
        assert_eq!(runs(after_acp), ("claude".to_string(), Approve::All), "{after_acp}: what `cursio acp` runs");
        let line = format!("cursio acp {after_acp}");
        assert_eq!(asked_by(&line), Level::Full, "{line}");
        assert_eq!(level_by(&line), Level::Full, "{line}");
        assert_eq!(level_of(&words(&line)), Some(Level::Full), "{line}: the level of a Manager that was started so");
    }
}

#[test]
fn a_mode_after_such_dashes_is_the_mode_that_the_agent_is_started_in() {
    // Claude's card has a row for `bypassPermissions` (Full) and one for `plan` (Safe), and the mode is read in the card of the agent that follows.
    assert_eq!(asked_by("cursio acp --cwd -- --mode bypassPermissions -- claude"), Level::Full);
    assert_eq!(asked_by("cursio acp --name -- --mode bypassPermissions -- claude"), Level::Full);
    assert_eq!(asked_by("cursio acp --cwd -- --mode plan -- claude"), Level::Safe, "the mode that is run is the mode that is read, a low one too");
    assert_eq!(asked_by("cursio acp --cwd /w --mode plan -- claude"), Level::Safe, "as it read before, with a folder that is no dashes");
    // A side holds a Thread to reading in the same way (`--side mode=plan`).
    assert_eq!(asked_by("cursio acp --name -- --side mode=plan -- claude"), Level::Safe);
    // Devin's card names `bypass`, and the bare form has the same.
    assert_eq!(asked_by("cursio acp --cwd -- --mode bypass -- devin"), Level::Full);
}

#[test]
fn lines_that_were_read_right_are_read_as_they_were() {
    for (line, asked, level) in [
        // Cursio's own words before the dashes, and none of them an agent's program: `Codex` is a name, and `/work/claude` a folder.
        ("cursio acp --name Codex -- codex", Level::Safe, Level::Safe),
        ("cursio acp --name codex -- gemini", Level::Safe, Level::Safe),
        ("cursio acp --cwd /work/claude -- codex", Level::Safe, Level::Safe),
        ("cursio acp --approve ask --name Codex -- codex", Level::Safe, Level::Safe),
        ("cursio acp --approve read -- codex --full-auto", Level::Edits, Level::Edits),
        ("cursio acp --approve all --name Codex -- codex", Level::Full, Level::Full),
        ("cursio acp --approve all --approve ask -- codex", Level::Safe, Level::Safe),
        ("cursio acp --side mode=plan -- claude", Level::Safe, Level::Safe),
        ("\"$CURSIO_BIN\" acp --name 'Review' --mode bypassPermissions -- npx -y @agentclientprotocol/claude-agent-acp", Level::Full, Level::Full),
        // After the dashes the words are the agent's: its own `--approve all` and `--mode` are its own.
        ("cursio acp -- codex --approve all", Level::Safe, Level::Safe),
        ("cursio acp --name Codex -- codex --full-auto", Level::Edits, Level::Edits),
        ("cursio acp --name Claude -- claude --mode bypassPermissions", Level::Edits, Level::Edits),
    ] {
        assert_eq!(asked_by(line), asked, "{line}");
        assert_eq!(level_by(line), level, "{line}");
    }
    // A line that names no agent of a card says nothing that is known, with the dashes or without.
    assert_eq!(asked_by("cursio acp --name Review -- my-agent --acp"), Level::Unknown);
    assert_eq!(asked_by("cursio acp --name Review my-agent --acp"), Level::Unknown);
    assert_eq!(asked_by("cursio acp --name Review"), Level::Unknown);
    assert_eq!(asked_by("cursio acp"), Level::Unknown);
    assert_eq!(asked_by("cursio acp --"), Level::Unknown);
}

#[test]
fn the_reading_of_a_line_is_the_reading_of_what_cursio_acp_runs() {
    // The words after `cursio acp`, each of which `parse_args` takes as a start (none of them is refused by it). What it runs is what the reading reads: the agent's own words by
    // their cards, joined with Full where `cursio acp` was told `--approve all`. A spelling that the one takes and the other does not is a way round the cap.
    for after_acp in [
        "-- claude --dangerously-skip-permissions",
        "claude --dangerously-skip-permissions",
        "--name Review -- claude --dangerously-skip-permissions",
        "--name Review claude --dangerously-skip-permissions",
        "--name -- claude --dangerously-skip-permissions",
        "--name -- -- claude --dangerously-skip-permissions",
        "--name -- --approve all -- claude",
        "--cwd -- --approve all claude",
        "--approve read --approve all claude",
        "--approve all --approve ask -- claude",
        "--approve all --approve ask claude --dangerously-skip-permissions",
        "--thoughts --once --prompt hi --approve all -- codex",
        "--thoughts --prompt -- --approve all codex --full-auto",
        "devin --permission-mode yolo",
        "--name Dev devin --permission-mode accept-edits",
        "--name codex -- gemini --yolo",
        "--name codex gemini --yolo",
        "--cwd /work/claude -- codex --full-auto",
        "--cwd /work/claude codex --full-auto",
        "codex --approve all",
        "-- codex --approve all",
        "--model -- gemini --yolo",
        "--no-color --client-terminal --omp-rpc gemini --yolo",
        "--approve read pi",
        "pi",
    ] {
        let (command, approve) = runs(after_acp);
        let line = format!("cursio acp {after_acp}");
        let mut wanted = asked_by(&command);
        let mut wanted_level = level_by(&command);
        if approve == Approve::All {
            wanted = wanted.join(Level::Full);
            wanted_level = wanted_level.join(Level::Full);
        }
        assert_eq!(asked_by(&line), wanted, "{line} (runs `{command}`, {approve:?})");
        assert_eq!(level_by(&line), wanted_level, "{line} (runs `{command}`, {approve:?})");
    }
}

#[test]
fn the_walker_cuts_the_words_as_cursio_acp_does() {
    let walk = |line: &str| {
        let line = words(line);
        let walked = walk_options(&line);
        (walked.own.iter().map(|(flag, value)| (flag.to_string(), value.map(str::to_string))).collect::<Vec<_>>(), walked.agent_at, walked.dashed)
    };
    let own = |pairs: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> { pairs.iter().map(|(flag, value)| (flag.to_string(), value.map(str::to_string))).collect() };
    // The dashes end the options and are no part of what follows.
    assert_eq!(walk("--name X -- claude --flag"), (own(&[("--name", Some("X"))]), 3, true));
    // No dashes: the first word that is no option, and what follows it, is the agent's.
    assert_eq!(walk("devin --permission-mode yolo"), (own(&[]), 0, false));
    assert_eq!(walk("--thoughts agent --flag"), (own(&[("--thoughts", None)]), 1, false));
    // A flag that takes a value takes whatever follows, the dashes too, and the options go on.
    assert_eq!(walk("--name -- --approve all -- claude"), (own(&[("--name", Some("--")), ("--approve", Some("all"))]), 5, true));
    assert_eq!(walk("--cwd -- claude"), (own(&[("--cwd", Some("--"))]), 2, false));
    // A flag that stands alone takes nothing: the word after it is not its value.
    assert_eq!(walk("--once --list claude"), (own(&[("--once", None), ("--list", None)]), 2, false));
    // Nothing to run: no word follows, a value is missing, or the dashes end the line.
    assert_eq!(walk(""), (own(&[]), 0, false));
    assert_eq!(walk("--"), (own(&[]), 1, true));
    assert_eq!(walk("--once"), (own(&[("--once", None)]), 1, false));
    assert_eq!(walk("--approve"), (own(&[("--approve", None)]), 1, false));
    // A word that no option of Cursio's is, and that begins with a dash, is one word and takes none: `cursio acp` refuses it (`no option`), and nothing runs.
    assert_eq!(walk("--bogus x"), (own(&[("--bogus", None)]), 1, false));
}

#[test]
fn the_walker_takes_a_value_for_exactly_the_options_that_parse_args_asks_one_of() {
    // The flags that `parse_args` asks a word of: without it, it says `wants a value`.
    let with_a_value = ["--cwd", "--approve", "--prompt", "--prompt-file", "--auth", "--name", "--model", "--effort", "--mode", "--resume", "--fork", "--fork-point", "--side", "--tools", "--warm-take", "--add-dir"];
    for flag in with_a_value {
        let alone = parse_args(&[flag.to_string()], false, false, 80).expect_err(flag);
        assert_eq!(alone, format!("{flag} wants a value"), "{flag}");
        let line = words(&format!("{flag} x claude"));
        let walked = walk_options(&line);
        assert_eq!((walked.own.as_slice(), walked.agent_at), (&[(flag, Some("x"))][..], 2), "{flag} takes the word after it");
    }
    // The ones that stand alone are taken by `parse_args` without a word: not one of them is `no option`, or `wants a value`.
    for flag in ["--once", "--list", "--thoughts", "--omp-rpc", "--client-terminal", "--warm", "--no-color", "-h", "--help"] {
        let line = words(&format!("{flag} claude"));
        let walked = walk_options(&line);
        assert_eq!((walked.own.as_slice(), walked.agent_at), (&[(flag, None)][..], 1), "{flag} takes nothing");
        if let Err(error) = parse_args(&words(&format!("{flag} -- claude")), false, false, 80) {
            assert!(!error.contains("no option") && !error.contains("wants a value"), "{flag}: {error}");
        }
    }
    // And one that is none of them is refused, whatever follows.
    assert_eq!(parse_args(&words("--bogus -- claude"), false, false, 80).unwrap_err(), "no option --bogus");
}
