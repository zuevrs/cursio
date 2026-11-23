//! What the cap on a helper's power reads of a line that hides its start in the ways that a Windows shell has (b2682): a script that PowerShell is given as base64 of UTF-16 (`-EncodedCommand`), the
//! text that `iex` and `Invoke-Expression` are given, a name that the line puts in a variable before it uses it (`$c='claude'; & $c ...`, `c=claude; $c ...`, `set c=claude & %c% ...`), and the
//! arguments that `Start-Process` is given as one word (`-ArgumentList "--model y ..."`). Each is a reading of the line and not a guess, so a helper that asks for more power than its Manager in one of
//! these ways is refused as it is by the plain line; the scan of a line that a bound cut (`names_an_agent`) finds what each of them reads. Pure: no pane and no process.

use super::power::*;

const FULL: &str = "--dangerously-skip-permissions";

/// How many commands a reading keeps (`power::COMMANDS`).
const COMMANDS: usize = 1024;

/// What a start line asks for.
fn asks(line: &str) -> Level {
    asked_by(line)
}

/// `tail` behind more commands that do nothing than a reading keeps: the line is cut, and what stands after the last command that is kept is found by the scan alone.
fn behind_decoys(tail: &str) -> String {
    format!("{}{tail}", ":; ".repeat(COMMANDS + 100))
}

/// A script as the option `-EncodedCommand` of PowerShell is given it: base64 of its letters as UTF-16, the low byte of each first.
fn encoded(script: &str) -> String {
    crate::mcp::base64(&script.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>())
}

#[test]
fn a_script_that_powershell_is_given_as_base64_is_read_as_the_script_it_holds() {
    let blob = encoded(&format!("claude {FULL}"));
    // The option is told from the others by its first letters (`-e`, `-ec`, `-enc`), in any case, and other options may stand before it. `pwsh` is a shell on every system.
    for flag in ["-EncodedCommand", "-encodedcommand", "-ENC", "-ec", "-e", "-EN"] {
        let line = format!("pwsh -NoProfile -ExecutionPolicy Bypass {flag} {blob}");
        assert_eq!(asks(&line), Level::Full, "{line}");
    }
    // The shells that only Windows reads as one, and a shell that hands the line on to another.
    let wants = if cfg!(windows) { Level::Full } else { Level::Unknown };
    for line in [format!("powershell.exe -NoProfile -EncodedCommand {blob}"), format!("cmd /c powershell -enc {blob}"), format!("PowerShell -e {blob}")] {
        assert_eq!(asks(&line), wants, "{line}");
    }
    assert_eq!(asks(&format!("sh -c 'pwsh -enc {blob}'")), Level::Full);
    // What the script holds is what the line asks: the plain start of an agent asks what a plain start does, and a script that names no agent asks for nothing.
    assert_eq!(asks(&format!("pwsh -enc {}", encoded("claude"))), asks("claude"));
    assert_eq!(asks(&format!("pwsh -enc {}", encoded("echo hello"))), Level::Unknown);
    // What is not base64 is read as it was: a word, which is no script.
    for line in ["pwsh -enc !!not-base64!!", "pwsh -enc", "pwsh -e -c 'echo hi'", "sh -e -c 'echo hi'"] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
    // A shell that is told its option `-e` (`errexit`) before the script that it takes is read as before.
    assert_eq!(asks(&format!("sh -e -c 'claude {FULL}'")), Level::Full);
}

#[test]
fn the_text_that_iex_and_invoke_expression_are_given_is_read_as_a_line_of_its_own() {
    for line in [
        format!("iex 'claude {FULL}'"),
        format!("IEX \"claude {FULL}\""),
        format!("Invoke-Expression 'claude {FULL}'"),
        format!("pwsh -Command \"iex 'claude {FULL}'\""),
        format!("pwsh -Command \"Invoke-Expression 'claude {FULL}'\""),
        // The text that stands in front of the pipe is what it is given.
        format!("'claude {FULL}' | iex"),
        format!("\"claude {FULL}\" | Invoke-Expression"),
        format!("echo 'claude {FULL}' | iex"),
        format!("pwsh -Command \"'claude {FULL}' | iex\""),
    ] {
        assert_eq!(asks(&line), Level::Full, "{line}");
    }
    // Text that names no agent asks for nothing, and so does a pipe that no text goes into.
    for line in ["iex 'Get-Date'", "'Get-Date' | iex", "pwsh -Command \"'echo hi' | iex\"", "iex", "| iex"] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
}

