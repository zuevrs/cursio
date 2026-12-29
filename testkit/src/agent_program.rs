//! A program that stands in for an agent in a test, given as the lines of a shell script. What it does is what a stand-in of an agent does: it reads a line
//! (`read -r NAME`), says one (`printf '%s\n' '...'`), writes down what it was told (`printf '%s\n' "$NAME" >> 'FILE'`, `pwd >> 'FILE'`), says something on its
//! error line (`echo '...' >&2`), and ends or waits (`exit N`, `sleep N`). One that refuses its first starts keeps a count of them in a file (`n=$(cat 'FILE' 2>/dev/null || echo 0)`,
//! `n=$((n + 1))`, `echo $n > 'FILE'`) and tests it (`if [ "$n" -le 2 ]; then` ... `fi`). One that is counted by its starts puts a word at the end of a file at each (`echo started >> 'FILE'`).
//!
//! A Unix runs the script with `sh`. Windows has no `sh`, so the same lines are said in PowerShell, which every Windows has, and are run by it: a test says what
//! the agent does once and each system does it. A line that is none of these is refused (`lines_in_powershell`), so that a script that grows says so where it
//! cannot be said and is not left to do something else.

use std::path::{Path, PathBuf};

/// What a PowerShell script of a stand-in begins with: the three streams as text in UTF-8 with no byte order mark and a line feed for a line end, which are what a
/// reader of the agent's lines expects, and the two ways of writing a line to a file with the same bytes. The streams are opened by the system's handles and not
/// through the console, which a program that has none (it was started with no window) cannot ask for.
const PROLOGUE: &str = r#"$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding($false)
$reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), $utf8)
$writer = New-Object System.IO.StreamWriter([Console]::OpenStandardOutput(), $utf8)
$writer.NewLine = "`n"
$writer.AutoFlush = $true
$errors = New-Object System.IO.StreamWriter([Console]::OpenStandardError(), $utf8)
$errors.NewLine = "`n"
$errors.AutoFlush = $true
function Add-Line($file, $text) { [System.IO.File]::AppendAllText($file, $text + "`n", $utf8) }
function Set-Line($file, $text) { [System.IO.File]::WriteAllText($file, $text + "`n", $utf8) }
function Read-Count($file) { if (Test-Path -LiteralPath $file) { [int]([System.IO.File]::ReadAllText($file).Trim()) } else { 0 } }
"#;

/// The program and its words that run `script` as an agent, the file of it staged in `dir` under `name`. A Unix runs it with `sh`, which only reads the file.
/// On Windows the file is `name.ps1` in PowerShell and the last word is `name`, so that a word of the command names the program as it does on a Unix, where the
/// file has that name (the card of an adapter is found by the name of its program).
pub fn staged(dir: &Path, name: &str, script: &str) -> Vec<String> {
    if cfg!(windows) {
        staged_powershell(dir, name, &lines_in_powershell(script))
    } else {
        let path = write_whole(dir, name, script);
        vec!["sh".to_string(), path.to_string_lossy().into_owned()]
    }
}

/// `staged` for a script that is told in PowerShell already (`body` is what follows what every script begins with).
pub fn staged_powershell(dir: &Path, name: &str, body: &str) -> Vec<String> {
    // With a byte order mark, so that PowerShell reads a folder with letters of the person's own in its name as they are and not as the system's code page.
    let path = write_whole(dir, &format!("{name}.ps1"), &format!("\u{feff}{PROLOGUE}{body}"));
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    vec![
        format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe"),
        "-NoProfile".to_string(),
        "-NonInteractive".to_string(),
        "-ExecutionPolicy".to_string(),
        "Bypass".to_string(),
        "-File".to_string(),
        path.to_string_lossy().into_owned(),
        name.to_string(),
    ]
}

/// The file written whole under a name of its own and then put in its place, so that no reader sees half of it.
fn write_whole(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    let staged = dir.join(format!("{name}.part"));
    std::fs::write(&staged, text).unwrap();
    std::fs::rename(&staged, &path).unwrap();
    path
}

