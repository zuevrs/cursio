//! Which file a word of a manifest's `run` line stands for in a plugin's folder. The program that is started and the files that an approval
//! pins are one question, so the answer is here once.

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
