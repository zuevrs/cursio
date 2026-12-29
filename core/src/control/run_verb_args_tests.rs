//! What a command that `cursio run` types for `cmd` and for PowerShell hands to the program: each word as the program reads it from its command line, in its place, and nothing that a word
//! says is run. The program is the stand-in of `testkit::argv_echo` (this test program, started again, which writes the words that Windows gave it and the folder it works in into a file), where
//! the commands of a person were. The lines are the ones that `run` types (`cmd_command_line` and `typed_for_cmd`, `powershell_command_line` and `typed_for_powershell`, and `shim_line` for the
//! `.cmd` that npm leaves for a program), run by the real `cmd` and the real Windows PowerShell as they read a line that was typed: no pane, no session server, no agent. Each word that a
//! spelling can hand over arrives as it was written; a word that it cannot is refused for it (`powershell_quoted`, a control character) and is not in the groups that are run. PowerShell 7 and
//! Git Bash are not tried here: neither is on this machine.

use super::*;
use crate::testkit::argv_echo::{self, Said};
use crate::testkit::scratch::Scratch;
use std::os::windows::process::CommandExt as _;

fn marks() -> Marks {
    Marks::new("c0ffee2")
}

fn own(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The first of what a shell wrote, for the message of a test that failed.
fn shown(wrote: &str) -> String {
    wrote.trim().chars().take(400).collect()
}

/// The name that the shim is found by: a bare name, as a command of a person names a program that npm installed.
const SHIM: &str = "cursio-argv-shim";

/// The folders of a test: where the stand-in stands (a name with Cyrillic, a blank, and the signs that `cmd` reads as its own, which are in a folder of a person as `Program Files (x86)` and
/// `Tom & Jerry` are), where its shim stands (a batch file that runs the stand-in beside it with the words that it was given, and is on the PATH of the shell), and where the shell works.
struct Setup {
    _scratch: Scratch,
    folder: PathBuf,
    exe: PathBuf,
    shims: PathBuf,
    out: PathBuf,
}

impl Setup {
    fn new(name: &str) -> Setup {
        let scratch = Scratch::new(name);
        let base = scratch.create().to_path_buf();
        let folder = base.join("work folder");
        std::fs::create_dir_all(&folder).expect("a folder to work in");
        let exe = argv_echo::place(&base.join("Мои программы (x86) & ^ ' !"), "эхо слов.exe");
        let shims = base.join("shim folder");
        argv_echo::place(&shims, "echo.exe");
        std::fs::write(shims.join(format!("{SHIM}.cmd")), "@echo off\r\n\"%~dp0echo.exe\" %*\r\nexit /b %errorlevel%\r\n").expect("a batch file");
        let out = base.join("said.json");
        Setup { _scratch: scratch, folder, exe, shims, out }
    }

    /// Where the bare name of the shim is: the file that npm leaves.
    fn found(&self) -> impl Fn(&str) -> Option<PathBuf> + '_ {
        move |name| (name == SHIM).then(|| self.shims.join(format!("{SHIM}.cmd")))
    }
}

/// How a command is spelt and run: the stand-in itself or its shim, typed into a pane of `cmd` or of Windows PowerShell.
#[derive(Clone, Copy, Debug)]
enum Way {
    CmdProgram,
    CmdShim,
    PowerShellProgram,
    PowerShellShim,
}

const ALL_WAYS: [Way; 4] = [Way::CmdProgram, Way::CmdShim, Way::PowerShellProgram, Way::PowerShellShim];

impl Way {
    fn is_cmd(self) -> bool {
        matches!(self, Way::CmdProgram | Way::CmdShim)
    }

    /// Whether `cmd` reads the line on the way: where it types the line itself, and where PowerShell hands the shim's line to `cmd` (`cmd /d /s /c`). `cmd` reads `%NAME%` of a variable that is set
    /// wherever it stands, in quotes too.
    fn reads_percent(self) -> bool {
        !matches!(self, Way::PowerShellProgram)
    }

    /// The word that names the program in the command.
    fn program(self, setup: &Setup) -> String {
        match self {
            Way::CmdProgram | Way::PowerShellProgram => setup.exe.display().to_string(),
            Way::CmdShim | Way::PowerShellShim => SHIM.to_string(),
        }
    }

