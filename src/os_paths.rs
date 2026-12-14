//! Where a person's folders are, asked in one place: the home, the folder of the settings, the folder of what Cursio keeps and of its
//! server's socket, the temporary folder, the null device and the person's shell.
//!
//! On macOS and Linux every answer is what the code that asked the environment itself gave before it asked here (`HOME`, then the
//! password file, then a folder that no one can write in; `XDG_CONFIG_HOME` or `~/.config`; `~/Library/Application Support/Cursio` on a
//! Mac, `XDG_STATE_HOME` or `~/.local/state` and then `cursio` elsewhere): the functions that take their inputs as arguments
//! (`config_dir_in`, `data_dir_in`) are the same formulas with the environment taken out, so that a test can give every case and no test
//! reads the real home. On Windows the answers are the folders that a Windows program keeps its files in: `%USERPROFILE%`, `%APPDATA%`,
//! `%LOCALAPPDATA%\cursio`, `%TEMP%` and `NUL`, and there is no login shell to ask (`login_shell_path` is none).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The home of this person as the environment gives it, and nothing of its own added: `HOME` on a Unix and `USERPROFILE` on Windows,
/// none where it is not set. A place that reads it raw (it filters, or keeps no home) asks this, and a place that needs a folder
/// whatever the environment says asks `home_dir`.
pub fn home_var() -> Option<OsString> {
    #[cfg(unix)]
    {
        std::env::var_os("HOME")
    }
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
    }
}

/// The home of this person: `home_var` when it is set and not empty, else the folder of the account in the system's own table, else a
/// folder that no one can write in (`config::home_of`, which keeps the words of why).
pub fn home_dir() -> PathBuf {
    crate::config::home_of(home_var())
}

/// The folder that a freedesktop variable (`XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`) names, where it names one: a value that is
/// set, is not empty and is a whole path. Anything else is no answer, as if the variable were not set, which is the rule of the freedesktop
/// standard: an empty value taken for a folder would put the files of a program in whatever folder it happens to run in, and Finder starts
/// a program in `/`.
pub fn xdg_folder(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|folder| folder.is_absolute())
}

/// The folder of the settings: `XDG_CONFIG_HOME` where it names a whole folder (`xdg_folder`), else `.config` in the home.
#[cfg(unix)]
pub fn config_dir() -> PathBuf {
    config_dir_in(std::env::var_os("XDG_CONFIG_HOME"), &home_dir())
}

/// The folder of the settings on Windows: the roaming folder of the account, `%APPDATA%`.
#[cfg(windows)]
pub fn config_dir() -> PathBuf {
    windows_folder(std::env::var_os("APPDATA"), &home_dir(), "AppData/Roaming")
}

/// The folder of what stays on this computer on Windows, `%LOCALAPPDATA%`, where the installer of a program puts it (`AppData\Local\cursor-agent`): the folder that the variable names, else
/// where Windows itself puts it under the profile.
#[cfg(windows)]
pub fn local_dir() -> PathBuf {
    windows_folder(std::env::var_os("LOCALAPPDATA"), &home_dir(), "AppData/Local")
}

/// `config_dir` with the environment given.
#[cfg(any(unix, test))]
pub(crate) fn config_dir_in(xdg_config_home: Option<OsString>, home: &Path) -> PathBuf {
    xdg_folder(xdg_config_home).unwrap_or_else(|| home.join(".config"))
}

/// The folder of what Cursio keeps between runs (`state.json`, its log, its server's socket), before `CURSIO_HOME` says another:
/// `~/Library/Application Support/Cursio` on a Mac, `cursio` in `XDG_STATE_HOME` or `~/.local/state` on any other Unix, and on Windows
/// `cursio` in `%LOCALAPPDATA%`, the folder that does not roam from one computer to the next, as a socket and a pid must not. A test build
/// never asks: `config::data_dir` gives each test process a folder of its own before it comes here.
#[cfg(not(test))]
pub fn data_dir() -> PathBuf {
    #[cfg(unix)]
    {
        data_dir_in(cfg!(target_os = "macos"), std::env::var_os("XDG_STATE_HOME"), &home_dir())
    }
    #[cfg(windows)]
    {
        windows_data_dir(std::env::var_os("LOCALAPPDATA"), &home_dir())
    }
}

/// `data_dir` on Windows with the environment given: `cursio` in `%LOCALAPPDATA%`, or where Windows itself puts that folder.
#[cfg(any(windows, test))]
fn windows_data_dir(local_app_data: Option<OsString>, home: &Path) -> PathBuf {
    windows_folder(local_app_data, home, "AppData/Local").join("cursio")
}