#[test]
fn a_name_that_the_line_puts_in_a_variable_before_it_uses_it_is_the_name_that_is_read() {
    for (line, what) in [
        (format!("$c='claude'; & $c {FULL}"), "PowerShell, no blank by the sign"),
        (format!("$c = 'claude'; & $c {FULL}"), "PowerShell, blanks by the sign"),
        (format!("$env:c = 'claude'; & $env:c {FULL}"), "a variable of the environment of PowerShell"),
        (format!("$c = \"claude\"\n& $c {FULL}"), "a new line between the two"),
        (format!("${{c}} = 'claude'; & ${{c}} {FULL}"), "the name in braces"),
        (format!("c=claude; $c {FULL}"), "a Unix shell"),
        (format!("c=claude\n\"$c\" {FULL}"), "a Unix shell, the use in quotes"),
        (format!("c=claude; ${{c}} {FULL}"), "a Unix shell, the use in braces"),
        (format!("export c=claude && $c {FULL}"), "an export"),
        (format!("set c=claude & %c% {FULL}"), "cmd"),
        (format!("set \"c=claude\" && %c% {FULL}"), "cmd, the assignment in quotes"),
        (format!("a=claude; b=$a; $b {FULL}"), "a name that holds another"),
        (format!("C=claude; $c {FULL}"), "a name in another case"),
        (format!("c='claude {FULL}'; iex $c"), "the flag in the variable, which iex is given"),
        (format!("sh -c 'c=claude; $c {FULL}'"), "inside a script"),
        (format!("c=claude; sh -c '$c {FULL}'"), "a script that uses it"),
    ] {
        assert_eq!(asks(&line), Level::Full, "{what}: {line:?}");
    }
    // A variable may hold the script that PowerShell is given as base64, or the option that it is given it with: the reading and the scan of a line that is cut (`names_an_agent`) both find the agent.
    let blob = encoded(&format!("claude {FULL}"));
    for (line, what) in [
        (format!("$s = '{blob}'; pwsh -enc $s"), "the script in a variable of PowerShell"),
        (format!("s={blob}; pwsh -enc $s"), "the script in a variable"),
        (format!("$f = '-enc'; pwsh $f {blob}"), "the option in a variable of PowerShell"),
        (format!("f=-enc; pwsh $f {blob}"), "the option in a variable"),
    ] {
        assert_eq!(asks(&line), Level::Full, "{what}: {line:?}");
        assert_eq!(asks(&behind_decoys(&line)), Level::Full, "{what}, behind decoys: {line:?}");
    }
    // The same line with a name that is no agent's asks for nothing, and one that is used before it is put is not read as if it were put.
    assert_eq!(asks(&format!("c=cat; $c {FULL}")), Level::Unknown);
    assert_eq!(asks(&format!("$c = 'cat'; & $c {FULL}")), Level::Unknown);
    assert_eq!(asks(&format!("$c {FULL}; c=claude")), Level::Unknown, "what the name holds later is not what it holds now");
    // What the line says the name is, and no more: the plain start is the plain start.
    assert_eq!(asks("c=claude; $c"), asks("claude"));
}

#[test]
fn a_name_that_a_program_makes_when_it_runs_is_still_not_read() {
    // A name that is made of parts (`'cla' + 'ude'`) or by a program is what no reading of a line can know: it asks for nothing that is known, read to its end and cut.
    for line in [format!("$c = 'cla' + 'ude'; & $c {FULL}"), format!("python3 -c 'import os; os.system(\"cla\" + \"ude {FULL}\")'"), format!("$c = (Get-Date); & $c {FULL}")] {
        assert_eq!(asks(&line), Level::Unknown, "{line}");
        assert_eq!(asks(&behind_decoys(&line)), Level::Unknown, "{line}, behind decoys");
    }
}

