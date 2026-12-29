//! `cursio run` of a command that npm gave as a shim: a `.cmd` for the program, with a `.ps1` beside it (and the program of Node's own `npm` is one). A pane of `cmd` runs the `.cmd`. PowerShell takes
//! the `.ps1` first, which a computer that has not allowed scripts (its default) refuses to run, so a pane of PowerShell is typed the `.cmd` through `cmd` (`shim_line`). The first group says what is
//! typed and has no shell in it, so it runs on every system with the shims as files of a folder that the test made. The last group runs the line in the real shells of this Windows, with a shim in a
//! folder of the test that prints the words that it was given, and says that each word arrives as it was given. No session server, no pane and no agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::small::strings as said;

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

/// The name of the program of the shim in these tests: no computer has a program of it.
const SHIM: &str = "cursio-shim-for-a-run";

/// A folder that holds `SHIM.cmd` and `SHIM.ps1`, the files that npm leaves, and `plain.exe`, a program that is no shim. The first group of tests only looks the files up.
fn folder_with_a_shim(room: &Scratch) -> PathBuf {
    let folder = room.create().to_path_buf();
    std::fs::write(folder.join(format!("{SHIM}.cmd")), "@exit /b 0\r\n").unwrap();
    std::fs::write(folder.join(format!("{SHIM}.ps1")), "exit 0\n").unwrap();
    std::fs::write(folder.join("plain.exe"), "MZ").unwrap();
    folder
}

/// Where a bare name is in `folder`: the file of a kind that a Windows runs, `.cmd`, `.bat` or `.exe`, as the lookup of a program does.
fn found_in(folder: &Path) -> impl Fn(&str) -> Option<PathBuf> + '_ {
    move |name| ["cmd", "bat", "exe"].iter().map(|kind| folder.join(format!("{name}.{kind}"))).find(|file| file.is_file())
}

/// What `shim_line` makes of `words` for `dialect`, in a folder that holds nothing of the names that are asked about.
fn spelt_for(dialect: Dialect, words: &[&str], found: &impl Fn(&str) -> Option<PathBuf>) -> Option<Result<String, String>> {
    shim_line(dialect, &said(words), &marks(), found, &|_: &str| false)
}

// ---- what is typed ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_command_that_is_a_shim_of_npm_is_typed_into_powershell_through_its_cmd_and_nothing_else_is_spelt_again() {
    let room = Scratch::new("run-shim-typed");
    let folder = folder_with_a_shim(&room);
    let found = found_in(&folder);
    // The words are spelt for `cmd` as a pane of `cmd` is typed them, and are the one string that `cmd` is given: a word with a space is in `"`, a backslash stays, a `&` is no end of the command.
    let words = [SHIM, "one two", r"C:\Program Files\x", r"plain\back", "a&b", "100%", "it's"];
    let line = spelt_for(Dialect::PowerShell, &words, &found).expect("a shim is spelt for PowerShell").expect("a line that can be typed");
    let inner = format!("{SHIM} \"one two\" \"C:\\Program Files\\x\" plain\\back \"a&b\" \"100%\" \"it's\"");
    let one_string = format!("'{}'", inner.replace('\'', "''"));
    assert_eq!(line, typed_for_powershell(&format!("cmd /d /s /c {one_string}"), &marks()).unwrap());
    assert!(!line.contains("&&"), "Windows PowerShell has no `&&`: {line}");
    // The line that the cap on another computer's helpers reads is the one that was made before, for the words as they stand: this is spelt after it, for the pane alone.
    let before = line_for_dialect(Dialect::PowerShell, &said(&words), &marks()).expect("the words have a spelling for PowerShell").1;
    assert_ne!(line, before, "the line that `check_machine_power` reads is not this one");
    assert!(before.contains(&format!("; {SHIM} 'one two' ")), "{before}");
    // A program that is no shim, one that is not found and the shells that read a shim as it should are left as they were.
    assert!(spelt_for(Dialect::PowerShell, &["plain", "a b"], &found).is_none(), "an `.exe` is run by PowerShell as it is");
    assert!(spelt_for(Dialect::PowerShell, &["cargo", "test"], &found).is_none(), "a program that is not found is not a shim");
    assert!(spelt_for(Dialect::PowerShell, &[], &found).is_none());
    for dialect in [Dialect::Cmd, Dialect::Posix] {
        assert!(spelt_for(dialect, &words, &found).is_none(), "{dialect:?} runs what it is typed as it always did");
    }
    // A word that cannot be typed at all: a control character reaches the console as a key.
    let refused = spelt_for(Dialect::PowerShell, &[SHIM, "a\nb"], &found).expect("a shim").expect_err("a line break is refused");
    assert!(refused.contains("line break"), "{refused}");
}