/// `data_dir` with the environment given: whether this is a Mac, `XDG_STATE_HOME` and the home.
#[cfg(any(unix, test))]
pub(crate) fn data_dir_in(mac: bool, xdg_state_home: Option<OsString>, home: &Path) -> PathBuf {
    if mac {
        home.join("Library").join("Application Support").join("Cursio")
    } else {
        xdg_folder(xdg_state_home).unwrap_or_else(|| home.join(".local").join("state")).join("cursio")
    }
}

/// `named` when it is set and not empty, else `below` in the home: a Windows account whose `%APPDATA%` is not set has the folder where
/// Windows itself would have put it.
#[cfg(any(windows, test))]
fn windows_folder(named: Option<OsString>, home: &Path, rel: &str) -> PathBuf {
    named.filter(|folder| !folder.is_empty()).map(PathBuf::from).unwrap_or_else(|| below(home, rel))
}

/// A place written as a person reads it, in the words of the system they are on: on a Mac or Linux the home is `~` (`~/.claude/settings.json`);
/// on Windows a place is named by the folder it is in, as the system names its own (`%APPDATA%\cursio\config.toml`, `%LOCALAPPDATA%\cursio`,
/// `%USERPROFILE%\.claude\settings.json`), and never by a `~` that no program of Windows reads. A place that is in none of them is told as it is.
pub fn shown(path: &Path) -> String {
    #[cfg(unix)]
    {
        match crate::procinfo::home() {
            Some(home) => match path.strip_prefix(&home) {
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => path.display().to_string(),
            },
            None => path.display().to_string(),
        }
    }
    #[cfg(windows)]
    {
        let names = windows_names();
        let folders: Vec<(&str, &Path)> = names.iter().map(|(name, folder)| (*name, folder.as_path())).collect();
        shown_on_windows(path, &folders)
    }
}

/// A place as `shown` wrote it, with the folder that its first word names told in full: on Windows `%APPDATA%\cursio\config.toml` is
/// `C:\Users\Ann\AppData\Roaming\cursio\config.toml`. What a program prints for a person to read at a prompt, or for the window of another
/// computer to show, has no shell or window of the system to turn `%APPDATA%` into the folder, so it says the folder. A text that does not begin with
/// one of those words is as it was, and on a Mac or Linux `shown` writes no such word (`~` is what the person's own shell reads), so nothing changes there.
pub fn shown_in_full(place: &str) -> String {
    #[cfg(windows)]
    {
        let names = windows_names();
        let folders: Vec<(&str, &Path)> = names.iter().map(|(name, folder)| (*name, folder.as_path())).collect();
        shown_in_full_on_windows(place, &folders)
    }
    #[cfg(not(windows))]
    {
        place.to_string()
    }
}

