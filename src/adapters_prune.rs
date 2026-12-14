//! The old versions of the adapters, taken away by what runs from them and not by the clock.
//!
//! `sweep_at` goes by the time of a folder: a day after a newer one took its place. A folder that was COPIED is as new as the copy, so a home that is seeded from another (a trial window's
//! is, with `cp -cR` of the adapters of the last one) never lets a version grow old: one trial home held ten versions of three adapters, 2.3 GB of its 2.4. What a version is kept for is a
//! program that runs from it, so that is what is asked here: of each adapter the version that starts (`current`), the one on trial (`next`), the one that this Cursio pins, the newest of the
//! folders and every version that a program running now was started from stay, and the rest goes. A Thread that is started again always starts from the version that starts, so a
//! session that can be resumed needs no older one.
//!
//! The running programs are listed from the system (as `workspace::auto_clean` lists their folders): their command lines are read for the one path under the adapters' folder and nothing of
//! them is shown, kept or sent. Windows keeps the line of a program as one text and not as a list of words, and a path is the same path in any case and with either slash there, so
//! `named_in` reads it as that (`in_use` on a PC). Where the programs cannot be listed (a block of Windows that is not read as it is laid out, a snapshot that is refused) nothing is taken away
//! from here and the Storage card counts none, so the clock's rule is all there is.

use super::*;
use std::collections::BTreeSet;

/// The folders of `home` that a program running now was started from, as `NAME-VERSION`: `node /h/adapters/claude-0.9.0/node_modules/x/index.js` names `claude-0.9.0`. None where the command line
/// of another program cannot be read.
#[cfg(unix)]
pub(crate) fn in_use(home: &Path) -> Option<BTreeSet<String>> {
    let prefixes = prefixes_of(home);
    let mut used = BTreeSet::new();
    for pid in crate::procinfo::all_pids() {
        if let Some(args) = crate::procinfo::process_args(pid) {
            used.extend(args.iter().filter_map(|arg| folder_in(arg, &prefixes)));
        }
    }
    Some(used)
}

/// The folders of `home` that a program running now was started from, as `NAME-VERSION`, on Windows: the command line of each program is read from its own block (`procinfo::command_lines`).
/// None where the programs cannot be listed.
#[cfg(windows)]
pub(crate) fn in_use(home: &Path) -> Option<BTreeSet<String>> {
    Some(named_in(home, &crate::procinfo::command_lines()?))
}

/// A text as Windows compares a path: in small letters, with a slash as a backslash and a run of backslashes as one (a program that was given a path in JSON has `C:\\Users\\me`, and a
/// path that begins `\\?\` is the same path without it). It is done to both sides of a comparison, so it is the same on both.
#[cfg(any(windows, test))]
pub(crate) fn as_windows_compares(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for letter in text.chars().flat_map(char::to_lowercase) {
        let letter = if letter == '/' { '\\' } else { letter };
        if !(letter == '\\' && folded.ends_with('\\')) {
            folded.push(letter);
        }
    }
    folded
}

/// A folded path (`as_windows_compares`) without the marker of a path that the system is told to read as it stands: `\?\c:\x` is `c:\x`, and `\?\unc\host\share` is `\host\share`, which
/// is what `\\host\share` folds to. `fs::canonicalize` writes a path so, and a command line never does.
#[cfg(any(windows, test))]
pub(crate) fn without_verbatim(folded: &str) -> String {
    if let Some(rest) = folded.strip_prefix("\\?\\unc\\") {
        format!("\\{rest}")
    } else {
        folded.strip_prefix("\\?\\").unwrap_or(folded).to_string()
    }
}

/// The folder `home` as a command line says it, folded and with its separator at the end: the folder as it is called and as the system really has it.
#[cfg(any(windows, test))]
fn windows_prefixes_of(home: &Path) -> Vec<String> {
    let mut places = vec![home.to_path_buf()];
    places.extend(fs::canonicalize(home).ok());
    let mut prefixes: Vec<String> = Vec::new();
    for place in places {
        let mut text = without_verbatim(&as_windows_compares(&place.to_string_lossy()));
        if !text.ends_with('\\') {
            text.push('\\');
        }
        if !prefixes.contains(&text) {
            prefixes.push(text);
        }
    }
    prefixes
}

/// A letter that a name of a folder of an adapter is made of (`claude-0.9.0-beta.1`): what follows a name in a line and is one of these makes it a longer name, and not this one.
#[cfg(any(windows, test))]
fn is_name_letter(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '.' | '-' | '_' | '+' | '~')
}

/// Whether the folded `line` has the folded `name` as the folder under `prefix` and no more of a name after it (`claude-0.9.0\x.js`, `claude-0.9.0"` and the end of the line are the folder
/// `claude-0.9.0`; `claude-0.9.0-beta.1\x.js` is another).
#[cfg(any(windows, test))]
fn line_names(line: &str, prefix: &str, name: &str) -> bool {
    let path = format!("{prefix}{name}");
    line.match_indices(&path).any(|(at, _)| line[at + path.len()..].chars().next().is_none_or(|next| !is_name_letter(next)))
}

