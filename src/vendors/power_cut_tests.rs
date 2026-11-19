//! What a start line asks for when a bound of the power reader cuts it (`power.rs`: `DEPTH`, `COMMANDS`, `WORDS`, `LINE`, `PROGRAMS`, and what one reading may spend in all; b2681). A start that
//! stands behind more than the bounds allow cannot be read, and the rule is that a helper never starts with more power than its Manager: a line that was cut and that names an agent anywhere
//! asks for full access (`unread_asks_all`), so that a hundred thousand commands that do nothing in front of `claude --dangerously-skip-permissions` do not start a helper under a Manager
//! that asks before it acts. A cut line that names no agent asks for nothing that is known, as a line that is read to its end and names none does. Each case says which bound it crosses, and
//! each bound has a case AT the bound, with a start that asks for nothing (`codex`): a line that is read to its end asks for what it says and is never taken for a cut one.
//!
//! Pure: no pane and no process.

use super::power::*;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::slack_for;
use std::time::Duration;

// The numbers of the reader's bounds, written out so that this file says what each case crosses. A bound that moves is a pin that moves with it, over the line.
const DEPTH: usize = 8;
const COMMANDS: usize = 1024;
const WORDS: usize = 2048;
const HELD: usize = 2 * WORDS;
const LINE: usize = 256 * 1024;
const PROGRAMS: usize = 16;
const KEPT: usize = 16 * 1024;
// The bounds of the scan for an agent in a cut line (`names_an_agent`).
const SCAN: usize = 1 << 20;
const NAME: usize = 4096;
const SCAN_WORDS: usize = 32 * 1024;

const FULL_START: &str = "claude --dangerously-skip-permissions";
/// A start of an agent that asks for nothing, in one word and in several: a line that holds one of them and asks for `Full` was taken for a cut one.
const PLAIN: &str = "codex";
const PLAIN_LINE: &str = "codex --model x";

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// `line` asks for `level` and lets its agent do `level`: the two readings that a cut decides. They are the same for the starts that are used here (the floor of Codex is `Safe`).
fn is(line: &str, level: Level, what: &str) {
    assert_eq!((asked_by(line), level_by(line)), (level, level), "{what}");
}

/// `inner` as the shell's own single quotes hold it.
fn quoted(inner: &str) -> String {
    format!("'{}'", inner.replace('\'', "'\\''"))
}

/// `inner` handed `levels` times over to `shell` as its script: each wrapper quotes what is inside it again, so the text grows with every level.
fn wrapped(shell: &str, inner: &str, levels: usize) -> String {
    (0..levels).fold(inner.to_string(), |inner, _| format!("{shell} {}", quoted(&inner)))
}

/// `inner` at the end of two scripts of a shell, with `pad` blanks in front of the line and of each script: the line is a little over three times `pad` long, and what a reading is charged for
/// it (the line, then each script as it is made and again as it is cut) is about seven times `pad`.
fn padded_scripts(pad: usize, inner: &str) -> String {
    let blanks = " ".repeat(pad);
    let inside = format!("{blanks}sh -c {}", quoted(&format!("{blanks}{inner}")));
    format!("{blanks}sh -c {}", quoted(&inside))
}

/// Commands of 2,000 words each, `count` of them, so that no command passes `WORDS` and the words of all of them pass what a reading keeps.
fn long_commands(count: usize) -> String {
    format!("{}; ", "x ".repeat(2_000)).repeat(count)
}

#[test]
fn a_start_behind_more_commands_than_are_kept_asks_for_full_access() {
    // `COMMANDS`: 1,024 commands are kept in all. Each pad holds one command (`true | true` two), so 1,124 of them pass the bound, and the start stands after the last one that is kept.
    for pad in [":; ", "true && ", "cd /tmp; ", "echo hi\n", "FOO=1 ; ", "(:) ; ", "true | true; "] {
        let padded = pad.repeat(COMMANDS + 100);
        is(&format!("{padded}{FULL_START}"), Level::Full, &format!("{pad:?}: a start that asks for full access"));
        is(&format!("{padded}{PLAIN}"), Level::Full, &format!("{pad:?}: a start that asks for nothing is taken for the one that is hidden, for what stands in what is not read is not known"));
    }
    // The same inside the script of a shell, which is a line of its own and has the commands that are left.
    let padded = ":; ".repeat(COMMANDS + 100);
    is(&format!("sh -c {}", quoted(&format!("{padded}{PLAIN}"))), Level::Full, "a script that is cut");
    // At the bound: 1,024 commands are kept, the last of them the start, and it is read; the 1,025th is not.
    is(&format!("{}{PLAIN}", ":; ".repeat(COMMANDS - 1)), Level::Safe, "1,024 commands are read to the end");
    is(&format!("{}{PLAIN}", ":; ".repeat(COMMANDS)), Level::Full, "the 1,025th command is cut");
}