/// The folders that `shown` names a place by on Windows, each with the word that names it. A folder that is not known (`CURSIO_HOME`, when no one chose
/// one) is empty, and names nothing.
#[cfg(windows)]
fn windows_names() -> [(&'static str, PathBuf); 4] {
    let home = crate::procinfo::home().unwrap_or_else(home_dir);
    let local = windows_folder(std::env::var_os("LOCALAPPDATA"), &home, "AppData/Local");
    let roaming = config_dir();
    // The one folder that a person may have chosen for all that Cursio keeps (`CURSIO_HOME`) is named by the variable that says so.
    let chosen = std::env::var_os("CURSIO_HOME").map(PathBuf::from).unwrap_or_default();
    [("%LOCALAPPDATA%", local), ("%APPDATA%", roaming), ("%USERPROFILE%", home), ("%CURSIO_HOME%", chosen)]
}

/// `shown_in_full` for Windows, with the folders given as name and place: a text that begins with a name, whole (`%APPDATA%` and not `%APPDATAX%`), has it
/// told as the folder, and what follows keeps the backslashes that `shown_on_windows` put there.
#[cfg(any(windows, test))]
fn shown_in_full_on_windows(place: &str, folders: &[(&str, &Path)]) -> String {
    for (name, folder) in folders {
        let Some(rest) = place.strip_prefix(name) else { continue };
        if folder.as_os_str().is_empty() || !(rest.is_empty() || rest.starts_with('\\')) {
            continue;
        }
        let folder = folder.display().to_string();
        // A folder that is a drive's root already ends in the backslash that `rest` begins with.
        return if rest.is_empty() { folder } else { format!("{}{rest}", folder.trim_end_matches('\\')) };
    }
    place.to_string()
}

/// `shown` for Windows, with the folders given as name and place: the one that holds the path most closely names it (`%LOCALAPPDATA%` is
/// inside `%USERPROFILE%`, and is the one that is said), and what is below it follows with the backslashes of the system.
#[cfg(any(windows, test))]
fn shown_on_windows(path: &Path, folders: &[(&str, &Path)]) -> String {
    let nearest = folders
        .iter()
        .filter(|(_, folder)| !folder.as_os_str().is_empty())
        .filter_map(|(name, folder)| Some((folder.components().count(), *name, path.strip_prefix(folder).ok()?)))
        .max_by_key(|(depth, _, _)| *depth);
    match nearest {
        Some((_, name, rest)) => {
            let mut text = name.to_string();
            for part in rest.components() {
                text.push('\\');
                text.push_str(&part.as_os_str().to_string_lossy());
            }
            text
        }
        None => path.display().to_string(),
    }
}

/// The folder where the server keeps its socket and what says that it runs. It is where `data_dir` is wherever a socket fits an address in it
/// (`CURSIO_HOME` moves both), and is asked by its own name so that a system that keeps a socket somewhere else says so here only: a unix socket's
/// address is short, and a data folder too deep for it has the socket in a short folder of its own (`runtime_dir_in`).
#[cfg(any(not(windows), test))]
pub fn runtime_dir() -> PathBuf {
    #[cfg(unix)]
    {
        // SAFETY: geteuid cannot fail.
        let uid = unsafe { libc::geteuid() };
        runtime_dir_in(crate::config::data_dir(), Path::new("/tmp"), uid)
    }
    #[cfg(not(unix))]
    crate::config::data_dir()
}

/// `runtime_dir` with the places given. The data folder is where the socket goes when it fits an address there; a unix socket's address holds about a
/// hundred bytes, and a home folder of more than about fifty-five (a home that was moved to another disk, a name in a script whose letters take two bytes
/// each) leaves no room for it, and the server then could not start at all. Then the socket goes to a short folder under `short_root` that this user
/// alone can enter, named by the data folder so that every program of this person that asks finds the same one. Where that does not fit or cannot
/// be made either, it is the data folder, and `config::socket_path_problem` says why the server cannot start.
#[cfg(unix)]
pub(crate) fn runtime_dir_in(data: PathBuf, short_root: &Path, uid: u32) -> PathBuf {
    use std::os::unix::ffi::OsStrExt as _;
    if crate::config::socket_path_problem(&data.join("cursio.sock")).is_none() {
        return data;
    }
    // FNV-1a over the bytes of the data folder: a name that is the same in every program and every run.
    let hash = data.as_os_str().as_bytes().iter().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193));
    let folder = short_root.join(format!("cursio-{uid}-{hash:08x}"));
    if crate::config::socket_path_problem(&folder.join("cursio.sock")).is_none() && crate::peer::private_folder(&folder).is_ok() { folder } else { data }
}

/// The temporary folder of this person: `TMPDIR` or `/tmp` on a Unix, `%TEMP%` on Windows (the standard library knows which).
pub fn temp_dir() -> PathBuf {
    std::env::temp_dir()
}

/// The file that takes what is written to it and gives nothing back, as a place that is named to a program (`core.hooksPath` of a
/// plugin's git, the settings that a hermetic git of a test is told to read). The `/dev/null` that is a word of git's own diffs or of a
/// script that a Unix shell runs is not a place of this machine and stays as it is.
pub fn null_device() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

/// The names of the variables of the environment that a helper started with an empty one is given back, so that it still finds its home,
/// its temporary folder and the person's keys (a plugin's git: `plugin_install::run_git_with`). On a Unix they are the ones git read there
/// before; on Windows the folders of the account and the system, which that system's programs ask for by these names.
pub fn helper_env_names() -> &'static [&'static str] {
    #[cfg(unix)]
    {
        &["HOME", "USER", "LOGNAME", "TMPDIR", "SSH_AUTH_SOCK", "SYSTEMROOT"]
    }
    #[cfg(windows)]
    {
        &[
            "USERPROFILE",
            "HOMEDRIVE",
            "HOMEPATH",
            "APPDATA",
            "LOCALAPPDATA",
            "TEMP",
            "TMP",
            "SYSTEMROOT",
            "COMSPEC",
            "PATHEXT",
            "USERNAME",
            "SSH_AUTH_SOCK",
        ]
    }
}

/// The program of the login shell of this person, as the environment names it (`SHELL`): none where it names none. A Windows has no
/// login shell to start for a PATH that a person's profile makes, so it is none there and what asked it goes without.
pub fn login_shell_path() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        std::env::var_os("SHELL").map(PathBuf::from)
    }
    #[cfg(windows)]
    {
        None
    }
}

/// The letters that stand between the names of a place that is written as text: `/` on a Unix, where a `\` is a letter of a name, and `/` or
/// `\` on Windows, which reads both.
pub fn separators() -> &'static [char] {
    #[cfg(windows)]
    {
        &['/', '\\']
    }
    #[cfg(not(windows))]
    {
        &['/']
    }
}

