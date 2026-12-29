//! Tests only, on Windows: a program that says what it was started with, for the tests of how the words of a command become the one line that Windows
//! gives a program (`os_conpty::spawn`, the lines typed for `cmd` and for PowerShell, the batch file of an npm shim). It is this test program run again, as the
//! typing tests run it for a program that reads text: a test of its own (`STAND_IN_TEST`) that does nothing in an ordinary run, and where the variable
//! `CURSIO_ARGV_ECHO` names a file it writes into it what it was started with, in the units of 16 bits that Windows holds, so that a letter outside the basic
//! plane is told as it is and not as a console shows it.
//!
//! The words that a start is tried with go after the first `--` of its line (`words`), and the stand-in tells the ones that follow it: as the standard library
//! reads the line (which is how a program of the C runtime reads it), as `CommandLineToArgvW` does, and the line as it is. It tells the folder it works in
//! and the path of its own program too. It ends with the code in `CURSIO_ARGV_ECHO_EXIT` where there is one. The program is started by a path that the test makes
//! (`place`), so the path can have a space, Cyrillic and a letter outside the basic plane in it, and nothing but this program is ever started by a test of
//! these: no user's program, no agent.

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};

/// The variable that makes this test program the stand-in, and names the file that it says what it was started with in.
const STAND_IN: &str = "CURSIO_ARGV_ECHO";
/// The code the stand-in ends with, as a number (a code that is more than `i32::MAX` is the one that Windows holds as that number).
const EXIT: &str = "CURSIO_ARGV_ECHO_EXIT";
/// What stands between the words of the stand-in's own start and the words that it is tried with.
const SEPARATOR: &str = "--";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineW() -> *const u16;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn CommandLineToArgvW(line: *const u16, count: *mut i32) -> *mut *mut u16;
}

/// The units of the text that ends with a 0, as far as that.
///
/// # Safety
/// `text` is the start of a text of units that ends with a 0.
unsafe fn units_to_the_end(text: *const u16) -> Vec<u16> {
    let mut units = Vec::new();
    let mut at = 0;
    // SAFETY: the text ends with a 0, which stops the loop, so no unit that is read is past it.
    unsafe {
        while *text.add(at) != 0 {
            units.push(*text.add(at));
            at += 1;
        }
    }
    units
}

/// The name of the stand-in as the harness of the tests is asked for it (`--exact`): the path of the test without the name of the program.
fn the_stand_in_test() -> String {
    let module = module_path!();
    let module = module.split_once("::").map_or(module, |(_, inside)| inside);
    format!("{module}::the_argv_echo_stand_in_says_what_it_was_started_with_only_where_a_test_started_it")
}

/// The stand-in. In a run of the tests it has no file to write and is over at once.
#[test]
fn the_argv_echo_stand_in_says_what_it_was_started_with_only_where_a_test_started_it() {
    let Some(out) = std::env::var_os(STAND_IN) else { return };
    let units = |text: &OsStr| -> Vec<u16> { text.encode_wide().collect() };
    let separator: Vec<u16> = SEPARATOR.encode_utf16().collect();
    let after_the_separator = |all: Vec<Vec<u16>>| -> Option<Vec<Vec<u16>>> { all.iter().position(|word| *word == separator).map(|at| all[at + 1..].to_vec()) };

    let own: Vec<Vec<u16>> = std::env::args_os().map(|word| units(&word)).collect();
    let words = after_the_separator(own);

    // SAFETY: the system's own line of this program is a text that ends with a 0, which lives as long as the program does.
    let line = unsafe { units_to_the_end(GetCommandLineW()) };
    let mut line_ended = line.clone();
    line_ended.push(0);
    let mut count = 0_i32;
    // SAFETY: `line_ended` ends with a 0 and outlives the call, `count` is a number that the call writes.
    let argv = unsafe { CommandLineToArgvW(line_ended.as_ptr(), &mut count) };
    let mut by_the_system = Vec::new();
    if !argv.is_null() {
        for at in 0..usize::try_from(count).unwrap_or(0) {
            // SAFETY: the call made `count` texts that each end with a 0, in a block that is freed once, below, after the last of them was read.
            by_the_system.push(unsafe { units_to_the_end(*argv.add(at)) });
        }
        // SAFETY: the block is the one that the call made, and nothing reads it after this.
        unsafe { LocalFree(argv.cast()) };
    }
    let by_the_system = after_the_separator(by_the_system);

    let said = serde_json::json!({
        "words": words,
        "by_the_system": by_the_system,
        "line": line,
        "folder": units(std::env::current_dir().unwrap_or_default().as_os_str()),
        "program": units(std::env::current_exe().unwrap_or_default().as_os_str()),
    });
    std::fs::write(&out, said.to_string()).expect("the stand-in writes what it was started with");
    if let Some(code) = std::env::var(EXIT).ok().and_then(|code| code.parse::<u32>().ok()) {
        std::process::exit(code as i32);
    }
}

