//! What a program is given when a pane starts it (`spawn`): each word of the command as an argument of its own, as it was written and in the place where it stood; the folder
//! it works in, which no word changes; the code it ends with; and what a start that cannot be made says. The program is the stand-in of `testkit::argv_echo` (this test program,
//! started again by a name in a scratch folder), which writes what Windows gave it into a file as units of 16 bits, so what is compared is what the program holds and not what a
//! console shows. Nothing is typed into a console and no shell reads a word, but for the `cmd` that Windows puts in front of a batch file (the form in which npm installs a
//! program), which reads the line before the program does and is the one place where a word can be taken for a command.

use super::win::{Process, WinPtyHandle, spawn};
use super::win_tests::{MAKING_A_CONSOLE, ended_within, environment};
use crate::testkit::argv_echo::{self, Said};
use crate::testkit::scratch::Scratch;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::Duration;

fn own(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Starts `program` as a pane starts its program, with the words of `payload` after what makes it the stand-in, in `cwd` where one is given, saying what it was started with in `out`
/// and ending with `exit` where one is given.
fn start(program: &str, payload: &[String], cwd: Option<&Path>, out: &Path, exit: Option<u32>) -> std::io::Result<(Process, WinPtyHandle)> {
    start_with(program, payload, cwd, out, exit, &[])
}

/// `start`, with the variables `more` set for the program as well.
fn start_with(program: &str, payload: &[String], cwd: Option<&Path>, out: &Path, exit: Option<u32>, more: &[(&str, &str)]) -> std::io::Result<(Process, WinPtyHandle)> {
    let mut environment = environment();
    environment.extend(more.iter().map(|(name, value)| (OsString::from(name), OsString::from(value))));
    environment.extend(argv_echo::variables(out, exit).into_iter().map(|(name, value)| (OsString::from(name), OsString::from(value))));
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`).
    let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
    spawn(program, &argv_echo::arguments(payload), cwd, &environment, 120, 30)
}

/// What the stand-in was started with, and the code that it ended with.
struct Ran {
    said: Said,
    code: u32,
}

/// Starts the stand-in `program`, waits for it to end, and gives what it said.
fn run(program: &Path, payload: &[String], cwd: Option<&Path>, out: &Path, exit: Option<u32>) -> Ran {
    let _ = std::fs::remove_file(out);
    let (mut process, handle) = match start(&program.to_string_lossy(), payload, cwd, out, exit) {
        Ok(started) => started,
        Err(error) => panic!("the stand-in {} was not started: {error}", program.display()),
    };
    let status = ended_within(&mut process, Duration::from_secs(60)).unwrap_or_else(|| panic!("the stand-in {} did not end", program.display()));
    drop(handle);
    Ran { said: argv_echo::said_in(out), code: status.code().map_or(u32::MAX, |code| code as u32) }
}

/// Whether two paths name the same place as Windows spells it (the case of a letter is not a difference).
fn same_place(one: &Path, other: &Path) -> bool {
    one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}

/// The groups of words of the corpus of the stand-in, each a start of its own.
fn groups() -> Vec<(&'static str, Vec<String>)> {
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
    ]
}

#[test]
fn each_word_of_a_command_is_one_argument_as_it_was_written_and_stands_where_it_stood() {
    let scratch = Scratch::new("args words");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe");
    let out = folder.join("said.json");
    let mut wrong = Vec::new();
    for (what, words) in groups() {
        let mut backwards = words.clone();
        backwards.reverse();
        // Each word has two other neighbours the second time, and a word that ended its line the first time begins it.
        for (way, payload) in [("in order", words), ("backwards", backwards)] {
            let ran = run(&program, &payload, Some(&folder), &out, None);
            if let Some(difference) = argv_echo::first_difference(ran.said.words(), &payload) {
                wrong.push(format!("{what}, {way}, as the standard library reads the line: {difference}"));
            }
            if let Some(difference) = argv_echo::first_difference(ran.said.by_the_system.as_deref().unwrap_or_default(), &payload) {
                wrong.push(format!("{what}, {way}, as CommandLineToArgvW reads the line: {difference}"));
            }
            if ran.code != 0 {
                wrong.push(format!("{what}, {way}: the program ended with {}", ran.code));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(argv_echo::canary_files(&folder), Vec::<String>::new(), "a word was run as a command");
}

#[test]
fn an_empty_word_is_an_argument_of_its_own_wherever_it_stands() {
    let scratch = Scratch::new("args empty");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe");
    let out = folder.join("said.json");
    let cases: Vec<(&str, Vec<String>)> = vec![
        ("no word", vec![]),
        ("one", own(&[""])),
        ("two", own(&["", ""])),
        ("three", own(&["", "", ""])),
        ("at the end", own(&["a", ""])),
        ("at the front", own(&["", "a"])),
        ("between two", own(&["a", "", "b"])),
        ("round a word", own(&["", "a", ""])),
        ("round a dash and a blank", own(&["", "-", " ", ""])),
        ("next to a quote", own(&["\"", "", "\""])),
        ("next to a backslash", own(&["\\", "", "\\"])),
        ("between words with blanks", own(&["a b", "", "c d"])),
        ("after a word that has a blank and ends in a backslash", own(&["a b\\", "", "c"])),
        ("sixty of them", vec![String::new(); 60]),
        ("every third of forty", (0..40).map(|at| if at % 3 == 0 { String::new() } else { format!("w{at}") }).collect()),
    ];
    let mut wrong = Vec::new();
    for (what, payload) in cases {
        let ran = run(&program, &payload, Some(&folder), &out, None);
        if let Some(difference) = argv_echo::first_difference(ran.said.words(), &payload) {
            wrong.push(format!("{what}: {difference}"));
        }
        if let Some(difference) = argv_echo::first_difference(ran.said.by_the_system.as_deref().unwrap_or_default(), &payload) {
            wrong.push(format!("{what}, as CommandLineToArgvW reads the line: {difference}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_line_that_is_nearly_as_long_as_windows_takes_is_given_whole() {
    let scratch = Scratch::new("args long");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe");
    let out = folder.join("said.json");
    // One word of thirty thousand letters, and a thousand words of twenty-nine: the line is under the 32 767 units that `CreateProcessW` takes in both.
    let one = vec!["x".repeat(30_000)];
    let many: Vec<String> = (0..1000).map(|at| format!("word-{at:04}-{}", "y".repeat(20))).collect();
    for (what, payload) in [("one long word", one), ("a thousand words", many)] {
        let ran = run(&program, &payload, Some(&folder), &out, None);
        assert_eq!(argv_echo::first_difference(ran.said.words(), &payload), None, "{what}");
    }
}

#[test]
fn text_of_every_script_is_given_as_it_was_and_so_are_the_path_of_the_program_and_the_folder_it_works_in() {
    let scratch = Scratch::new("args text");
    let base = scratch.create().to_path_buf();
    let out = base.join("said.json");
    // Where the program stands and works: a name with Cyrillic, a blank, an emoji (two units) and the signs that a shell reads, which nothing reads here; Cyrillic alone; an emoji alone;
    // Japanese with a letter of the second plane; two kinds of blank that are no space.
    let names = ["Мои программы \u{1f600} (x86) & ^ ! ' [a] #1 100%", "папка с пробелом", "\u{1f600}", "日本語 \u{20bb7}", "no\u{a0}break and\u{3000}wide blanks"];
    let mut wrong = Vec::new();
    for name in names {
        let folder = base.join(name);
        let program = argv_echo::place(&folder.join("bin dir"), &format!("echo {name}.exe"));
        let mut payload = own(argv_echo::TEXT);
        payload.extend([folder.display().to_string(), program.display().to_string(), "C:\\Users\\Иван Зуев\\".to_string()]);
        let ran = run(&program, &payload, Some(&folder), &out, None);
        if let Some(difference) = argv_echo::first_difference(ran.said.words(), &payload) {
            wrong.push(format!("{name:?}: {difference}"));
        }
        if !same_place(&ran.said.program, &program) {
            wrong.push(format!("{name:?}: the program says that it was started by {}, not {}", ran.said.program.display(), program.display()));
        }
        if !same_place(&ran.said.folder, &folder) {
            wrong.push(format!("{name:?}: the program works in {}, not in {}", ran.said.folder.display(), folder.display()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_folder_the_program_works_in_is_the_one_it_was_given_and_no_word_changes_it() {
    let scratch = Scratch::new("args folder");
    let base = scratch.create().to_path_buf();
    let program = argv_echo::place(&base.join("bin"), "echo.exe");
    let out = base.join("said.json");
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("a folder to point at");
    // Words that a shell, a tool or a person reads as "go there": none is read by anybody here.
    let mut payload = own(&["cd", "..", "/d", "C:\\", "pushd", "--cwd", "--workdir=C:\\Windows", "-C", "C:\\Windows", "\\\\?\\C:\\", "..\\..", "&&", "cd", "\\", "%CD%", "%~dp0", "~", "./", ".\\"]);
    payload.extend([elsewhere.display().to_string(), format!("--cwd={}", elsewhere.display()), format!("cd /d \"{}\"", elsewhere.display())]);
    let mut wrong = Vec::new();
    for name in ["plain", "папка с пробелом", "\u{1f600} emoji", "a b\\c d", "trailing dot and blank", "100% & ^ ! ( ) ' #"] {
        let folder = base.join(name);
        std::fs::create_dir_all(&folder).expect("a folder to work in");
        let ran = run(&program, &payload, Some(&folder), &out, None);
        if !same_place(&ran.said.folder, &folder) {
            wrong.push(format!("{name:?}: the program works in {}, not in {}", ran.said.folder.display(), folder.display()));
        }
        if let Some(difference) = argv_echo::first_difference(ran.said.words(), &payload) {
            wrong.push(format!("{name:?}: {difference}"));
        }
    }
    // The folder that a word names is not entered for the program either, whichever folder it began in.
    let ran = run(&program, &payload, Some(&elsewhere), &out, None);
    assert!(same_place(&ran.said.folder, &elsewhere), "{}", ran.said.folder.display());
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_code_a_program_ends_with_is_the_code_that_is_read_whatever_it_is() {
    let scratch = Scratch::new("args exit");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe");
    let out = folder.join("said.json");
    let mut wrong = Vec::new();
    for code in [0_u32, 1, 2, 7, 42, 255, 256, 1000, 0x7fff_ffff, 0x8000_0000, 0xC000_0005, 0xC000_013A, u32::MAX] {
        let ran = run(&program, &own(&["a b", ""]), Some(&folder), &out, Some(code));
        if ran.code != code {
            wrong.push(format!("the program ended with {code:#x} and {:#x} was read", ran.code));
        }
        // What it was given and said is there whatever its code: the start that failed is told by the code and nothing was sent after it.
        if argv_echo::first_difference(ran.said.words(), &own(&["a b", ""])).is_some() {
            wrong.push(format!("with the code {code:#x} the program was given {:?}", ran.said.words()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A start that is to be refused: the error that it gave, and the proof that nothing ran (the stand-in said nothing). A start that was made is said as a problem, and its program is waited for.
fn refused(program: &str, payload: &[String], cwd: Option<&Path>, out: &Path) -> Result<std::io::Error, String> {
    let _ = std::fs::remove_file(out);
    match start(program, payload, cwd, out, None) {
        Err(error) if out.exists() => Err(format!("the start was refused ({error}) and the program said something all the same")),
        Err(error) => Ok(error),
        Ok((mut process, handle)) => {
            let ended = ended_within(&mut process, Duration::from_secs(30));
            let said = out.exists().then(|| argv_echo::said_in(out));
            drop(handle);
            let _ = process.kill();
            Err(format!("a program was started (it ended: {}) and was given {:?}", ended.is_some(), said.map(|said| (said.words, said.line))))
        }
    }
}

#[test]
fn a_start_that_cannot_be_made_is_an_error_that_has_words_and_starts_nothing() {
    let scratch = Scratch::new("args errors");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe").display().to_string();
    let out = folder.join("said.json");
    let text_file = folder.join("not a program.exe");
    std::fs::write(&text_file, "this is a text and no program").expect("a file that is no program");
    let a_folder = folder.join("a folder.exe");
    std::fs::create_dir_all(&a_folder).expect("a folder with the name of a program");
    let nowhere = folder.join("nowhere");
    let missing = folder.join("no such folder").join("echo.exe").display().to_string();
    let cases: Vec<(&str, String, Vec<String>, Option<PathBuf>)> = vec![
        ("a program that is not there", missing, vec![], Some(folder.clone())),
        ("a folder in place of the program", a_folder.display().to_string(), vec![], Some(folder.clone())),
        ("a text in place of the program", text_file.display().to_string(), vec![], Some(folder.clone())),
        ("no name for the program", String::new(), own(&["a"]), Some(folder.clone())),
        ("a folder to work in that is not there", program.clone(), vec![], Some(nowhere)),
        ("a folder to work in that is a file", program.clone(), vec![], Some(text_file.clone())),
        ("a line that is longer than Windows takes", program.clone(), vec!["x".repeat(40_000)], Some(folder.clone())),
        ("a thousand words that together are longer than Windows takes", program.clone(), (0..1000).map(|_| "z".repeat(40)).collect(), Some(folder.clone())),
    ];
    let mut wrong = Vec::new();
    for (what, program, payload, cwd) in cases {
        match refused(&program, &payload, cwd.as_deref(), &out) {
            Ok(error) => {
                let words = crate::io_words::why(&error);
                if words.is_empty() || words.contains("os error") {
                    wrong.push(format!("{what}: the error has no words of its own: {words:?} ({error:?})"));
                }
            }
            Err(problem) => wrong.push(format!("{what}: {problem}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_nul_in_a_word_is_an_error_and_the_line_is_not_cut_short_at_it() {
    let scratch = Scratch::new("args nul");
    let folder = scratch.create().to_path_buf();
    let program = argv_echo::place(&folder.join("bin"), "echo.exe").display().to_string();
    let out = folder.join("said.json");
    let cases: Vec<(&str, String, Vec<String>)> = vec![
        ("in the middle of an argument", program.clone(), own(&["a\0b", "c"])),
        ("alone", program.clone(), own(&["\0"])),
        ("at the end of the last", program.clone(), own(&["abc\0"])),
        ("at the front of one", program.clone(), own(&["first", "\0second", "third"])),
        ("in the program", format!("{program}\0.exe"), own(&["a"])),
    ];
    let mut wrong = Vec::new();
    for (what, program, payload) in cases {
        match refused(&program, &payload, Some(&folder), &out) {
            Ok(error) if error.kind() == ErrorKind::InvalidInput => {}
            Ok(error) => wrong.push(format!("{what}: the error is {:?}, and is not one of an input that cannot be given", error.kind())),
            Err(problem) => wrong.push(format!("{what}: {problem}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---- a batch file: the program that npm gives, which Windows starts through `cmd` ---------------------------------------------------------------------

/// A batch file as npm writes one for a program (`claude.cmd`): the stand-in is beside it, it runs it with the words that the batch file was given as they stand on its line
/// (`%*`), and it ends with the code of that. `extension` is the one of the file (`cmd`, `bat`).
fn shim(folder: &Path, extension: &str) -> PathBuf {
    let place = folder.join("shim dir");
    argv_echo::place(&place, "echo.exe");
    let file = place.join(format!("agent.{extension}"));
    std::fs::write(&file, "@echo off\r\n\"%~dp0echo.exe\" %*\r\nexit /b %errorlevel%\r\n").expect("a batch file");
    file
}

/// The words that a batch file is given in these tests: what `cmd` reads as more than a letter (a command after this one, a pipe, a redirect, a group, a caret, a percent sign, a bang, a quote),
/// a blank, a backslash at the end, a URL, text of other scripts, and what would make a file if it were run.
fn for_a_batch_file() -> Vec<String> {
    let mut words = own(&[
        "a&b",
        "a|b",
        "a<b",
        "a>b",
        "a^b",
        "a(b)",
        "(",
        ")",
        "&",
        "&&",
        "|",
        "||",
        ">",
        "<",
        "^",
        "a b",
        "a  b",
        "C:\\Program Files (x86)\\a b\\",
        "C:\\dir\\",
        "a\\",
        "x y\\",
        "\"",
        "a\"b",
        "say \"hi\" & bye",
        "x\" & echo no & \"y",
        "\\\"",
        "50%",
        "%CURSIO_NO_SUCH_VARIABLE%",
        "!",
        "a!b",
        ",",
        ";",
        "=",
        "a,b;c=d",
        "'",
        "`",
        "~",
        "http://host/path?a=1&b=2",
        "https://example.com/a b?q=c&d=e",
        "Привет мир",
        "a\u{1f600}b & \u{1f600}",
        "",
        "a\nb",
        "a\rb",
    ]);
    words.extend(argv_echo::canaries());
    words
}