/// `rel`, a place below another that a table or the program writes with `/` between its names (`.config/opencode`, `fish/fish_history`),
/// below `base`. On a Unix it is `base.join(rel)` as it always was. On Windows each name is added by itself, so the text of the place has one
/// kind of separator (`C:\Users\me\.config\opencode`, not `C:\Users\me\.config/opencode`): a program that reads the text of a path, or
/// a place that is written with the `\\?\` that takes no `/` at all, reads the second one wrongly.
pub fn below(base: &Path, rel: &str) -> PathBuf {
    #[cfg(unix)]
    {
        base.join(rel)
    }
    #[cfg(windows)]
    {
        below_by_names(base, rel)
    }
}

/// `below` the way Windows has it: a name at a time, an empty one (`a//b`, a `/` at the end) added as nothing.
#[cfg(any(windows, test))]
fn below_by_names(base: &Path, rel: &str) -> PathBuf {
    let mut place = base.to_path_buf();
    for name in rel.split('/').filter(|name| !name.is_empty()) {
        place.push(name);
    }
    place
}

/// What follows the last separator of a place that is written as text (a path that an agent reports, the program of a command line): the
/// name of the file, or none where the text ends in a separator, as `rsplit('/').next()` said everywhere this stands for it. For a text that
/// has no separator in it, all of it.
pub fn last_part(text: &str) -> &str {
    text.rsplit(separators()).next().unwrap_or(text)
}

/// The name of the place that a text names: `last_part` with the separators at its end ignored (`/home/me/code/` is `code`).
pub fn name_of(text: &str) -> &str {
    last_part(text.trim_end_matches(separators()))
}

/// Whether a word that stands among words (the first word of a title, of a command, a line that a search printed) looks like a place: it has a separator in it, which is all that a place says
/// that a name does not. `src/a.rs`, `./run`, `../x` and `/etc/hosts` are places on every system; on Windows so are `src\a.rs`, `.\run`, `..\x`, `\Users` and `\\host\share`, and `C:\work`, whose drive is
/// followed by one. A name with none in it (`Cargo.toml`, `agent_start`) is not one here, and an address (`https://x.org/a`) has them and is told from a place by the caller, which knows what it takes the
/// word for. A `\` is a letter of a name on a Unix.
pub fn looks_like_a_path(word: &str) -> bool {
    word.contains(separators())
}

/// Where the colon stands that ends a place in a text that says a place in a file (`a.rs:42`, `src\a.rs:42:7`): the first one that is not the colon of a drive. On Windows the colon of the drive that
/// begins the text (`C:\work\a.rs:42`, `\\?\C:\work\a.rs:42`) is passed over; a Unix has no drive, and its first colon is the one.
pub fn position_colon(text: &str) -> Option<usize> {
    #[cfg(windows)]
    {
        let drive = drive_len(text);
        text[drive..].find(':').map(|at| at + drive)
    }
    #[cfg(not(windows))]
    {
        text.find(':')
    }
}