#[test]
fn a_line_of_one_word_that_runs_a_shim_or_joins_commands_with_and_and_is_typed_into_powershell_in_the_way_of_that_shell() {
    let room = Scratch::new("run-shim-line");
    let folder = folder_with_a_shim(&room);
    let found = found_in(&folder);
    let cases = [
        // A plain program that is a shim goes through `cmd`, as `agent start` types it.
        (format!("{SHIM} a b"), format!("cmd /c {SHIM} a b")),
        // Windows PowerShell has no `&&`: the next command is run when the one before went well, as `Typed::and_then` says, and a shim goes through `cmd` in it.
        (format!("{SHIM} a && {SHIM} b"), format!("cmd /c {SHIM} a; if ($?) {{ cmd /c {SHIM} b }}")),
        (format!("cargo build && {SHIM} b"), format!("cargo build; if ($?) {{ cmd /c {SHIM} b }}")),
    ];
    for (line, spelt) in cases {
        let made = spelt_for(Dialect::PowerShell, &[line.as_str()], &found).expect("the line is spelt for PowerShell").expect("a line that can be typed");
        assert_eq!(made, typed_for_powershell(&spelt, &marks()).unwrap(), "{line}");
        assert!(!made.contains("&&"), "{made}");
    }
    // A line that is the person's own, and says more than a program and what it is given, is typed as it was written.
    for line in ["cargo test", "Get-ChildItem | Sort-Object Name", "cargo build; cargo test", "echo a || echo b", "plain x"] {
        assert!(spelt_for(Dialect::PowerShell, &[line], &found).is_none(), "{line}");
    }
    // The other shells read `&&` and a shim themselves.
    let joined = format!("{SHIM} a && {SHIM} b");
    for dialect in [Dialect::Cmd, Dialect::Posix] {
        assert!(spelt_for(dialect, &[joined.as_str()], &found).is_none(), "{dialect:?}");
    }
}

#[cfg(windows)]
#[test]
fn the_cap_on_helpers_reads_a_command_through_the_line_that_is_typed_for_its_shim() {
    // The server judges the line that the pane is typed (`Launch::input`), and a helper that asks for full access asks for it through the shim as it asks for it plain: `cmd /c` hands its script on.
    let room = Scratch::new("run-shim-power");
    let folder = folder_with_a_shim(&room);
    std::fs::write(folder.join("claude.cmd"), "@exit /b 0\r\n").unwrap();
    let found = found_in(&folder);
    let all: [&[&str]; 3] = [&["claude", "--dangerously-skip-permissions"], &["claude", "--model", "opus"], &["claude"]];
    for words in all {
        let line = spelt_for(Dialect::PowerShell, words, &found).expect("claude is a shim here").expect("a line that can be typed");
        let plain = crate::agents::command_line(&said(words));
        assert_eq!(power::asked_by_all([line.as_str()]), power::asked_by_all([plain.as_str()]), "{words:?}: {line}");
    }
    let full = spelt_for(Dialect::PowerShell, all[0], &found).unwrap().unwrap();
    assert_ne!(power::asked_by_all([full.as_str()]), power::asked_by_all(["ls"]), "the line asks for something");
}

// ---- the line run by the real shells ---------------------------------------------------------------------------------------------------

/// The variable that says that this test program was started by the shim, to print the words it was given.
#[cfg(windows)]
const PRINTS: &str = "CURSIO_RUN_SHIM_PRINTS";

/// The program behind the shim (as `node` is behind the shim of npm): when the shim of a test started it, it says each word that it was given, one in each line, as `WORD[word]`; when the tests are
/// run it does nothing.
#[cfg(windows)]
#[test]
fn the_words_that_a_shim_was_given() {
    if std::env::var_os(PRINTS).is_none() {
        return;
    }
    // The line that says which test is running is begun when this prints, so the words begin a line of their own.
    println!();
    for word in std::env::args().skip_while(|word| word != "--").skip(1) {
        println!("WORD[{word}]");
    }
}