    /// What `run` types for the command with `payload` after what makes the program the stand-in; `Err` where the spelling refuses a word.
    fn typed(self, setup: &Setup, payload: &[String]) -> Result<String, String> {
        let mut words = vec![self.program(setup)];
        words.extend(argv_echo::arguments(payload));
        match self {
            Way::CmdProgram | Way::CmdShim => typed_for_cmd(&cmd_command_line(&words), &marks()),
            Way::PowerShellProgram => typed_for_powershell(&powershell_command_line(&words)?, &marks()),
            Way::PowerShellShim => shim_line(Dialect::PowerShell, &words, &marks(), &setup.found(), &|_: &str| false).expect("a shim is spelt for PowerShell"),
        }
    }

    /// Runs the typed line in the real shell as it reads a line that was typed, with the stand-in told where to say what it was given and to end with the code 3, in the folder of the test, the
    /// shim's folder first on the PATH, and the variables `more`. The code of the shell, what it wrote, and what the stand-in said (None where it said nothing).
    fn run(self, setup: &Setup, typed: &str, more: &[(&str, &str)]) -> (i32, String, Option<Said>) {
        let _ = std::fs::remove_file(&setup.out);
        let line = typed.trim_end_matches('\r');
        let mut command = if self.is_cmd() {
            let mut command = std::process::Command::new(crate::os_shell::cmd_program());
            command.args(["/d", "/s", "/c"]).raw_arg(format!("\"{line}\""));
            command
        } else {
            let mut command = std::process::Command::new(windows_powershell());
            command.args(["-NoProfile", "-NoLogo", "-Command", line]);
            command
        };
        let before = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(std::iter::once(setup.shims.clone()).chain(std::env::split_paths(&before))).expect("a PATH");
        command.env("PATH", path).envs(more.iter().copied()).envs(argv_echo::variables(&setup.out, Some(3))).current_dir(&setup.folder).stdin(std::process::Stdio::null());
        let ran = command.output().expect("the shell starts");
        let wrote = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        (ran.status.code().unwrap_or(-1), wrote, setup.out.exists().then(|| argv_echo::said_in(&setup.out)))
    }
}

/// Windows PowerShell, which every Windows has.
fn windows_powershell() -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let shell = root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    assert!(shell.is_file(), "no Windows PowerShell on this computer");
    shell
}

/// What `cmd` makes of the names that these words have that are variables that are set (it reads `%NAME%` wherever it stands, in quotes too, and no spelling of `run` stops it): the value of
/// `COMSPEC`, which every Windows has, and `CD`, the folder that the shell works in. A word with no such name in it is as it was.
fn after_cmd(word: &str, folder: &Path) -> String {
    word.replace("%COMSPEC%", &std::env::var("COMSPEC").expect("a Windows has COMSPEC")).replace("%CD%", &folder.to_string_lossy())
}

/// The groups of words that are run.
fn groups() -> Vec<(&'static str, Vec<String>)> {
    let mut folder_changes = own(&["cd", "..", "/d", "C:\\", "pushd", "--cwd", "--workdir=C:\\Windows", "-C", "C:\\Windows", "..\\..", "&&", "cd", "\\", "%CD%", "%~dp0", "~", "./", ".\\"]);
    folder_changes.push("cd /d C:\\Windows & echo no".to_string());
    folder_changes.push("; Set-Location C:\\Windows".to_string());
    vec![
        ("edges", own(argv_echo::EDGES)),
        ("blanks", own(argv_echo::SPACES)),
        ("backslashes", own(argv_echo::BACKSLASHES)),
        ("quotes", own(argv_echo::QUOTES)),
        ("text", own(argv_echo::TEXT)),
        ("signs of a shell", own(argv_echo::PUNCTUATION)),
        ("percent signs", own(argv_echo::PERCENTS)),
        ("control characters", own(argv_echo::CONTROLS)),
        ("words that would make a file", argv_echo::canaries()),
        ("words that look like a change of folder", folder_changes),
        ("an empty word between others", own(&["a", "", "b", "", ""])),
    ]
}

/// Whether the spelling for `way` refuses `word` by its own rules: an empty word, one with a `"`, or one with a blank and a backslash at the end, for a program that PowerShell starts
/// (`powershell_quoted`: Windows PowerShell and PowerShell 7 hand them over in two ways), and a control character for every spelling (the console would read it as a key).
fn is_refused(way: Way, word: &str) -> bool {
    let control = word.chars().any(|letter| letter.is_ascii_control());
    match way {
        Way::CmdProgram | Way::CmdShim | Way::PowerShellShim => control,
        Way::PowerShellProgram => control || word.is_empty() || word.contains('"') || (word.ends_with('\\') && word.contains(char::is_whitespace)),
    }
}

fn same_place(one: &Path, other: &Path) -> bool {
    one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}

