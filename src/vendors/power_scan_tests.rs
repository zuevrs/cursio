//! What the scan of a cut line for the name of an agent finds (`power::names_an_agent`, b2811). A line that decoys cut is read for the name of an agent once more, by words, and a helper
//! never starts with more power than its Manager, so the scan has to find every name that the reader would have read had it read the line to its end. A name that a line CONTINUES is one
//! the reader reads (`cla\` and a new line and `ude` is `claude` to a Unix shell, `cla^` to cmd and ``cla` `` to PowerShell the same), and the scan cut its words at the new line, so a
//! start spelled so, behind more commands than a reading keeps, was read as nothing. What the reader reads is what the scan names, whatever the line is made of (the last test says it
//! for lines that are made at random), and what stays as it was by design is pinned beside it.
//!
//! Pure: no pane and no process.

use super::power::*;

/// How many commands a reading keeps (`power::COMMANDS`).
const COMMANDS: usize = 1024;
const FULL: &str = "--dangerously-skip-permissions";

/// `tail` behind more commands that do nothing than a reading keeps: the line is cut, and what stands after the last command that is kept is found by the scan alone.
fn behind_decoys(tail: &str) -> String {
    format!("{}{tail}", ":; ".repeat(COMMANDS + 100))
}

/// `line` asks for full access and lets its agent have it.
fn is_full(line: &str, what: &str) {
    assert_eq!((asked_by(line), level_by(line)), (Level::Full, Level::Full), "{what}");
}

/// `line` asks for nothing that is known: a line that is cut and has no agent's name in it, or one that is read to its end and has none.
fn is_unknown(line: &str, what: &str) {
    assert_eq!((asked_by(line), level_by(line)), (Level::Unknown, Level::Unknown), "{what}");
}

/// `inner` as the shell's own single quotes hold it.
fn quoted(inner: &str) -> String {
    format!("'{}'", inner.replace('\'', "'\\''"))
}

#[test]
fn a_name_that_a_line_continues_is_found_in_a_line_that_is_cut() {
    // The reader reads the name where the line is not cut: `cla`, a backslash, a new line and `ude` are the one word.
    is_full(&format!("cla\\\nude {FULL}"), "a continued name, read to its end");
    // Behind the commands that a reading keeps the scan is all there is, and it joined no line.
    for (line, what) in [
        (format!("cla\\\nude {FULL}"), "a continued name"),
        (format!("c\\\nl\\\na\\\nude {FULL}"), "a name continued three times"),
        (format!("/usr/local/bin/cla\\\nude {FULL}"), "the path of a continued name"),
        (format!("cla\\\n''ude {FULL}"), "a continued name with quotes in it"),
        (format!("sh -c {}", quoted(&format!("cla\\\nude {FULL}"))), "a script in single quotes"),
        (format!("sh -c \"cla\\\nude {FULL}\""), "a script in double quotes"),
        (format!("eval {}", quoted(&format!("cla\\\nude {FULL}"))), "an eval"),
        (format!("x && cla\\\nude {FULL}"), "a continued name after a command"),
        (format!("npx -y @anthropic-ai/claude-\\\ncode@latest {FULL}"), "a continued package"),
    ] {
        is_full(&behind_decoys(&line), &format!("{what}, behind decoys"));
    }
}

#[test]
fn a_name_that_cmd_or_powershell_continues_is_found_in_a_line_that_is_cut_on_every_system() {
    // The scan is the same on every system: it finds what any of the readings of the line could find, and the shells of Windows join a line that ends in a caret (cmd) or a backtick (PowerShell).
    for (name, what) in [
        ("cla^\nude", "a caret"),
        ("cla`\nude", "a backtick"),
        ("cla^\r\nude", "a caret before a carriage return and a new line"),
        ("cla`\r\nude", "a backtick before a carriage return and a new line"),
        ("c^\nl^\na`\nude", "three of them"),
    ] {
        is_full(&behind_decoys(&format!("{name} {FULL}")), &format!("{what}, behind decoys"));
    }
}

#[test]
fn a_name_that_cmd_or_powershell_continues_is_read_on_windows_and_is_two_words_elsewhere() {
    // Where a line is read as the shells of Windows read it (`commands_in`) the caret and the backtick join the lines in the reader too; elsewhere they are a letter and the end of a command,
    // and the two words that stand on the two sides of the new line are no agent's.
    let windows = if cfg!(windows) { Level::Full } else { Level::Unknown };
    for line in [format!("cla^\nude {FULL}"), format!("cla`\nude {FULL}"), format!("cla^\r\nude {FULL}")] {
        assert_eq!((asked_by(&line), level_by(&line)), (windows, windows), "{line:?}");
    }
}