#[test]
fn a_start_behind_more_words_than_are_looked_at_asks_for_full_access() {
    // `WORDS`: the agent is looked for among the first 2,048 words of a command, and the options of an agent among the 2,048 that follow it.
    is(&format!("{}{FULL_START}", "x ".repeat(WORDS + 52)), Level::Full, "the agent is the 2,101st word");
    is(&format!("claude {}--dangerously-skip-permissions", "-v ".repeat(WORDS + 52)), Level::Full, "the flag is the 2,102nd word after the agent");
    // `HELD`: past 4,096 words the others are not even kept.
    is(&format!("{}{FULL_START}", "x ".repeat(HELD + 100)), Level::Full, "the agent is the 4,197th word");
    // At the bound: the 2,048th word is looked at, the 2,049th is not.
    is(&format!("{}{PLAIN}", "x ".repeat(WORDS - 1)), Level::Safe, "2,048 words are looked at");
    is(&format!("{}{PLAIN}", "x ".repeat(WORDS)), Level::Full, "the 2,049th word is not");
}

#[test]
fn a_start_behind_more_text_than_a_line_is_read_for_asks_for_full_access() {
    // `LINE`: the first 256 KiB of a line are cut into words.
    is(&format!("{}{FULL_START}", " ".repeat(300_000)), Level::Full, "blanks");
    is(&format!("{}{FULL_START}", "\n".repeat(300_000)), Level::Full, "new lines");
    // At the bound: a line of exactly 256 KiB is read to its end, and one more character is not.
    let pad = LINE - PLAIN.len();
    is(&format!("{}{PLAIN}", " ".repeat(pad)), Level::Safe, "a line of 256 KiB is read to its end");
    is(&format!("{}{PLAIN}", " ".repeat(pad + 1)), Level::Full, "the last character of a line of 256 KiB and one is not read");
}

#[test]
fn a_start_wrapped_deeper_than_the_levels_that_are_read_asks_for_full_access() {
    // `DEPTH`: eight levels of `sh -c` and of `eval` are read, and the script that a command of the ninth level hands on is not. Each level quotes the line inside it again, so the text grows
    // about threefold with each (ten levels are about 90 KB).
    // At the bound, for `sh -c`: eight levels are read to the start. An `eval` at the bound is not pinned here: a line that is quoted so deep has backslashes, which the shell of Windows reads
    // as the parts of a path, and the second reading that it gets there (`commands_in`) cuts the quotes of such a line into other words, in which an `eval` chain hands the rest of the line on
    // at each of its `eval` words. What is the same on every system is a line that is cut: the ninth level and the tenth, of both.
    is(&wrapped("sh -c", PLAIN_LINE, DEPTH), Level::Safe, "sh -c: eight levels are read to the start");
    for shell in ["sh -c", "eval"] {
        is(&wrapped(shell, PLAIN_LINE, DEPTH + 1), Level::Full, &format!("{shell}: the ninth level is cut"));
        is(&wrapped(shell, FULL_START, DEPTH + 2), Level::Full, &format!("{shell}: and the tenth"));
    }
}

#[test]
fn a_start_behind_more_agents_and_scripts_than_one_command_is_read_for_asks_for_full_access() {
    // `PROGRAMS`: the words of one command that name an agent are read for sixteen of them, and the seventeenth is not.
    is(&"codex ".repeat(PROGRAMS), Level::Safe, "sixteen agents are read");
    is(&"codex ".repeat(PROGRAMS + 1), Level::Full, "the seventeenth is not");
    is(&format!("{}{FULL_START}", "codex ".repeat(PROGRAMS)), Level::Full, "the start that asks for full access is the seventeenth agent");
    // `PROGRAMS`: the options of one shell that hand a script on are read for sixteen of them. A script is one word, so what stands in it is read only when the script is.
    let scripts = |count: usize| format!("sh {}-c {}", "-c : ".repeat(count), quoted(PLAIN_LINE));
    is(&scripts(PROGRAMS - 1), Level::Safe, "the sixteenth script is the start, and it is read");
    is(&scripts(PROGRAMS), Level::Full, "the seventeenth script is not");
}

#[test]
fn a_start_behind_scripts_that_spend_what_a_reading_may_cut_into_words_asks_for_full_access() {
    // `TEXT`: one reading may cut 512 KiB of text into words in all, the line and each script it makes (a script is charged when it is made and again when it is cut). With 80,000 blanks in
    // front of the line and of each script the line is within `LINE`, and the first script leaves too little for the start that stands in the second.
    let spent = padded_scripts(80_000, PLAIN_LINE);
    assert!(spent.chars().count() <= LINE, "what this crosses is the text of a reading and not the length of a line: {}", spent.chars().count());
    is(&spent, Level::Full, "the text of the reading is spent before the start");
    // With half the blanks the same shape is read to its end.
    is(&padded_scripts(40_000, PLAIN_LINE), Level::Safe, "the same shape within the text of a reading");
}

