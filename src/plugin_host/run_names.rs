//! Which file a word of a manifest's `run` line stands for in a plugin's folder, and what a program that a line names is started as. The program
//! that is started and the files that an approval pins are one question, and a build line asks the other one, so the answers are here once.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The file that `word` stands for in `dir`, links followed: the word as it is written where that is a file, else the word with an ending that a
/// program has on this system, the first of those that is a file. `cursio plugin new` writes `target/release/demo`, and where cargo builds
/// `demo.exe` (Windows) that is the file the word stands for, so the same folder runs on both systems. A system that gives a program no ending
/// (a Unix) has the word as it is written and nothing else. The word is a relative path that stays inside `dir`: the callers have seen to that.
pub fn file_in(dir: &Path, word: &str) -> Option<PathBuf> {
    let is_file = |path: &Path| std::fs::metadata(path).is_ok_and(|meta| meta.is_file());
    let written = dir.join(word);
    if is_file(&written) {
        return Some(written);
    }
    crate::os_exec::program_names(word).into_iter().filter(|name| name != word).map(|name| dir.join(name)).find(|path| is_file(path))
}

/// What the first word of a line that names a program is started as, with `path` as the PATH that a bare name is looked for in. Windows knows a program
/// by the endings of its own list (`PATHEXT`: `npm` is `npm.cmd`) and `Command::new` adds `.exe` to a bare name and nothing else, so there a bare name
/// is started as the file that `os_exec::find_program` finds for it. Every other system leaves a bare name to the program that starts it (a Unix finds
/// it by that program's PATH), and so does a name with a place in it (the plugin's own file) and a name that no folder has: starting it fails as it always did.
pub fn program_on(word: &str, path: &OsStr) -> PathBuf {
    if cfg!(windows)
        && let Some(file) = crate::os_exec::find_program(word, path)
    {
        return file;
    }
    PathBuf::from(word)
}

/// What a plugin is told when its program did not start: the system's own reason after the name, and, when the program is the interpreter of a Python or a Node plugin and is not
/// there, what to get, since a person who has never had either is told nothing by `it is not there`.
pub fn start_failure(program: &Path, error: &std::io::Error) -> String {
    let said = format!("failed to start `{}`: {}", program.display(), crate::io_words::why(error));
    match interpreter_need(program).filter(|_| error.kind() == std::io::ErrorKind::NotFound) {
        Some(need) => crate::io_words::with_next(&said, need),
        None => said,
    }
}

/// What the interpreter that a program's name is of needs to be there: the oldest it can be (the SDK's copy in the plugin runs on it) and the way on.
fn interpreter_need(program: &Path) -> Option<&'static str> {
    let name = program.file_stem()?.to_str()?.to_ascii_lowercase();
    match name.as_str() {
        "python3" | "python" | "py" => Some("This is a Python plugin: install Python 3.8 or newer, then reload the plugin"),
        "node" | "nodejs" => Some("This is a Node plugin: install Node 18 or newer, then reload the plugin"),
        _ => None,
    }
}
