//! `release/windows/tools/scene.ps1` runs one scene of the app in a world of its own (`SCENES.md`), and it holds a mutex for the whole run so that no second app starts. It is a script that no
//! test of this tree runs (it starts the app), so what it says is pinned as text, as the other scripts of the image are: the questions that it puts to the system do not wait for ever (b2600).

use super::{read, unix};

const TOOL: &str = "release/windows/tools/scene.ps1";

/// The lines of the tool that are code, with their numbers: the block of words at its head (`<# ... #>`) and the notes (`# ...`) are not, and may name `Get-CimInstance` to say why a call is bounded.
fn code(text: &str) -> Vec<(usize, &str)> {
    let mut in_block = false;
    let mut lines = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        in_block |= trimmed.starts_with("<#");
        let is_note = in_block || trimmed.starts_with('#');
        if in_block && trimmed.ends_with("#>") {
            in_block = false;
        }
        if !is_note {
            lines.push((at + 1, line));
        }
    }
    lines
}

#[test]
fn the_tool_is_plain_ascii_and_has_nothing_that_windows_powershell_5_1_does_not_read() {
    let text = unix(&read(TOOL));
    if let Some((at, ch)) = text.char_indices().find(|(_, ch)| !ch.is_ascii()) {
        panic!("{TOOL} has {ch:?} at byte {at}: a file that Windows reads in its own code page is ASCII only");
    }
    for (at, line) in code(&text) {
        for banned in [" && ", " || ", " ?? ", "?.", "??="] {
            assert!(!line.contains(banned), "{TOOL}:{at}: `{banned}` is of PowerShell 7: {line}");
        }
    }
}

#[test]
fn every_question_that_the_tool_puts_to_wmi_or_to_taskkill_is_waited_for_a_number_of_seconds_and_no_longer() {
    // b2600: `Get-CimInstance` was asked at the start and at the end of a run, and `taskkill` was run by `&`: each waits for the system for as long as the system takes, and WMI took minutes while
    // the mutex of the one app was held, so every other run was refused meanwhile. The questions go to a program of their own that is waited for with a time and ended when it does not answer.
    let text = unix(&read(TOOL));
    let code = code(&text);
    let asks: Vec<usize> = code
        .iter()
        .filter(|(_, line)| ["Get-CimInstance", "Get-WmiObject", "Win32_Process", "wmic", "Invoke-CimMethod"].iter().any(|word| line.contains(word)))
        .map(|(at, _)| *at)
        .collect();
    assert_eq!(asks.len(), 1, "{TOOL} puts a question to WMI at lines {asks:?}: it is put at one place, to a program that is waited for (`Run-Bounded`)");
    assert!(code.iter().any(|(_, line)| line.trim_start().starts_with("function Run-Bounded(")), "the helper that waits for a program a number of seconds is `Run-Bounded`");
    assert!(text.contains("WaitForExit($seconds * 1000)"), "the helper waits for the program for a time that its caller gives");
    assert!(text.contains("$child.Kill()"), "the helper ends the program that did not answer: the one that it started, and no other");
    for (at, line) in &code {
        let trimmed = line.trim_start();
        assert!(!(trimmed.contains("taskkill") && (trimmed.starts_with('&') || trimmed.starts_with("Start-Process"))), "{TOOL}:{at}: `&` and `Start-Process` wait for ever (or not at all): {line}");
    }
    let tree = code.iter().find(|(_, line)| line.contains("taskkill.exe")).expect("the tool ends the tree that it started with taskkill").1;
    assert!(tree.contains("Run-Bounded"), "taskkill is run by the helper: {tree}");
    // The time is one number, in seconds, that the tool names.
    assert!(code.iter().any(|(_, line)| line.trim_start().starts_with("$AskSec = ")), "{TOOL} names the seconds that a question is waited for");
}

#[test]
fn the_one_app_mutex_is_let_go_when_the_system_does_not_answer_and_the_run_is_given_up() {
    let text = unix(&read(TOOL));
    let code = code(&text);
    // The question before the app starts: no answer is no start, and the mutex goes at once (the process that ends would let it go too, but a run that is waiting in a hung call holds it).
    let before = code.iter().position(|(_, line)| line.trim_start().starts_with("if ($null -eq $sharing)")).expect("the tool says what it does when WMI does not answer before the app starts");
    let said = code[before].1;
    assert!(said.contains("$mutex.ReleaseMutex()") && said.contains("Fail "), "no answer before the start: the mutex is let go, and the run stops: {said}");
    // The question after the run: no answer is said, and the results are brought back all the same; the mutex is let go where it always was, by the `finally`.
    let after = code.iter().position(|(_, line)| line.trim_start().starts_with("if ($null -eq $left)")).expect("the tool says what it does when WMI does not answer after the run");
    assert!(code[after].1.contains("scene: "), "no answer after the run is said: {}", code[after].1);
    let finally = code.iter().position(|(_, line)| line.trim_start().starts_with("finally")).expect("the run is a try with a finally");
    assert!(code[finally..].iter().take(3).any(|(_, line)| line.contains("$mutex.ReleaseMutex()")), "the mutex is let go at the end of every run, however it ended");
    assert!(after < finally && before < after);
}