/// Every word of every group through `way`: the refused ones are the ones that the spelling's own rules refuse, the rest arrive whole and in their places (in order and backwards), the shell
/// ends with the code of the program, the program works in the folder it was started in, and no word made a file.
fn through(way: Way, name: &str) {
    let setup = Setup::new(name);
    let mut wrong = Vec::new();
    for (what, words) in groups() {
        let (mut taken, mut refused) = (Vec::new(), Vec::new());
        for word in &words {
            match way.typed(&setup, std::slice::from_ref(word)) {
                Ok(_) => taken.push(word.clone()),
                Err(_) => refused.push(word.clone()),
            }
        }
        for word in &words {
            let (spelling, rules) = (refused.contains(word), is_refused(way, word));
            if spelling != rules {
                wrong.push(format!("{way:?}, {what}: {word:?} is {} by the spelling and by its rules {}", if spelling { "refused" } else { "taken" }, if rules { "refused" } else { "taken" }));
            }
        }
        if taken.is_empty() {
            continue;
        }
        let mut backwards = taken.clone();
        backwards.reverse();
        for (order, payload) in [("in order", taken), ("backwards", backwards)] {
            let typed = way.typed(&setup, &payload).unwrap_or_else(|refused| panic!("{way:?} refused the words that it took: {refused}"));
            let (code, wrote, said) = way.run(&setup, &typed, &[]);
            let Some(said) = said else {
                wrong.push(format!("{way:?}, {what}, {order}: the program said nothing (the shell ended with {code}): {}", shown(&wrote)));
                continue;
            };
            let wanted: Vec<String> = if way.reads_percent() { payload.iter().map(|word| after_cmd(word, &setup.folder)).collect() } else { payload.clone() };
            if let Some(difference) = argv_echo::first_difference(said.words(), &wanted) {
                wrong.push(format!("{way:?}, {what}, {order}: {difference}"));
            }
            if code != 3 {
                wrong.push(format!("{way:?}, {what}, {order}: the shell ended with {code}, the program with 3: {}", shown(&wrote)));
            }
            if !same_place(&said.folder, &setup.folder) {
                wrong.push(format!("{way:?}, {what}, {order}: the program works in {}, not in {}", said.folder.display(), setup.folder.display()));
            }
        }
    }
    assert_eq!(argv_echo::canary_files(&setup.folder), Vec::<String>::new(), "{way:?}: a word was run as a command");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_word_of_a_command_typed_for_cmd_reaches_a_program_whole_and_in_its_place() {
    through(Way::CmdProgram, "run args cmd program");
}

#[test]
fn every_word_of_a_command_typed_for_cmd_reaches_the_batch_file_of_a_shim_and_the_program_behind_it_whole() {
    through(Way::CmdShim, "run args cmd shim");
}

#[test]
fn every_word_that_windows_powershell_can_be_given_reaches_a_program_whole_and_in_its_place() {
    through(Way::PowerShellProgram, "run args powershell program");
}

#[test]
fn every_word_of_a_command_typed_for_powershell_reaches_the_batch_file_of_a_shim_and_the_program_behind_it_whole() {
    through(Way::PowerShellShim, "run args powershell shim");
}

#[test]
fn a_variable_that_is_set_is_read_by_cmd_inside_quotes_and_by_no_other_spelling_and_what_it_says_is_no_command() {
    // The limit that `cmd_quoted` says it has: `%NAME%` is read by `cmd` wherever it stands. What this holds is that nothing but the value is put in: the word stays one word, and what the value says
    // (a `&`, a pipe and a redirect, in a word that is in quotes) is no command, so the file that it would make is not made. A quote in a value is the one thing that cannot be held: it is no part of
    // this value.
    let setup = Setup::new("run args percent");
    let value = "x & echo x>canary-1.txt | echo y";
    let word = "before %CURSIO_ARGV_VALUE% after".to_string();
    for way in ALL_WAYS {
        let typed = way.typed(&setup, std::slice::from_ref(&word)).expect("the word is spelt");
        let (code, wrote, said) = way.run(&setup, &typed, &[("CURSIO_ARGV_VALUE", value)]);
        let said = said.unwrap_or_else(|| panic!("{way:?}: the program said nothing (the shell ended with {code}): {}", shown(&wrote)));
        let wanted = if way.reads_percent() { format!("before {value} after") } else { word.clone() };
        assert_eq!(said.words(), [wanted], "{way:?}");
        assert_eq!(argv_echo::canary_files(&setup.folder), Vec::<String>::new(), "{way:?}: what a variable says was run");
    }
}