/// What the stand-in was started with, as it said it.
#[derive(Debug)]
pub struct Said {
    /// The words after the `--`, as the standard library reads the line. None where there was no `--`.
    pub words: Option<Vec<String>>,
    /// The same words as `CommandLineToArgvW` reads them.
    pub by_the_system: Option<Vec<String>>,
    /// The line of the program as Windows holds it.
    pub line: String,
    /// The folder the program works in.
    pub folder: PathBuf,
    /// The path that the program was started by.
    pub program: PathBuf,
}

impl Said {
    /// The words after the `--`, which a test that is sure of them takes whole.
    pub fn words(&self) -> &[String] {
        self.words.as_deref().unwrap_or_else(|| panic!("the stand-in was started with no `--` in its line: {}", self.line))
    }
}

/// The text of units, where a unit that is no letter is a U+FFFD (a start that was told wrong is told wrong, and a letter that was not is not the same).
fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn units_in(value: &serde_json::Value) -> Vec<u16> {
    value.as_array().expect("units").iter().map(|unit| u16::try_from(unit.as_u64().expect("a unit")).expect("a unit of 16 bits")).collect()
}

fn words_in(value: &serde_json::Value) -> Option<Vec<String>> {
    value.as_array().map(|words| words.iter().map(|word| text(&units_in(word))).collect())
}

/// What the stand-in wrote in `out`. A test that started a stand-in that did not get as far as the end of its own start is told so: `out` is not there.
pub fn said_in(out: &Path) -> Said {
    let written = std::fs::read_to_string(out).unwrap_or_else(|error| panic!("the stand-in said nothing in {}: {error}", out.display()));
    let said: serde_json::Value = serde_json::from_str(&written).expect("what the stand-in wrote is JSON");
    Said {
        words: words_in(&said["words"]),
        by_the_system: words_in(&said["by_the_system"]),
        line: text(&units_in(&said["line"])),
        folder: PathBuf::from(OsString::from_wide(&units_in(&said["folder"]))),
        program: PathBuf::from(OsString::from_wide(&units_in(&said["program"]))),
    }
}

/// Where `got` is not `wanted`: the first word that differs, or how many words there were against how many were wanted. None where they are the same.
pub fn first_difference(got: &[String], wanted: &[String]) -> Option<String> {
    if let Some((at, (got, wanted))) = got.iter().zip(wanted).enumerate().find(|(_, (got, wanted))| got != wanted) {
        return Some(format!("word {at} is {got:?} where {wanted:?} was written"));
    }
    (got.len() != wanted.len()).then(|| format!("{} words came where {} were written (the first {} are the same)", got.len(), wanted.len(), got.len().min(wanted.len())))
}

/// The words that follow the program to make it the stand-in: the test that it is, the flags that make the harness run only that, and the `--` that the words
/// of `payload` follow.
pub fn arguments<S: AsRef<str>>(payload: &[S]) -> Vec<String> {
    let mut words = vec![the_stand_in_test(), "--exact".into(), "--nocapture".into(), "--test-threads".into(), "1".into(), SEPARATOR.into()];
    words.extend(payload.iter().map(|word| word.as_ref().to_string()));
    words
}

/// The variables that make the program that gets them the stand-in that says what it was started with in `out`, and ends with `exit` where one is given.
pub fn variables(out: &Path, exit: Option<u32>) -> Vec<(String, String)> {
    let mut variables = vec![(STAND_IN.to_string(), out.display().to_string())];
    variables.extend(exit.map(|code| (EXIT.to_string(), code.to_string())));
    variables
}

/// Words that are only an edge of an argument: a dash, two of them, a lone letter, the signs that a reader of flags or switches takes for its own, an equal sign at either end.
pub const EDGES: &[&str] = &["a", "-", "--", "---", "-x", "-x=", "--x=", "--=", "/", "/?", "/c", "=", "a=b", "=b", "a=", "0", "-1", ".", ".."];

