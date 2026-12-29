//! Which of the copies of an agent's program is THE one: the one that Cursio reads the version of, starts and updates.
//!
//! A Mac can hold two copies of one agent in two folders: an old one in a place of the home that Cursio looks in early, and a new one that Homebrew, npm or a version manager put where only a terminal's PATH has it.
//! The folders that Cursio looks in (`search_dirs`) have an order of their own, and the first copy there was the one that was taken, where the person's login shell, which a Terminal pane runs, takes the first
//! copy of ITS PATH: the card said `1.19.6 -> 2.5.1` for an agent that the panes ran on 2.5.1, and a Thread started the old one.
//!
//! The rule, in one place (`pick`, which `agents::find` asks for the program of a card): the copy is the one that the person's shell says it runs (`command -v`), when it is one of the copies that the folders
//! have; where the shell has not said, or says a copy that the folders do not have, the order of the folders stands, so a copy that the shell's PATH lacks is still found, behind. What the shell said is the
//! answer that Cursio keeps from the asks that it makes anyway (`agents::ask_login_shell_patiently`): nothing is asked of the shell here, so until some ask has been made (the palette's first opening, the
//! Agents page) the order of the folders is the only one there is. Only the programs that are a card's own are picked so: `git`, `ssh`, `node`, the shell itself and the order of `search_dirs` are as they were.
//! A PC keeps its order (its PATH is the person's own and nothing there says a copy by a way from the root).

use super::ShellHas;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(any(test, test_support)))]
use std::sync::Mutex;

/// What the person's shell said it runs for each program of a card that it was asked about, by the program's name: the first copy in its own PATH. Kept for the session by what answers the asks; a test says its own,
/// for its own thread (`say`), and the asks of a test keep nothing, as their shell is the one of the computer that runs them.
#[cfg(not(any(test, test_support)))]
static SAID: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