/// How many bytes at the beginning of `text` are a drive of Windows that a separator follows: 2 for `C:\work` and `d:/work`, 6 for `\\?\C:\work`, and none for any other text: a letter and a colon with no separator after
/// them are not told from a file of one letter with a line after it (`a:12`), and that colon is the first one.
#[cfg(any(windows, test))]
fn drive_len(text: &str) -> usize {
    let (skipped, rest) = text.strip_prefix(r"\\?\").map_or((0, text), |rest| (4, rest));
    match rest.as_bytes() {
        [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic() => skipped + 2,
        _ => 0,
    }
}

/// Whether a place that is written as text starts at a root: `/` on a Unix, and on Windows also a drive (`C:\`, `C:/`) or a share
/// (`\\host\share`). A text with a `/` in front is rooted on Windows as well, for the place that a computer far away tells of.
pub fn is_rooted(text: &str) -> bool {
    text.starts_with('/') || is_rooted_on_windows(text)
}

#[cfg(windows)]
fn is_rooted_on_windows(text: &str) -> bool {
    windows_root(text)
}

#[cfg(not(windows))]
fn is_rooted_on_windows(_text: &str) -> bool {
    false
}

/// Whether the text starts the way a place of Windows does: `\\` (a share, or `\\?\`), or a letter, a colon and a separator.
#[cfg(any(windows, test))]
fn windows_root(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with("\\\\") || (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
}

/// What follows `~` and a separator in a place that is typed from the home folder: `code/app` for `~/code/app`, and for `~\code\app` on
/// Windows, where a person types either. None for any other text, and for `~` alone, which is the home folder itself.
pub fn tilde_below(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('~')?;
    let mut letters = rest.chars();
    match letters.next() {
        Some(first) if separators().contains(&first) => Some(letters.as_str()),
        _ => None,
    }
}

/// A place below the home folder as it is said from the home folder: `~/` and its names with `/` between them on every system, as the
/// config and the cards write it (a Windows reads `/` too), and not a text with `~/` in front and `\` between the names. `rest` is what
/// follows the home folder in the path (`Path::strip_prefix`).
pub fn tilde_form(rest: &Path) -> String {
    format!("~/{}", crate::os_fs::git_name(rest))
}

/// Where a scripted run of the app puts the files that it makes when the script names none: `/tmp` on a Unix, where those names have always
/// been, and the temporary folder of the person on Windows, which has no `/tmp`.
pub fn script_dir() -> PathBuf {
    #[cfg(unix)]
    {
        PathBuf::from("/tmp")
    }
    #[cfg(windows)]
    {
        temp_dir()
    }
}

/// What follows `folder` in `path`, where both are written as text and `path` is inside it: `src/a.rs` for `/work/app/src/a.rs` in
/// `/work/app` (or `/work/app/`). None where it is not inside, or is the folder itself. A Windows reads `\` and `/` as one, and tells a place by
/// the rule that decides whether two places are one (`os_fs::place_key`): the capital and the small letter of a name are one name, the drive
/// letter too, and `\\?\` in front of either is no part of the place. A Unix takes the words as they are.
pub fn inside<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    #[cfg(windows)]
    {
        crate::os_fs::inside_text(path, folder)
    }
    #[cfg(not(windows))]
    {
        let rest = path.strip_prefix(folder.trim_end_matches(separators()))?;
        let mut letters = rest.chars();
        match letters.next() {
            Some(first) if separators().contains(&first) => Some(letters.as_str()),
            _ => None,
        }
    }
}

/// A path that is written as text, with `/` between its names (`C:/data/a.log`) where Windows has `\`: the form that a glob is held against,
/// as globs are written with `/` on every system. A Unix says the text as it is.
pub fn with_slashes(text: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(windows)]
    {
        std::borrow::Cow::Owned(text.replace('\\', "/"))
    }
    #[cfg(not(windows))]
    {
        std::borrow::Cow::Borrowed(text)
    }
}

/// `base`, then `rel` below it, all as text (`below` for a folder that is kept as a `String`): `base/rel` on a Unix, as it was written
/// there, and a path with the one kind of separator on Windows.
pub fn join_text(base: &str, rel: &str) -> String {
    #[cfg(unix)]
    {
        format!("{base}/{rel}")
    }
    #[cfg(windows)]
    {
        below(Path::new(base), rel).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod folders_tests;

#[cfg(test)]
mod text_tests;

#[cfg(test)]
mod xdg_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn os(text: &str) -> Option<OsString> {
        Some(OsString::from(text))
    }

    /// A folder that a variable can name, whole on any system (a path on Windows needs its drive, so `/xdg` is not one there): the temporary folder, under a name, as `xdg_tests` makes one.
    fn whole(name: &str) -> OsString {
        std::env::temp_dir().join(name).into_os_string()
    }

    /// The same folder as a person's shell may leave it, with the separator at its end.
    fn slashed(folder: &OsString) -> OsString {
        let mut text = folder.clone();
        text.push(std::path::MAIN_SEPARATOR_STR);
        text
    }

    /// The folder that a variable of the environment names, as the rules of freedesktop read it: a whole path, and nothing else. Mended to the new fact (an empty `XDG_CONFIG_HOME` or
    /// `XDG_STATE_HOME`, or a relative one, was taken as it stood, and the files of the program went into the folder that it happened to run in; since `xdg_folder` it names nothing,
    /// as if it were not set, and the home's own folder is used). Where a whole path is named the places are still the ones that the code computed by itself before.
    fn named_folder(xdg: Option<OsString>) -> Option<PathBuf> {
        xdg.map(PathBuf::from).filter(|folder| folder.is_absolute())
    }

    /// The places that the code computed by itself before, written out as they were (and, for a variable that names nothing, as they are now), so that the new functions are held to them.
    fn old_config_path(xdg: Option<OsString>, home: &Path) -> PathBuf {
        named_folder(xdg).unwrap_or_else(|| home.join(".config")).join("cursio/config.toml")
    }

    fn old_data_dir(mac: bool, xdg: Option<OsString>, home: &Path) -> PathBuf {
        if mac {
            home.join("Library/Application Support/Cursio")
        } else {
            named_folder(xdg).unwrap_or_else(|| home.join(".local/state")).join("cursio")
        }
    }

    /// The homes that a person's environment can give, with the trailing slash that some shells leave, and the way a program with no
    /// `HOME` is told its home (a folder that is given to `home_of` and never read from the disk of the test).
    fn homes() -> Vec<PathBuf> {
        ["/Users/someone", "/Users/someone/", "/home/someone", "/var/empty", "/", "/home/some one/with space"].iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_folder_of_the_settings_is_what_xdg_says_and_else_dot_config_in_the_home_for_every_environment() {
        let named = whole("xdg-config");
        for home in homes() {
            for xdg in [None, os(""), Some(named.clone()), Some(slashed(&named)), os("relative/config")] {
                let new = config_dir_in(xdg.clone(), &home).join("cursio").join("config.toml");
                assert_eq!(new, old_config_path(xdg.clone(), &home), "home {home:?}, XDG_CONFIG_HOME {xdg:?}");
            }
        }
        let home = Path::new("/Users/someone");
        assert_eq!(config_dir_in(None, home), PathBuf::from("/Users/someone/.config"));
        assert_eq!(config_dir_in(Some(named.clone()), home), PathBuf::from(&named));
        // Mended to the new fact (`xdg_folder`, `xdg_tests`): what the environment says is taken as it is only where it names a whole folder; an empty one or a relative one is no answer,
        // and the settings are in `.config` of the home, not in the folder that the program runs in.
        for nothing in [os(""), os("relative/config")] {
            assert_eq!(config_dir_in(nothing.clone(), home), PathBuf::from("/Users/someone/.config"), "{nothing:?} names no whole folder");
        }
    }

    #[test]
    fn the_folder_of_what_cursio_keeps_is_the_same_on_a_mac_and_on_any_other_unix_as_it_always_was() {
        let named = whole("xdg-state");
        for home in homes() {
            for xdg in [None, os(""), Some(named.clone()), Some(slashed(&named)), os("relative/state")] {
                for mac in [true, false] {
                    assert_eq!(data_dir_in(mac, xdg.clone(), &home), old_data_dir(mac, xdg.clone(), &home), "mac {mac}, home {home:?}, XDG_STATE_HOME {xdg:?}");
                }
            }
        }
        let home = Path::new("/Users/someone");
        assert_eq!(data_dir_in(true, Some(named.clone()), home), PathBuf::from("/Users/someone/Library/Application Support/Cursio"), "a Mac ignores XDG");
        assert_eq!(data_dir_in(false, None, home), PathBuf::from("/Users/someone/.local/state/cursio"));
        assert_eq!(data_dir_in(false, Some(named.clone()), home), PathBuf::from(&named).join("cursio"));
        // Mended to the new fact (`xdg_folder`, `xdg_tests`): an empty variable or a relative one names no whole folder, so what the program keeps is below `.local/state` of the home, never in the
        // folder that it runs in.
        for nothing in [os(""), os("relative/state")] {
            assert_eq!(data_dir_in(false, nothing.clone(), home), PathBuf::from("/Users/someone/.local/state/cursio"), "{nothing:?} names no whole folder");
        }
    }

    #[test]
    fn the_home_is_what_the_environment_says_and_never_the_shared_folder_where_it_says_nothing() {
        let home_of = crate::config::home_of;
        assert_eq!(home_of(os("/Users/someone")), PathBuf::from("/Users/someone"));
        assert_eq!(home_of(os("/Users/someone/")), PathBuf::from("/Users/someone/"), "a trailing slash is kept as it was given");
        for none in [None, os("")] {
            let home = home_of(none.clone());
            assert!(home.is_absolute() && !home.starts_with("/tmp") && !home.as_os_str().is_empty(), "{none:?}: {home:?}");
        }
    }

    #[test]
    fn a_windows_folder_is_the_one_the_environment_names_and_else_the_one_windows_puts_below_the_home() {
        let home = Path::new("C:/Users/someone");
        assert_eq!(windows_folder(os("D:/Roaming"), home, "AppData/Roaming"), PathBuf::from("D:/Roaming"));
        assert_eq!(windows_folder(None, home, "AppData/Roaming"), PathBuf::from("C:/Users/someone/AppData/Roaming"));
        assert_eq!(windows_folder(os(""), home, "AppData/Local"), PathBuf::from("C:/Users/someone/AppData/Local"), "an empty name names nothing");
    }

    #[cfg(unix)]
    #[test]
    fn a_helper_with_an_empty_environment_is_given_back_the_names_that_git_was_given_before() {
        assert_eq!(helper_env_names(), ["HOME", "USER", "LOGNAME", "TMPDIR", "SSH_AUTH_SOCK", "SYSTEMROOT"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_helper_on_windows_is_given_back_the_folders_of_the_account_and_of_the_system() {
        let names = helper_env_names();
        for needed in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "TEMP", "SYSTEMROOT", "PATHEXT"] {
            assert!(names.contains(&needed), "{needed} is asked for by the programs of Windows");
        }
        assert!(!names.contains(&"HOME"), "a Windows account has no HOME");
    }

    #[cfg(unix)]
    #[test]
    fn the_places_that_need_no_environment_say_what_a_unix_says() {
        assert_eq!(null_device(), "/dev/null");
        assert_eq!(temp_dir(), std::env::temp_dir());
        assert_eq!(login_shell_path(), std::env::var_os("SHELL").map(PathBuf::from));
        assert_eq!(home_var(), std::env::var_os("HOME"));
        assert_eq!(runtime_dir(), crate::config::data_dir(), "the socket lives where the server's other files do");
        assert_eq!(runtime_dir().join("cursio.sock"), crate::config::socket_path());
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_places_are_the_ones_of_the_account_and_there_is_no_login_shell() {
        assert_eq!(null_device(), "NUL");
        assert_eq!(login_shell_path(), None);
        assert!(home_dir().is_absolute());
        assert!(config_dir().is_absolute());
        assert_eq!(runtime_dir(), crate::config::data_dir(), "the server's key file lives where its other files do");
        assert_eq!(home_var(), std::env::var_os("USERPROFILE"));
    }

    #[test]
    fn the_data_folder_on_windows_is_cursio_in_the_local_folder_that_does_not_roam_for_every_environment() {
        let home = Path::new("C:/Users/someone");
        assert_eq!(windows_data_dir(os("D:/Local"), home), PathBuf::from("D:/Local/cursio"));
        assert_eq!(windows_data_dir(None, home), PathBuf::from("C:/Users/someone/AppData/Local/cursio"));
        assert_eq!(windows_data_dir(os(""), home), PathBuf::from("C:/Users/someone/AppData/Local/cursio"), "an empty name names nothing");
    }

    #[test]
    fn a_place_on_windows_is_written_by_the_folder_it_is_in_and_never_by_a_tilde() {
        let (local, roaming, home) = (Path::new("C:/Users/me/AppData/Local"), Path::new("C:/Users/me/AppData/Roaming"), Path::new("C:/Users/me"));
        let folders = [("%LOCALAPPDATA%", local), ("%APPDATA%", roaming), ("%USERPROFILE%", home)];
        for (place, written) in [
            ("C:/Users/me/AppData/Roaming/cursio/config.toml", r"%APPDATA%\cursio\config.toml"),
            ("C:/Users/me/AppData/Local/cursio/server.json", r"%LOCALAPPDATA%\cursio\server.json"),
            ("C:/Users/me/AppData/Local/cursio", r"%LOCALAPPDATA%\cursio"),
            ("C:/Users/me/.claude/settings.json", r"%USERPROFILE%\.claude\settings.json"),
            ("C:/Users/me/AppData/LocalLow/x", r"%USERPROFILE%\AppData\LocalLow\x"),
            ("C:/Users/me", "%USERPROFILE%"),
            ("C:/Users/me/AppData/Roaming", "%APPDATA%"),
            ("C:/Users/you/.claude/settings.json", "C:/Users/you/.claude/settings.json"),
            ("D:/work/x", "D:/work/x"),
        ] {
            let said = shown_on_windows(Path::new(place), &folders);
            assert_eq!(said, written, "{place}");
            assert!(!said.contains('~'), "{said}");
        }
        // An account whose roaming folder is somewhere else is still named by it.
        let moved = [("%APPDATA%", Path::new("D:/Roaming")), ("%USERPROFILE%", home)];
        assert_eq!(shown_on_windows(Path::new("D:/Roaming/cursio/config.toml"), &moved), r"%APPDATA%\cursio\config.toml");
        // A folder that is not known is no folder: nothing is taken for it.
        let none = [("%APPDATA%", Path::new(""))];
        assert_eq!(shown_on_windows(Path::new("C:/Users/me/x"), &none), "C:/Users/me/x");
        // The folder that a person chose for all of it is the nearest, wherever it is, and is named by its variable.
        let chosen = [("%LOCALAPPDATA%", local), ("%USERPROFILE%", home), ("%CURSIO_HOME%", Path::new("C:/Users/me/AppData/Local/elsewhere"))];
        assert_eq!(shown_on_windows(Path::new("C:/Users/me/AppData/Local/elsewhere/window.log"), &chosen), r"%CURSIO_HOME%\window.log");
        assert_eq!(shown_on_windows(Path::new("C:/Users/me/AppData/Local/cursio/window.log"), &chosen), r"%LOCALAPPDATA%\cursio\window.log");
    }

    #[test]
    fn a_place_that_a_folder_of_windows_names_is_told_in_full_and_any_other_is_left_as_it_is() {
        let folders = [
            ("%LOCALAPPDATA%", Path::new(r"C:\Users\me\AppData\Local")),
            ("%APPDATA%", Path::new(r"C:\Users\me\AppData\Roaming")),
            ("%USERPROFILE%", Path::new(r"C:\Users\me")),
            ("%CURSIO_HOME%", Path::new("")),
        ];
        for (place, told) in [
            (r"%USERPROFILE%\.claude\settings.json", r"C:\Users\me\.claude\settings.json"),
            (r"%APPDATA%\cursio\config.toml", r"C:\Users\me\AppData\Roaming\cursio\config.toml"),
            (r"%LOCALAPPDATA%\cursio", r"C:\Users\me\AppData\Local\cursio"),
            ("%USERPROFILE%", r"C:\Users\me"),
            // A word that only begins like a name is no folder, and a folder that no one chose names nothing.
            (r"%USERPROFILE%x\y", r"%USERPROFILE%x\y"),
            (r"%CURSIO_HOME%\window.log", r"%CURSIO_HOME%\window.log"),
            // What is not named by one is as it was written: a `~` of a Mac, a folder in full, nothing.
            ("~/.claude/settings.json", "~/.claude/settings.json"),
            (r"D:\work\x", r"D:\work\x"),
            ("", ""),
        ] {
            assert_eq!(shown_in_full_on_windows(place, &folders), told, "{place}");
        }
        // The root of a drive ends in the backslash that what follows begins with, and says it once.
        let root = [("%CURSIO_HOME%", Path::new(r"D:\"))];
        assert_eq!(shown_in_full_on_windows(r"%CURSIO_HOME%\window.log", &root), r"D:\window.log");
        assert_eq!(shown_in_full_on_windows("%CURSIO_HOME%", &root), r"D:\");
    }

    #[cfg(windows)]
    #[test]
    fn what_cursio_reads_and_writes_is_told_on_windows_by_the_variables_of_the_system() {
        // The folders as this process has them, whatever they are: a place in one of them is named by it.
        assert_eq!(shown(&config_dir().join("cursio").join("config.toml")), r"%APPDATA%\cursio\config.toml");
        let home = crate::procinfo::home().unwrap_or_else(home_dir);
        assert_eq!(shown(&home.join(".claude").join("settings.json")), r"%USERPROFILE%\.claude\settings.json");
        let local = windows_data_dir(std::env::var_os("LOCALAPPDATA"), &home);
        assert_eq!(shown(&local.join("server.json")), r"%LOCALAPPDATA%\cursio\server.json");
    }
}

#[cfg(all(test, unix))]
mod runtime_dir_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_data_folder_too_deep_for_a_socket_gives_the_socket_a_short_folder_of_its_own() {
        let root = Path::new("/tmp").join(format!("cursio-runtime-dir-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // A folder that fits an address is the folder, as it always was.
        let near = PathBuf::from("/Users/someone/Library/Application Support/Cursio");
        assert_eq!(runtime_dir_in(near.clone(), &root, 501), near);
        // A home of forty letters that take two bytes each leaves no room: the address would be 130 bytes.
        let deep = PathBuf::from(format!("/Users/{}/Library/Application Support/Cursio", "\u{44f}".repeat(40)));
        assert!(crate::config::socket_path_problem(&deep.join("cursio.sock")).is_some());
        let short = runtime_dir_in(deep.clone(), &root, 501);
        assert_ne!(short, deep);
        assert!(short.starts_with(&root) && crate::config::socket_path_problem(&short.join("cursio.sock")).is_none(), "{short:?}");
        assert_eq!(runtime_dir_in(deep.clone(), &root, 501), short, "the same folder for the same data folder, whoever asks");
        // Another data folder has another one, and so has another user of the computer.
        let other = PathBuf::from(format!("/Users/{}/Library/Application Support/Cursio", "\u{44e}".repeat(40)));
        assert_ne!(runtime_dir_in(other, &root, 501), short);
        assert_ne!(runtime_dir_in(deep.clone(), &root, 502), short);
        assert_eq!(std::fs::metadata(&short).unwrap().permissions().mode() & 0o777, 0o700, "no one else enters it");
        // Where the short folder does not fit either, the data folder stays, and the server says why it cannot start.
        let far = Path::new("/tmp").join("x".repeat(100));
        assert_eq!(runtime_dir_in(deep.clone(), &far, 501), deep);
        let _ = std::fs::remove_dir_all(&root);
    }
}