#[test]
fn a_batch_file_is_given_a_word_as_it_was_written_or_the_start_is_refused_and_no_word_is_run() {
    let scratch = Scratch::new("args batch");
    let folder = scratch.create().to_path_buf();
    let out = folder.join("said.json");
    let mut wrong = Vec::new();
    for extension in ["cmd", "bat", "CMD"] {
        let file = shim(&folder, extension);
        let program = file.display().to_string();
        let mut accepted = Vec::new();
        // The file that npm writes is a `.cmd`, and every word is tried on it; the other two spellings of what Windows runs through `cmd` get the words that are worst for it.
        let words = if extension == "cmd" { for_a_batch_file() } else { own(&["a&b", "x\" & echo no & \"y", "a b\\", "50%", "", "Привет мир", "a\nb"]) };
        for word in words {
            let payload = std::slice::from_ref(&word);
            let _ = std::fs::remove_file(&out);
            match start(&program, payload, Some(&folder), &out, None) {
                Err(error) => {
                    if error.kind() != ErrorKind::InvalidInput || out.exists() {
                        wrong.push(format!(".{extension} {word:?}: the start failed as {:?} ({error})", error.kind()));
                    }
                }
                Ok((mut process, handle)) => {
                    let ended = ended_within(&mut process, Duration::from_secs(60));
                    drop(handle);
                    let _ = process.kill();
                    if ended.is_none() || !out.exists() {
                        wrong.push(format!(".{extension} {word:?}: the program did not say what it was given (it ended: {})", ended.is_some()));
                    } else if let Some(difference) = argv_echo::first_difference(argv_echo::said_in(&out).words(), payload) {
                        wrong.push(format!(".{extension} {word:?}: {difference}"));
                    } else {
                        accepted.push(word);
                    }
                }
            }
        }
        // The words that were taken, together and backwards: each next to others than the ones it had.
        if extension == "cmd" && !accepted.is_empty() {
            let mut backwards = accepted.clone();
            backwards.reverse();
            for (way, payload) in [("in order", accepted.clone()), ("backwards", backwards)] {
                let ran = run(&file, &payload, Some(&folder), &out, Some(3));
                if let Some(difference) = argv_echo::first_difference(ran.said.words(), &payload) {
                    wrong.push(format!(".{extension}, the words that were taken, {way}: {difference}"));
                }
                if ran.code != 3 {
                    wrong.push(format!(".{extension}, {way}: the code of the program is 3 and the batch file ended with {}", ran.code));
                }
            }
        }
    }
    assert_eq!(argv_echo::canary_files(&folder), Vec::<String>::new(), "a word was run as a command");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_word_with_the_name_of_a_variable_that_is_set_reaches_a_batch_file_as_it_was_written() {
    // `cmd` reads `%NAME%` wherever it stands, in quotes too, and a name that is set would be put in as its value. The line of a batch file writes each `%` so that it is not (`launch`), so the word is the
    // word and not what the variable says; and what the value says (a command after this one, a pipe, a redirect) is run by nothing, which the file that it would make shows.
    let scratch = Scratch::new("args percent");
    let folder = scratch.create().to_path_buf();
    let file = shim(&folder, "cmd");
    let out = folder.join("said.json");
    let value = "x & echo x>canary-21.txt | echo y";
    let payload = own(&["before %CURSIO_ARGV_VALUE% after", "%CURSIO_ARGV_VALUE%", "%CD%", "%COMSPEC%", "100%"]);
    let (mut process, handle) = start_with(&file.to_string_lossy(), &payload, Some(&folder), &out, None, &[("CURSIO_ARGV_VALUE", value)]).expect("the batch file starts");
    let ended = ended_within(&mut process, Duration::from_secs(60));
    drop(handle);
    let _ = process.kill();
    assert!(ended.is_some() && out.exists(), "the program did not say what it was given (it ended: {})", ended.is_some());
    assert_eq!(argv_echo::first_difference(argv_echo::said_in(&out).words(), &payload), None);
    assert_eq!(argv_echo::canary_files(&folder), Vec::<String>::new(), "what a variable says was run as a command");
}