/// The lines of `script` as PowerShell says them, one for each, with the empty ones left out. Panics at a line that it is not told how to say.
pub fn lines_in_powershell(script: &str) -> String {
    let mut said = String::new();
    for line in script.lines().map(str::trim).filter(|line| !line.is_empty()) {
        said.push_str(&line_in_powershell(line));
        said.push('\n');
    }
    said
}

/// `text` as a PowerShell word in single quotes, where a quote is written twice.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// What is between two single quotes that are the first and the last of `text`, when no other is between them.
fn between_quotes(text: &str) -> Option<&str> {
    let inside = text.strip_prefix('\'')?.strip_suffix('\'')?;
    (!inside.contains('\'')).then_some(inside)
}

/// The name of a variable of the script as PowerShell has it: with a word of our own before it, so that none is a word that PowerShell keeps for itself.
fn variable(name: &str) -> String {
    assert!(!name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_'), "a variable of a stand-in with a name that is no word: {name}");
    format!("$v_{name}")
}

fn refused(line: &str) -> ! {
    panic!("a line of a stand-in that PowerShell is not told how to say: {line}")
}

fn line_in_powershell(line: &str) -> String {
    if let Some(name) = line.strip_prefix("read -r ") {
        return format!("{} = $reader.ReadLine()", variable(name.trim()));
    }
    if let Some(rest) = line.strip_prefix("printf '%s\\n' ") {
        if let Some(text) = between_quotes(rest) {
            return format!("$writer.WriteLine({})", quoted(text));
        }
        // What was read, put at the end of a file (`>>`) or in it alone (`>`).
        if let Some(rest) = rest.strip_prefix("\"$")
            && let Some((name, after)) = rest.split_once('"')
        {
            let after = after.trim();
            let (write, file) = match (after.strip_prefix(">> "), after.strip_prefix("> ")) {
                (Some(file), _) => ("Add-Line", file),
                (None, Some(file)) => ("Set-Line", file),
                (None, None) => refused(line),
            };
            let Some(file) = between_quotes(file.trim()) else { refused(line) };
            return format!("{write} {} {}", quoted(file), variable(name));
        }
        refused(line);
    }
    if let Some(file) = line.strip_prefix("pwd >> ") {
        let Some(file) = between_quotes(file.trim()) else { refused(line) };
        // In brackets: as the word of a command it would be the text of the call and not what it gives.
        return format!("Add-Line {} ([Environment]::CurrentDirectory)", quoted(file));
    }
    if let Some(rest) = line.strip_prefix("echo ") {
        if let Some(text) = rest.strip_suffix(" >&2") {
            let Some(text) = between_quotes(text.trim()) else { refused(line) };
            return format!("$errors.WriteLine({})", quoted(text));
        }
        // A word put at the end of a file: each start of the program is a line of it.
        if let Some((word, file)) = rest.split_once(" >> ")
            && !word.contains(['\'', '"', '$', ' '])
            && let Some(file) = between_quotes(file.trim())
        {
            return format!("Add-Line {} {}", quoted(file), quoted(word));
        }
        // A count, written down: a number is no text, so it is made one.
        if let Some((word, file)) = rest.split_once(" > ")
            && let Some(name) = word.strip_prefix('$')
            && let Some(file) = between_quotes(file.trim())
        {
            return format!("Set-Line {} ([string]{})", quoted(file), variable(name));
        }
        if let Some((word, file)) = rest.split_once(" > ")
            && !word.contains(['\'', '"', '$', ' '])
            && let Some(file) = between_quotes(file.trim())
        {
            return format!("Set-Line {} {}", quoted(file), quoted(word));
        }
        refused(line);
    }
    // A count that is kept in a file: read (a file that is not there counts nothing), and put up by one.
    if let Some((name, rest)) = line.split_once("=$(cat ")
        && let Some(file) = rest.strip_suffix(" 2>/dev/null || echo 0)").and_then(between_quotes)
    {
        return format!("{} = Read-Count {}", variable(name), quoted(file));
    }
    if let Some((name, rest)) = line.split_once("=$((")
        && rest.strip_suffix("))").is_some_and(|sum| sum == format!("{name} + 1"))
    {
        return format!("{0} = {0} + 1", variable(name));
    }
    // The one test that a stand-in has: a count against a number, which is where it refuses its first starts.
    if let Some(rest) = line.strip_prefix("if [ \"$")
        && let Some((name, rest)) = rest.split_once("\" -")
        && let Some((test, number)) = rest.split_once(' ')
        && ["le", "lt", "ge", "gt", "eq", "ne"].contains(&test)
        && let Some(number) = number.strip_suffix(" ]; then").filter(|number| number.parse::<u32>().is_ok())
    {
        return format!("if ({} -{test} {number}) {{", variable(name));
    }
    if line == "fi" {
        return "}".to_string();
    }
    if let Some(code) = line.strip_prefix("exit ").filter(|code| code.trim().parse::<u8>().is_ok()) {
        return format!("exit {}", code.trim());
    }
    if let Some(seconds) = line.strip_prefix("sleep ").filter(|seconds| seconds.trim().parse::<u32>().is_ok()) {
        return format!("Start-Sleep -Seconds {}", seconds.trim());
    }
    refused(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_a_stand_in_are_said_in_powershell_one_for_one() {
        let script = r#"
read -r init
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read -r new
printf '%s\n' "$new" >> 'C:\work dir\told.log'
printf '%s\n' "$new" > 'C:\work dir\new.log'
pwd >> 'C:\work dir\told.log'
echo 'no key for you' >&2
echo started > 'C:\work dir\started'
echo begun >> 'C:\work dir\begun'
n=$(cat 'C:\work dir\starts' 2>/dev/null || echo 0)
n=$((n + 1))
echo $n > 'C:\work dir\starts'
if [ "$n" -le 2 ]; then
  echo 'not signed in' >&2
  exit 1
fi
sleep 60
exit 4
"#;
        let said = lines_in_powershell(script);
        assert_eq!(
            said.lines().collect::<Vec<_>>(),
            [
                "$v_init = $reader.ReadLine()",
                r#"$writer.WriteLine('{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}')"#,
                "$v_new = $reader.ReadLine()",
                r"Add-Line 'C:\work dir\told.log' $v_new",
                r"Set-Line 'C:\work dir\new.log' $v_new",
                r"Add-Line 'C:\work dir\told.log' ([Environment]::CurrentDirectory)",
                "$errors.WriteLine('no key for you')",
                r"Set-Line 'C:\work dir\started' 'started'",
                r"Add-Line 'C:\work dir\begun' 'begun'",
                r"$v_n = Read-Count 'C:\work dir\starts'",
                "$v_n = $v_n + 1",
                r"Set-Line 'C:\work dir\starts' ([string]$v_n)",
                "if ($v_n -le 2) {",
                "$errors.WriteLine('not signed in')",
                "exit 1",
                "}",
                "Start-Sleep -Seconds 60",
                "exit 4",
            ]
        );
    }

    #[test]
    fn a_line_that_it_is_not_told_how_to_say_is_refused_and_not_left_to_do_something_else() {
        for line in [
            "rm -rf /",
            "echo $HOME",
            "printf '%s\\n' \"$a\" | sed s/a/b/",
            "printf '%s\\n' 'it's'",
            "read x",
            "exit many",
            "sleep soon",
            "here=\"$PWD\"",
        ] {
            assert!(std::panic::catch_unwind(|| lines_in_powershell(line)).is_err(), "{line}");
        }
    }

    #[test]
    fn a_quote_in_a_word_is_written_twice_and_a_word_of_a_variable_is_one_of_our_own() {
        assert_eq!(quoted("it's"), "'it''s'");
        assert_eq!(variable("switch"), "$v_switch");
        assert_eq!(between_quotes("'a b'"), Some("a b"));
        assert_eq!(between_quotes("'a'b'"), None);
        assert_eq!(between_quotes("a"), None);
    }
}