/// The folders of `home` that one of `lines` (the command lines of the programs that run, one text each) names a path in. Each line is searched as a whole for the path of each folder that there
/// is, and is not cut into words: Windows keeps no list of words, and programs cut their lines by rules of their own. A longer name that begins the same (`claude-0.9.0-beta.1` for
/// `claude-0.9.0`) is not taken for the shorter. A path that is written in a form that is not looked for (a short name with a `~` in it) is not seen, so its folder is taken for one that nothing
/// runs from; Windows then keeps the files of the program that does run from it, and `remove_old` counts only the folders that went whole.
#[cfg(any(windows, test))]
pub(crate) fn named_in(home: &Path, lines: &[String]) -> BTreeSet<String> {
    let prefixes = windows_prefixes_of(home);
    let lines: Vec<String> = lines.iter().map(|line| as_windows_compares(line)).collect();
    let mut used = BTreeSet::new();
    let Ok(entries) = fs::read_dir(home) else { return used };
    for entry in entries.flatten().filter(|entry| entry.path().is_dir()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let folded = as_windows_compares(&name);
        if lines.iter().any(|line| prefixes.iter().any(|prefix| line_names(line, prefix, &folded))) {
            used.insert(name);
        }
    }
    used
}

/// What a command line says of the folder, as the start of a path to it: the folder as it is called and as the system really has it (`/var` and `/private/var`), each with its separator.
#[cfg(unix)]
fn prefixes_of(home: &Path) -> Vec<String> {
    let mut prefixes = vec![home.to_string_lossy().into_owned()];
    if let Ok(real) = fs::canonicalize(home) {
        let real = real.to_string_lossy().into_owned();
        if !prefixes.contains(&real) {
            prefixes.push(real);
        }
    }
    for prefix in &mut prefixes {
        if !prefix.ends_with(std::path::MAIN_SEPARATOR) {
            prefix.push(std::path::MAIN_SEPARATOR);
        }
    }
    prefixes
}

/// The folder under the adapters' folder that one word of a command line is in: `/h/adapters/claude-0.9.0/x.js` and `--require=/h/adapters/claude-0.9.0/x.js` both say `claude-0.9.0`.
#[cfg(unix)]
pub(crate) fn folder_in(arg: &str, prefixes: &[String]) -> Option<String> {
    prefixes.iter().find_map(|prefix| {
        let at = arg.find(prefix.as_str())?;
        let name = arg[at + prefix.len()..].split(std::path::MAIN_SEPARATOR).next()?;
        (!name.is_empty()).then(|| name.to_string())
    })
}

/// How a version is ranked among others: its numbers first (`0.99.0` is before `0.102.0`), a release before its own pre-release's successor (`1.0.0` after `1.0.0-beta.2`), then the text.
pub(crate) fn rank(version: &str) -> (Vec<u64>, bool, String) {
    let end = version.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(version.len());
    let (numbers, rest) = version.split_at(end);
    (numbers.split('.').filter(|part| !part.is_empty()).map(|part| part.parse().unwrap_or(0)).collect(), rest.is_empty(), rest.to_string())
}

/// The folders of `home` that nothing wants: of each adapter every version but the one that starts, the one on trial, the one that this Cursio pins, the newest and those that `in_use` names.
/// Names and pointers are read and nothing else, and what is no adapter's folder is never named.
pub(crate) fn old_folders(home: &Path, in_use: &BTreeSet<String>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(home) else { return Vec::new() };
    let folders: Vec<String> = entries.flatten().filter(|entry| entry.path().is_dir()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    let mut old = Vec::new();
    for adapter in known() {
        let mine: Vec<&String> = folders.iter().filter(|name| is_folder_name(name, adapter.name)).collect();
        let version = |name: &String| rank(name.strip_prefix(adapter.name).unwrap_or(name.as_str()).trim_start_matches('-'));
        let newest = mine.iter().copied().max_by_key(|name| version(name));
        let pinned = adapter.pin.as_ref().map(|pin| format!("{}-{pin}", adapter.name));
        let (current, next) = (read_folder(home, adapter.name, "current"), read_folder(home, adapter.name, "next"));
        for name in mine {
            let wanted = [current.as_ref(), next.as_ref(), pinned.as_ref(), newest].contains(&Some(name));
            if !wanted && !in_use.contains(name) {
                old.push(home.join(name));
            }
        }
    }
    old.sort();
    old
}

/// What a removal of the old folders came to: how many went, and why one stayed (the first cause, in the words that go after a colon), or why none could be taken where the running programs
/// could not be listed. None where nothing is left that should have gone.
pub(crate) struct Removed {
    pub(crate) gone: usize,
    pub(crate) why: Option<String>,
}

/// Why nothing is taken away where the running programs cannot be listed: a folder that one runs from must not go, and there is no telling which.
const UNLISTED: &str = tr_const!("Cursio could not tell which versions are in use");

/// Takes the old folders away and says how many went and, where one stayed, why. Nothing goes while the running programs cannot be listed, and never a folder that one runs from: it is asked
/// for the moment of the removal, not for the moment that a person saw the button.
pub(crate) fn remove_old_told(home: &Path) -> Removed {
    let Some(used) = in_use(home) else { return Removed { gone: 0, why: Some(tr!(UNLISTED).to_string()) } };
    let (mut gone, mut why) = (0, None);
    for path in old_folders(home, &used) {
        match fs::remove_dir_all(&path) {
            Ok(()) => gone += 1,
            Err(error) => {
                why.get_or_insert_with(|| crate::io_words::why(&error));
            }
        }
    }
    for adapter in known() {
        forget_warmed(home, &adapter);
    }
    Removed { gone, why }
}

/// Takes the old folders away and says how many went.
pub(crate) fn remove_old(home: &Path) -> usize {
    remove_old_told(home).gone
}