#[cfg(any(test, test_support))]
thread_local! {
    static SAID: std::cell::RefCell<Vec<(String, PathBuf)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// How many times what the shell said has changed. What was made of the copy that was taken is made again when this has moved (`opencode::here` keeps its line for a minute), so that a change of copy is a
/// change of key.
static MOVED: AtomicU64 = AtomicU64::new(0);

/// What the shell said it runs for the program called `name`, if it has said.
fn said(name: &str) -> Option<PathBuf> {
    #[cfg(any(test, test_support))]
    return SAID.with(|said| said.borrow().iter().find(|(kept, _)| kept == name).map(|(_, way)| way.clone()));
    #[cfg(not(any(test, test_support)))]
    SAID.lock().ok()?.iter().find(|(kept, _)| kept == name).map(|(_, way)| way.clone())
}

/// Whether `binary` is the program of a card (`VendorSpec::tui_binary`): the only names that the rule picks a copy for.
fn is_card_program(binary: &str) -> bool {
    crate::vendors::all().iter().any(|vendor| vendor.spec().tui_binary == binary)
}

/// What `said` is once the shell has answered `has` to the question about the programs `asked`: each program of a card that was asked takes the way that the shell gave it in place of what it gave before; a shell
/// that answered to the end and gave none has no copy of it now (an alias or a function has no way, and a program that was taken away has none); a shell that was not done says nothing new of what it had not
/// said yet, so what was known stays. Says whether `said` changed.
pub(super) fn said_after(said: &mut Vec<(String, PathBuf)>, asked: &[String], has: &ShellHas) -> bool {
    let before = said.clone();
    for name in asked.iter().filter(|name| is_card_program(name)) {
        let answer = has.ways.get(name).filter(|path| names_program(path, name));
        match (answer, has.complete()) {
            (Some(way), _) => match said.iter_mut().find(|(kept, _)| kept == name) {
                Some(entry) => entry.1 = way.clone(),
                None => said.push((name.clone(), way.clone())),
            },
            (None, true) => said.retain(|(kept, _)| kept != name),
            (None, false) => {}
        }
    }
    *said != before
}

/// Keeps what the shell said (`said_after`), and counts a change (`generation`).
#[cfg(not(any(test, test_support)))]
pub(super) fn keep(asked: &[String], has: &ShellHas) {
    if let Ok(mut said) = SAID.lock()
        && said_after(&mut said, asked, has)
    {
        MOVED.fetch_add(1, Ordering::Release);
    }
}

/// The count of the changes of what the shell said (`MOVED`).
pub fn generation() -> u64 {
    MOVED.load(Ordering::Acquire).wrapping_add(crate::update_check::thread_program::selection_generation())
}

/// Whether two ways are one file: the same way, two spellings of one place that a PC does not tell apart (`os_fs::same_place`: `C:\Ann\npm\codex.cmd` and `c:/ann/NPM/CODEX.CMD`, a `\\?\` in front), which
/// the words alone say and which holds for a copy that is gone too, or two ways that lead to the same file (a link). What asks whether a copy is still the selected one off the window's thread (the update's tie
/// to the Thread, the other copies of a row, the question about the plan) asks this, so that a copy is not another one for the spelling of its place; the window's own thread asks `os_fs::same_place`, which reads no disk.
pub fn same_file(one: &std::path::Path, other: &std::path::Path) -> bool {
    one == other || crate::os_fs::same_place(one, other) || matches!((std::fs::canonicalize(one), std::fs::canonicalize(other)), (Ok(one), Ok(other)) if one == other)
}

fn names_program(path: &Path, binary: &str) -> bool {
    path.is_absolute() && path.file_name().is_some_and(|name| name == binary)
}

/// A shell answer can select a folder only for the exact bare program asked for.
pub(super) fn shell_folder(binary: &str) -> Option<PathBuf> {
    let path = said(binary).filter(|path| names_program(path, binary))?;
    path.parent().map(PathBuf::from)
}

/// Resolve the directory alias without accepting another launcher from outside the search.
fn alias_in(folder: &Path, dirs: &[PathBuf]) -> Option<PathBuf> {
    // A caller can have the physical folder while the shell names a version-manager
    // link. Compare parents only. A shared executable target in another folder
    // does not grant that folder a place in this search. Launch via the caller's path.
    let physical = folder.canonicalize().ok()?;
    dirs.iter()
        .filter(|dir| dir.is_absolute())
        .find(|dir| dir.canonicalize().is_ok_and(|path| path == physical))
        .cloned()
}

/// THE rule: the copy of the program `binary` among the folders `dirs` that the shell runs, for the program of a card; none for any other name, on a PC, and where the shell has not said (the caller goes on
/// with the first copy of its folders, `os_exec::find_in`).
pub(super) fn pick(binary: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if let Some(path) = crate::update_check::thread_program::preferred(binary, dirs) {
        return Some(path);
    }
    if cfg!(not(unix)) || !is_card_program(binary) {
        return None;
    }
    let folder = shell_folder(binary)?;
    let dir = if dirs.contains(&folder) {
        folder
    } else {
        alias_in(&folder, dirs)?
    };
    crate::os_exec::program_in(&dir, binary)
}

/// Keep the table's choice among the actual answers. A saved Windows launcher
/// may have a different ending from the first program in that same folder.
pub(super) fn prefer(binary: &str, found: &[PathBuf], within: std::time::Duration) -> Option<PathBuf> {
    let dirs: Vec<_> = found.iter().filter_map(|path| path.parent().map(PathBuf::from)).collect();
    if let Some(path) = crate::update_check::thread_program::preferred(binary, &dirs) {
        return Some(path);
    }
    if cfg!(unix)
        && is_card_program(binary)
        && let Some(folder) = shell_folder(binary)
    {
        let runs = folder.join(binary);
        if found.contains(&runs) {
            return Some(runs);
        }
        // Resolving an alias may itself touch an unavailable share.
        if found.len() > 1 {
            if within.is_zero() {
                return None;
            }
            let answers = crate::os_exec::asked_of_dirs(&[folder], within, move |dir| alias_in(dir, &dirs));
            let answered = answers.into_iter().next().flatten()?;
            if let Some(dir) = answered {
                return found.iter().find(|path| path.parent() == Some(dir.as_path())).cloned();
            }
        }
    }
    found.first().cloned()
}

/// A test says what its shell said, for its own thread, until the guard is let go: the program of a card and the way, for each.
#[cfg(any(test, test_support))]
pub fn say(ways: &[(&str, &Path)]) -> Said {
    SAID.with(|said| *said.borrow_mut() = ways.iter().map(|(name, way)| ((*name).to_string(), way.to_path_buf())).collect());
    Said
}

/// What a test's `say` gives back: what the shell said is taken back when it is dropped.
#[cfg(any(test, test_support))]
pub struct Said;

#[cfg(any(test, test_support))]
impl Drop for Said {
    fn drop(&mut self) {
        SAID.with(|said| said.borrow_mut().clear());
    }
}
