//! The `cursio` of a pane (`build115_new_tab_starts_calm`, t5): a folder of Cursio's own at the head of the PATH of every shell it starts, with
//! `cursio` in it, a link to the program that is running, so that `cursio ps` and the rest of the command line work in a pane of any Cursio (a build in
//! a build folder, a trial window, an app that stands nowhere that the person's own PATH reaches) and an agent that is started in a pane finds it too.
//!
//! The folder is `bin` in Cursio's own home: `CURSIO_HOME` where that is said (a trial window and a scripted run each have one, so a link made there is
//! its own and the person's is never changed by it), else `~/.cursio`. The link is made when a pane starts, by the program that starts the pane, whole or
//! not at all (`Disk::link` makes a new link beside the old and moves it into place, so a shell that starts at the same moment, or a second window, finds
//! the name there, as the old link or the new one, never gone; on APFS a lookup that follows the link in the hair of the move can fail once, the very
//! next one does not: `pane_tests` counts it), and mended at the next pane when the app was replaced or moved. It is made nowhere a person could
//! mind: a test binary never makes one, a home that is not this user's, that cannot be written or whose name cannot stand on a PATH gets none and
//! no word of it, and a `cursio` in the folder that is not a link of Cursio's own (a file, a link to some other program) is never replaced, moved or
//! removed, and then the folder is not put on the PATH either, so that it is never run. Only the PATH of the shell is changed, which goes with
//! every shell alike: zsh, bash and fish are started with the same variable (a shell Cursio does not cover, or one with `shell_integration` off, is
//! started with it too), and what a login shell's own startup files do to the PATH is theirs (macOS's `path_helper` moves the folders of `/etc/paths`
//! to the front, so ours stands behind them and before the rest).

use super::{COMMAND, Disk, Entry, is_cursio_binary, real, resolved};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The folder that the PATH of a pane starts with: `bin` in `CURSIO_HOME` where that is said, else in `~/.cursio`. None where neither can stand on a
/// PATH: a relative folder is another place at every prompt, so a `CURSIO_HOME` that is not absolute gives none, and there is no home to say.
pub fn bin_in(cursio_home: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    let base = match cursio_home.filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => home?.join(".cursio"),
    };
    (base.is_absolute() && stands_on_a_path(&base)).then(|| base.join("bin"))
}

/// Whether a folder can be one entry of a PATH: the colon is what a PATH is cut at, so a folder with one in its name cannot be named there.
/// On Windows none holds a link: no link is made there (it needs a privilege), so this folder of Cursio's own is none, and a pane there has the folder
/// of `cursio.exe` in front of its PATH instead (`exe_folder_in_front`, which cuts a PATH at `;` and knows the colon of a drive).
fn stands_on_a_path(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use crate::os_fs::OsStrExt as _;
        !dir.as_os_str().as_bytes().contains(&b':')
    }
    #[cfg(windows)]
    {
        let _ = dir;
        false
    }
}

/// Why nothing was put on the PATH of a pane. None of them is an error to say: a pane that starts without the folder is a pane as it always was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// The program that runs is a test binary (`target/.../deps/cursio-<hash>`): a test never makes a link.
    TestBinary,
    /// The folder cannot be one entry of a PATH.
    NotOnAPath,
    /// The folder, or the one above it that is there, belongs to another user.
    NotMine,
    /// The folder cannot be made or written to.
    Closed,
    /// Something that is not a link of Cursio's own stands at `cursio` in the folder, and is left as it is.
    Stranger,
}

/// What a link in the folder is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linked {
    /// There was none and it was made.
    Made,
    /// A link of Cursio's that went where this program is not (an older build, an app that was moved or is gone) now goes to it.
    Mended,
    /// It was there and went to this program: nothing was written.
    Fresh,
}