/// A blank in a word, in each place that matters to a reader that cuts a line at blanks: inside, at the front, at the end, alone, doubled, and the blanks that are no space.
pub const SPACES: &[&str] = &[
    "two words",
    " lead",
    "trail ",
    " both ",
    "  ",
    " ",
    "a  b",
    "a b c d",
    "C:\\Program Files\\App",
    "C:\\Program Files (x86)\\My App\\app.exe",
    "--name=two words",
    "key = value",
    "a\u{a0}b",
    "a\u{3000}b",
    "\u{2003}",
    "\u{feff}x",
];

/// A backslash in a word: alone and in runs, in the middle and at the end, at the end of a path with a blank in it (where it stands in front of the quote that the line puts there),
/// and in the spellings of a share, a device and a long path.
pub const BACKSLASHES: &[&str] = &[
    "\\",
    "\\\\",
    "\\\\\\",
    "\\a",
    "a\\",
    "a\\\\",
    "a\\b",
    "a\\\\b",
    "a\\\\\\b",
    "C:\\dir",
    "C:\\dir\\",
    "C:\\dir\\\\",
    "C:\\dir\\\\\\",
    "C:\\",
    "C:\\\\",
    "\\\\server\\share",
    "\\\\server\\share\\",
    "\\\\?\\C:\\dir\\",
    "\\\\.\\pipe\\name",
    "C:\\My Dir",
    "C:\\My Dir\\",
    "C:\\My Dir\\\\",
    "C:\\My Dir\\sub dir\\",
    "a b\\",
    "a b\\\\",
    "a b\\\\\\",
    "\\ ",
    " \\",
    "\\ \\",
    "x\\ y\\",
    "/",
    "//",
    "C:/dir/",
    "C:\\dir/",
    "./",
    ".\\",
    "..\\",
];

/// A quote in a word: alone, in pairs, at either end, round the word, after backslashes (one, two and three of them), and with the other quotes of a text (a single one, a curly one,
/// a back tick, a caret) and the text of a flag or of JSON that has quotes and blanks together.
pub const QUOTES: &[&str] = &[
    "\"",
    "\"\"",
    "\"\"\"",
    "\"\"\"\"",
    "a\"b",
    "\"a\"",
    "\"a",
    "a\"",
    "say \"hi\"",
    "say \"hi\" there",
    "\"two words\"",
    "\"two\" \"words\"",
    "\\\"",
    "\\\\\"",
    "\\\\\\\"",
    "a\\\"b",
    "a\\\\\"b",
    "a\\\\\\\"b c",
    "C:\\x\\\"y",
    "C:\\My Dir\\\"x",
    "\"C:\\My Dir\\\"",
    "a b\\\"",
    "'",
    "''",
    "'single'",
    "it's",
    "it's \"mixed\"",
    "a'b\"c",
    "\u{2018}x\u{2019}",
    "\u{201c}hi\u{201d}",
    "\u{ab}x\u{bb}",
    "`",
    "``",
    "^\"",
    "\"^",
    "\"&\"",
    "\" & echo no & \"",
    "x\" & echo no & \"y",
    "--msg=\"a b\"",
    "--json={\"a\":1,\"b\":[2,3]}",
    "{\"k\":\"v w\"}",
];

/// Cyrillic, other scripts, and what is outside the basic plane (two units of 16 bits each): an emoji, two, one between letters, a family of three that joiners hold together, a flag,
/// a letter of the mathematical alphabet, ideographs of the second plane, the first and the last place there is.
pub const TEXT: &[&str] = &[
    "Привет",
    "привет мир",
    "Ёж и ёлка",
    "C:\\Users\\Иван Зуев\\",
    "C:\\Users\\Иван Зуев\\Мои документы\\файл.txt",
    "日本語",
    "한국어",
    "עברית",
    "العربية",
    "e\u{301}",
    "ß",
    "İ",
    "a\u{200b}b",
    "\u{202e}rtl",
    "\u{fe0f}",
    "\u{e000}",
    "\u{fffd}",
    "\u{1f600}",
    "\u{1f600}\u{1f600}",
    "a\u{1f600}b",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{1f1f7}\u{1f1fa}",
    "\u{1d51c}\u{1d52b}",
    "\u{20bb7}\u{91ce}\u{5bb6}",
    "\u{10000}",
    "\u{10ffff}",
    "emoji \u{1f600}, \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} and \u{65e5}\u{672c}\u{8a9e} together",
];

