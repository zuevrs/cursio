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

/// The folder of the settings: `XDG_CONFIG_HOME` where it is set (even to nothing: what the environment says is taken as it is), else
/// `.config` in the home.
#[cfg(unix)]
pub fn config_dir() -> PathBuf {
    config_dir_in(std::env::var_os("XDG_CONFIG_HOME"), &home_dir())
}

/// The folder of the settings on Windows: the roaming folder of the account, `%APPDATA%`.
#[cfg(windows)]
pub fn config_dir() -> PathBuf {
    windows_folder(std::env::var_os("APPDATA"), &home_dir(), "AppData/Roaming")
}

/// `config_dir` with the environment given.
#[cfg(any(unix, test))]
pub(crate) fn config_dir_in(xdg_config_home: Option<OsString>, home: &Path) -> PathBuf {
    xdg_config_home.map(PathBuf::from).unwrap_or_else(|| home.join(".config"))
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
        windows_folder(std::env::var_os("LOCALAPPDATA"), &home_dir(), "AppData/Local").join("cursio")
    }
}

/// `data_dir` with the environment given: whether this is a Mac, `XDG_STATE_HOME` and the home.
#[cfg(any(unix, test))]
pub(crate) fn data_dir_in(mac: bool, xdg_state_home: Option<OsString>, home: &Path) -> PathBuf {
    if mac {
        home.join("Library/Application Support/Cursio")
    } else {
        xdg_state_home.map(PathBuf::from).unwrap_or_else(|| home.join(".local/state")).join("cursio")
    }
}

/// `named` when it is set and not empty, else `below` in the home: a Windows account whose `%APPDATA%` is not set has the folder where
/// Windows itself would have put it.
#[cfg(any(windows, test))]
fn windows_folder(named: Option<OsString>, home: &Path, below: &str) -> PathBuf {
    named.filter(|folder| !folder.is_empty()).map(PathBuf::from).unwrap_or_else(|| home.join(below))
}

/// The folder where the server keeps its socket, its log and what says that it runs. It is where `data_dir` is on every system today
/// (`CURSIO_HOME` moves both), and is asked by its own name so that a system that keeps a socket somewhere else says so here only.
pub fn runtime_dir() -> PathBuf {
    crate::config::data_dir()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn os(text: &str) -> Option<OsString> {
        Some(OsString::from(text))
    }

    /// The places that the code computed by itself before, written out as they were, so that the new functions are held to them.
    fn old_config_path(xdg: Option<OsString>, home: &Path) -> PathBuf {
        xdg.map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("cursio/config.toml")
    }

    fn old_data_dir(mac: bool, xdg: Option<OsString>, home: &Path) -> PathBuf {
        if mac {
            home.join("Library/Application Support/Cursio")
        } else {
            xdg.map(PathBuf::from).unwrap_or_else(|| home.join(".local/state")).join("cursio")
        }
    }

    /// The homes that a person's environment can give, with the trailing slash that some shells leave, and the way a program with no
    /// `HOME` is told its home (a folder that is given to `home_of` and never read from the disk of the test).
    fn homes() -> Vec<PathBuf> {
        ["/Users/someone", "/Users/someone/", "/home/someone", "/var/empty", "/", "/home/some one/with space"].iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_folder_of_the_settings_is_what_xdg_says_and_else_dot_config_in_the_home_for_every_environment() {
        for home in homes() {
            for xdg in [None, os(""), os("/xdg/config"), os("/xdg/config/"), os("relative/config")] {
                let new = config_dir_in(xdg.clone(), &home).join("cursio").join("config.toml");
                assert_eq!(new, old_config_path(xdg.clone(), &home), "home {home:?}, XDG_CONFIG_HOME {xdg:?}");
            }
        }
        assert_eq!(config_dir_in(None, Path::new("/Users/someone")), PathBuf::from("/Users/someone/.config"));
        assert_eq!(config_dir_in(os("/xdg"), Path::new("/Users/someone")), PathBuf::from("/xdg"));
        assert_eq!(config_dir_in(os(""), Path::new("/Users/someone")), PathBuf::from(""), "what the environment says, empty or not, is taken as it is");
    }

    #[test]
    fn the_folder_of_what_cursio_keeps_is_the_same_on_a_mac_and_on_any_other_unix_as_it_always_was() {
        for home in homes() {
            for xdg in [None, os(""), os("/xdg/state"), os("/xdg/state/")] {
                for mac in [true, false] {
                    assert_eq!(data_dir_in(mac, xdg.clone(), &home), old_data_dir(mac, xdg.clone(), &home), "mac {mac}, home {home:?}, XDG_STATE_HOME {xdg:?}");
                }
            }
        }
        let home = Path::new("/Users/someone");
        assert_eq!(data_dir_in(true, os("/xdg/state"), home), PathBuf::from("/Users/someone/Library/Application Support/Cursio"), "a Mac ignores XDG");
        assert_eq!(data_dir_in(false, None, home), PathBuf::from("/Users/someone/.local/state/cursio"));
        assert_eq!(data_dir_in(false, os("/xdg/state"), home), PathBuf::from("/xdg/state/cursio"));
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
        assert!(data_dir().ends_with("cursio"));
        assert!(home_dir().is_absolute());
    }
}