/// The shim that npm would make for a program that is this test program: the `.cmd` hands what it is given (`%*`) to it as it is, and a `.ps1` beside it says that it is the wrong one.
#[cfg(windows)]
fn the_shim_that_prints(folder: &Path) {
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let cmd = format!("@echo off\r\nset {PRINTS}=1\r\n\"{}\" --exact {module}::the_words_that_a_shim_was_given --nocapture --test-threads=1 -- %*\r\n", program.display());
    std::fs::write(folder.join(format!("{SHIM}.cmd")), cmd).unwrap();
    std::fs::write(folder.join(format!("{SHIM}.ps1")), "'WRONG DOOR: the ps1 of the shim ran'\r\n").unwrap();
}

/// A session whose pane is the real `shell`, with `folder` on the PATH of what it runs: what is launched is run at once and its screen is what the pane shows, as the stand-ins of the other tests of this
/// verb show a pane (the prompt and the echo of the line first, no space at the end of a row).
#[cfg(windows)]
struct RealPane {
    shell: PathBuf,
    folder: PathBuf,
    screen: String,
    code: i32,
    typed: Vec<String>,
}

#[cfg(windows)]
impl RealPane {
    fn of(shell: &Path, folder: &Path) -> RealPane {
        RealPane { shell: shell.to_path_buf(), folder: folder.to_path_buf(), screen: String::new(), code: -1, typed: Vec::new() }
    }

    fn run(&mut self, line: &str) {
        use std::io::Read as _;
        use std::os::windows::process::CommandExt as _;
        let (mut reader, writer) = std::io::pipe().expect("a pipe");
        let mut command = std::process::Command::new(&self.shell);
        match dialect_of(&self.shell) {
            Dialect::Cmd => command.args(["/d", "/s", "/c"]).raw_arg(format!("\"{line}\"")),
            _ => command.args(["-NoProfile", "-NoLogo", "-Command", line]),
        };
        let before = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(std::iter::once(self.folder.clone()).chain(std::env::split_paths(&before))).expect("a PATH");
        command.env("PATH", path).stdin(std::process::Stdio::null()).stdout(writer.try_clone().expect("the pipe is shared")).stderr(writer);
        let mut child = command.spawn().expect("the shell starts");
        // The command holds the writing ends of the pipe until it is dropped: the reading ends when the shell has gone and they are all closed.
        drop(command);
        let mut wrote = Vec::new();
        reader.read_to_end(&mut wrote).expect("what the shell wrote");
        self.code = child.wait().expect("the shell ends").code().unwrap_or(-1);
        let rows: String = String::from_utf8_lossy(&wrote).replace("\r\n", "\n").lines().map(|row| format!("{}\n", row.trim_end())).collect();
        self.screen = format!("> {line}\n{rows}");
    }
}

#[cfg(windows)]
impl Panes for RealPane {
    fn launch(&mut self, launch: Launch) -> Result<u32, String> {
        let line = launch.input.expect("a line is typed").trim_end_matches('\r').to_string();
        self.run(&line);
        self.typed.push(line);
        Ok(1)
    }

    fn wait_for_end(&mut self, _: u32, _: Option<Duration>) -> Result<Option<i32>, String> {
        Ok(Some(self.code))
    }

    fn text(&mut self, _: u32, rows: usize) -> Result<String, String> {
        let all: Vec<&str> = self.screen.lines().collect();
        Ok(all[all.len().saturating_sub(rows)..].iter().map(|row| format!("{row}\n")).collect())
    }

    fn close(&mut self, _: u32) {}

    fn program(&mut self, _: u32) -> Option<String> {
        Some(self.shell.to_string_lossy().into_owned())
    }
}

/// The PowerShells of this computer: Windows PowerShell, which every Windows has, and PowerShell 7 where `pwsh` is on the PATH.
#[cfg(windows)]
fn powershells() -> Vec<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut found = vec![root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")];
    if let Some(path) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&path).map(|folder| folder.join("pwsh.exe")).filter(|file| file.is_file()).take(1));
    }
    found.retain(|file| file.is_file());
    assert!(!found.is_empty(), "no PowerShell on this computer");
    found
}