#[test]
fn a_mark_that_is_escaped_or_a_word_that_is_longer_joins_nothing_that_is_an_agent() {
    // `\\` at the end of a line is a backslash and the new line is a new line: no name is made of what stands on the two sides of it, and neither reading makes one.
    for (line, what) in [
        (format!("cla\\\\\nude {FULL}"), "an escaped backslash"),
        (format!("cla^^\nude {FULL}"), "an escaped caret"),
        (format!("cla``\nude {FULL}"), "an escaped backtick"),
        (format!("cla\\\nudette {FULL}"), "a continued word that is longer than the name"),
        (format!("cla\\\nude-nope {FULL}"), "a continued word that is another name"),
        (format!("xcla\\\nude {FULL}"), "a continued word that has more in front of it"),
    ] {
        is_unknown(&behind_decoys(&line), &format!("{what}, behind decoys"));
    }
    // A new line with no mark before it, and a mark with no new line after it, join nothing.
    is_unknown(&behind_decoys(&format!("cla\nude {FULL}")), "a new line");
    is_unknown(&behind_decoys(&format!("cla\\ ude {FULL}")), "a backslash and a blank");
}

#[test]
fn what_stays_as_it_was_by_design_stays() {
    // The name of an agent anywhere in a command is read as a start of it, whatever the command does with the name (the over-refusal that a cap that cannot run the line has to have): an `echo` of
    // a name asks for what the name asks for.
    is_full(&format!("echo claude {FULL}"), "the name of an agent as the word of an echo");
    // Mended to the new fact (b2682): a name that the line puts in a variable itself and then uses (`prog=claude; $prog ...`) is read as the name that it holds, in a line that is read to its end and in
    // one that is cut (`power_hidden_tests.rs`); it was pinned as read for nothing.
    is_full(&format!("prog=claude; $prog {FULL}"), "a name that the line puts in a variable and uses");
    is_full(&behind_decoys(&format!("prog=claude; $prog {FULL}")), "a name that the line puts in a variable and uses, behind decoys");
    // A name that the line makes at run time is not read, in a line that is read to its end and in one that is cut: no scan can find what a program makes when it runs.
    let line = format!("python3 -c 'import os; os.system(\"cla\" + \"ude {FULL}\")'");
    is_unknown(&line, &format!("{line:?}, read to its end"));
    is_unknown(&behind_decoys(&line), &format!("{line:?}, behind decoys"));
    // A line that is cut and names no agent anywhere asks for nothing that is known.
    is_unknown(&behind_decoys("echo hi"), "decoys that name no agent");
}

#[test]
fn the_scan_finds_every_agent_that_the_reader_reads() {
    // Lines that are put together at random from pieces that a shell reads in its own ways (quotes, backslashes, new lines, the joins of a line, the ends of a command): whatever the
    // reader reads an agent in, the scan names one in, so that a line that is cut can hide none that the reader could have read. A small generator of the numbers, so that the run is the same every time.
    let pieces = [
        "claude", "claude", "cla", "cla", "ude", "ude", "\\\n", "\\\n", "^\n", "`\n", "^\r\n", "''", "\"\"", "\\", " ", " ", ";", "|", "$(", ")", "#", "\n", "'", "\"", "x", "sh -c", "eval", "`", "&&", "\r\n",
        "\t", "-c", "\\\\\n", "^^\n", "$'",
    ];
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut missed = Vec::new();
    for _ in 0..60_000 {
        let count = 1 + (next() % 10) as usize;
        let line: String = (0..count).map(|_| pieces[(next() % pieces.len() as u64) as usize]).collect();
        if asked_by(&line) != Level::Unknown && !names_an_agent(&line) {
            missed.push(line);
        }
    }
    missed.truncate(5);
    assert!(missed.is_empty(), "the reader reads an agent in lines that the scan names none in: {missed:?}");
}

#[test]
fn the_words_of_all_the_scans_of_a_line_are_counted_together() {
    // Thirty thousand words that name no agent, fewer than the scan looks at (`power::SCAN_WORDS`, 32768, with the decoys' words): a line that joins nothing is scanned once, to its end, and names none.
    is_unknown(&behind_decoys(&"abcdefghijk lmnopqrstuv wxyzabcdefg\n".repeat(10_000)), "thirty thousand words that join nothing");
    // The same words with a mark at the end of each line are scanned again as each shell joins them, and what the scans look at is counted in all, so that a line that joins costs no more than one that does not:
    // the words past the bound are read as the name of an agent (a line that has more words than are looked at is read as if it named one).
    is_full(&behind_decoys(&"abcdefghijk\\\nlmnopqrstuv^\nwxyzabcdefg`\n".repeat(10_000)), "thirty thousand words that join, in three scans");
}