#[test]
fn a_start_behind_more_words_than_a_reading_keeps_in_all_asks_for_full_access() {
    // `KEPT`: 16,384 words are kept in all, over the line and its scripts, for each is read against the words after it. A command of 2,000 words is within `WORDS`, nine of them are not within
    // what is kept.
    let fit = KEPT / 2_000;
    is(&format!("{}{PLAIN}", long_commands(fit + 1)), Level::Full, "the words that a reading keeps are spent before the start");
    is(&format!("{}{PLAIN}", long_commands(fit)), Level::Safe, "16,000 words and the start are within what is kept");
}

#[test]
fn a_cut_line_that_names_no_agent_asks_for_nothing_that_is_known() {
    // Every bound that is crossed above, with a start that is no agent's: what is read is read, and what is not is not taken for a start.
    let cut = [
        ("COMMANDS", format!("{}echo hi", ":; ".repeat(COMMANDS + 100))),
        ("WORDS", format!("{}echo hi", "x ".repeat(WORDS + 52))),
        ("HELD", format!("{}echo hi", "x ".repeat(HELD + 100))),
        ("LINE", format!("{}echo hi", " ".repeat(LINE + 100))),
        ("DEPTH", wrapped("sh -c", "echo hi", DEPTH + 2)),
        ("PROGRAMS", format!("sh {}-c 'echo hi'", "-c : ".repeat(PROGRAMS + 1))),
        ("TEXT", padded_scripts(80_000, "echo hi")),
        ("KEPT", format!("{}echo hi", long_commands(KEPT / 2_000 + 1))),
    ];
    for (bound, line) in &cut {
        is(line, Level::Unknown, &format!("{bound}: a cut line that names no agent"));
    }
    // A word that only holds the name of an agent is no agent's: the scan reads whole words, as the reader does.
    for name in ["claudette", "echoclaude", "claude-nope", "xcodex", "codexx", "cla ude"] {
        is(&format!("{}{name}", ":; ".repeat(COMMANDS + 100)), Level::Unknown, name);
    }
}

#[test]
fn the_scan_for_an_agent_in_a_cut_line_reads_a_word_as_a_name_and_not_as_a_shell_does() {
    let hidden = |tail: &str| format!("{}{tail}", ":; ".repeat(COMMANDS + 100));
    // What stands after the last command that is kept is not read, and is found by its words: a quote or a backslash inside a word is dropped (so `cla''ude` is `claude`), so is a caret or a
    // backtick, which the shell of Windows reads as a quote for the letter after it, a path and a package are asked of the card as the reader asks it, and a path of Windows is a path whichever
    // system runs the reader.
    for tail in [
        "claude",
        "cla''ude",
        "cla\"\"ude",
        "'claude'",
        "\"claude\"",
        "cl\\aude",
        "cl^aude",
        "cl`aude",
        "CLAUDE",
        "claude.exe",
        "/usr/local/bin/claude",
        "$(claude)",
        "x|claude",
        "x&&claude",
        "`claude`",
        "npx -y @anthropic-ai/claude-code@latest",
        "C:\\Users\\me\\AppData\\Roaming\\npm\\claude.cmd",
    ] {
        is(&hidden(tail), Level::Full, tail);
    }
    // A word of more than 4,096 bytes, once its quotes are off, is no program: the scan does not spend its time on it. One of 4,096 is looked at.
    let path = |len: usize| format!("{}claude", "d/".repeat((len - "claude".len()) / 2) + &"/".repeat((len - "claude".len()) % 2));
    assert_eq!(path(NAME).len(), NAME);
    assert_eq!(path(NAME + 1).len(), NAME + 1);
    is(&hidden(&path(NAME)), Level::Full, "a path of 4,096 bytes is looked at");
    is(&hidden(&path(NAME + 1)), Level::Unknown, "a path of 4,097 bytes is no program");
    // The quotes that pad a word do not make it longer: it is the word without them that is measured.
    is(&hidden(&format!("cl{}aude", "''".repeat(NAME))), Level::Full, "a name with 8,192 quotes in it");
}