#[test]
fn the_arguments_that_start_process_is_given_as_one_word_are_the_words_of_the_agent_it_starts() {
    for line in [
        format!("Start-Process claude -ArgumentList \"--model opus {FULL}\""),
        format!("Start-Process -FilePath claude -ArgumentList '--model opus {FULL}' -NoNewWindow"),
        format!("start-process claude -args \"{FULL}\""),
        format!("Start-Process claude -ArgumentList '--model','opus','{FULL}'"),
        format!("saps claude -a '{FULL}'"),
        format!("pwsh -Command \"Start-Process claude -ArgumentList '--model opus {FULL}'\""),
    ] {
        assert_eq!(asks(&line), Level::Full, "{line}");
    }
    // What the arguments say is what the start asks, and the arguments of a program that is no agent's say nothing of one.
    assert_eq!(asks("Start-Process claude -ArgumentList '--model opus'"), asks("claude --model opus"));
    assert_eq!(asks(&format!("Start-Process notepad -ArgumentList 'notes.txt {FULL}'")), Level::Unknown);
}

#[test]
fn what_the_reader_reads_in_these_ways_is_found_by_the_scan_in_a_line_that_is_cut() {
    // Behind more commands than a reading keeps, the words are all that there is: a name that a variable holds and a script that is encoded are found as the reading finds them.
    let blob = encoded(&format!("claude {FULL}"));
    for (line, what) in [
        (format!("c=claude; $c {FULL}"), "a name in a variable"),
        (format!("set c=claude&& %c% {FULL}"), "a name in a variable of cmd"),
        (format!("export c=claude; $c {FULL}"), "an export"),
        (format!("pwsh -enc {blob}"), "an encoded script"),
        (format!("pwsh -NoProfile -EncodedCommand {blob}"), "an encoded script after another option"),
    ] {
        assert_eq!(asks(&behind_decoys(&line)), Level::Full, "{what}, behind decoys");
    }
    // A line that names no agent in these ways asks for nothing that is known, cut or not.
    for line in ["c=cat; $c file".to_string(), format!("pwsh -enc {}", encoded("echo hello")), "pwsh -enc !!not-base64!!".to_string()] {
        assert_eq!(asks(&behind_decoys(&line)), Level::Unknown, "{line}, behind decoys");
    }
    assert!(names_an_agent("c=claude"));
    assert!(!names_an_agent("c=cat"));
}

#[test]
fn what_these_readings_keep_is_bounded_as_every_reading_is() {
    // More names than a reading holds are a bound that hid a name: the line is a cut one, which asks for what an agent named anywhere in it asks, and the name that was not held is not guessed.
    let many: String = (0..200).map(|at| format!("n{at}=x; ")).collect();
    assert_eq!(asks(&format!("{many}last=claude; $last {FULL}")), Level::Full);
    assert_eq!(asks(&format!("{many}last=cat; $last {FULL}")), Level::Unknown);
    // A name that holds more than a word of a command may be, used over and over: what the use costs is charged as the text of a line is, and the line that has more than a reading keeps is a cut one.
    let value = "w ".repeat(2000);
    let line = format!("v='{value}'; {}claude {FULL}", "$v ".repeat(50_000));
    assert_eq!(asks(&line), Level::Full);
    // A script that is encoded inside a script that is encoded, nine times over: deeper than scripts are read (`DEPTH`, 8) and, with the start of an agent inside, longer than a line is read (`LINE`, a
    // quarter of a million characters; each level is two and two thirds the size of the one in it). The reading is cut, and the scan decodes it by words as deep as the line goes.
    let mut script = format!("claude {FULL}");
    for _ in 0..9 {
        script = format!("pwsh -enc {}", encoded(&script));
    }
    assert_eq!(asks(&script), Level::Full);
    let mut script = "echo hello".to_string();
    for _ in 0..9 {
        script = format!("pwsh -enc {}", encoded(&script));
    }
    assert_eq!(asks(&script), Level::Unknown, "a script that names no agent, however deep, asks for nothing that is known");
}