/// The signs that a shell reads as its own (a command after this one, a pipe, a redirect, a group, a variable, a command in a back tick, a comment, a glob, a home), alone, in words,
/// and in a URL, which has `&` and `?` and `#` in it as a matter of course.
pub const PUNCTUATION: &[&str] = &[
    "&",
    "&&",
    "|",
    "||",
    ";",
    ";;",
    ",",
    "(",
    ")",
    "()",
    "{",
    "}",
    "{}",
    "[",
    "]",
    "[]",
    "<",
    ">",
    ">>",
    "<<",
    "2>&1",
    ">out.txt",
    "<in.txt",
    "|more",
    "a&b",
    "a|b",
    "a;b",
    "a,b",
    "a(b)",
    "a>b",
    "a<b",
    "a^b",
    "a^",
    "^",
    "^^",
    "^&",
    "$",
    "$HOME",
    "${HOME}",
    "$(whoami)",
    "`whoami`",
    "$env:USERNAME",
    "$_",
    "@",
    "@x",
    "#",
    "# note",
    "~",
    "~/x",
    "!",
    "!!",
    "!x!",
    "+",
    "*",
    "?",
    "*.*",
    "?.txt",
    "x:y",
    "a:b:c",
    "http://host:80/path?a=1&b=2#frag",
    "https://example.com/a b?q=c&d=e",
];

/// The signs that `cmd` reads as the name of a variable (`%name%`, a parameter of a batch file, a substring) and a bang that a delayed expansion reads. A name that no variable has is left as
/// it is by `cmd`; one that a variable has is not (`cmd` reads it wherever it stands, in quotes too), which is why a test of a wrapper of `cmd` gives no name that is set.
pub const PERCENTS: &[&str] = &["%", "%%", "100%", "50% off", "%1", "%*", "%~dp0", "%CURSIO_NO_SUCH_VARIABLE%", "%%CURSIO_NO_SUCH_VARIABLE%%", "!CURSIO_NO_SUCH_VARIABLE!"];

/// A control character in a word. Not one of them can be typed into a console as it is (a line break is the key that runs the line, a tab completes), so they are for a start that gives
/// the words as they are and for no line that is typed.
pub const CONTROLS: &[&str] = &[
    "a\tb",
    "\t",
    "a\nb",
    "a\r\nb",
    "\r",
    "\n",
    "line one\nline two\r\nline three\n",
    "\u{b}",
    "\u{c}",
    "\u{1b}[31mred\u{1b}[0m",
    "\u{7f}",
    "\u{1}\u{2}\u{3}",
    "a\u{85}b",
    "a\u{2028}b",
];

/// Words that would make a file in the folder of the program if a shell ran them: each names its own file (`canary-N.txt`), and the file is the proof. Each is a word of a command that
/// is not to be run, for `cmd`, for PowerShell, and for the shells that read a line as `sh` does.
pub fn canaries() -> Vec<String> {
    [
        "& echo x>canary-1.txt &",
        "&& echo x>canary-2.txt",
        "| echo x>canary-3.txt",
        "^& echo x>canary-4.txt",
        ">canary-5.txt",
        "(echo x>canary-6.txt)",
        "%COMSPEC% /c echo x>canary-7.txt",
        "; New-Item canary-8.txt",
        "$(New-Item canary-9.txt)",
        "`n New-Item canary-10.txt",
        "& New-Item canary-11.txt",
        "| Out-File canary-12.txt",
        "'; New-Item canary-13.txt; '",
        "@(New-Item canary-14.txt)",
        "$(echo x > canary-15.txt)",
        "; echo x > canary-16.txt ;",
        "`echo x > canary-17.txt`",
        "x\" & echo x>canary-18.txt & \"y",
        "x\\\" & echo x>canary-19.txt & \\\"y",
        "x' & echo x>canary-20.txt & 'y",
    ]
    .iter()
    .map(|word| word.to_string())
    .collect()
}

/// The files of `folder` that a canary word made, by name.
pub fn canary_files(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| entries.filter_map(|entry| entry.ok()).map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with("canary-")).collect())
        .unwrap_or_default();
    found.sort();
    found
}

/// This test program as `name` in `folder` (made, with what is above it), a link to the one file and not a copy of it, so the path that a start is given can be any
/// that a file can have. A second call with the same place gives the link that the first one made.
pub fn place(folder: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap_or_else(|error| panic!("the folder {} for the stand-in: {error}", folder.display()));
    let path = folder.join(name);
    if path.exists() {
        return path;
    }
    let this = std::env::current_exe().expect("the program that runs the test is somewhere");
    std::fs::hard_link(&this, &path).unwrap_or_else(|error| panic!("a link to the test program at {}: {error}", path.display()));
    path
}