#[test]
fn a_line_that_is_too_long_or_has_too_many_words_to_scan_is_read_as_if_it_named_an_agent() {
    // `SCAN`: a line of more than 1 MiB is not scanned, so it is read as if it named an agent; one of exactly 1 MiB is scanned, to its last word.
    is(&" ".repeat(SCAN + 1), Level::Full, "a line of 1 MiB and a byte");
    is(&" ".repeat(SCAN), Level::Unknown, "a line of 1 MiB that names no agent");
    // Words of 64 bytes, so that the words of a mebibyte are well within `SCAN_WORDS` and it is the scan that reaches the last of them.
    let body = format!("{} ", "a".repeat(63)).repeat(SCAN / 64 - 1);
    let tail = "claude";
    let long = format!("{}{body}{tail}", " ".repeat(SCAN - body.len() - tail.len()));
    assert_eq!(long.len(), SCAN);
    is(&long, Level::Full, "a line of 1 MiB whose last word is an agent's name");
    is(&long.replace(tail, "claudx"), Level::Unknown, "and one whose last word is not");
    // `SCAN_WORDS`: a line that has more words than the scan looks at is read as if it named an agent too, and one that has as many is scanned to its last word.
    is(&format!("{}x", "ab ".repeat(SCAN_WORDS - 1)), Level::Unknown, "32,768 words that name no agent");
    is(&format!("{}x", "ab ".repeat(SCAN_WORDS)), Level::Full, "32,769 words");
    is(&format!("{}claude", "ab ".repeat(SCAN_WORDS - 1)), Level::Full, "an agent that is the last of the words that are scanned");
}

#[test]
fn a_cut_start_is_refused_in_the_words_of_a_full_ask_and_no_way_out_is_told() {
    let manager = words("claude --permission-mode plan");
    let cut = format!("{}{FULL_START}", ":; ".repeat(COMMANDS + 100));
    let asked = asked_by_all([cut.as_str()]);
    assert_eq!(asked, Level::Full);
    // The words are those of a start that asks for full access, as they were: no sentence is made for a line that was cut.
    let said = verdict_in(asked, "Ada", Some(&manager), None).expect_err("a start that was cut and names an agent asks for more than a Manager that asks");
    assert_eq!(said, "refused: a helper does not get more power than its Manager: it asked for full access and Ada has less; ask the user to start it");
    assert_eq!(Err(said.clone()), verdict_in(Level::Full, "Ada", Some(&manager), None));
    assert_eq!(with_way_out(said.clone(), [cut.as_str()], asked), said);
    // A plain start of Claude Code in what is read (which asks for what auto mode lets it do) and a cut after it: it is the cut that asks for full access, and no way out is told for it.
    let plain = format!("claude; {}", ":; ".repeat(COMMANDS + 100));
    let asked = asked_by_all([plain.as_str()]);
    assert_eq!(asked, Level::Full);
    let said = verdict_in(asked, "Ada", Some(&manager), None).expect_err("full access is above a Manager that asks");
    assert_eq!(with_way_out(said.clone(), [plain.as_str()], asked), said);
    // A Manager that may do everything lets it start.
    assert_eq!(verdict_in(asked, "Ada", Some(&words("claude --dangerously-skip-permissions")), None), Ok(()));
}

/// The longest that the scan of one of the worst lines may take, in the thread's CPU time, in the test build (opt-level 0, which is several times slower than the app's).
const WORST: Duration = Duration::from_millis(400);

#[test]
fn the_scan_of_a_line_of_a_mebibyte_is_read_in_a_short_time() {
    // Each line is cut by a bound (a mebibyte is more than the reader reads of a line) and so the scan runs: as many short words as it looks at (each is asked of the card), more of them than it looks
    // at, words that hold a quote or a backslash (each is made again without them), words of the longest length that is looked at, one word, and a line just past the scan, which is not scanned.
    let lines = [
        ("as many short words as are scanned", format!("{}x", "ab ".repeat(SCAN_WORDS - 1)), Level::Unknown),
        ("short words", "ab ".repeat(SCAN / 3), Level::Full),
        ("words with a quote", "a'b ".repeat(SCAN / 4), Level::Full),
        ("words with a backslash", "a\\b ".repeat(SCAN / 4), Level::Full),
        ("words of 4,096 bytes", format!("{} ", "a".repeat(NAME)).repeat(SCAN / (NAME + 1)), Level::Unknown),
        ("one word", "a".repeat(SCAN), Level::Unknown),
        ("a line past the scan", " ".repeat(SCAN + 1), Level::Full),
    ];
    let mut worst = Duration::ZERO;
    for (what, line, level) in &lines {
        let began = thread_cpu_time();
        let asked = asked_by(line);
        let took = thread_cpu_time().saturating_sub(began);
        eprintln!("power scan, {what}: {took:?}");
        assert_eq!(asked, *level, "{what}");
        assert!(took < slack_for(WORST), "{what} took {took:?} of CPU time to read");
        worst = worst.max(took);
    }
    eprintln!("power scan, the worst: {worst:?}");
}