/// Whether a path is the file of a test binary: `target/.../deps/cursio-` and sixteen hex digits, as cargo names it.
pub fn is_test_binary(exe: &Path) -> bool {
    let name = exe.file_name().and_then(OsStr::to_str);
    let in_deps = exe.parent().and_then(Path::file_name).is_some_and(|folder| folder == "deps");
    in_deps
        && name
            .and_then(|name| name.strip_prefix("cursio-"))
            .is_some_and(|hash| hash.len() >= 8 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Whether a path is a program of some Cursio, by what Cursio calls it: the app's `Contents/MacOS/cursio` (of any copy), a file called `cursio` or
/// `cursio-<build>` (a build folder, a Computer's `~/.cursio/bin`, a lane's `cursio_offscreen_...`), and the link `current` of a Computer's
/// `.cursio/bin` (a `current` in any other `bin`, `/usr/local/bin` for one, is somebody else's). What this is asked of is a link that stands in
/// Cursio's own folder, so a stranger there is the rare case, and it is left alone when it is one.
pub fn is_a_cursio_program(path: &Path) -> bool {
    if is_cursio_binary(path) {
        return true;
    }
    let Some(name) = path.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    let folder_is = |folder: Option<&Path>, word: &str| folder.and_then(Path::file_name).is_some_and(|found| found == word);
    name == COMMAND
        || name.strip_prefix(COMMAND).is_some_and(|rest| rest.starts_with(['-', '_', '+']))
        || (name == "current" && folder_is(path.parent(), "bin") && folder_is(path.parent().and_then(Path::parent), ".cursio"))
}

/// Makes `cursio` in the folder `bin` a link to `exe`, the program that is running, and says what it did. Only what is Cursio's own is touched: a link
/// that goes to some program of Cursio's is put over, whole, where it does not go to `exe`; anything else at that name is left as it is.
pub fn make(bin: &Path, exe: &Path, disk: &dyn Disk) -> Result<Linked, Left> {
    if is_test_binary(exe) {
        return Err(Left::TestBinary);
    }
    if !stands_on_a_path(bin) || !bin.is_absolute() {
        return Err(Left::NotOnAPath);
    }
    let at = bin.join(COMMAND);
    // What stands there is looked at first, so that a folder that can no longer be written but has the right link in it still counts as ready.
    match disk.entry(bin) {
        Entry::Link { to, works } => {
            let to = resolved(bin, &to);
            if works && real(&to) == real(exe) {
                return Ok(Linked::Fresh);
            }
            if !is_a_cursio_program(&to) {
                return Err(Left::Stranger);
            }
            if !disk.mine(bin) {
                return Err(Left::NotMine);
            }
            disk.pane_link(exe, &at).map(|()| Linked::Mended).map_err(|_| Left::Closed)
        }
        Entry::Other => Err(Left::Stranger),
        Entry::Nothing => {
            if !disk.mine(bin) {
                return Err(Left::NotMine);
            }
            disk.make_dir(bin).map_err(|_| Left::Closed)?;
            disk.pane_link(exe, &at).map(|()| Linked::Made).map_err(|_| Left::Closed)
        }
    }
}

/// The PATH that a pane's shell is started with, when the folder is put in front of the one it would have: `bin:` and `path`. None where nothing is
/// to change: no PATH to put it in front of (a shell with none finds its own), one that is not text, or one that has the folder in front already.
pub fn in_front(bin: &Path, path: Option<&OsStr>) -> Option<String> {
    let path = path?.to_str().filter(|path| !path.is_empty())?;
    let bin = bin.to_str()?;
    // Only the FIRST entry is compared (nothing is searched in the PATH here), so it is read as text up to the first colon and not cut into
    // folders: `agents::path_dirs` would drop a relative first entry and answer for the next one, which is not what "in front already" means.
    let first = path.find(':').map_or(path, |colon| &path[..colon]);
    if first == bin {
        return None;
    }
    Some(format!("{bin}:{path}"))
}

/// The PATH of a pane on Windows, where no link is made (a link needs a privilege there): the folder of `cursio.exe` in front of `path`, which is
/// cut at `;` there. It is written on text and not on `Path`, which reads no `\` as a separator on a Mac, so that the rule is held there too.
/// None where nothing is to change: the program is not called `cursio.exe` (a test binary is `cursio-<hash>.exe`), its folder is not a whole
/// place that a PATH can hold (a relative one, or one with a `;` or a `"` in it), there is no PATH, or the folder is in front already (Windows
/// does not tell `C:\X` from `c:\x\` or from `"C:\X"`, and a PATH may write an entry in any of them).
pub fn exe_folder_in_front(exe: &str, path: &str) -> Option<String> {
    // `std::env::current_exe` can say a program by its long name (`\\?\C:\...`), which no PATH reads: the folder is the one it names.
    let exe = match exe.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => exe.strip_prefix(r"\\?\").unwrap_or(exe).to_string(),
    };
    let (folder, name) = exe.rsplit_once(['\\', '/'])?;
    // A folder of a PATH that is not from the root of a drive or of a computer is read from the folder that each program is in at the time.
    if !name.eq_ignore_ascii_case("cursio.exe") || path.is_empty() || folder.contains([';', '"']) || !crate::marks::is_a_whole_place(folder) {
        return None;
    }
    let first = path.split(';').next().unwrap_or(path);
    (as_folder(first) != as_folder(folder)).then(|| format!("{folder};{path}"))
}

/// A folder as Windows compares one: in lower case, with `\` for `/`, and with no quotes and no `\` after it.
fn as_folder(entry: &str) -> String {
    entry.trim().trim_matches('"').trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase()
}

/// The longest value that a variable of the environment of a program may have on Windows (`32,767` letters, with the end): a PATH that would be longer is left as it is.
const MOST_PATH: usize = 32_000;

/// What a pane of Windows has behind its PATH: the folders where Cursio found the programs of its agents (`agents::kept_programs::kept_agent_folders`) and the PATH has not. A Thread starts an agent by
/// the way that Cursio found for it, in a folder that an installer made after this program began (a program reads its PATH once, when it starts) or that no PATH ever named, and the same agent typed
/// by its name into a pane was not found there: the page said that it was installed and its Terminal could not run it. They stand BEHIND the PATH, so that no program that a person's own PATH has is put
/// aside by one of them. None where nothing is to change: no PATH to put them behind (a shell with none finds its own), every folder is on it already (Windows does not tell `C:\X` from `c:\x\` or from
/// `"C:\X"`), or the folders cannot stand on a PATH (a relative one, or one with a `;` or a `"` in it), or the PATH would be longer than Windows takes.
pub fn agent_folders_behind(path: &str, folders: &[String]) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    let mut known: Vec<String> = path.split(';').map(as_folder).collect();
    let mut behind = String::new();
    for folder in folders {
        if folder.contains([';', '"']) || !crate::marks::is_a_whole_place(folder) {
            continue;
        }
        let key = as_folder(folder);
        if known.contains(&key) {
            continue;
        }
        known.push(key);
        behind.push(';');
        behind.push_str(folder);
    }
    if behind.is_empty() {
        return None;
    }
    let whole = format!("{}{behind}", path.trim_end_matches(';'));
    (whole.len() <= MOST_PATH).then_some(whole)
}

/// The PATH of a pane on Windows: the folder of `cursio.exe` in front (`exe_folder_in_front`) and the folders of the agents that Cursio found behind (`agent_folders_behind`). None where neither changes it.
pub fn path_on_windows(exe: &str, path: &str, agent_folders: &[String]) -> Option<String> {
    let front = exe_folder_in_front(exe, path);
    agent_folders_behind(front.as_deref().unwrap_or(path), agent_folders).or(front)
}

/// The PATH a pane is to be started with, for a program `exe` and the folder `bin`: the link is made (or found as it should be), and then, only
/// if `bin/cursio` goes to this program, the folder is put in front of `path`.
pub fn path_for(bin: &Path, exe: &Path, disk: &dyn Disk, path: Option<&OsStr>) -> Option<String> {
    make(bin, exe, disk).ok()?;
    in_front(bin, path)
}

/// What a pane's shell is started with as its PATH, from what this program knows of itself: made where the link may be made and none where it may
/// not. A test binary asks nothing of the disk at all (`cfg!(test)`: the same rule as `is_test_binary`, for the one that cannot see its own name).
pub fn path_of_panes() -> Option<String> {
    if cfg!(any(test, test_support)) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    // Windows makes no link (it needs a privilege there): the folder of the program itself goes in front of the PATH, which is what a pane on a
    // Mac has by the link. The folders of the agents that Cursio found and the PATH lacks go behind it.
    if cfg!(windows) {
        let folders: Vec<String> = crate::agents::kept_programs::kept_agent_folders().iter().filter_map(|folder| folder.to_str().map(str::to_string)).collect();
        return path_on_windows(exe.to_str().unwrap_or_default(), &std::env::var("PATH").ok()?, &folders);
    }
    let bin = bin_in(std::env::var_os("CURSIO_HOME").as_deref(), crate::procinfo::home().as_deref())?;
    path_for(&bin, &exe, &super::RealDisk, std::env::var_os("PATH").as_deref())
}

/// What the doctor says of it: the link in the pane folder of this Cursio's home, and whether it goes to the program that asks.
pub fn standing(bin: &Path, exe: &Path, disk: &dyn Disk) -> Standing {
    match disk.entry(bin) {
        Entry::Nothing => Standing::NotYet,
        Entry::Link { to, works } => {
            let to = resolved(bin, &to);
            if works && real(&to) == real(exe) { Standing::Here(to) } else { Standing::Elsewhere(to) }
        }
        Entry::Other => Standing::Stranger,
    }
}

/// How the folder of the panes stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// No link yet: the first pane that starts makes it.
    NotYet,
    /// It goes to this program.
    Here(PathBuf),
    /// It goes to another program of Cursio's (or nowhere): the next pane that starts puts it right.
    Elsewhere(PathBuf),
    /// Something that is not a link of Cursio's stands there.
    Stranger,
}