/// What `cursio run -- WORDS` comes to in a pane that is the real `shell`, where `folder` holds the shim and is on the PATH of the shell and among the folders that programs are looked for in (the test
/// put it first, `programs_first`): the words are typed as `run_command` types them (the line for the shell that the pane is taken to have), the pane is started as `started` starts it, and the run is
/// read as `finish` reads it. What the shim printed is returned, with what the pane showed and the code.
#[cfg(windows)]
fn run_through(shell: &Path, folder: &Path, words: &[&str]) -> (Vec<String>, String, i32) {
    let words = said(words);
    let guessed = dialect_of(shell);
    let (_, typed) = line_for_dialect(guessed, &words, &marks()).expect("the words have a spelling for this shell");
    let mut pane = RealPane::of(shell, folder);
    let number = started(&mut pane, Launch { input: Some(typed), ..Launch::default() }, &words, &marks(), guessed).expect("the pane starts");
    let ran = finish(&mut pane, number, &marks(), Some(Duration::from_secs(60))).expect("the run ends");
    let printed = ran.output.lines().filter_map(|row| row.strip_prefix("WORD[")?.strip_suffix(']')).map(str::to_string).collect();
    (printed, format!("{}\n{}", pane.typed.join("\n"), ran.output), ran.exit)
}

/// The shim's name and then the words.
#[cfg(windows)]
fn with_the_shim(words: &[&'static str]) -> Vec<&'static str> {
    let mut all = vec![SHIM];
    all.extend(words);
    all
}

#[cfg(windows)]
#[test]
fn a_shim_of_npm_runs_in_a_pane_of_cmd_with_each_word_as_it_was_typed() {
    let first = crate::testkit::programs_first::with(&[]);
    the_shim_that_prints(first.folder());
    let words = ["one two", "say \"hi\"", r"C:\Program Files\x\", r"plain\back", "a&b", "a;b", "100%", "it's", "--flag=1"];
    let (printed, shown, exit) = run_through(&crate::os_shell::cmd_program(), first.folder(), &with_the_shim(&words));
    assert_eq!(exit, 0, "{shown}");
    assert_eq!(printed, words, "each word arrives as it was typed: {shown}");
}

#[cfg(windows)]
#[test]
fn a_shim_of_npm_with_a_ps1_beside_it_runs_its_cmd_in_a_pane_of_powershell_with_each_word_as_it_was_typed() {
    let first = crate::testkit::programs_first::with(&[]);
    the_shim_that_prints(first.folder());
    // The two PowerShells hand a `"` over in two ways, and a space and a trailing backslash together too: these words are refused for a program that PowerShell starts (`powershell_quoted`), and a
    // shim has them by `cmd`, which reads them from one string. The words that have a spelling for both are typed as they were.
    let words = ["one two", r"C:\Program Files\x", r"plain\back", "a&b", "a;b", "100%", "it's", "--flag=1"];
    for shell in powershells() {
        let (printed, shown, exit) = run_through(&shell, first.folder(), &with_the_shim(&words));
        assert!(!shown.contains("WRONG DOOR"), "{shell:?}: PowerShell took the `.ps1` of the shim, which a computer that has not allowed scripts refuses to run: {shown}");
        assert_eq!(exit, 0, "{shell:?}: {shown}");
        assert_eq!(printed, words, "{shell:?}: each word arrives as it was typed: {shown}");
    }
}

#[cfg(windows)]
#[test]
fn a_line_of_two_commands_that_and_and_joins_runs_in_each_powershell_and_goes_through_the_shim() {
    let first = crate::testkit::programs_first::with(&[]);
    the_shim_that_prints(first.folder());
    let line = format!("{SHIM} first && {SHIM} second");
    for shell in powershells() {
        let (printed, shown, exit) = run_through(&shell, first.folder(), &[line.as_str()]);
        assert!(!shown.contains("WRONG DOOR") && !shown.contains("not a valid statement separator"), "{shell:?}: {shown}");
        assert_eq!(exit, 0, "{shell:?}: {shown}");
        assert_eq!(printed, ["first", "second"], "{shell:?}: the second runs after the first went well: {shown}");
    }
}
